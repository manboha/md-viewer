use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct Tab {
    pub id: u32,
    pub path: PathBuf,
    pub missing: bool,
    /// 3MB 넘는 파일을 "그래도 열기"로 확인한 탭. 탭을 갔다 돌아와도 확인 화면을 다시 보이지 않는다.
    pub large_ok: bool,
    /// D49: "이미지 불러오기"로 허용한 기준 폴더 밖 이미지(정규화한 경로). 이 탭에서만 보이고 탭을 닫으면 사라진다.
    pub allowed_images: Vec<PathBuf>,
}

#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct TabInfo {
    pub id: u32,
    pub name: String,
    pub path: String,
    pub missing: bool,
}

/// 열린 탭의 목록과 활성 탭. 경로는 이 안에만 있고 화면은 탭 번호로만 가리킨다.
#[derive(Default, Debug)]
pub struct Tabs {
    list: Vec<Tab>,
    active: Option<u32>,
    next_id: u32,
}

fn same_path(a: &Path, b: &Path) -> bool {
    a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase()
}

impl Tabs {
    /// 파일을 연다. 이미 열린 경로(대소문자 무시)면 그 탭을 활성화하고, 아니면 새 탭을 만든다.
    /// 반환: (탭 번호, 새로 만들었는지)
    pub fn open(&mut self, path: PathBuf) -> (u32, bool) {
        if let Some(t) = self.list.iter().find(|t| same_path(&t.path, &path)) {
            let id = t.id;
            self.active = Some(id);
            return (id, false);
        }
        self.next_id += 1;
        let id = self.next_id;
        self.list.push(Tab { id, path, missing: false, large_ok: false, allowed_images: Vec::new() });
        self.active = Some(id);
        (id, true)
    }

    pub fn activate(&mut self, id: u32) -> bool {
        if self.list.iter().any(|t| t.id == id) {
            self.active = Some(id);
            true
        } else {
            false
        }
    }

    /// 탭을 닫는다. 활성 탭이었으면 오른쪽 이웃, 없으면 왼쪽 이웃이 활성이 된다. 없는 번호는 false.
    pub fn close(&mut self, id: u32) -> bool {
        let Some(pos) = self.list.iter().position(|t| t.id == id) else { return false };
        self.list.remove(pos);
        if self.active == Some(id) {
            self.active = self.list.get(pos).or_else(|| pos.checked_sub(1).and_then(|p| self.list.get(p))).map(|t| t.id);
        }
        true
    }

    pub fn path_of(&self, id: u32) -> Option<PathBuf> {
        self.list.iter().find(|t| t.id == id).map(|t| t.path.clone())
    }

    pub fn active(&self) -> Option<u32> {
        self.active
    }

    pub fn active_path(&self) -> Option<PathBuf> {
        self.active.and_then(|id| self.path_of(id))
    }

    pub fn set_missing(&mut self, id: u32, missing: bool) {
        if let Some(t) = self.list.iter_mut().find(|t| t.id == id) {
            t.missing = missing;
        }
    }

    pub fn confirm_large(&mut self, id: u32) {
        if let Some(t) = self.list.iter_mut().find(|t| t.id == id) {
            t.large_ok = true;
        }
    }

    pub fn large_ok(&self, id: u32) -> bool {
        self.list.iter().any(|t| t.id == id && t.large_ok)
    }

    /// 밖 이미지를 이 탭에 허용하고 번호를 돌려준다(이미 허용했으면 그 번호). 없는 탭은 None.
    pub fn allow_image(&mut self, id: u32, p: PathBuf) -> Option<usize> {
        let t = self.list.iter_mut().find(|t| t.id == id)?;
        if let Some(i) = t.allowed_images.iter().position(|x| x == &p) {
            return Some(i);
        }
        t.allowed_images.push(p);
        Some(t.allowed_images.len() - 1)
    }

    /// 이 탭에서 이미 허용한 경로의 번호.
    pub fn allowed_index(&self, id: u32, p: &Path) -> Option<usize> {
        self.list.iter().find(|t| t.id == id)?.allowed_images.iter().position(|x| x == p)
    }

    pub fn allowed_image(&self, id: u32, i: usize) -> Option<PathBuf> {
        self.list.iter().find(|t| t.id == id)?.allowed_images.get(i).cloned()
    }

    pub fn infos(&self) -> Vec<TabInfo> {
        self.list
            .iter()
            .map(|t| TabInfo {
                id: t.id,
                name: t.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
                path: t.path.to_string_lossy().into_owned(),
                missing: t.missing,
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(s: &str) -> PathBuf {
        PathBuf::from(s)
    }

    #[test]
    fn open_new_then_duplicate_activates_existing() {
        let mut t = Tabs::default();
        let (a, created) = t.open(p(r"C:\v\A.md"));
        assert!(created);
        let (b, created) = t.open(p(r"C:\v\b.md"));
        assert!(created);
        assert_ne!(a, b);
        assert_eq!(t.active(), Some(b));
        let (again, created) = t.open(p(r"c:\V\a.MD")); // 대소문자만 다름
        assert!(!created);
        assert_eq!(again, a);
        assert_eq!(t.active(), Some(a));
        assert_eq!(t.infos().len(), 2);
    }

    #[test]
    fn close_moves_active_to_right_then_left() {
        let mut t = Tabs::default();
        let (a, _) = t.open(p("a.md"));
        let (b, _) = t.open(p("b.md"));
        let (c, _) = t.open(p("c.md"));
        t.activate(b);
        assert!(t.close(b));
        assert_eq!(t.active(), Some(c)); // 오른쪽 이웃
        assert!(t.close(c));
        assert_eq!(t.active(), Some(a)); // 오른쪽이 없으면 왼쪽
        assert!(t.close(a));
        assert_eq!(t.active(), None);
        assert!(t.infos().is_empty());
    }

    #[test]
    fn closing_inactive_tab_keeps_active() {
        let mut t = Tabs::default();
        let (a, _) = t.open(p("a.md"));
        let (b, _) = t.open(p("b.md"));
        assert!(t.close(a));
        assert_eq!(t.active(), Some(b));
    }

    #[test]
    fn unknown_ids_are_ignored() {
        let mut t = Tabs::default();
        let (a, _) = t.open(p("a.md"));
        assert!(!t.close(999));
        assert!(!t.activate(999));
        assert_eq!(t.active(), Some(a));
        assert_eq!(t.path_of(999), None);
        t.set_missing(999, true); // 무시
        assert!(!t.infos()[0].missing);
    }

    #[test]
    fn large_confirmation_is_per_tab() {
        let mut t = Tabs::default();
        let (a, _) = t.open(p("a.md"));
        let (b, _) = t.open(p("b.md"));
        assert!(!t.large_ok(a));
        t.confirm_large(a);
        assert!(t.large_ok(a));
        assert!(!t.large_ok(b));
        t.activate(b);
        t.activate(a);
        assert!(t.large_ok(a)); // 갔다 와도 유지
        t.close(a);
        let (a2, _) = t.open(p("a.md"));
        assert!(!t.large_ok(a2)); // 닫고 다시 열면 다시 확인
        t.confirm_large(999); // 없는 번호는 무시
    }

    #[test]
    fn allowed_images_are_per_tab() {
        let mut t = Tabs::default();
        let (a, _) = t.open(p("a.md"));
        let (b, _) = t.open(p("b.md"));
        let img = p(r"C:\밖\x.png");
        assert_eq!(t.allowed_index(a, &img), None);
        assert_eq!(t.allow_image(a, img.clone()), Some(0));
        assert_eq!(t.allow_image(a, img.clone()), Some(0)); // 중복은 같은 번호
        assert_eq!(t.allow_image(a, p(r"C:\밖\y.png")), Some(1));
        assert_eq!(t.allowed_index(a, &img), Some(0));
        assert_eq!(t.allowed_image(a, 0), Some(img.clone()));
        assert_eq!(t.allowed_index(b, &img), None, "다른 탭에는 허용되지 않음");
        assert_eq!(t.allowed_image(b, 0), None);
        assert_eq!(t.allow_image(999, img.clone()), None);
        t.close(a);
        let (a2, _) = t.open(p("a.md"));
        assert_eq!(t.allowed_index(a2, &img), None, "닫았다 다시 열면 다시 눌러야 함");
    }

    #[test]
    fn ids_are_not_reused_and_missing_flag_is_kept() {
        let mut t = Tabs::default();
        let (a, _) = t.open(p("a.md"));
        t.set_missing(a, true);
        assert!(t.infos()[0].missing);
        t.close(a);
        let (b, _) = t.open(p("a.md"));
        assert_ne!(a, b);
        assert!(!t.infos()[0].missing);
    }
}
