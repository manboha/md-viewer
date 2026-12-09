# Markdown Viewer

[English](#english) · [한국어](#한국어)

## English

A lightweight viewer for Markdown (.md) files on Windows. Double-click a file and it opens right away; editing is left to Notepad. When you save in Notepad, the viewer updates immediately.

### Features

- GitHub-flavored Markdown (tables, task lists, strikethrough, footnotes, autolinks)
- Code highlighting (highlight.js), math (KaTeX), Mermaid diagrams
- Obsidian syntax: wikilinks `[[note]]`, image embeds `![[image.png]]`, callouts `> [!note]`
  - Linked notes are looked up in the vault that has an `.obsidian` folder, or in the file's own folder if there is no vault.
- Several files in tabs (if a window is already open, new files open as tabs)
- Folder browser sidebar, outline, find, source view with line numbers
- Adjustable font, text size, text width and line spacing
- Follows the Windows light and dark mode
- Ctrl+E opens the current file in Notepad
- When the file changes, the view refreshes and keeps its scroll position
- The interface follows the Windows display language: Korean on Korean Windows, English otherwise

Press F1 or the `?` button at the bottom right to see the shortcuts and the version.

### Files and network

- Files and folders you open are only read, never changed. The only file the app writes is its settings file (`%APPDATA%\md-viewer\settings.json`).
- All libraries are bundled with the app, so documents display fully without an internet connection.
- Remote images are not loaded automatically; they load only when you press "Load image".
- HTML inside a document is reduced to an allowed set of tags.
- `http` and `https` links open in your default browser.
- Files that are not UTF-8 are read with the system's legacy code page (the same "ANSI" encoding Notepad uses, e.g. CP949 on Korean Windows, Windows-1252 on English Windows).

### Install

1. Download `Markdown.Viewer_<version>_x64-setup.exe` from [Releases](../../releases) and run it. It installs for your account only, without administrator rights.
2. Right-click a `.md` file, choose **Open with → Choose another app**, pick Markdown Viewer and press **Always**. From then on, double-clicking opens it.

Notes

- Built and tested on Windows 11 (64-bit). Not tested on Windows 10.
- Requires the Microsoft Edge WebView2 Runtime, which comes with Windows 11.
- The installer is not code-signed, so SmartScreen may show a warning the first time.
- Default text font: Segoe UI on English Windows; Pretendard on Korean Windows if installed, otherwise Malgun Gothic.

### Build it yourself

Requirements: [Rust](https://rustup.rs/) (stable), Tauri CLI 2 (`cargo install tauri-cli --version "^2"`), WebView2

```powershell
cd src-tauri
cargo test          # tests
cargo build         # debug build → target\debug\md-viewer.exe
cargo tauri build   # release build and installer → target\release\bundle\nsis\
```

Run a debug build with `.\target\debug\md-viewer.exe "<file path>"`. The interface is plain JavaScript without a framework (`src/`); the app itself is Tauri 2 (`src-tauri/`). To try the other interface language, set the environment variable `MDV_LANG` to `en` or `ko` before starting the app.

### License

MIT License ([LICENSE](LICENSE)). Licenses of the bundled KaTeX, Mermaid and highlight.js are in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

---

## 한국어

윈도에서 마크다운(.md) 파일을 보기 위한 가벼운 뷰어입니다. 파일을 더블클릭하면 바로 열리고, 편집은 메모장으로 합니다. 메모장에서 저장하면 뷰어 화면도 곧바로 바뀝니다.

### 주요 기능

- GitHub 스타일 마크다운(표, 체크박스, 취소선, 각주, 자동 링크)
- 코드 하이라이트(highlight.js), 수식(KaTeX), Mermaid 다이어그램
- 옵시디언 문법: 위키링크 `[[노트]]`, 이미지 임베드 `![[그림.png]]`, 콜아웃 `> [!note]`
  - 링크한 노트는 `.obsidian` 폴더가 있는 볼트 안에서 찾고, 볼트가 아니면 파일이 있는 폴더에서 찾습니다.
- 탭으로 여러 파일 보기(창이 이미 떠 있으면 새 탭으로 열림)
- 폴더 탐색 사이드바, 목차, 찾기, 원문(행 번호) 보기
- 글꼴, 글자 크기, 본문 폭, 줄 간격 조절
- 윈도 라이트·다크 모드 자동 적용
- Ctrl+E로 지금 보는 파일을 메모장에서 열기
- 파일이 바뀌면 스크롤 위치를 유지한 채 다시 표시
- 화면 언어는 윈도 표시 언어를 따릅니다: 한국어 윈도는 한국어, 그 밖에는 영어

단축키와 버전은 F1을 누르거나 오른쪽 아래 `?` 버튼을 누르면 볼 수 있습니다.

### 파일과 인터넷 사용

- 연 파일과 폴더는 읽기만 하고 고치지 않습니다. 앱이 만드는 파일은 설정 파일(`%APPDATA%\md-viewer\settings.json`) 하나뿐입니다.
- 필요한 라이브러리가 모두 앱에 들어 있어서 인터넷 없이도 문서를 제대로 보여 줍니다.
- 외부 이미지는 자동으로 불러오지 않고, "이미지 불러오기"를 눌러야 불러옵니다.
- 문서에 섞인 HTML은 허용한 태그만 남기고 지웁니다.
- `http`·`https` 링크를 누르면 기본 브라우저에서 열립니다.
- UTF-8이 아닌 파일은 시스템의 옛 코드 페이지(메모장의 "ANSI"와 같은 인코딩, 한국어 윈도는 CP949, 영어 윈도는 Windows-1252)로 읽습니다.

### 설치

1. [Releases](../../releases)에서 `Markdown.Viewer_<버전>_x64-setup.exe`를 내려받아 실행합니다. 관리자 권한 없이 내 계정에만 설치됩니다.
2. `.md` 파일을 오른쪽 클릭하고 **연결 프로그램 → 다른 앱 선택**에서 Markdown Viewer를 고른 뒤 **항상**을 누르면, 그다음부터는 더블클릭으로 열립니다.

참고

- Windows 11(64비트)에서 만들고 테스트했습니다. Windows 10에서는 확인하지 않았습니다.
- Microsoft Edge WebView2 런타임이 필요합니다. Windows 11에는 기본으로 깔려 있습니다.
- 코드 서명을 하지 않아서 처음 실행할 때 SmartScreen 경고가 뜰 수 있습니다.
- 본문 기본 글꼴: 한국어 윈도는 Pretendard(설치돼 있지 않으면 맑은 고딕), 영어 윈도는 Segoe UI입니다.

### 직접 빌드하기

준비물: [Rust](https://rustup.rs/)(stable), Tauri CLI 2(`cargo install tauri-cli --version "^2"`), WebView2

```powershell
cd src-tauri
cargo test          # 테스트
cargo build         # 디버그 빌드 → target\debug\md-viewer.exe
cargo tauri build   # 릴리스 빌드와 설치 파일 → target\release\bundle\nsis\
```

디버그 빌드는 `.\target\debug\md-viewer.exe "<파일 경로>"`로 실행합니다. 화면은 프레임워크 없이 JavaScript로(`src/`), 앱 본체는 Tauri 2로(`src-tauri/`) 만들었습니다. 다른 화면 언어를 보려면 앱을 띄우기 전에 환경 변수 `MDV_LANG`을 `en`이나 `ko`로 두면 됩니다.

### 라이선스

MIT 라이선스입니다([LICENSE](LICENSE)). 함께 들어 있는 KaTeX, Mermaid, highlight.js의 라이선스는 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)에 있습니다.
