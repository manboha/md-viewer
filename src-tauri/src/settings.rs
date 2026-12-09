//! 설정 파일 `%APPDATA%\md-viewer\settings.json` 하나. 앱이 쓰는 유일한 파일이다.
//! 쓸 때는 임시 파일에 쓴 뒤 교체하고, 깨진 파일은 지우지 않고 이름을 바꿔 남긴다.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const FILE_NAME: &str = "settings.json";

/// 마지막 창 위치·크기. 위치는 물리 픽셀, 크기는 논리 크기(모니터 배율이 달라져도 같은 모양). 최대화면 일반 크기를 담는다.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct WindowState {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
    pub maximized: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Settings {
    pub sidebar_open: bool,
    /// 오른쪽 목차 패널 열림
    pub toc_open: bool,
    pub font: String,
    pub font_size: u32,
    pub width: u32,
    pub line_height: f32,
    /// 사이드바가 마지막으로 보인 폴더. Rust만 정한다(화면이 보내는 값은 무시, `with_screen_values`).
    pub last_dir: Option<String>,
    /// 마지막 창 위치·크기. Rust만 정한다.
    pub window: Option<WindowState>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            sidebar_open: true,
            toc_open: true,
            font: crate::i18n::default_font().into(),
            font_size: 16,
            width: 720,
            line_height: 1.7,
            last_dir: None,
            window: None,
        }
    }
}

impl Settings {
    /// 범위를 벗어난 값을 고친다. 글꼴 이름에는 CSS를 깨뜨릴 글자를 허용하지 않는다.
    pub fn clamped(mut self) -> Self {
        let d = Settings::default();
        self.font = self
            .font
            .chars()
            .filter(|c| !c.is_control() && !";{}\"'\\<>()/*`".contains(*c))
            .take(64)
            .collect::<String>()
            .trim()
            .to_string();
        if self.font.is_empty() {
            self.font = d.font;
        }
        self.font_size = self.font_size.clamp(12, 28);
        self.width = self.width.clamp(480, 1200);
        self.line_height = if self.line_height.is_finite() { self.line_height.clamp(1.3, 2.2) } else { d.line_height };
        self.last_dir = self.last_dir.take().filter(|p| !p.trim().is_empty() && p.len() <= 1024 && !p.chars().any(char::is_control));
        if let Some(w) = self.window.as_mut() {
            w.x = w.x.clamp(-32000, 32000);
            w.y = w.y.clamp(-32000, 32000);
            w.w = w.w.clamp(640, 8000);
            w.h = w.h.clamp(420, 8000);
        }
        self
    }

    /// 화면이 보낸 설정을 받아들이되, 폴더·창 위치처럼 Rust만 정하는 값은 지금 값을 그대로 둔다.
    pub fn with_screen_values(&self, incoming: Settings) -> Settings {
        Settings { last_dir: self.last_dir.clone(), window: self.window.clone(), ..incoming }.clamped()
    }
}

/// 설정 폴더(`%APPDATA%\md-viewer`). 환경 변수가 없으면 None.
pub fn dir() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("md-viewer"))
}

/// 1970-01-01부터의 초 → `yyyyMMdd-HHmmss`(UTC). 날짜 라이브러리 없이 계산한다.
fn stamp(secs: u64) -> String {
    let days = (secs / 86400) as i64;
    let rem = secs % 86400;
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}{m:02}{d:02}-{:02}{:02}{:02}", rem / 3600, rem % 3600 / 60, rem % 60)
}

/// `load`의 결과.
pub struct Loaded {
    pub settings: Settings,
    /// 사용자에게 알릴 안내(첫 화면에 한 번)
    pub note: Option<String>,
    /// 이번 실행에서 설정 파일을 써도 되는지. 있는 파일을 읽지 못했으면(잠금 등) false:
    /// 기본값으로 덮어써 원래 설정을 잃지 않게 한다.
    pub can_save: bool,
}

/// 파일을 읽는다. 없으면 기본값(파일은 만들지 않음). 깨졌으면 기본값을 돌려주고
/// 깨진 파일을 `settings.broken-<날짜시각>.json`으로 바꿔 남긴다. 그 밖의 이유로 읽지 못하면
/// 기본값으로 시작하되 이번 실행에서는 저장하지 않는다(`can_save: false`).
pub fn load(dir: &Path) -> Loaded {
    let ok = |settings, note| Loaded { settings, note, can_save: true };
    let path = dir.join(FILE_NAME);
    let text = match std::fs::read(&path) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return ok(Settings::default(), None),
        Err(e) => {
            return Loaded {
                settings: Settings::default(),
                note: Some(crate::i18n::settings_unreadable(e)),
                can_save: false,
            }
        }
    };
    let text = text.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&text);
    match serde_json::from_slice::<Settings>(text) {
        Ok(s) => ok(s.clamped(), None),
        Err(_) => {
            let secs = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let mut broken = dir.join(format!("settings.broken-{}.json", stamp(secs)));
            let mut n = 1;
            while broken.exists() {
                broken = dir.join(format!("settings.broken-{}-{n}.json", stamp(secs)));
                n += 1;
            }
            match std::fs::rename(&path, &broken) {
                Ok(()) => ok(
                    Settings::default(),
                    Some(crate::i18n::settings_broken_kept(
                        &broken.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
                    )),
                ),
                // 보존하지 못했으면 원래 자리에 남은 깨진 파일을 덮어쓰지 않는다.
                Err(e) => Loaded {
                    settings: Settings::default(),
                    note: Some(crate::i18n::settings_broken_not_kept(e)),
                    can_save: false,
                },
            }
        }
    }
}

/// 임시 파일에 쓴 뒤 교체한다(쓰는 도중 꺼져도 기존 파일이 남는다).
pub fn save(dir: &Path, s: &Settings) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let tmp = dir.join("settings.json.tmp");
    let json = serde_json::to_vec_pretty(s).map_err(std::io::Error::other)?;
    std::fs::write(&tmp, json)?;
    std::fs::rename(&tmp, dir.join(FILE_NAME)).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("md-viewer-settings-{}", std::process::id())).join(name);
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn missing_file_gives_defaults_and_creates_nothing() {
        let d = base("none");
        let Loaded { settings: s, note, can_save } = load(&d);
        assert_eq!(s, Settings::default());
        assert!(note.is_none());
        assert!(can_save);
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 0);
    }

    #[test]
    fn partial_keys_fill_defaults() {
        let d = base("partial");
        std::fs::write(d.join(FILE_NAME), r#"{"font_size": 20, "sidebar_open": false}"#).unwrap();
        let Loaded { settings: s, note, .. } = load(&d);
        assert!(note.is_none());
        assert_eq!(s.font_size, 20);
        assert!(!s.sidebar_open);
        assert_eq!(s.width, 720);
        assert_eq!(s.font, "Pretendard"); // 언어를 정하지 않은 시험은 한국어 기본값(D55)
    }

    #[test]
    fn out_of_range_values_are_clamped() {
        let s = Settings { font: "a;}b{".into(), font_size: 999, width: 1, line_height: f32::NAN, ..Default::default() }.clamped();
        assert_eq!(s.font, "ab");
        assert_eq!(s.font_size, 28);
        assert_eq!(s.width, 480);
        assert_eq!(s.line_height, 1.7);
        let e = Settings { font: ";;".into(), ..Default::default() }.clamped();
        assert_eq!(e.font, "Pretendard");
    }

    #[test]
    fn screen_cannot_set_last_dir_or_window() {
        let cur = Settings {
            last_dir: Some(r"D:\notes".into()),
            window: Some(WindowState { x: 10, y: 20, w: 1000, h: 700, maximized: false }),
            ..Default::default()
        };
        let evil = Settings { font_size: 20, last_dir: Some(r"C:\Windows".into()), window: None, ..Default::default() };
        let out = cur.with_screen_values(evil);
        assert_eq!(out.font_size, 20); // 화면이 정할 수 있는 값은 받아들임
        assert_eq!(out.last_dir.as_deref(), Some(r"D:\notes"));
        assert_eq!(out.window, cur.window);
    }

    #[test]
    fn last_dir_and_window_are_sanitized() {
        let s = Settings {
            last_dir: Some("a\nb".into()),
            window: Some(WindowState { x: 99999, y: -99999, w: 1, h: 99999, maximized: true }),
            ..Default::default()
        }
        .clamped();
        assert_eq!(s.last_dir, None);
        let w = s.window.unwrap();
        assert_eq!((w.x, w.y, w.w, w.h, w.maximized), (32000, -32000, 640, 8000, true));
        assert_eq!(Settings { last_dir: Some("  ".into()), ..Default::default() }.clamped().last_dir, None);
    }

    #[test]
    fn broken_file_is_kept_under_a_new_name() {
        let d = base("broken");
        std::fs::write(d.join(FILE_NAME), "{ 깨짐").unwrap();
        let Loaded { settings: s, note, can_save } = load(&d);
        assert_eq!(s, Settings::default());
        assert!(can_save); // 깨진 파일은 이름을 바꿔 보존했으므로 새로 저장해도 된다
        assert!(note.unwrap().contains("settings.broken-"));
        assert!(!d.join(FILE_NAME).exists());
        let kept: Vec<_> = std::fs::read_dir(&d).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        assert_eq!(kept.len(), 1, "{kept:?}");
        assert!(kept[0].starts_with("settings.broken-") && kept[0].ends_with(".json"));
        assert_eq!(std::fs::read_to_string(d.join(&kept[0])).unwrap(), "{ 깨짐");
    }

    #[test]
    fn save_then_load_round_trips_and_replaces() {
        let d = base("save");
        let mut s = Settings { font_size: 18, toc_open: false, ..Default::default() };
        save(&d, &s).unwrap();
        s.width = 900;
        save(&d, &s).unwrap(); // 기존 파일을 교체
        assert_eq!(load(&d).settings, s);
        assert!(!d.join("settings.json.tmp").exists());
    }

    #[test]
    #[cfg(windows)]
    fn unreadable_file_is_not_overwritten() {
        // 다른 프로그램이 잠가 읽지 못한 경우(깨진 것과 다름): 기본값으로 시작하되 저장은 막는다.
        use std::os::windows::fs::OpenOptionsExt;
        let d = base("locked");
        std::fs::write(d.join(FILE_NAME), r#"{"font_size": 20}"#).unwrap();
        let lock = std::fs::OpenOptions::new().read(true).share_mode(0).open(d.join(FILE_NAME)).unwrap();
        let l = load(&d);
        drop(lock);
        assert_eq!(l.settings, Settings::default());
        assert!(!l.can_save);
        assert!(l.note.unwrap().contains("저장하지 않음"));
        // 잠금이 풀린 뒤에도 원래 파일이 그대로 있어야 한다(load는 아무것도 바꾸지 않음).
        assert_eq!(std::fs::read_to_string(d.join(FILE_NAME)).unwrap(), r#"{"font_size": 20}"#);
        assert!(load(&d).can_save);
    }

    #[test]
    fn stamp_format() {
        assert_eq!(stamp(0), "19700101-000000");
        assert_eq!(stamp(1_796_702_708), "20261208-040508");
    }
}
