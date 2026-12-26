mod browse;
mod file;
mod i18n;
mod render;
mod settings;
mod tabs;
mod timing;
mod vault;
mod watch;

use file::OpenedFile;
use serde::Serialize;
use std::borrow::Cow;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tabs::{TabInfo, Tabs};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_dialog::DialogExt;

/// 저장 도중에 읽어 비었을 때 다시 읽기까지 기다리는 시간.
const RETRY_AFTER: Duration = Duration::from_millis(150);

/// 문서를 다시 그릴 때 이보다 오래된 기준 폴더 색인은 백그라운드로 다시 만든다(D38 ②).
const INDEX_MAX_AGE: Duration = Duration::from_secs(30);

/// 앱의 모든 상태. 파일 경로는 여기(Rust)에만 있고, 화면은 탭 번호로만 가리킨다.
struct AppState {
    tabs: Mutex<Tabs>,
    vaults: vault::Vaults,
    /// 탭마다 하나의 감시(버리면 멈춘다)
    watchers: Mutex<HashMap<u32, notify::RecommendedWatcher>>,
    /// 가장 최근 갱신 처리를 시작한 시각(저장→갱신 시간 측정용)
    refresh: Mutex<Option<(Instant, &'static str)>>,
    /// 설정(시작할 때 읽고, 화면이 바꾸면 저장). 폴더는 `%APPDATA%\md-viewer`.
    settings: Mutex<settings::Settings>,
    settings_dir: Option<PathBuf>,
    /// 있는 설정 파일을 읽지 못했으면(잠금 등) false: 이번 실행에서는 파일을 쓰지 않아 원래 설정을 지킨다.
    settings_save_ok: bool,
    /// 설정 파일이 깨졌을 때의 안내(첫 화면에 한 번 보임)
    settings_note: Mutex<Option<String>>,
    /// 사이드바가 지금 보여 주는 폴더와 그 목록의 번호→경로 표(화면은 번호만 쓴다)
    browse: Mutex<Browse>,
}

/// 화면이 다시 그릴 때 필요한 모든 것.
#[derive(Serialize, Default, Clone)]
struct View {
    tabs: Vec<TabInfo>,
    active: Option<u32>,
    opened: Option<OpenedFile>,
    /// 화면 상단에 잠깐 보일 안내(예: 파일을 찾을 수 없음)
    notice: Option<String>,
    /// 위키링크의 `#제목`
    heading: Option<String>,
    settings: settings::Settings,
    /// D45: 화면이 이 탭의 화면(DOM)을 그대로 가지고 있어 파일을 읽지 않았다(opened는 None)
    reused: bool,
    /// D54: 도움말 팝업에 보일 앱 버전과 설정 파일 위치. 처음 상태(`get_state`)에만 싣는다
    about: Option<About>,
    /// D55: 화면 언어("ko"/"en")와 언어별 본문 기본 글꼴(Aa의 "기본값으로"). 처음 상태(`get_state`)에만 싣는다
    lang: Option<&'static str>,
    default_font: Option<&'static str>,
}

#[derive(Serialize, Clone, Debug)]
struct About {
    /// Cargo.toml의 `version` 한 곳에서 온다
    version: String,
    /// 표시용 글자만. 앱은 이 경로를 화면 요청으로 열지 않는다. APPDATA가 없으면 None
    settings_path: Option<String>,
}

fn about() -> About {
    About {
        version: env!("CARGO_PKG_VERSION").to_string(),
        settings_path: settings::dir().map(|d| d.join(settings::FILE_NAME).display().to_string()),
    }
}

#[derive(Serialize, Clone)]
struct FileChanged {
    tab_id: u32,
    /// 활성 탭이 아니면 None(활성화할 때 다시 읽는다). 저장 도중이라 다시 읽어도 읽지 못했을 때도 None(이전 화면 유지)
    file: Option<OpenedFile>,
}

#[derive(Serialize, Clone)]
struct TabId {
    tab_id: u32,
}

fn open(path: &Path, force: bool) -> OpenedFile {
    finish(file::read_file(path, force))
}

/// 읽은 파일을 렌더해 화면에 보낼 모양으로 만든다.
fn finish(mut f: OpenedFile) -> OpenedFile {
    timing::mark("파일 읽음");
    if f.error.is_none() && f.too_large.is_none() {
        f.html = render::render(&f.text);
        timing::mark("렌더 완료");
    }
    // 화면은 html만 쓴다. 원문을 다시 보내지 않는다.
    f.text = String::new();
    f
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// 파일이 속한 볼트(없으면 만들고 색인을 백그라운드에서 시작). 색인이 끝나면 `index-ready` 이벤트.
fn ensure_vault(app: &AppHandle, file: &Path) -> Arc<vault::Vault> {
    let h = app.clone();
    app.state::<AppState>().vaults.for_file(file, move |id| {
        let _ = h.emit("index-ready", id);
    })
}

/// D38 ②: 탭 전환·파일 갱신으로 다시 그릴 때, 그 파일의 기준 폴더 색인이 오래됐으면 백그라운드로 다시 만든다.
/// 끝나면 `index-ready`를 보내 화면이 흐린 링크·찾지 못한 이미지만 다시 확인하게 한다.
fn refresh_stale_index(app: &AppHandle, file: &Path) {
    let h = app.clone();
    ensure_vault(app, file).refresh_if_stale(INDEX_MAX_AGE, move |id| {
        let _ = h.emit("index-ready", id);
    });
}

/// 지금 상태로 View를 만든다(활성 탭을 읽어 렌더).
fn make_view(app: &AppHandle, force: bool, notice: Option<String>, heading: Option<String>) -> View {
    make_view_keep(app, force, notice, heading, &[])
}

/// `keep`: 화면이 화면(DOM)을 그대로 가지고 있는 탭(D45). 새 활성 탭이 그 안에 있으면 파일을 읽지 않는다.
fn make_view_keep(app: &AppHandle, force: bool, notice: Option<String>, heading: Option<String>, keep: &[u32]) -> View {
    let st = app.state::<AppState>();
    let (active, path) = {
        let t = lock(&st.tabs);
        (t.active(), t.active_path())
    };
    let force = force || active.is_some_and(|id| lock(&st.tabs).large_ok(id));
    let reused = !force && active.is_some_and(|id| keep.contains(&id)) && path.as_ref().is_some_and(|p| p.exists());
    let opened = if reused { None } else { path.as_ref().map(|p| open(p, force)) };
    if let (Some(id), Some(p)) = (active, path.as_ref()) {
        lock(&st.tabs).set_missing(id, !p.exists());
    }
    let tabs = lock(&st.tabs).infos();
    let settings = lock(&st.settings).clone();
    View { tabs, active, opened, notice, heading, settings, reused, ..Default::default() }
}

fn start_tab_watch(app: &AppHandle, id: u32, path: PathBuf) {
    let h = app.clone();
    let result = watch::start(path, move |change| {
        let st = h.state::<AppState>();
        *lock(&st.refresh) = Some((Instant::now(), "저장→갱신(감시 신호 처리 시작부터 그리기 끝까지)"));
        // 탭이 이미 닫혔으면 아무것도 하지 않는다.
        let Some(path) = lock(&st.tabs).path_of(id) else { return };
        match change {
            watch::Change::Changed => {
                let active = {
                    let mut t = lock(&st.tabs);
                    t.set_missing(id, false);
                    t.active() == Some(id)
                };
                // 저장 도중이라 다시 읽어도 읽지 못하면 None: 화면은 이전 화면을 유지한다.
                let file = if active { file::read_stable(&path, RETRY_AFTER).map(finish) } else { None };
                if file.is_some() {
                    refresh_stale_index(&h, &path);
                }
                let _ = h.emit("file-changed", FileChanged { tab_id: id, file });
            }
            watch::Change::Missing => {
                lock(&st.tabs).set_missing(id, true);
                let _ = h.emit("file-missing", TabId { tab_id: id });
            }
        }
    });
    match result {
        Ok(w) => {
            lock(&app.state::<AppState>().watchers).insert(id, w);
        }
        Err(e) => eprintln!("파일 감시를 시작하지 못함(뷰어는 그대로 동작): {e}"),
    }
}

/// 파일을 탭으로 연다(이미 열려 있으면 그 탭을 활성화). 새 탭이면 감시와 볼트 색인을 시작한다.
fn open_tab(app: &AppHandle, path: PathBuf, with_vault: bool) -> u32 {
    let st = app.state::<AppState>();
    let (id, created) = lock(&st.tabs).open(path.clone());
    sync_browse_to_tab(app, id);
    if created {
        start_tab_watch(app, id, path.clone());
        if with_vault {
            ensure_vault(app, &path);
        }
    }
    id
}

// ---------- 화면이 부를 수 있는 명령(전부 경로를 받지 않는다) ----------

#[tauri::command(async)]
fn get_state(app: AppHandle) -> View {
    let note = lock(&app.state::<AppState>().settings_note).take();
    View {
        about: Some(about()),
        lang: Some(i18n::code()),
        default_font: Some(i18n::default_font()),
        ..make_view(&app, false, note, None)
    }
}

/// 화면이 바꾼 설정을 범위 보정해 저장하고 보정한 값을 돌려준다.
#[tauri::command]
fn save_settings(state: State<AppState>, settings: settings::Settings) -> Result<settings::Settings, String> {
    let s = {
        let mut cur = lock(&state.settings);
        let s = cur.with_screen_values(settings); // 폴더·창 위치는 Rust가 정한 값을 유지
        *cur = s.clone();
        s
    };
    if !state.settings_save_ok {
        return Ok(s); // 이번 실행에서는 메모리에만 둔다(시작할 때 안내함)
    }
    let dir = state.settings_dir.as_ref().ok_or(i18n::t(i18n::Msg::NoSettingsDir))?;
    settings::save(dir, &s).map_err(i18n::settings_save_failed)?;
    Ok(s)
}

// ---------- 사이드바 폴더 탐색(한 폴더의 이름만 읽음. 화면은 번호만 보내고 경로는 Rust가 기억한다) ----------

#[derive(Default)]
struct Browse {
    dir: Option<PathBuf>,
    entries: Vec<PathBuf>,
}

#[derive(Serialize, Default)]
struct BrowseRow {
    id: u32,
    name: String,
    dir: bool,
}

#[derive(Serialize, Default)]
struct BrowseList {
    /// 머리글에 보일 폴더 이름(루트면 `D:\`)
    name: String,
    /// 머리글 툴팁용 전체 경로(표시만 하고 화면은 다시 보내지 않는다)
    full: String,
    can_up: bool,
    rows: Vec<BrowseRow>,
    /// 활성 탭의 파일이 목록에 있으면 그 번호(강조용)
    current: Option<u32>,
    error: Option<String>,
}

/// 사이드바 폴더를 바꾼다. 마지막 폴더(`last_dir`)는 메모리에만 기록하고 창을 닫을 때 설정 파일에 쓴다.
fn set_browse_dir(app: &AppHandle, dir: PathBuf) {
    let st = app.state::<AppState>();
    lock(&st.settings).last_dir = Some(dir.to_string_lossy().into_owned());
    lock(&st.browse).dir = Some(dir);
}

/// 사이드바를 그 탭의 파일이 있는 폴더로 맞춘다.
fn sync_browse_to_tab(app: &AppHandle, id: u32) {
    let path = lock(&app.state::<AppState>().tabs).path_of(id);
    if let Some(dir) = path.as_deref().and_then(Path::parent) {
        set_browse_dir(app, dir.to_path_buf());
    }
}

fn same_file(a: &Path, b: &Path) -> bool {
    a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase()
}

/// 지금 폴더의 목록을 만든다. 폴더가 정해진 적 없으면 활성 탭의 폴더, 없으면 마지막 폴더를 쓴다.
fn browse_view(app: &AppHandle) -> BrowseList {
    let st = app.state::<AppState>();
    let current_dir = lock(&st.browse).dir.clone();
    let dir = match current_dir {
        Some(d) => d,
        None => {
            let from_tab = lock(&st.tabs).active_path().and_then(|p| p.parent().map(Path::to_path_buf));
            let from_last = lock(&st.settings).last_dir.clone().map(PathBuf::from);
            let Some(d) = from_tab.or(from_last) else { return BrowseList::default() };
            set_browse_dir(app, d.clone());
            d
        }
    };
    let mut out = BrowseList {
        name: browse::display_name(&dir),
        full: dir.to_string_lossy().into_owned(),
        can_up: browse::parent_of(&dir).is_some(),
        ..Default::default()
    };
    match browse::list_dir(&dir) {
        Ok(list) => {
            let active = lock(&st.tabs).active_path();
            let mut entries = Vec::with_capacity(list.len());
            for (i, (e, p)) in list.into_iter().enumerate() {
                if !e.dir && active.as_deref().is_some_and(|a| same_file(a, &p)) {
                    out.current = Some(i as u32);
                }
                out.rows.push(BrowseRow { id: i as u32, name: e.name, dir: e.dir });
                entries.push(p);
            }
            lock(&st.browse).entries = entries;
        }
        Err(e) => {
            lock(&st.browse).entries.clear();
            out.error = Some(i18n::folder_open_failed(e));
        }
    }
    out
}

/// 사이드바 목록. 첫 화면이 나온 뒤 화면이 부른다(느린 드라이브여도 화면을 막지 않도록 async).
#[tauri::command(async)]
fn browse_list(app: AppHandle) -> BrowseList {
    browse_view(&app)
}

/// 번호의 하위 폴더로 들어간다.
#[tauri::command(async)]
fn browse_enter(app: AppHandle, id: u32) -> BrowseList {
    let target = {
        let st = app.state::<AppState>();
        let b = lock(&st.browse);
        b.entries.get(id as usize).filter(|p| p.is_dir()).cloned()
    };
    if let Some(p) = target {
        set_browse_dir(&app, p);
    }
    browse_view(&app)
}

/// 상위 폴더로 간다(드라이브 루트에서는 그대로).
#[tauri::command(async)]
fn browse_up(app: AppHandle) -> BrowseList {
    let up = lock(&app.state::<AppState>().browse).dir.as_deref().and_then(browse::parent_of);
    if let Some(p) = up {
        set_browse_dir(&app, p);
    }
    browse_view(&app)
}

/// 번호의 파일을 연다. 이미 열려 있으면 그 탭을 활성화한다.
#[tauri::command(async)]
fn browse_open(app: AppHandle, id: u32) -> View {
    let path = {
        let st = app.state::<AppState>();
        let b = lock(&st.browse);
        b.entries.get(id as usize).filter(|p| p.is_file()).cloned()
    };
    match path {
        Some(p) => {
            open_tab(&app, p, true);
            make_view(&app, false, None, None)
        }
        None => View { notice: Some(i18n::t(i18n::Msg::FileNotFound).into()), ..Default::default() },
    }
}

// ---------- 창 제어(제목 표시줄을 대신하므로 필요). 화면에 창 권한을 열지 않고 Rust 명령으로 처리 ----------

#[tauri::command]
fn window_minimize(window: tauri::WebviewWindow) {
    let _ = window.minimize();
}

/// 최대화/복원을 바꾸고, 바꾼 뒤 최대화 여부를 돌려준다.
#[tauri::command]
fn window_toggle_maximize(window: tauri::WebviewWindow) -> bool {
    if window.is_maximized().unwrap_or(false) {
        let _ = window.unmaximize();
    } else {
        let _ = window.maximize();
    }
    window.is_maximized().unwrap_or(false)
}

#[tauri::command]
fn window_is_maximized(window: tauri::WebviewWindow) -> bool {
    window.is_maximized().unwrap_or(false)
}

#[tauri::command]
fn window_close(window: tauri::WebviewWindow) {
    let _ = window.close();
}

#[tauri::command]
fn window_start_drag(window: tauri::WebviewWindow) {
    let _ = window.start_dragging();
}

/// 탭을 활성화하고 다시 읽는다. `force`는 3MB 초과 확인 뒤 열기.
#[tauri::command(async)]
fn activate_tab(app: AppHandle, id: u32, force: bool, keep: Option<Vec<u32>>) -> View {
    let st = app.state::<AppState>();
    let changed = lock(&st.tabs).active() != Some(id);
    {
        let mut t = lock(&st.tabs);
        t.activate(id);
        if force {
            t.confirm_large(id); // 확인한 탭은 갔다 돌아와도 다시 묻지 않는다
        }
    }
    if changed {
        sync_browse_to_tab(&app, id);
    }
    let path = lock(&st.tabs).active_path();
    if let Some(p) = path {
        refresh_stale_index(&app, &p);
    }
    make_view_keep(&app, force, None, None, &keep.unwrap_or_default())
}

/// 원문 보기(행번호): 활성 탭 파일의 원문을 렌더 없이 돌려준다. 경로는 화면이 아니라 Rust가 기억한 활성 탭의 것이다.
#[tauri::command(async)]
fn get_source(app: AppHandle) -> Option<OpenedFile> {
    let st = app.state::<AppState>();
    let (id, path) = {
        let t = lock(&st.tabs);
        (t.active()?, t.active_path()?)
    };
    let large_ok = lock(&st.tabs).large_ok(id);
    Some(file::read_file(&path, large_ok))
}

#[tauri::command(async)]
fn close_tab(app: AppHandle, id: u32, keep: Option<Vec<u32>>) -> View {
    let st = app.state::<AppState>();
    if lock(&st.tabs).close(id) {
        lock(&st.watchers).remove(&id);
    }
    let now_active = lock(&st.tabs).active();
    if let Some(a) = now_active {
        sync_browse_to_tab(&app, a);
    }
    make_view_keep(&app, false, None, None, &keep.unwrap_or_default())
}

/// `+` 단추: 파일 열기 대화상자를 띄우고 고른 파일을 새 탭으로 연다(대화상자는 경로 범위 검사의 예외).
#[tauri::command(async)]
fn pick_and_open(app: AppHandle) -> View {
    let picked = app
        .dialog()
        .file()
        .add_filter("Markdown", &["md", "markdown"])
        .blocking_pick_file()
        .and_then(|p| p.into_path().ok());
    if let Some(p) = picked {
        open_tab(&app, p, true);
        return make_view(&app, false, None, None);
    }
    // 취소하면 바뀐 것이 없다. 화면은 이 결과를 무시한다.
    View { tabs: lock(&app.state::<AppState>().tabs).infos(), ..Default::default() }
}

/// 위키링크를 새 탭으로 연다. 대상은 이름이고, 파일은 Rust가 볼트 색인에서 찾는다.
#[tauri::command(async)]
fn open_wikilink(app: AppHandle, tab_id: u32, target: String) -> View {
    let st = app.state::<AppState>();
    let Some(from) = lock(&st.tabs).path_of(tab_id) else {
        return View { notice: Some(i18n::t(i18n::Msg::TabNotFound).into()), ..Default::default() };
    };
    let v = ensure_vault(&app, &from);
    // D38 ①: 못 찾았거나 고른 파일이 없으면 즉시 다시 색인하고 한 번 더 찾는다.
    match v.resolve_note_fresh(&target, &from) {
        Some(r) => {
            open_tab(&app, r.path, true);
            make_view(&app, false, None, r.heading)
        }
        None => View { notice: Some(i18n::file_not_found_named(target.trim())), ..Default::default() },
    }
}

/// 위키링크 대상이 존재하는지(없으면 화면이 흐리게 표시).
#[tauri::command(async)]
fn resolve_links(app: AppHandle, tab_id: u32, targets: Vec<String>) -> Vec<bool> {
    let Some(from) = lock(&app.state::<AppState>().tabs).path_of(tab_id) else {
        return vec![true; targets.len()];
    };
    let v = ensure_vault(&app, &from);
    v.with_index(|i| targets.iter().map(|t| i.resolve_note(&v.root, t, &from).is_some()).collect())
}

#[derive(serde::Deserialize)]
struct ImgRef {
    /// "embed"(![[이름]]) 또는 "local"(상대 경로)
    kind: String,
    value: String,
}

/// 이미지 하나의 답. `url`이 없고 `outside`이면 기준 폴더 밖의 실제 이미지라 "이미지 불러오기" 단추를 둔다(D49).
#[derive(Serialize, Default)]
struct ImgAnswer {
    url: Option<String>,
    outside: bool,
}

/// 이 탭에서 허용한 밖 이미지 주소. 탭 번호와 허용 목록의 번호만 담는다(경로는 Rust에만).
fn outside_url(tab_id: u32, i: usize) -> String {
    format!("http://vault.localhost/x/{tab_id}/{i}")
}

/// 이미지 참조 → 볼트 안의 파일을 가리키는 주소(없으면 None). 볼트 밖의 실제 이미지는 이 탭에서 허용했으면 주소, 아니면 `outside`.
#[tauri::command(async)]
fn resolve_images(app: AppHandle, tab_id: u32, refs: Vec<ImgRef>) -> Vec<ImgAnswer> {
    let Some(from) = lock(&app.state::<AppState>().tabs).path_of(tab_id) else {
        return refs.iter().map(|_| ImgAnswer::default()).collect();
    };
    let v = ensure_vault(&app, &from);
    refs.iter()
        .map(|r| {
            let url = inside_image_url(&v, &from, r);
            if url.is_some() || r.kind != "local" {
                return ImgAnswer { url, outside: false };
            }
            match vault::outside_image_path(&v.root, &from, &r.value) {
                Some(p) => match lock(&app.state::<AppState>().tabs).allowed_index(tab_id, &p) {
                    Some(i) => ImgAnswer { url: Some(outside_url(tab_id, i)), outside: false },
                    None => ImgAnswer { url: None, outside: true },
                },
                None => ImgAnswer::default(),
            }
        })
        .collect()
}

/// D49: "이미지 불러오기" 단추. 화면은 참조 문자열만 보내고, 경로 해석·확장자 검사·허용 기억은 여기서 한다.
#[tauri::command(async)]
fn allow_image(app: AppHandle, tab_id: u32, value: String) -> Option<String> {
    let st = app.state::<AppState>();
    let from = lock(&st.tabs).path_of(tab_id)?;
    let v = ensure_vault(&app, &from);
    let p = vault::outside_image_path(&v.root, &from, &value)?;
    let i = lock(&st.tabs).allow_image(tab_id, p)?;
    Some(outside_url(tab_id, i))
}

/// 볼트 안 이미지의 주소(없거나 밖이면 None).
fn inside_image_url(v: &vault::Vault, from: &Path, r: &ImgRef) -> Option<String> {
    let file = match r.kind.as_str() {
        "local" => vault::resolve_relative_image(&v.root, from, &r.value),
        // 임베드는 색인이 필요하다(끝날 때까지 기다림)
        "embed" => v
            .with_index(|i| i.resolve_attachment(&v.root, &vault::percent_decode(&r.value), from))
            .and_then(|p| vault::check_image_path(&v.root, &p)),
        _ => None,
    }?;
    Some(format!("http://vault.localhost/{}/{}", v.id, v.rel_url_path(&file)?))
}

/// 활성 탭의 파일을 윈도 메모장으로 연다. 경로는 화면이 아니라 Rust가 기억한 것을 쓴다.
#[tauri::command]
fn open_in_notepad(state: State<AppState>) -> Result<(), String> {
    let path = lock(&state.tabs).active_path().ok_or(i18n::t(i18n::Msg::NoOpenFile))?;
    if !path.exists() {
        // 없는 경로를 넘기면 메모장이 새 파일을 만들겠느냐고 묻는다.
        return Err(i18n::t(i18n::Msg::NotepadFileMissing).to_string());
    }
    // 경로를 인자 하나로 넘긴다(문자열을 이어 붙이지 않으므로 한글·공백이 안전).
    std::process::Command::new("notepad.exe")
        .arg(path)
        .spawn()
        .map(|_| ())
        .map_err(i18n::notepad_failed)
}

/// http(s) 링크만 기본 브라우저로 연다. 그 밖의 주소 형식(file:, javascript: 등)은 열지 않는다.
/// explorer.exe는 명령줄을 쉼표로 나눠 읽을 수 있어 `,`와 `\`가 든 주소는 실험하지 않고 거부한다.
fn external_url_ok(url: &str) -> bool {
    (url.starts_with("http://") || url.starts_with("https://"))
        && url.len() <= 2048
        && !url.chars().any(|c| c.is_control() || c.is_whitespace() || "\"<>^|`,\\".contains(c))
}

/// explorer.exe에 넘길 인자. 따옴표가 없으면 explorer가 `=`를 구분자로 읽어 주소 대신 "문서" 폴더를 연다.
/// 주소 안의 `"`는 `external_url_ok`가 이미 막는다.
fn explorer_arg(url: &str) -> String {
    format!("\"{url}\"")
}

#[tauri::command]
fn open_external(url: String) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    if !external_url_ok(&url) {
        return Err(i18n::t(i18n::Msg::BadUrl).to_string());
    }
    std::process::Command::new("explorer.exe")
        // `arg`는 공백이 있을 때만 따옴표를 붙이고 직접 넣은 따옴표는 이스케이프하므로 `raw_arg`를 쓴다.
        .raw_arg(explorer_arg(&url))
        .spawn()
        .map(|_| ())
        .map_err(i18n::browser_failed)
}

#[tauri::command]
fn report_first_paint(app: AppHandle, ms: f64, now: Option<f64>, how: Option<String>) {
    // 화면이 보고한 값은 기록용으로만 쓴다. `ms`는 본문을 실제로 칠한 시각, `now`는 보낸 시각(둘 다 페이지 로드 기준, D47).
    let fin = |v: f64| if v.is_finite() { v } else { 0.0 };
    let ms = fin(ms);
    let how = how.unwrap_or_default();
    eprintln!("[timing] 첫 화면(화면 기준 페이지 로드부터, {how}): {ms:.1} ms");
    timing::mark("첫 화면 보고 수신");
    // 받은 시각에서 "칠한 뒤 보내기까지 걸린 시간"을 빼서 프로세스 시작 기준으로 바꾼다(전달 지연만큼 조금 크게 잡힌다).
    if let Some(now) = now.map(fin) {
        let lag = (now - ms).max(0.0);
        eprintln!("[timing] 첫 화면(프로세스 시작부터, 본문을 칠한 시각): {:.1} ms", timing::elapsed_ms() - lag);
    }
    // 본문을 먼저 보여 준 뒤에 볼트 색인을 시작한다.
    let path = lock(&app.state::<AppState>().tabs).active_path();
    if let Some(p) = path {
        ensure_vault(&app, &p);
    }
}

/// 화면이 갱신을 다 그린 뒤 부른다. 신호 처리 시작부터의 시간을 기록한다.
#[tauri::command]
fn report_refresh_done(state: State<AppState>) {
    if let Some((t, label)) = lock(&state.refresh).take() {
        eprintln!("[timing] {label}: {:.1} ms", t.elapsed().as_secs_f64() * 1000.0);
    }
}

fn vault_response(app: &AppHandle, uri_path: &str) -> Option<(Vec<u8>, &'static str)> {
    let (id, rel) = uri_path.strip_prefix('/')?.split_once('/')?;
    if id == "x" {
        // D49: 탭에서 허용한 밖 이미지. 번호로만 찾고, 내보내기 전에 이미지 파일인지 다시 확인한다.
        let (tab, i) = rel.split_once('/')?;
        let p = lock(&app.state::<AppState>().tabs).allowed_image(tab.parse().ok()?, i.parse().ok()?)?;
        if !p.is_file() || !render::is_image_name(&p.file_name()?.to_string_lossy()) {
            return None;
        }
        let bytes = std::fs::read(&p).ok()?;
        return Some((bytes, vault::mime_for(&p)));
    }
    let v = app.state::<AppState>().vaults.get(id.parse().ok()?)?;
    let rel = vault::percent_decode(rel);
    // 정규화한 경로가 볼트 안에 있고 이미지 확장자일 때만 내준다(`..`, 절대 경로, 정션 모두 여기서 걸러진다).
    let p = vault::check_image_path(&v.root, &v.root.join(rel))?;
    let bytes = std::fs::read(&p).ok()?;
    Some((bytes, vault::mime_for(&p)))
}

/// 저장된 창의 제목 줄 쪽 한 점(왼쪽 위에서 오른쪽 100, 아래 20픽셀)이 어느 모니터 안에 있으면 쓸 수 있는 위치로 본다.
fn window_is_visible(ws: &settings::WindowState, monitors: &[(i32, i32, u32, u32)]) -> bool {
    let (px, py) = (i64::from(ws.x) + 100, i64::from(ws.y) + 20);
    monitors.iter().any(|&(x, y, w, h)| {
        px >= i64::from(x) && px < i64::from(x) + i64::from(w) && py >= i64::from(y) && py < i64::from(y) + i64::from(h)
    })
}

/// 창이 움직이거나 크기가 바뀔 때 지금 일반(최대화 아닌) 위치·크기를 메모리에 기록한다. 최소화 중에는 기록하지 않는다.
fn remember_window(window: &tauri::Window) {
    if window.is_minimized().unwrap_or(false) {
        return;
    }
    let st = window.app_handle().state::<AppState>();
    let mut s = lock(&st.settings);
    if window.is_maximized().unwrap_or(false) {
        // 최대화 직전의 일반 크기는 그대로 두고 표시만 바꾼다(기록이 없으면 저장하지 않는다).
        if let Some(w) = s.window.as_mut() {
            w.maximized = true;
        }
        return;
    }
    let (Ok(pos), Ok(size), Ok(sf)) = (window.outer_position(), window.inner_size(), window.scale_factor()) else { return };
    if size.width == 0 || size.height == 0 {
        return;
    }
    s.window = Some(settings::WindowState {
        x: pos.x,
        y: pos.y,
        w: (f64::from(size.width) / sf).round() as u32,
        h: (f64::from(size.height) / sf).round() as u32,
        maximized: false,
    });
}

fn path_from_args(args: &[String], cwd: &str) -> Option<PathBuf> {
    let p = PathBuf::from(args.get(1)?);
    Some(if p.is_absolute() { p } else { Path::new(cwd).join(p) })
}

pub fn run() {
    timing::start();
    i18n::init(); // 화면 언어(D55). 설정 안내 문구·기본 글꼴이 따르므로 설정보다 먼저
    // 첫 인자가 파일 경로. 그 뒤 인자는 무시.
    let initial = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .map(|p| std::path::absolute(&p).unwrap_or(p));

    let settings_dir = settings::dir();
    let loaded = match &settings_dir {
        Some(d) => settings::load(d),
        None => settings::Loaded { settings: settings::Settings::default(), note: None, can_save: true },
    };
    timing::mark("설정 읽음");

    tauri::Builder::default()
        // 두 번째 실행은 이 창의 새 탭으로 연다(가장 먼저 등록).
        .plugin(tauri_plugin_single_instance::init(|app, args, cwd| {
            if let Some(p) = path_from_args(&args, &cwd) {
                *lock(&app.state::<AppState>().refresh) = Some((Instant::now(), "열기(떠 있는 창: 두 번째 실행 수신부터 그리기 끝까지)"));
                open_tab(app, p, true);
                let view = make_view(app, false, None, None);
                let _ = app.emit("view-changed", view);
            }
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState {
            tabs: Mutex::new(Tabs::default()),
            vaults: vault::Vaults::default(),
            watchers: Mutex::new(HashMap::new()),
            refresh: Mutex::new(None),
            settings: Mutex::new(loaded.settings),
            settings_dir,
            settings_save_ok: loaded.can_save,
            settings_note: Mutex::new(loaded.note),
            browse: Mutex::new(Browse::default()),
        })
        .register_uri_scheme_protocol("vault", |ctx, request| {
            use tauri::http::Response;
            match vault_response(ctx.app_handle(), request.uri().path()) {
                Some((bytes, mime)) => Response::builder()
                    .status(200)
                    .header("Content-Type", mime)
                    .body(Cow::Owned(bytes))
                    .unwrap_or_default(),
                None => Response::builder().status(404).body(Cow::Borrowed(&b""[..])).unwrap_or_default(),
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_state,
            activate_tab,
            get_source,
            close_tab,
            pick_and_open,
            open_wikilink,
            resolve_links,
            resolve_images,
            allow_image,
            open_in_notepad,
            open_external,
            report_first_paint,
            report_refresh_done,
            save_settings,
            browse_list,
            browse_enter,
            browse_up,
            browse_open,
            window_minimize,
            window_toggle_maximize,
            window_is_maximized,
            window_close,
            window_start_drag
        ])
        .on_window_event(|window, event| {
            // 윈도 밝기 설정이 바뀌면 Mica도 그에 맞춘다.
            #[cfg(target_os = "windows")]
            if let tauri::WindowEvent::ThemeChanged(theme) = event {
                let _ = window_vibrancy::apply_mica(window, Some(*theme == tauri::Theme::Dark));
            }
            // 창 위치·크기와 마지막 폴더는 메모리에 두었다가 창을 닫을 때 설정 파일에 한 번만 쓴다.
            match event {
                tauri::WindowEvent::Moved(_) | tauri::WindowEvent::Resized(_) => remember_window(window),
                tauri::WindowEvent::CloseRequested { .. } => {
                    remember_window(window);
                    let st = window.app_handle().state::<AppState>();
                    if let Some(dir) = st.settings_dir.as_ref().filter(|_| st.settings_save_ok) {
                        let s = lock(&st.settings).clone();
                        if let Err(e) = settings::save(dir, &s) {
                            eprintln!("설정을 저장하지 못함: {e}");
                        }
                    }
                }
                _ => {}
            }
        })
        .setup(move |app| {
            timing::mark("창 생성");
            // 처음 크기: 기본 1280×1040이되, 화면 작업 영역(작업 표시줄 제외)의 92%를 넘지 않게 줄이고 가운데에 둔다.
            // 창·모니터 호출은 setup(메인 스레드) 안에서 부르면 멈추므로 별도 스레드에서 한다.
            let saved_window = lock(&app.state::<AppState>().settings).window.clone();
            if let Some(w) = app.get_webview_window("main") {
                std::thread::spawn(move || {
                    // 지난번 위치·크기가 지금도 화면 안이면 그대로 쓴다(모니터가 바뀌어 밖이면 아래 기본 배치).
                    if let Some(ws) = saved_window {
                        let mons: Vec<(i32, i32, u32, u32)> = w
                            .available_monitors()
                            .map(|v| v.iter().map(|m| (m.position().x, m.position().y, m.size().width, m.size().height)).collect())
                            .unwrap_or_default();
                        if window_is_visible(&ws, &mons) {
                            eprintln!("[window] 저장된 위치·크기 사용: {},{} {}x{} 최대화={}", ws.x, ws.y, ws.w, ws.h, ws.maximized);
                            let _ = w.set_size(tauri::LogicalSize::new(f64::from(ws.w), f64::from(ws.h)));
                            let _ = w.set_position(tauri::PhysicalPosition::new(ws.x, ws.y));
                            if ws.maximized {
                                let _ = w.maximize();
                            }
                            return;
                        }
                        eprintln!("[window] 저장된 위치가 화면 밖이라 기본 배치 사용");
                    }
                    let monitor = w.current_monitor().ok().flatten().or_else(|| w.primary_monitor().ok().flatten());
                    let Some(m) = monitor else {
                        eprintln!("[window] 모니터 정보를 얻지 못해 기본 크기 사용");
                        return;
                    };
                    let sf = m.scale_factor();
                    let wa = m.work_area();
                    let max_w = f64::from(wa.size.width) / sf * 0.92;
                    let max_h = f64::from(wa.size.height) / sf * 0.92;
                    let (nw, nh) = (1280f64.min(max_w), 1040f64.min(max_h));
                    eprintln!("[window] 작업 영역 {}x{} (배율 {sf}) → 창 {nw:.0}x{nh:.0}", wa.size.width, wa.size.height);
                    let _ = w.set_size(tauri::LogicalSize::new(nw, nh));
                    let _ = w.center();
                });
            }
            #[cfg(target_os = "windows")]
            if let Some(w) = app.get_webview_window("main") {
                let dark = w.theme().ok().map(|t| t == tauri::Theme::Dark);
                if let Err(e) = window_vibrancy::apply_mica(&w, dark) {
                    eprintln!("Mica 적용 실패: {e}");
                }
            }
            if let Some(p) = initial.clone() {
                // 볼트 색인은 첫 화면이 보인 뒤(report_first_paint)에 시작한다.
                open_tab(app.handle(), p, false);
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("앱 실행 실패");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn about_reports_cargo_version_and_settings_file() {
        let a = about();
        assert_eq!(a.version, env!("CARGO_PKG_VERSION"));
        assert!(!a.version.is_empty());
        if std::env::var_os("APPDATA").is_some() {
            let p = a.settings_path.expect("APPDATA가 있으면 경로가 있어야 함");
            assert!(p.ends_with("md-viewer\\settings.json") || p.ends_with("md-viewer/settings.json"), "{p}");
        }
    }

    #[test]
    fn external_urls_are_limited_to_http() {
        assert!(external_url_ok("https://example.com/a?b=1#c"));
        assert!(external_url_ok("http://example.com"));
        for bad in [
            "file:///C:/Windows/notepad.exe",
            "javascript:alert(1)",
            "ftp://example.com",
            "C:\\Windows\\notepad.exe",
            "https://example.com/a b",
            "https://example.com/\"x",
            "https://example.com/a|calc",
            "https://example.com/a\nb",
            "https://a,C:\\Windows\\System32", // explorer가 쉼표로 인자를 나눌 수 있음(인계.md 전체 검토 4번)
            "https://example.com/a\\b",
            "",
        ] {
            assert!(!external_url_ok(bad), "{bad}");
        }
    }

    #[test]
    fn external_url_is_quoted_for_explorer() {
        let url = "https://example.com/watch?v=1&t=2#c";
        assert!(external_url_ok(url));
        assert_eq!(explorer_arg(url), "\"https://example.com/watch?v=1&t=2#c\"");
    }

    #[test]
    fn saved_window_must_be_on_a_monitor() {
        let ws = |x, y| settings::WindowState { x, y, w: 1000, h: 700, maximized: false };
        let two = [(0, 0, 1920, 1080), (1920, 0, 1920, 1080)];
        assert!(window_is_visible(&ws(100, 100), &two));
        assert!(window_is_visible(&ws(2000, 50), &two)); // 둘째 모니터
        assert!(!window_is_visible(&ws(5000, 100), &two)); // 모니터가 빠짐
        assert!(!window_is_visible(&ws(100, 2000), &two));
        assert!(!window_is_visible(&ws(100, 100), &[]));
        assert!(window_is_visible(&ws(-1900, 50), &[(-1920, 0, 1920, 1080)])); // 왼쪽 모니터(음수 좌표)
    }

    #[test]
    fn args_to_path() {
        let a = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(path_from_args(&a(&["x.exe", r"C:\a\b.md"]), r"D:\cwd"), Some(PathBuf::from(r"C:\a\b.md")));
        assert_eq!(path_from_args(&a(&["x.exe", "b.md"]), r"D:\cwd"), Some(Path::new(r"D:\cwd").join("b.md")));
        assert_eq!(path_from_args(&a(&["x.exe"]), r"D:\cwd"), None);
    }
}
