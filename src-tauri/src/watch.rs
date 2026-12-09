use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// 짧은 시간에 몰려 오는 신호를 하나로 묶는 시간.
pub const BATCH: Duration = Duration::from_millis(80);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    /// 파일이 있다(새로 생기거나 바뀜). 다시 읽을 것.
    Changed,
    /// 파일이 없다(지워지거나 이름이 바뀜).
    Missing,
}

/// 이벤트 경로 중 하나라도 감시 대상과 파일 이름이 같으면 true(윈도: 대소문자 무시).
pub fn matches(paths: &[PathBuf], target: &Path) -> bool {
    let Some(want) = target.file_name().map(|n| n.to_string_lossy().to_lowercase()) else {
        return false;
    };
    paths
        .iter()
        .any(|p| p.file_name().is_some_and(|n| n.to_string_lossy().to_lowercase() == want))
}

/// 열린 파일의 상위 폴더를 감시한다(바꿔치기 저장을 잡으려고 파일이 아니라 폴더).
/// 반환값을 버리면 감시가 멈춘다. 콜백은 하나의 스레드에서 순서대로 불린다.
pub fn start(
    target: PathBuf,
    on_change: impl Fn(Change) + Send + 'static,
) -> notify::Result<RecommendedWatcher> {
    let target = std::path::absolute(&target).unwrap_or(target);
    let dir = target
        .parent()
        .map(Path::to_path_buf)
        .ok_or_else(|| notify::Error::generic("상위 폴더 없음"))?;

    let (tx, rx) = mpsc::channel::<()>();
    let t = target.clone();
    let mut watcher = notify::recommended_watcher(move |res: notify::Result<Event>| {
        if let Ok(ev) = res {
            if matches(&ev.paths, &t) {
                let _ = tx.send(());
            }
        }
    })?;
    watcher.watch(&dir, RecursiveMode::NonRecursive)?;

    std::thread::spawn(move || {
        // watcher가 버려지면 tx도 버려져 recv가 끝난다.
        while rx.recv().is_ok() {
            // 첫 신호 뒤 BATCH 동안 오는 신호를 모두 삼킨다.
            let deadline = Instant::now() + BATCH;
            loop {
                let left = deadline.saturating_duration_since(Instant::now());
                if left.is_zero() || rx.recv_timeout(left).is_err() {
                    break;
                }
            }
            // 이벤트 종류가 아니라 그때의 파일 상태로 판단한다.
            on_change(if target.exists() { Change::Changed } else { Change::Missing });
        }
    });
    Ok(watcher)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir()
            .join(format!("md-viewer-watch-{}", std::process::id()))
            .join(name)
            .join("한글 폴더");
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn collect(target: &Path) -> (RecommendedWatcher, mpsc::Receiver<Change>) {
        let (tx, rx) = mpsc::channel();
        let w = start(target.to_path_buf(), move |c| {
            let _ = tx.send(c);
        })
        .unwrap();
        (w, rx)
    }

    const WAIT: Duration = Duration::from_secs(2);

    #[test]
    fn name_matching() {
        let t = Path::new(r"C:\a\공백 있는 파일.MD");
        assert!(matches(&[PathBuf::from(r"C:\a\공백 있는 파일.md")], t));
        assert!(matches(&[PathBuf::from(r"C:\a\x.tmp"), PathBuf::from(r"C:\a\공백 있는 파일.MD")], t));
        assert!(!matches(&[PathBuf::from(r"C:\a\다른.md")], t));
        assert!(!matches(&[], t));
    }

    #[test]
    fn overwrite_in_place() {
        let d = dir("overwrite");
        let f = d.join("공백 있는 파일.md");
        fs::write(&f, "처음").unwrap();
        let (_w, rx) = collect(&f);
        std::thread::sleep(Duration::from_millis(200));
        fs::write(&f, "바뀜").unwrap();
        assert_eq!(rx.recv_timeout(WAIT), Ok(Change::Changed));
    }

    #[test]
    fn replace_via_temp_file() {
        let d = dir("replace");
        let f = d.join("note.md");
        fs::write(&f, "처음").unwrap();
        let (_w, rx) = collect(&f);
        std::thread::sleep(Duration::from_millis(200));
        let tmp = d.join("note.md.tmp123");
        fs::write(&tmp, "바뀜").unwrap();
        fs::rename(&tmp, &f).unwrap();
        assert_eq!(rx.recv_timeout(WAIT), Ok(Change::Changed));
        assert_eq!(fs::read_to_string(&f).unwrap(), "바뀜");
    }

    #[test]
    fn other_files_are_ignored() {
        let d = dir("other");
        let f = d.join("note.md");
        fs::write(&f, "처음").unwrap();
        let (_w, rx) = collect(&f);
        std::thread::sleep(Duration::from_millis(200));
        fs::write(d.join("다른.md"), "x").unwrap();
        assert!(rx.recv_timeout(Duration::from_millis(500)).is_err());
    }

    #[test]
    fn delete_then_recreate() {
        let d = dir("delete");
        let f = d.join("note.md");
        fs::write(&f, "처음").unwrap();
        let (_w, rx) = collect(&f);
        std::thread::sleep(Duration::from_millis(200));
        fs::remove_file(&f).unwrap();
        assert_eq!(rx.recv_timeout(WAIT), Ok(Change::Missing));
        std::thread::sleep(Duration::from_millis(200));
        fs::write(&f, "다시").unwrap();
        assert_eq!(rx.recv_timeout(WAIT), Ok(Change::Changed));
    }

    #[test]
    fn rapid_writes_are_batched() {
        let d = dir("rapid");
        let f = d.join("note.md");
        fs::write(&f, "0").unwrap();
        let (_w, rx) = collect(&f);
        std::thread::sleep(Duration::from_millis(200));
        for i in 1..=10 {
            fs::write(&f, i.to_string()).unwrap();
            std::thread::sleep(Duration::from_millis(5));
        }
        let mut n = 0;
        while rx.recv_timeout(Duration::from_millis(500)).is_ok() {
            n += 1;
        }
        assert!(n >= 1, "신호 없음");
        assert!(n < 10, "묶이지 않음: {n}번");
        assert_eq!(fs::read_to_string(&f).unwrap(), "10");
    }
}
