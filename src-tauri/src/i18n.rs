//! 화면 언어(D55). 윈도 사용자 UI 언어가 한국어면 한국어, 그 밖에는 영어. 앱 안에 언어 선택 메뉴는 없다.
//! 시작할 때 `init()`으로 한 번 정하고(`settings::load`보다 먼저), 화면에는 `get_state`의 `View.lang`으로 알린다.
//! 시험용으로 환경 변수 `MDV_LANG=en`·`ko`가 있으면 그 값을 쓴다. 정하지 않았으면(Rust 시험) 한국어.
//! Rust가 화면에 보내는 문구는 모두 여기 있다(화면 쪽 문구는 `src/i18n.js`). 개발용 stderr 로그는 대상이 아니다.
//! 옛 인코딩 대체 읽기(D10 보완)는 화면 언어가 아니라 시스템 ANSI 코드 페이지(메모장의 "ANSI")를 따른다.

use encoding_rs::Encoding;
use std::fmt::Display;
use std::sync::OnceLock;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    Ko,
    En,
}

static LANG: OnceLock<Lang> = OnceLock::new();

#[cfg(windows)]
#[link(name = "kernel32")]
extern "system" {
    fn GetUserDefaultUILanguage() -> u16;
    fn GetACP() -> u32;
}

/// LANGID의 주 언어(아래 10비트)가 한국어(0x12)면 한국어.
pub fn lang_from_langid(id: u16) -> Lang {
    if id & 0x3FF == 0x12 {
        Lang::Ko
    } else {
        Lang::En
    }
}

fn lang_from_env(v: &str) -> Option<Lang> {
    match v.trim().to_ascii_lowercase().as_str() {
        "ko" => Some(Lang::Ko),
        "en" => Some(Lang::En),
        _ => None,
    }
}

fn detect() -> Lang {
    if let Some(l) = std::env::var("MDV_LANG").ok().as_deref().and_then(lang_from_env) {
        return l;
    }
    #[cfg(windows)]
    {
        // SAFETY: 인자 없는 kernel32 함수. 실패하지 않고 LANGID를 돌려준다.
        lang_from_langid(unsafe { GetUserDefaultUILanguage() })
    }
    #[cfg(not(windows))]
    {
        Lang::En
    }
}

/// 시작할 때 한 번 부른다. 다시 불러도 처음 값이 남는다.
pub fn init() -> Lang {
    *LANG.get_or_init(detect)
}

pub fn lang() -> Lang {
    LANG.get().copied().unwrap_or(Lang::Ko)
}

/// 화면에 보내는 언어 코드(`src/i18n.js`의 표 이름과 같다).
pub fn code() -> &'static str {
    match lang() {
        Lang::Ko => "ko",
        Lang::En => "en",
    }
}

/// 본문 기본 글꼴(D55, D31을 바꿈). 한국어는 Pretendard(설치돼 있지 않으면 CSS 대체 순서로 맑은 고딕), 영어는 Segoe UI.
pub fn default_font() -> &'static str {
    match lang() {
        Lang::Ko => "Pretendard",
        Lang::En => "Segoe UI",
    }
}

// ---------- 옛 인코딩 대체 읽기 ----------

/// 윈도 ANSI 코드 페이지 → (encoding_rs 인코딩, 상태 표시줄에 보일 이름). 모르는 값은 서유럽(1252).
pub fn legacy_for_codepage(cp: u32) -> (&'static Encoding, &'static str) {
    use encoding_rs::*;
    match cp {
        949 => (EUC_KR, "CP949"),
        932 => (SHIFT_JIS, "Shift_JIS"),
        936 => (GBK, "GBK"),
        950 => (BIG5, "Big5"),
        874 => (WINDOWS_874, "Windows-874"),
        1250 => (WINDOWS_1250, "Windows-1250"),
        1251 => (WINDOWS_1251, "Windows-1251"),
        1253 => (WINDOWS_1253, "Windows-1253"),
        1254 => (WINDOWS_1254, "Windows-1254"),
        1255 => (WINDOWS_1255, "Windows-1255"),
        1256 => (WINDOWS_1256, "Windows-1256"),
        1257 => (WINDOWS_1257, "Windows-1257"),
        1258 => (WINDOWS_1258, "Windows-1258"),
        _ => (WINDOWS_1252, "Windows-1252"),
    }
}

/// 이 PC의 시스템 ANSI 코드 페이지로 정한 대체 인코딩. 한국어 윈도(949)는 CP949.
pub fn legacy_encoding() -> (&'static Encoding, &'static str) {
    static CP: OnceLock<u32> = OnceLock::new();
    #[cfg(windows)]
    // SAFETY: 인자 없는 kernel32 함수.
    let cp = *CP.get_or_init(|| unsafe { GetACP() });
    #[cfg(not(windows))]
    let cp = *CP.get_or_init(|| 1252);
    // 시스템 로캘을 UTF-8(65001, "베타: 유니코드 UTF-8 사용")로 둔 한국어 윈도는 옛 파일이 대개 CP949다.
    let cp = if cp == 65001 && lang() == Lang::Ko { 949 } else { cp };
    legacy_for_codepage(cp)
}

// ---------- Rust가 화면에 보내는 문구 ----------

#[derive(Clone, Copy, Debug)]
pub enum Msg {
    NotText,
    SomeCharsReplaced,
    NoSettingsDir,
    FileNotFound,
    TabNotFound,
    NoOpenFile,
    NotepadFileMissing,
    BadUrl,
}

pub fn t(m: Msg) -> &'static str {
    use Lang::*;
    use Msg::*;
    match (m, lang()) {
        (NotText, Ko) => "텍스트 파일이 아님",
        (NotText, En) => "Not a text file",
        (SomeCharsReplaced, Ko) => "일부 글자를 읽을 수 없어 대체 문자로 표시함",
        (SomeCharsReplaced, En) => "Some characters could not be read and are shown as replacement characters",
        (NoSettingsDir, Ko) => "설정 폴더(APPDATA)를 찾을 수 없음",
        (NoSettingsDir, En) => "Settings folder (APPDATA) not found",
        (FileNotFound, Ko) => "파일을 찾을 수 없음",
        (FileNotFound, En) => "File not found",
        (TabNotFound, Ko) => "탭을 찾을 수 없음",
        (TabNotFound, En) => "Tab not found",
        (NoOpenFile, Ko) => "열린 파일이 없음",
        (NoOpenFile, En) => "No file is open",
        (NotepadFileMissing, Ko) => "파일이 없어 메모장으로 열 수 없음",
        (NotepadFileMissing, En) => "The file no longer exists, so it cannot be opened in Notepad",
        (BadUrl, Ko) => "열 수 없는 주소",
        (BadUrl, En) => "This address cannot be opened",
    }
}

/// 언어별 문구 하나 고르기(매개변수가 있는 문구용).
fn pick(ko: String, en: String) -> String {
    match lang() {
        Lang::Ko => ko,
        Lang::En => en,
    }
}

pub fn cannot_read(e: impl Display) -> String {
    pick(format!("파일을 읽을 수 없음: {e}"), format!("Cannot read the file: {e}"))
}

pub fn file_not_found_named(name: &str) -> String {
    pick(format!("파일을 찾을 수 없음: {name}"), format!("File not found: {name}"))
}

pub fn folder_open_failed(e: impl Display) -> String {
    pick(format!("폴더를 열 수 없음: {e}"), format!("Cannot open the folder: {e}"))
}

pub fn settings_save_failed(e: impl Display) -> String {
    pick(format!("설정을 저장하지 못함: {e}"), format!("Could not save settings: {e}"))
}

pub fn notepad_failed(e: impl Display) -> String {
    pick(format!("메모장을 실행하지 못함: {e}"), format!("Could not start Notepad: {e}"))
}

pub fn browser_failed(e: impl Display) -> String {
    pick(format!("브라우저를 열지 못함: {e}"), format!("Could not open the browser: {e}"))
}

pub fn settings_unreadable(e: impl Display) -> String {
    pick(
        format!("설정 파일을 읽지 못해 기본값으로 시작(이번 실행에서는 설정을 저장하지 않음): {e}"),
        format!("Could not read the settings file; started with defaults (settings will not be saved this session): {e}"),
    )
}

pub fn settings_broken_kept(name: &str) -> String {
    pick(
        format!("설정 파일이 깨져 기본값으로 시작. 깨진 파일은 {name}로 남김"),
        format!("The settings file was broken; started with defaults. The broken file was kept as {name}"),
    )
}

pub fn settings_broken_not_kept(e: impl Display) -> String {
    pick(
        format!("설정 파일이 깨져 기본값으로 시작(보존하지 못해 이번 실행에서는 설정을 저장하지 않음: {e})"),
        format!("The settings file was broken; started with defaults (it could not be kept, so settings will not be saved this session: {e})"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn korean_ui_language_only_for_korean_langid() {
        assert_eq!(lang_from_langid(0x0412), Lang::Ko); // ko-KR
        assert_eq!(lang_from_langid(0x0409), Lang::En); // en-US
        assert_eq!(lang_from_langid(0x0411), Lang::En); // ja-JP
        assert_eq!(lang_from_langid(0x0809), Lang::En); // en-GB
    }

    #[test]
    fn env_override_accepts_only_ko_and_en() {
        assert_eq!(lang_from_env("en"), Some(Lang::En));
        assert_eq!(lang_from_env(" KO "), Some(Lang::Ko));
        assert_eq!(lang_from_env("fr"), None);
        assert_eq!(lang_from_env(""), None);
    }

    #[test]
    fn codepages_map_to_legacy_encodings() {
        assert_eq!(legacy_for_codepage(949), (encoding_rs::EUC_KR, "CP949"));
        assert_eq!(legacy_for_codepage(1252), (encoding_rs::WINDOWS_1252, "Windows-1252"));
        assert_eq!(legacy_for_codepage(1251).1, "Windows-1251");
        assert_eq!(legacy_for_codepage(932).0, encoding_rs::SHIFT_JIS);
        assert_eq!(legacy_for_codepage(65001), (encoding_rs::WINDOWS_1252, "Windows-1252"), "모르는 값(UTF-8 ACP 포함)은 1252");
    }

    #[test]
    fn unset_language_is_korean() {
        // 시험은 init()을 부르지 않으므로 한국어 문구·기본 글꼴이다(다른 시험의 기대값이 여기에 기댄다).
        assert_eq!(lang(), Lang::Ko);
        assert_eq!(t(Msg::NotText), "텍스트 파일이 아님");
        assert_eq!(default_font(), "Pretendard");
    }
}
