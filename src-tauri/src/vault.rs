use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

/// 색인에서 건너뛰는 폴더(소문자 비교). 앱은 이 폴더들도 쓰지 않는다.
const SKIP_DIRS: [&str; 4] = [".obsidian", ".git", ".trash", "node_modules"];

/// 열린 파일의 폴더에서 위로 올라가며 `.obsidian` 폴더가 있는 첫 곳. 없으면 파일의 폴더(설계 D7).
pub fn find_root(file: &Path) -> PathBuf {
    let start = file.parent().map(Path::to_path_buf).unwrap_or_else(|| PathBuf::from("."));
    let mut dir = Some(start.as_path());
    while let Some(d) = dir {
        if d.join(".obsidian").is_dir() {
            return d.to_path_buf();
        }
        dir = d.parent();
    }
    start
}

#[derive(Default, Debug)]
pub struct Index {
    /// 소문자 파일 이름(확장자 제외) → .md 경로들
    notes: HashMap<String, Vec<PathBuf>>,
    /// 소문자 파일 이름(확장자 포함) → 이미지 경로들
    attachments: HashMap<String, Vec<PathBuf>>,
}

fn lower_name(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default()
}

/// 파일 이름과 경로만 본다(내용은 읽지 않으므로 OneDrive 내려받기를 일으키지 않는다).
/// 심볼릭 링크·정션 폴더는 따라가지 않는다(순환과 볼트 밖으로 나가는 것을 막음).
pub fn build_index(root: &Path) -> Index {
    let mut idx = Index::default();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            let Ok(ft) = e.file_type() else { continue };
            let path = e.path();
            if ft.is_symlink() {
                continue;
            }
            if ft.is_dir() {
                if !SKIP_DIRS.contains(&lower_name(&path).as_str()) && !is_reparse_point(&path) {
                    stack.push(path);
                }
            } else if ft.is_file() {
                let name = lower_name(&path);
                if let Some(stem) = name.strip_suffix(".md") {
                    idx.notes.entry(stem.to_string()).or_default().push(path);
                } else if crate::render::is_image_name(&name) {
                    idx.attachments.entry(name).or_default().push(path);
                }
            }
        }
    }
    idx
}

#[cfg(windows)]
fn is_reparse_point(p: &Path) -> bool {
    use std::os::windows::fs::MetadataExt;
    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
    std::fs::symlink_metadata(p).is_ok_and(|m| m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0)
}
#[cfg(not(windows))]
fn is_reparse_point(_: &Path) -> bool {
    false
}

#[derive(Debug, PartialEq, Eq)]
pub struct Resolved {
    pub path: PathBuf,
    pub heading: Option<String>,
}

fn dir_components(p: &Path) -> Vec<String> {
    p.parent()
        .map(|d| {
            d.components()
                .filter_map(|c| match c {
                    Component::Normal(n) => Some(n.to_string_lossy().to_lowercase()),
                    _ => None,
                })
                .collect()
        })
        .unwrap_or_default()
}

/// 같은 이름이 여럿일 때의 순위(작을수록 우선): ① 열린 파일과 같은 폴더 ② 폴더 거리 ③ 경로 사전순.
fn rank(from_file: &Path, cand: &Path) -> (u8, usize, String) {
    let a = dir_components(from_file);
    let b = dir_components(cand);
    let common = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let dist = (a.len() - common) + (b.len() - common);
    (u8::from(dist != 0), dist, cand.to_string_lossy().to_lowercase())
}

/// `폴더/이름` 형태면 볼트 기준 경로 끝이 맞는 후보만 남긴다.
fn suffix_match(root: &Path, cand: &Path, name_lower: &str, with_ext: bool) -> bool {
    if !name_lower.contains('/') {
        return true;
    }
    let rel = cand.strip_prefix(root).unwrap_or(cand);
    let mut rel_s = rel.to_string_lossy().replace('\\', "/").to_lowercase();
    if !with_ext {
        if let Some(s) = rel_s.strip_suffix(".md") {
            rel_s = s.to_string();
        }
    }
    rel_s == name_lower || rel_s.ends_with(&format!("/{name_lower}"))
}

fn pick(root: &Path, list: Option<&Vec<PathBuf>>, name_lower: &str, with_ext: bool, from_file: &Path) -> Option<PathBuf> {
    list?
        .iter()
        .filter(|c| suffix_match(root, c, name_lower, with_ext))
        .min_by_key(|c| rank(from_file, c))
        .cloned()
}

impl Index {
    fn note_count(&self) -> usize {
        self.notes.values().map(Vec::len).sum()
    }

    /// 위키링크 대상(`노트`, `노트#제목`, `폴더/노트`, `노트.md`)을 파일로 바꾼다.
    pub fn resolve_note(&self, root: &Path, target: &str, from_file: &Path) -> Option<Resolved> {
        let (name, heading) = match target.split_once('#') {
            Some((n, h)) => (n, Some(h.trim().to_string()).filter(|h| !h.is_empty())),
            None => (target, None),
        };
        let name = name.trim().replace('\\', "/");
        if name.is_empty() {
            // `[[#제목]]`: 같은 문서 안
            return Some(Resolved { path: from_file.to_path_buf(), heading });
        }
        let mut lower = name.to_lowercase();
        if let Some(s) = lower.strip_suffix(".md") {
            lower = s.to_string();
        }
        let stem = lower.rsplit('/').next().unwrap_or(&lower).to_string();
        let path = pick(root, self.notes.get(&stem), &lower, false, from_file)?;
        Some(Resolved { path, heading })
    }

    /// 이미지 임베드 이름(`그림.png`, `img/그림.png`)을 파일로 바꾼다.
    pub fn resolve_attachment(&self, root: &Path, name: &str, from_file: &Path) -> Option<PathBuf> {
        let lower = name.trim().replace('\\', "/").to_lowercase();
        let file = lower.rsplit('/').next().unwrap_or(&lower).to_string();
        pick(root, self.attachments.get(&file), &lower, true, from_file)
    }
}

/// `%XX`를 풀어 쓴다(잘못된 것은 그대로 둔다).
pub fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Some(v) = std::str::from_utf8(&b[i + 1..i + 3]).ok().and_then(|h| u8::from_str_radix(h, 16).ok()) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub fn percent_encode_path(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~/".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// 볼트 안의 이미지 파일인지 확인한다. 정규화한 경로가 볼트 루트 안이고, 이미지 확장자이며, 실제 파일이어야 한다.
pub fn check_image_path(root: &Path, candidate: &Path) -> Option<PathBuf> {
    let root = root.canonicalize().ok()?;
    let p = candidate.canonicalize().ok()?;
    if !p.starts_with(&root) || !p.is_file() {
        return None;
    }
    let name = p.file_name()?.to_string_lossy().to_string();
    crate::render::is_image_name(&name).then_some(p)
}

/// 일반 마크다운 이미지(`img/a.png`)를 열린 파일의 폴더 기준으로 해석한다. 볼트 밖이면 None.
pub fn resolve_relative_image(root: &Path, from_file: &Path, rel: &str) -> Option<PathBuf> {
    let rel = percent_decode(rel);
    if rel.is_empty() || rel.contains(':') {
        return None; // 스킴·드라이브 문자
    }
    let rp = Path::new(&rel);
    if rp.is_absolute() || rel.starts_with('/') || rel.starts_with('\\') {
        return None;
    }
    check_image_path(root, &from_file.parent()?.join(rp))
}

/// D49·D52: 기준 폴더 밖 로컬 이미지 참조를 실제 파일로 해석한다(단추를 누를 때·허용 여부를 볼 때).
/// 상대 경로는 열린 파일의 폴더 기준, `C:\…`·`C:/…`는 절대 경로. 네트워크(UNC `\\`·`//`)와 스킴(`file:` 등)은
/// 접근하기 전에 거부한다(UNC는 경로를 확인하기만 해도 네트워크 인증을 시도할 수 있다).
/// 실제 이미지 파일이고 `root` 밖일 때만 정규화한 경로를 돌려준다(안이면 기존 경로가 처리).
pub fn outside_image_path(root: &Path, from_file: &Path, rel: &str) -> Option<PathBuf> {
    let rel = percent_decode(rel);
    if rel.is_empty() || rel.starts_with("\\\\") || rel.starts_with("//") || rel.chars().any(char::is_control) {
        return None;
    }
    let b = rel.as_bytes();
    let drive = b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b[2] == b'\\' || b[2] == b'/');
    let candidate = if drive {
        PathBuf::from(&rel)
    } else {
        // 드라이브 절대 경로가 아닌데 `:`가 있으면 스킴(file:, http: 등)이나 `C:a.png` 같은 드라이브 상대 경로
        if rel.contains(':') || rel.starts_with('/') || rel.starts_with('\\') {
            return None;
        }
        let parent = from_file.parent()?;
        if parent.to_string_lossy().starts_with("\\\\") && !parent.to_string_lossy().starts_with("\\\\?\\") {
            return None; // 네트워크 위치에서 연 파일의 밖 이미지는 다루지 않는다
        }
        parent.join(&rel)
    };
    let p = candidate.canonicalize().ok()?;
    if p.to_string_lossy().starts_with("\\\\?\\UNC\\") || !p.is_file() {
        return None;
    }
    if let Ok(r) = root.canonicalize() {
        if p.starts_with(&r) {
            return None;
        }
    }
    let name = p.file_name()?.to_string_lossy().to_string();
    crate::render::is_image_name(&name).then_some(p)
}

pub fn mime_for(p: &Path) -> &'static str {
    match p.extension().map(|e| e.to_string_lossy().to_lowercase()).as_deref() {
        Some("png") => "image/png",
        Some("jpg") | Some("jpeg") => "image/jpeg",
        Some("gif") => "image/gif",
        Some("webp") => "image/webp",
        Some("svg") => "image/svg+xml",
        Some("bmp") => "image/bmp",
        Some("avif") => "image/avif",
        _ => "application/octet-stream",
    }
}

// ---------- 볼트 하나와 목록 ----------

pub struct Vault {
    pub id: usize,
    pub root: PathBuf,
    index: Mutex<Option<Index>>,
    ready: Condvar,
    /// 색인을 마지막으로 다 만든 시각(D38: 오래됐는지 판단)
    built: Mutex<Option<Instant>>,
    /// 백그라운드 재색인이 돌고 있으면 true(겹쳐 시작하지 않음)
    rebuilding: AtomicBool,
}

impl Vault {
    #[cfg(test)]
    pub fn is_ready(&self) -> bool {
        self.index.lock().map(|g| g.is_some()).unwrap_or(false)
    }

    /// 색인이 끝날 때까지 기다린 뒤 쓴다(설계: 색인이 끝나기 전 위키링크 클릭은 끝날 때까지 기다림).
    pub fn with_index<R>(&self, f: impl FnOnce(&Index) -> R) -> R {
        let mut g = self.index.lock().unwrap_or_else(|e| e.into_inner());
        while g.is_none() {
            g = self.ready.wait(g).unwrap_or_else(|e| e.into_inner());
        }
        f(g.as_ref().expect("색인 준비됨"))
    }

    fn new(id: usize, root: PathBuf) -> Self {
        Vault { id, root, index: Mutex::new(None), ready: Condvar::new(), built: Mutex::new(None), rebuilding: AtomicBool::new(false) }
    }

    fn set_index(&self, idx: Index) {
        *self.index.lock().unwrap_or_else(|e| e.into_inner()) = Some(idx);
        *self.built.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
        self.ready.notify_all();
    }

    /// 색인을 지금 다시 만든다(호출한 스레드에서). 만드는 동안에도 옛 색인으로 다른 요청에 답한다.
    pub fn rebuild_now(&self) {
        let started = Instant::now();
        let idx = build_index(&self.root);
        eprintln!("[timing] 볼트 재색인(즉시, 노트 {}개): {:.1} ms", idx.note_count(), started.elapsed().as_secs_f64() * 1000.0);
        self.set_index(idx);
    }

    /// D38 ①: 위키링크를 누를 때. 못 찾았거나 찾은 파일이 없으면 즉시 다시 색인하고 한 번 더 찾는다.
    pub fn resolve_note_fresh(&self, target: &str, from: &Path) -> Option<Resolved> {
        let find = || self.with_index(|i| i.resolve_note(&self.root, target, from));
        match find() {
            Some(r) if r.path.is_file() => Some(r),
            _ => {
                self.rebuild_now();
                find().filter(|r| r.path.is_file())
            }
        }
    }

    /// D38 ②: 색인이 `max_age`보다 오래됐고 재색인 중이 아니면 백그라운드로 다시 만든다.
    /// 처음 색인이 아직 없으면(만드는 중) 시작하지 않는다. 끝나면 `on_done(id)`. 시작했으면 true.
    pub fn refresh_if_stale(self: &Arc<Self>, max_age: Duration, on_done: impl FnOnce(usize) + Send + 'static) -> bool {
        let stale = self.built.lock().unwrap_or_else(|e| e.into_inner()).is_some_and(|t| t.elapsed() >= max_age);
        if !stale || self.rebuilding.compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst).is_err() {
            return false;
        }
        let t = self.clone();
        std::thread::spawn(move || {
            let started = Instant::now();
            let idx = build_index(&t.root);
            eprintln!("[timing] 볼트 재색인(백그라운드, 노트 {}개): {:.1} ms", idx.note_count(), started.elapsed().as_secs_f64() * 1000.0);
            t.set_index(idx);
            t.rebuilding.store(false, Ordering::SeqCst);
            on_done(t.id);
        });
        true
    }

    /// 파일 경로 → 볼트 루트 기준 상대 경로(슬래시 구분). 볼트 밖이면 None.
    pub fn rel_url_path(&self, file: &Path) -> Option<String> {
        let root = self.root.canonicalize().ok()?;
        let f = file.canonicalize().ok()?;
        let rel = f.strip_prefix(&root).ok()?;
        Some(percent_encode_path(&rel.to_string_lossy().replace('\\', "/")))
    }
}

#[derive(Default)]
pub struct Vaults {
    list: Mutex<Vec<Arc<Vault>>>,
}

impl Vaults {
    /// 파일이 속한 볼트를 돌려준다. 처음 보는 루트면 만들고, 색인은 백그라운드 스레드에서 시작한다.
    /// `on_ready`는 새 색인이 끝났을 때 한 번 불린다(이미 있는 볼트면 불리지 않는다).
    pub fn for_file(&self, file: &Path, on_ready: impl FnOnce(usize) + Send + 'static) -> Arc<Vault> {
        let root = find_root(file);
        let key = root.canonicalize().unwrap_or_else(|_| root.clone());
        let mut list = self.list.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(v) = list.iter().find(|v| v.root.canonicalize().unwrap_or_else(|_| v.root.clone()) == key) {
            return v.clone();
        }
        let v = Arc::new(Vault::new(list.len(), root));
        list.push(v.clone());
        let t = v.clone();
        std::thread::spawn(move || {
            let started = std::time::Instant::now();
            let idx = build_index(&t.root);
            eprintln!("[timing] 볼트 색인(노트 {}개): {:.1} ms", idx.note_count(), started.elapsed().as_secs_f64() * 1000.0);
            t.set_index(idx);
            on_ready(t.id);
        });
        v
    }

    pub fn get(&self, id: usize) -> Option<Arc<Vault>> {
        self.list.lock().ok()?.get(id).cloned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn base(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("md-viewer-vault-{}", std::process::id())).join(name);
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn touch(p: &Path) {
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, "x").unwrap();
    }

    #[test]
    fn root_with_obsidian_folder() {
        let b = base("root1");
        fs::create_dir_all(b.join(".obsidian")).unwrap();
        touch(&b.join("하위").join("깊은").join("n.md"));
        assert_eq!(find_root(&b.join("하위").join("깊은").join("n.md")), b);
    }

    #[test]
    fn root_without_obsidian_is_file_folder() {
        let b = base("root2");
        touch(&b.join("a").join("n.md"));
        assert_eq!(find_root(&b.join("a").join("n.md")), b.join("a"));
    }

    #[test]
    fn index_skips_special_folders_and_finds_files() {
        let b = base("idx");
        touch(&b.join("a.md"));
        touch(&b.join("sub").join("B.MD"));
        touch(&b.join(".obsidian").join("x.md"));
        touch(&b.join(".git").join("y.md"));
        touch(&b.join("node_modules").join("z.md"));
        touch(&b.join("img").join("P.PNG"));
        touch(&b.join("img").join("t.txt"));
        let i = build_index(&b);
        assert!(i.notes.contains_key("a") && i.notes.contains_key("b"));
        assert_eq!(i.notes.len(), 2, "{:?}", i.notes.keys());
        assert!(i.attachments.contains_key("p.png"));
        assert_eq!(i.attachments.len(), 1);
    }

    #[test]
    fn resolve_variants() {
        let b = base("res");
        touch(&b.join("노트.md"));
        touch(&b.join("폴더").join("깊은.md"));
        let i = build_index(&b);
        let from = b.join("노트.md");
        let r = |t: &str| i.resolve_note(&b, t, &from);
        assert_eq!(r("노트").unwrap().path, b.join("노트.md"));
        assert_eq!(r("노트.md").unwrap().path, b.join("노트.md"));
        assert_eq!(r("폴더/깊은").unwrap().path, b.join("폴더").join("깊은.md"));
        assert_eq!(r("깊은#절 하나").unwrap().heading.as_deref(), Some("절 하나"));
        assert!(r("없는 노트").is_none());
        assert!(r("엉뚱한/깊은").is_none());
        let same = r("#제목").unwrap();
        assert_eq!(same.path, from);
        assert_eq!(same.heading.as_deref(), Some("제목"));
    }

    #[test]
    fn same_name_prefers_same_folder_then_closer_then_alphabetical() {
        let b = base("dup");
        touch(&b.join("a.md"));
        touch(&b.join("sub").join("a.md"));
        touch(&b.join("sub").join("deep").join("a.md"));
        touch(&b.join("x").join("y").join("a.md"));
        touch(&b.join("sub").join("b.md"));
        touch(&b.join("sub").join("deep").join("c.md"));
        touch(&b.join("top.md"));
        let i = build_index(&b);
        // 같은 폴더가 우선
        assert_eq!(i.resolve_note(&b, "a", &b.join("top.md")).unwrap().path, b.join("a.md"));
        assert_eq!(i.resolve_note(&b, "a", &b.join("sub").join("b.md")).unwrap().path, b.join("sub").join("a.md"));
        // 같은 폴더에 없으면 폴더 거리: deep/c.md 에서는 deep/a.md (거리 0)
        assert_eq!(i.resolve_note(&b, "a", &b.join("sub").join("deep").join("c.md")).unwrap().path, b.join("sub").join("deep").join("a.md"));
        // 거리가 같으면 경로 사전순: x/y/a.md(거리 2+), sub/a.md 는 sub 기준 거리가 더 가깝다
        let from = b.join("sub").join("other").join("o.md");
        touch(&from);
        let i = build_index(&b);
        assert_eq!(i.resolve_note(&b, "a", &from).unwrap().path, b.join("sub").join("a.md"));
    }

    #[test]
    fn tie_breaks_alphabetically() {
        let b = base("tie");
        touch(&b.join("p").join("a.md"));
        touch(&b.join("q").join("a.md"));
        touch(&b.join("r").join("o.md"));
        let i = build_index(&b);
        assert_eq!(i.resolve_note(&b, "a", &b.join("r").join("o.md")).unwrap().path, b.join("p").join("a.md"));
    }

    #[test]
    fn attachment_resolution() {
        let b = base("att");
        touch(&b.join("img").join("Pic.PNG"));
        touch(&b.join("other").join("pic.png"));
        touch(&b.join("n.md"));
        let i = build_index(&b);
        let from = b.join("n.md");
        assert!(i.resolve_attachment(&b, "pic.png", &from).is_some());
        assert_eq!(i.resolve_attachment(&b, "img/pic.png", &from).unwrap(), b.join("img").join("Pic.PNG"));
        assert!(i.resolve_attachment(&b, "nope.png", &from).is_none());
    }

    #[test]
    fn with_index_waits_until_ready() {
        let b = base("wait");
        touch(&b.join("n.md"));
        let v = Arc::new(Vault::new(0, b.clone()));
        let w = v.clone();
        let t = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(200));
            w.set_index(build_index(&w.root));
        });
        assert!(!v.is_ready());
        let started = std::time::Instant::now();
        let found = v.with_index(|i| i.notes.contains_key("n"));
        assert!(found);
        assert!(started.elapsed() >= std::time::Duration::from_millis(150), "기다리지 않음");
        t.join().unwrap();
    }

    #[test]
    fn image_path_checks() {
        let b = base("imgchk");
        let vault = b.join("vault");
        touch(&vault.join("n.md"));
        touch(&vault.join("img").join("a.png"));
        touch(&vault.join("img").join("a.txt"));
        touch(&b.join("outside.png"));
        let from = vault.join("n.md");
        assert!(resolve_relative_image(&vault, &from, "img/a.png").is_some());
        assert!(resolve_relative_image(&vault, &from, "img/%EA%B0%80.png").is_none()); // 없는 파일
        assert!(resolve_relative_image(&vault, &from, "img/a.txt").is_none()); // 이미지 아님
        assert!(resolve_relative_image(&vault, &from, "../outside.png").is_none()); // 볼트 밖
        assert!(resolve_relative_image(&vault, &from, "img/../../outside.png").is_none());
        assert!(resolve_relative_image(&vault, &from, &b.join("outside.png").to_string_lossy()).is_none()); // 절대 경로
        assert!(resolve_relative_image(&vault, &from, "https://example.com/a.png").is_none());
        assert!(resolve_relative_image(&vault, &from, "file:///C:/x.png").is_none());
        assert!(resolve_relative_image(&vault, &from, "").is_none());
    }

    #[cfg(windows)]
    #[test]
    fn junction_out_of_vault_is_rejected() {
        let b = base("junction");
        let vault = b.join("vault");
        touch(&vault.join("n.md"));
        touch(&b.join("secret").join("s.png"));
        let link = vault.join("link");
        let ok = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(&link)
            .arg(b.join("secret"))
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false);
        if !ok {
            eprintln!("정션을 만들 수 없어 건너뜀");
            return;
        }
        assert!(check_image_path(&vault, &link.join("s.png")).is_none());
        // 색인도 정션 안으로 들어가지 않는다
        let i = build_index(&vault);
        assert!(i.attachments.is_empty());
    }

    fn ready_vault(root: &Path) -> Arc<Vault> {
        let v = Arc::new(Vault::new(0, root.to_path_buf()));
        v.set_index(build_index(root));
        v
    }

    #[test]
    fn click_finds_note_created_after_index() {
        let b = base("fresh_new");
        touch(&b.join("a.md"));
        let v = ready_vault(&b);
        let from = b.join("a.md");
        touch(&b.join("sub").join("새 노트.md"));
        assert_eq!(v.resolve_note_fresh("새 노트", &from).map(|r| r.path), Some(b.join("sub").join("새 노트.md")));
        // 재색인 뒤 색인 자체에도 들어 있다(흐린 링크 다시 확인에 쓰임)
        assert!(v.with_index(|i| i.resolve_note(&b, "새 노트", &from)).is_some());
    }

    #[test]
    fn click_follows_renamed_note() {
        let b = base("fresh_ren");
        touch(&b.join("a.md"));
        touch(&b.join("old").join("n.md"));
        let v = ready_vault(&b);
        let from = b.join("a.md");
        fs::create_dir_all(b.join("new")).unwrap();
        fs::rename(b.join("old").join("n.md"), b.join("new").join("n.md")).unwrap();
        assert_eq!(v.resolve_note_fresh("n", &from).map(|r| r.path), Some(b.join("new").join("n.md")));
        // 지운 노트는 재색인 뒤에도 없음
        fs::remove_file(b.join("new").join("n.md")).unwrap();
        assert!(v.resolve_note_fresh("n", &from).is_none());
    }

    #[test]
    fn stale_index_rebuilds_in_background_once() {
        let b = base("stale");
        touch(&b.join("a.md"));
        let v = ready_vault(&b);
        touch(&b.join("later.md"));
        touch(&b.join("img").join("later.png"));
        // 아직 새 색인이면 시작하지 않음
        assert!(!v.refresh_if_stale(Duration::from_secs(30), |_| {}));
        let (tx, rx) = std::sync::mpsc::channel();
        assert!(v.refresh_if_stale(Duration::ZERO, move |id| { let _ = tx.send(id); }));
        assert_eq!(rx.recv_timeout(Duration::from_secs(10)), Ok(0));
        let from = b.join("a.md");
        assert!(v.with_index(|i| i.resolve_note(&b, "later", &from)).is_some());
        assert!(v.with_index(|i| i.resolve_attachment(&b, "later.png", &from)).is_some());
        // 방금 다시 만들었으므로 오래되지 않음
        assert!(!v.refresh_if_stale(Duration::from_secs(30), |_| {}));
    }

    #[test]
    fn no_second_background_rebuild_while_running() {
        let b = base("stale2");
        touch(&b.join("a.md"));
        let v = ready_vault(&b);
        v.rebuilding.store(true, Ordering::SeqCst); // 다른 재색인이 돌고 있는 것처럼
        assert!(!v.refresh_if_stale(Duration::ZERO, |_| {}));
        v.rebuilding.store(false, Ordering::SeqCst);
        // 처음 색인이 아직 없으면(처음 색인이 도는 중) 시작하지 않음
        let fresh = Arc::new(Vault::new(1, b.clone()));
        assert!(!fresh.refresh_if_stale(Duration::ZERO, |_| {}));
    }

    #[test]
    fn percent_round_trip() {
        assert_eq!(percent_decode("%EB%85%B8%ED%8A%B8%20a"), "노트 a");
        assert_eq!(percent_decode("100%"), "100%");
        assert_eq!(percent_decode("%zz"), "%zz");
        assert_eq!(percent_decode(&percent_encode_path("한글 폴더/a b.png")), "한글 폴더/a b.png");
    }

    #[test]
    fn outside_image_relative_and_absolute() {
        let b = base("outside1");
        let root = b.join("v");
        touch(&root.join("n.md"));
        touch(&root.join("in.png"));
        touch(&b.join("밖 그림.png"));
        touch(&b.join("note.txt"));
        let from = root.join("n.md");
        let out = b.join("밖 그림.png").canonicalize().unwrap();
        assert_eq!(outside_image_path(&root, &from, "../밖 그림.png"), Some(out.clone()));
        assert_eq!(outside_image_path(&root, &from, "../%EB%B0%96%20%EA%B7%B8%EB%A6%BC.png"), Some(out.clone()));
        let abs = b.join("밖 그림.png").to_string_lossy().into_owned();
        assert_eq!(outside_image_path(&root, &from, &abs), Some(out.clone()));
        assert_eq!(outside_image_path(&root, &from, &abs.replace('\\', "/")), Some(out));
        assert_eq!(outside_image_path(&root, &from, "in.png"), None, "기준 폴더 안은 기존 경로가 처리");
        assert_eq!(outside_image_path(&root, &from, "../note.txt"), None, "이미지 확장자만");
        assert_eq!(outside_image_path(&root, &from, "../없음.png"), None);
        assert_eq!(outside_image_path(&root, &from, ""), None);
    }

    #[test]
    fn outside_image_rejects_network_and_schemes() {
        let b = base("outside2");
        let from = b.join("n.md");
        touch(&from);
        for bad in [r"\\server\share\a.png", "//server/share/a.png", "file:///C:/a.png", "C:a.png", "/a.png", r"\a.png", "http://x/a.png"] {
            assert_eq!(outside_image_path(&b, &from, bad), None, "{bad}");
        }
    }
}
