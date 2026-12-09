use serde::Serialize;
use std::path::Path;

pub const LARGE_BYTES: u64 = 3 * 1024 * 1024; // D29: 7단계 실측으로 10MB에서 3MB로(3MB ≈ 첫 화면 4초)

#[derive(Serialize, Clone, Debug, Default)]
pub struct OpenedFile {
    pub path: String,
    pub name: String,
    pub text: String,
    pub html: String,
    pub error: Option<String>,
    /// UTF-8이 아니어서 다시 읽었을 때의 인코딩 이름("CP949").
    pub encoding: Option<String>,
    pub warning: Option<String>,
    /// 3MB 초과로 읽지 않았을 때의 파일 크기(바이트).
    pub too_large: Option<u64>,
    /// 상태 표시줄용. 줄 수(원문 보기 번호와 같은 기준)와 글자 수(줄바꿈 제외).
    pub lines: u32,
    pub chars: u32,
    /// 파일을 읽는 것 자체가 실패함(내용 문제와 구분). 화면에는 보내지 않는다.
    #[serde(skip)]
    pub read_failed: bool,
}

/// 줄 수는 CRLF·LF·CR로 나눈 개수(마지막 개행 뒤의 빈 줄도 한 줄), 글자 수는 줄바꿈을 뺀 유니코드 글자 수.
pub fn count_lines_chars(text: &str) -> (u32, u32) {
    let (mut lines, mut chars, mut prev_cr) = (1u32, 0u32, false);
    for c in text.chars() {
        match c {
            '\r' => {
                lines += 1;
                prev_cr = true;
            }
            '\n' => {
                if !prev_cr {
                    lines += 1;
                }
                prev_cr = false;
            }
            _ => {
                chars += 1;
                prev_cr = false;
            }
        }
    }
    (lines, chars)
}

/// 파일을 읽기 전용으로 읽는다. UTF-8(BOM 제거) → 실패하면 CP949 → 그래도 오류면 대체 문자와 경고.
/// NUL이 있으면 텍스트가 아님. 3MB 초과는 `force`가 아니면 읽지 않는다.
pub fn read_file(path: &Path, force: bool) -> OpenedFile {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mut out = OpenedFile {
        path: path.to_string_lossy().into_owned(),
        name,
        ..Default::default()
    };
    if !force {
        if let Ok(m) = std::fs::metadata(path) {
            if m.len() > LARGE_BYTES {
                out.too_large = Some(m.len());
                return out;
            }
        }
    }
    match std::fs::read(path) {
        Ok(bytes) => decode(&bytes, &mut out),
        Err(e) => {
            out.error = Some(crate::i18n::cannot_read(e));
            out.read_failed = true;
        }
    }
    out
}

/// 저장 도중에 읽은 것일 수 있을 때 쓴다: 오류이거나 내용이 비면 잠시 뒤 한 번만 다시 읽는다.
/// 두 번째 결과를 돌려준다(정말 빈 파일이면 빈 문서). 다시 읽어도 읽기 자체가 실패하면 None:
/// 부른 쪽은 이전 화면을 유지한다(설계 예외 규칙). 다음 저장 신호나 탭 활성화 때 다시 읽는다.
pub fn read_stable(path: &Path, retry_after: std::time::Duration) -> Option<OpenedFile> {
    let f = read_file(path, false);
    if f.too_large.is_none() && (f.error.is_some() || f.text.is_empty()) {
        std::thread::sleep(retry_after);
        let again = read_file(path, false);
        return (!again.read_failed).then_some(again);
    }
    Some(f)
}

fn decode(bytes: &[u8], out: &mut OpenedFile) {
    decode_with(bytes, out, crate::i18n::legacy_encoding());
}

/// UTF-8이 아니면 `legacy`(시스템 ANSI 코드 페이지, 한국어 윈도는 CP949)로 다시 읽는다(D10, D55 보완).
fn decode_with(bytes: &[u8], out: &mut OpenedFile, legacy: (&'static encoding_rs::Encoding, &'static str)) {
    let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    if bytes.contains(&0) {
        out.error = Some(crate::i18n::t(crate::i18n::Msg::NotText).to_string());
        return;
    }
    match std::str::from_utf8(bytes) {
        Ok(s) => out.text = s.to_owned(),
        Err(_) => {
            let (enc, label) = legacy;
            let (s, _, had_errors) = enc.decode(bytes);
            out.text = s.into_owned();
            out.encoding = Some(label.to_string());
            if had_errors {
                out.warning = Some(crate::i18n::t(crate::i18n::Msg::SomeCharsReplaced).to_string());
            }
        }
    }
    (out.lines, out.chars) = count_lines_chars(&out.text);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn tmp(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join("md-viewer-test").join("한글 폴더 이름");
        fs::create_dir_all(&dir).unwrap();
        dir.join(name)
    }

    #[test]
    fn utf8_without_bom() {
        let p = tmp("공백 있는 파일.md");
        fs::write(&p, "안녕\n두 줄").unwrap();
        let f = read_file(&p, false);
        assert_eq!(f.text, "안녕\n두 줄");
        assert_eq!(f.name, "공백 있는 파일.md");
        assert!(f.error.is_none());
        assert!(f.encoding.is_none());
    }

    #[test]
    fn utf8_with_bom_is_stripped() {
        let p = tmp("bom.md");
        let mut b = vec![0xEF, 0xBB, 0xBF];
        b.extend("# 제목".as_bytes());
        fs::write(&p, b).unwrap();
        assert_eq!(read_file(&p, false).text, "# 제목");
    }

    #[test]
    fn empty_file() {
        let p = tmp("empty.md");
        fs::write(&p, "").unwrap();
        let f = read_file(&p, false);
        assert_eq!(f.text, "");
        assert!(f.error.is_none());
    }

    #[test]
    fn missing_file_reports_error() {
        let p = tmp("없는 파일.md");
        let _ = fs::remove_file(&p);
        let f = read_file(&p, false);
        assert!(f.error.is_some());
        assert_eq!(f.name, "없는 파일.md");
    }

    #[test]
    fn cp949_is_decoded() {
        // 대체 인코딩은 PC의 ANSI 코드 페이지를 따르므로(D55) 시험은 코드 페이지를 직접 정한다.
        let (bytes, _, _) = encoding_rs::EUC_KR.encode("# 안녕하세요\n한글 문서");
        let mut f = OpenedFile::default();
        decode_with(&bytes, &mut f, crate::i18n::legacy_for_codepage(949));
        assert_eq!(f.text, "# 안녕하세요\n한글 문서");
        assert_eq!(f.encoding.as_deref(), Some("CP949"));
        assert!(f.warning.is_none());
    }

    #[test]
    fn western_legacy_file_is_decoded_with_1252() {
        let mut f = OpenedFile::default();
        decode_with(b"caf\xE9 \x93quoted\x94", &mut f, crate::i18n::legacy_for_codepage(1252));
        assert_eq!(f.text, "café \u{201C}quoted\u{201D}");
        assert_eq!(f.encoding.as_deref(), Some("Windows-1252"));
        assert!(f.warning.is_none());
    }

    #[test]
    fn invalid_bytes_warn() {
        let mut f = OpenedFile::default();
        decode_with(&[0x61, 0xFF, 0xFF, 0x62], &mut f, crate::i18n::legacy_for_codepage(949));
        assert!(f.warning.is_some());
        assert!(f.error.is_none());
    }

    #[test]
    fn binary_is_rejected() {
        let p = tmp("broken_binary.md");
        fs::write(&p, [0x4D, 0x5A, 0x00, 0x01, 0x02]).unwrap();
        let f = read_file(&p, false);
        assert_eq!(f.error.as_deref(), Some("텍스트 파일이 아님"));
        assert!(f.text.is_empty());
    }

    #[test]
    fn read_stable_waits_for_a_file_being_written() {
        let p = tmp("stable.md");
        fs::write(&p, "").unwrap(); // 저장 도중: 비어 있음
        let q = p.clone();
        let t = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(50));
            fs::write(&q, "채워짐").unwrap();
        });
        let f = read_stable(&p, std::time::Duration::from_millis(300)).unwrap();
        t.join().unwrap();
        assert_eq!(f.text, "채워짐");
    }

    #[test]
    fn read_stable_accepts_a_really_empty_file() {
        let p = tmp("stable_empty.md");
        fs::write(&p, "").unwrap();
        let f = read_stable(&p, std::time::Duration::from_millis(10)).unwrap();
        assert_eq!(f.text, "");
        assert!(f.error.is_none());
    }

    #[test]
    fn read_stable_gives_up_quietly_when_read_keeps_failing() {
        // 다시 읽어도 읽기 자체가 실패하면 결과를 내지 않는다: 화면은 이전 화면을 유지한다(설계 예외 규칙).
        let p = tmp("없는 파일.md");
        let _ = fs::remove_file(&p);
        assert!(read_stable(&p, std::time::Duration::from_millis(10)).is_none());
        // 내용 문제(텍스트 아님)는 읽기 실패가 아니므로 그대로 알린다.
        let q = tmp("stable_binary.md");
        fs::write(&q, b"a\0b").unwrap();
        let f = read_stable(&q, std::time::Duration::from_millis(10)).unwrap();
        assert_eq!(f.error.as_deref(), Some("텍스트 파일이 아님"));
    }

    #[test]
    fn counts_lines_and_chars_like_notepad() {
        assert_eq!(count_lines_chars(""), (1, 0));
        assert_eq!(count_lines_chars("가나\n다"), (2, 3));
        assert_eq!(count_lines_chars("a\r\nb\r\n"), (3, 2)); // 마지막 개행 뒤 빈 줄도 한 줄
        assert_eq!(count_lines_chars("a\rb\nc"), (3, 3));
        assert_eq!(count_lines_chars("a\n\rb"), (3, 2));
    }

    #[test]
    fn large_file_needs_confirmation() {
        let p = tmp("large.md");
        let f = fs::File::create(&p).unwrap();
        f.set_len(LARGE_BYTES + 1).unwrap(); // NUL로 채워진 희소 파일
        drop(f);
        let r = read_file(&p, false);
        assert_eq!(r.too_large, Some(LARGE_BYTES + 1));
        assert!(r.text.is_empty() && r.error.is_none());
        // 확인 후(force)에는 읽는다(여기서는 NUL이라 텍스트 아님으로 거절됨).
        let r = read_file(&p, true);
        assert!(r.too_large.is_none());
        assert!(r.error.is_some());
        let _ = fs::remove_file(&p);
    }
}
