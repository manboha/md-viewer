//! 사이드바 폴더 탐색: 한 폴더의 이름 목록만 읽는다(재귀·색인 없음). 파일 내용은 읽지 않으므로
//! OneDrive 내려받기를 일으키지 않는다. 읽기 전용.

use std::path::{Path, PathBuf};

/// 사이드바에서 숨기는 폴더(볼트 색인과 같은 기준).
const SKIP_DIRS: [&str; 4] = [".obsidian", ".git", ".trash", "node_modules"];

#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub name: String,
    pub dir: bool,
}

fn is_markdown_name(lower: &str) -> bool {
    lower.ends_with(".md") || lower.ends_with(".markdown")
}

#[cfg(windows)]
fn is_hidden_or_system(m: &std::fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    const HIDDEN: u32 = 0x2;
    const SYSTEM: u32 = 0x4;
    m.file_attributes() & (HIDDEN | SYSTEM) != 0
}
#[cfg(not(windows))]
fn is_hidden_or_system(_: &std::fs::Metadata) -> bool {
    false
}

/// 폴더 안의 하위 폴더(먼저)와 .md/.markdown 파일(이름순, 대소문자 무시). 숨김·시스템 항목,
/// 점으로 시작하는 이름, 심볼릭 링크, `SKIP_DIRS`는 뺀다. 재해석 지점(OneDrive 폴더 등)은 숨기지 않는다.
pub fn list_dir(dir: &Path) -> std::io::Result<Vec<(Entry, PathBuf)>> {
    let mut out: Vec<(Entry, PathBuf)> = Vec::new();
    for e in std::fs::read_dir(dir)?.flatten() {
        let Ok(ft) = e.file_type() else { continue };
        if ft.is_symlink() {
            continue;
        }
        let name = e.file_name().to_string_lossy().into_owned();
        let lower = name.to_lowercase();
        if name.starts_with('.') {
            continue;
        }
        let is_dir = ft.is_dir();
        if is_dir {
            if SKIP_DIRS.contains(&lower.as_str()) {
                continue;
            }
        } else if !(ft.is_file() && is_markdown_name(&lower)) {
            continue;
        }
        if e.metadata().is_ok_and(|m| is_hidden_or_system(&m)) {
            continue;
        }
        out.push((Entry { name, dir: is_dir }, e.path()));
    }
    out.sort_by_cached_key(|(e, _)| (!e.dir, e.name.to_lowercase()));
    Ok(out)
}

/// 상위 폴더. 드라이브 루트(`C:\`)나 UNC 공유 루트처럼 더 올라갈 곳이 없으면 None.
pub fn parent_of(dir: &Path) -> Option<PathBuf> {
    dir.parent().filter(|p| !p.as_os_str().is_empty()).map(Path::to_path_buf)
}

/// 사이드바 머리글에 보일 이름: 폴더 이름, 루트면 경로 전체(`D:\`).
pub fn display_name(dir: &Path) -> String {
    dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| dir.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("md-viewer-browse-{}", std::process::id())).join(name);
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn lists_folders_first_then_markdown_sorted_and_filtered() {
        let d = make("sorted");
        for f in ["b.md", "A.md", "c.markdown", "note.txt", "img.png", ".hidden.md"] {
            std::fs::write(d.join(f), "x").unwrap();
        }
        for sub in ["zeta", "Alpha", ".obsidian", ".git", "node_modules", ".dot"] {
            std::fs::create_dir(d.join(sub)).unwrap();
        }
        let names: Vec<(String, bool)> = list_dir(&d).unwrap().into_iter().map(|(e, _)| (e.name, e.dir)).collect();
        assert_eq!(
            names,
            vec![
                ("Alpha".to_string(), true),
                ("zeta".to_string(), true),
                ("A.md".to_string(), false),
                ("b.md".to_string(), false),
                ("c.markdown".to_string(), false),
            ]
        );
    }

    #[test]
    fn paths_point_at_the_listed_entries_and_empty_folder_is_fine() {
        let d = make("paths");
        assert!(list_dir(&d).unwrap().is_empty());
        std::fs::write(d.join("x.md"), "x").unwrap();
        let l = list_dir(&d).unwrap();
        assert_eq!(l[0].1, d.join("x.md"));
    }

    #[test]
    fn missing_folder_is_an_error() {
        assert!(list_dir(&make("gone").join("nope")).is_err());
    }

    #[test]
    fn parent_stops_at_the_root() {
        assert_eq!(parent_of(Path::new(r"D:\a\b")), Some(PathBuf::from(r"D:\a")));
        assert_eq!(parent_of(Path::new(r"D:\a")), Some(PathBuf::from(r"D:\")));
        assert_eq!(parent_of(Path::new(r"D:\")), None);
        assert_eq!(display_name(Path::new(r"D:\a\b")), "b");
        assert_eq!(display_name(Path::new(r"D:\")), r"D:\");
    }
}
