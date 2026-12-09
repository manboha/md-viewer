(async () => {
  const { invoke } = window.__TAURI__.core;
  const { listen } = window.__TAURI__.event;
  const doc = document.getElementById('doc');
  const page = document.querySelector('.page');
  const tabsEl = document.getElementById('tabs');
  const status = document.getElementById('status');
  const ctx = document.getElementById('ctx');
  const $ = (id) => document.getElementById(id);
  const tr = mdI18n.t; // 화면 문구(D55, i18n.js). 언어는 get_state를 받은 뒤 정해진다

  // 설정(Rust가 시작할 때 읽은 값). 이후로는 화면이 기준이고, 바꿀 때마다 저장을 요청한다.
  let settings = null;
  let defaultFont = 'Pretendard'; // "기본값으로"의 글꼴. get_state의 default_font(언어별, D55)로 바뀐다
  let saveTimer = 0;
  function changeSettings(part) {
    settings = { ...settings, ...part };
    if (part.font_size != null) settings.font_size = Math.min(28, Math.max(12, settings.font_size));
    mdSettings.applyCss(settings);
    paintZoom();
    scheduleSave();
  }
  function scheduleSave() {
    clearTimeout(saveTimer);
    saveTimer = setTimeout(async () => {
      try {
        settings = await invoke('save_settings', { settings });
        mdSettings.applyCss(settings);
      } catch (e) {
        flash(String(e));
      }
    }, 300);
  }

  const find = mdFind.create({
    doc, page, box: $('findbar'), input: $('find-input'), count: $('find-count'),
    prev: $('find-prev'), next: $('find-next'), close: $('find-close'), button: $('btn-find'),
  });
  $('btn-find').addEventListener('click', () => find.toggle());

  const sidebar = mdSidebar.create({
    el: $('sidebar'), filesEl: $('side-files'), headEl: $('side-folder'), upBtn: $('side-up'), tocPanel: $('tocpanel'), tocEl: $('side-toc'),
    doc, page, button: $('btn-side'), tocButton: $('btn-toc'), invoke,
    onOpenFile: (id) => openFromSidebar(id).catch((err) => flash(String(err))),
    onChange: (open, tocOpen) => changeSettings({ sidebar_open: open, toc_open: tocOpen }),
  });

  const fontPanel = mdSettings.create({
    pop: $('fontpop'), button: $('btn-font'), font: $('fp-font'), size: $('fp-size'), sizeDn: $('fp-size-dn'), sizeUp: $('fp-size-up'),
    width: $('fp-width'), widthV: $('fp-width-v'), line: $('fp-line'), lineV: $('fp-line-v'), reset: $('fp-reset'),
    get: () => settings, onChange: changeSettings, defaultFont: () => defaultFont,
  });

  // ---------- 도움말(D54): 상태 표시줄의 ? 단추와 F1. Aa 팝업과 동시에 열지 않는다 ----------
  const helpPop = $('helppop');
  const helpBtn = $('sb-help');
  const help = {
    isOpen: () => !helpPop.hidden,
    show() { fontPanel.hide(); helpPop.hidden = false; helpBtn.classList.add('on'); },
    hide() { helpPop.hidden = true; helpBtn.classList.remove('on'); },
    toggle() { if (help.isOpen()) help.hide(); else help.show(); },
  };
  helpBtn.addEventListener('click', help.toggle);
  $('btn-font').addEventListener('click', help.hide); // Aa를 열면 도움말은 닫는다
  document.addEventListener('pointerdown', (e) => {
    if (help.isOpen() && !helpPop.contains(e.target) && !helpBtn.contains(e.target)) help.hide();
  });
  function fillAbout(a) {
    if (!a) return;
    $('hp-ver').textContent = `Markdown Viewer ${a.version}`;
    if (a.settings_path) $('hp-settings').textContent = a.settings_path;
  }

  // ---------- 글자 크기: Ctrl+마우스 휠, Ctrl+(+/-/0). 브라우저 확대가 아니라 본문 글자 크기 설정을 바꾼다 ----------
  function stepFont(delta) {
    const next = Math.min(28, Math.max(12, settings.font_size + delta));
    if (next === settings.font_size) return;
    changeSettings({ font_size: next });
    fontPanel.sync();
  }
  document.addEventListener('wheel', (e) => {
    if (!e.ctrlKey) return;
    e.preventDefault();
    stepFont(e.deltaY < 0 ? 1 : -1);
  }, { passive: false });
  // ---------- 창 제어(제목 표시줄을 대신함). 모두 Rust 명령이고 화면에는 창 권한이 없다 ----------
  const root = document.documentElement;
  async function syncMaximized() {
    root.classList.toggle('maximized', await invoke('window_is_maximized'));
  }
  $('win-min').addEventListener('click', () => invoke('window_minimize'));
  $('win-max').addEventListener('click', async () => { root.classList.toggle('maximized', await invoke('window_toggle_maximize')); });
  $('win-close').addEventListener('click', () => invoke('window_close'));
  const titlebar = $('titlebar');
  // 탭·단추가 아닌 빈 곳에서만 끌기/더블클릭 최대화
  const emptyBar = (e) => !e.target.closest('.tab, button');
  // PointerEvent.detail은 항상 0이라 클릭 횟수를 못 알려 준다. mousedown을 써야 더블클릭의 첫 번째 누름만 끌기로 본다.
  titlebar.addEventListener('mousedown', (e) => {
    if (e.button === 0 && e.detail === 1 && emptyBar(e)) invoke('window_start_drag');
  });
  titlebar.addEventListener('dblclick', async (e) => {
    if (emptyBar(e)) root.classList.toggle('maximized', await invoke('window_toggle_maximize'));
  });
  let resizeTimer = 0;
  addEventListener('resize', () => { clearTimeout(resizeTimer); resizeTimer = setTimeout(syncMaximized, 100); });

  // 탭 목록과 활성 탭(Rust가 기준). 탭별 스크롤 위치만 화면이 보관한다.
  let state = { tabs: [], active: null };
  const scrolls = new Map();
  let gen = 0; // 문서를 다시 그릴 때마다 올라가는 번호. 늦게 온 응답이 새 문서를 건드리지 않게 한다.
  let ctxTab = null;
  let statusTimer = 0;

  // ---------- 작은 도구 ----------
  function flash(msg) {
    status.textContent = msg;
    clearTimeout(statusTimer);
    statusTimer = setTimeout(() => { status.textContent = ''; }, 4000);
  }

  function banner(msg, buttonLabel, onClick) {
    const d = document.createElement('div');
    d.className = 'banner';
    d.textContent = msg;
    if (buttonLabel) {
      const b = document.createElement('button');
      b.textContent = buttonLabel;
      b.addEventListener('click', onClick);
      d.append(b);
    }
    return d;
  }

  function notice(msg, buttonLabel, onClick) {
    doc.classList.remove('source');
    doc.replaceChildren(banner(msg, buttonLabel, onClick));
  }

  // href를 되돌린다. 잘못된 `%`가 있어도 던지지 않고 원문을 돌려준다(던지면 show()가 중간에 끊긴다).
  const safeDecode = (s) => { try { return decodeURIComponent(s); } catch { return s; } };

  const norm = (s) => s.trim().replace(/\s+/g, ' ').toLowerCase();

  function scrollToHeading(text, quiet = false) {
    const want = norm(text);
    for (const h of doc.querySelectorAll('h1,h2,h3,h4,h5,h6')) {
      if (norm(h.textContent) === want) { h.scrollIntoView(); return; }
    }
    if (!quiet) flash(tr('headingNotFound', { name: text }));
  }

  // ---------- 탭 바 ----------
  function renderTabs() {
    tabsEl.replaceChildren(...state.tabs.map((t) => {
      const el = document.createElement('div');
      el.className = 'tab' + (t.id === state.active ? ' active' : '');
      el.dataset.id = t.id;
      el.title = t.path;
      const name = document.createElement('span');
      name.className = 'tab-name';
      name.textContent = t.name;
      el.append(name);
      if (t.missing) {
        const m = document.createElement('span');
        m.className = 'missing';
        m.textContent = tr('tabMissing');
        el.append(m);
      }
      const x = document.createElement('button');
      x.className = 'tab-close';
      x.type = 'button';
      x.textContent = '×';
      x.title = tr('closeTab');
      x.addEventListener('click', (e) => { e.stopPropagation(); closeTab(t.id); });
      el.append(x);
      el.addEventListener('click', () => switchTo(t.id));
      el.addEventListener('auxclick', (e) => { if (e.button === 1) { e.preventDefault(); closeTab(t.id); } });
      el.addEventListener('contextmenu', (e) => {
        e.preventDefault();
        ctxTab = t.id;
        ctx.hidden = false;
        ctx.style.left = Math.min(e.clientX, innerWidth - ctx.offsetWidth - 4) + 'px';
        ctx.style.top = e.clientY + 'px';
      });
      return el;
    }));
    revealActiveTab();
    updateOverflow();
  }

  // 탭 넘침(D40): 활성 탭을 탭 바 안으로 끌어오고, 휠로 가로 스크롤, 숨은 탭이 있는 쪽 끝을 흐리게.
  const FADE = 24; // style.css .tabs.ov-l/.ov-r의 흐림 폭과 같게
  function revealActiveTab() {
    const el = tabsEl.querySelector('.tab.active');
    if (!el || tabsEl.scrollWidth <= tabsEl.clientWidth) return;
    const bar = tabsEl.getBoundingClientRect();
    const r = el.getBoundingClientRect();
    if (r.left < bar.left + FADE) tabsEl.scrollLeft -= bar.left + FADE - r.left;
    else if (r.right > bar.right - FADE) tabsEl.scrollLeft += r.right - (bar.right - FADE);
  }
  function updateOverflow() {
    const max = tabsEl.scrollWidth - tabsEl.clientWidth;
    tabsEl.classList.toggle('ov-l', max > 1 && tabsEl.scrollLeft > 1);
    tabsEl.classList.toggle('ov-r', max > 1 && tabsEl.scrollLeft < max - 1);
  }
  tabsEl.addEventListener('scroll', updateOverflow, { passive: true });
  new ResizeObserver(() => { revealActiveTab(); updateOverflow(); }).observe(tabsEl);
  tabsEl.addEventListener('wheel', (e) => {
    if (e.ctrlKey || tabsEl.scrollWidth <= tabsEl.clientWidth) return; // Ctrl+휠은 글자 크기(document 처리기)
    const d = Math.abs(e.deltaX) > Math.abs(e.deltaY) ? e.deltaX : e.deltaY;
    if (!d) return;
    e.preventDefault();
    tabsEl.scrollLeft += e.deltaMode === 1 ? d * 40 : d;
  }, { passive: false });

  function setMissing(id, missing) {
    const t = state.tabs.find((x) => x.id === id);
    if (t && t.missing !== missing) { t.missing = missing; renderTabs(); }
  }

  // ---------- 문서 그리기 ----------
  function placeholder(img, text) {
    const s = document.createElement('span');
    s.className = 'blocked-img';
    s.textContent = text;
    img.replaceWith(s);
    return s;
  }

  // 렌더된 HTML의 위키링크·이미지를 Rust에 물어 마무리한다(기준 폴더 색인이 끝날 때까지 Rust가 기다린다).
  function resolveDocument() {
    // 응답은 잡아 둔 요소에만 적용한다: 그 사이 탭을 바꿔 숨긴 화면(D45)도 결과를 받고, 버려진 화면에 적용해도 해가 없다.
    const tabId = state.active;
    if (tabId == null) return;

    const links = [...doc.querySelectorAll('a[data-wikilink]')];
    if (links.length) {
      const targets = [...new Set(links.map((a) => safeDecode(a.getAttribute('href') || '')))];
      invoke('resolve_links', { tabId, targets }).then((ok) => {
        const found = new Map(targets.map((t, i) => [t, ok[i]]));
        for (const a of links) {
          if (!found.get(safeDecode(a.getAttribute('href') || ''))) a.classList.add('dead');
        }
      }).catch(() => {});
    }

    const imgs = [...doc.querySelectorAll('img')];
    const refs = [];
    const targets = [];
    for (const img of imgs) {
      if (img.dataset.embed != null) { refs.push({ kind: 'embed', value: img.dataset.embed }); targets.push(img); }
      else if (img.dataset.local != null) { refs.push({ kind: 'local', value: img.dataset.local }); targets.push(img); }
      else if (img.dataset.remote != null) {
        // 원격 이미지는 접속하지 않는다. "불러오기"는 CSP 확인 뒤의 일이라 아직 동작하지 않는다.
        const s = placeholder(img, tr('remoteBlocked') + (img.alt ? ': ' + img.alt : ''));
        const b = document.createElement('button');
        b.textContent = tr('loadImage');
        b.disabled = true;
        s.append(b);
      } else {
        placeholder(img, tr('imageBlocked') + (img.alt ? ': ' + img.alt : ''));
      }
    }
    if (!refs.length) return;
    invoke('resolve_images', { tabId, refs }).then((answers) => {
      targets.forEach((img, i) => {
        const r = refs[i];
        const a = answers[i] || {};
        if (!a.url) { missingImage(img, r, tabId, a.outside); return; }
        setImage(img, r, a.url);
      });
    }).catch(() => {});
  }

  // 찾지 못한 이미지의 자리 표시. 색인을 다시 만든 뒤 다시 물을 수 있게 참조를 남긴다(D38 ②).
  // 기준 폴더 밖의 실제 이미지면 "이미지 불러오기" 단추를 둔다(D49). 누르면 Rust가 그 탭에만 허용한다.
  function missingImage(img, r, tabId, outside) {
    const s = placeholder(img, tr(r.kind === 'embed' ? 'embedNotFound' : 'outsideImage', { ref: r.value }));
    s.dataset.kind = r.kind;
    s.dataset.ref = r.value;
    s._img = img; // 찾으면 이 img를 되돌린다(alt·너비 등 렌더 결과 그대로)
    if (!outside) return;
    const b = document.createElement('button');
    b.type = 'button';
    b.textContent = tr('loadImage');
    b.addEventListener('click', async (e) => {
      e.stopPropagation();
      b.disabled = true;
      let url = null;
      try { url = await invoke('allow_image', { tabId, value: r.value }); } catch { url = null; }
      if (!url) { b.disabled = false; flash(tr('cannotLoadImage', { ref: r.value })); return; }
      if (!s.parentNode) return; // 그 사이 다시 그려져 버려진 자리 표시
      s.replaceWith(img);
      setImage(img, r, url);
    });
    s.append(b);
  }

  function setImage(img, r, url) {
    img.addEventListener('error', () => placeholder(img, tr('imageLoadFailed', { ref: r.value })), { once: true });
    img.src = url;
  }

  // 기준 폴더 색인을 다시 만든 뒤(index-ready): 지금 문서의 흐린 링크와 찾지 못한 이미지만 다시 확인한다(D38 ②).
  function recheckDocument() {
    // 응답은 잡아 둔 요소에만 적용한다: 그 사이 탭을 바꿔 숨긴 화면(D45)도 결과를 받고, 버려진 화면에 적용해도 해가 없다.
    const tabId = state.active;
    if (tabId == null || doc.classList.contains('source')) return;
    const dead = [...doc.querySelectorAll('a[data-wikilink].dead')];
    if (dead.length) {
      const targets = [...new Set(dead.map((a) => safeDecode(a.getAttribute('href') || '')))];
      invoke('resolve_links', { tabId, targets }).then((ok) => {
        const found = new Map(targets.map((t, i) => [t, ok[i]]));
        for (const a of dead) {
          if (found.get(safeDecode(a.getAttribute('href') || ''))) a.classList.remove('dead');
        }
      }).catch(() => {});
    }
    const holes = [...doc.querySelectorAll('.blocked-img[data-kind]')];
    if (!holes.length) return;
    const refs = holes.map((s) => ({ kind: s.dataset.kind, value: s.dataset.ref }));
    invoke('resolve_images', { tabId, refs }).then((answers) => {
      holes.forEach((s, i) => {
        const url = answers[i] && answers[i].url;
        if (!url || !s.parentNode || !s._img) return;
        s.replaceWith(s._img);
        setImage(s._img, refs[i], url);
      });
    }).catch(() => {});
  }

  // ---------- 행번호: 원문 보기(렌더 대신 원문을 번호 칸과 함께). 꺼진 채로 시작하고 저장하지 않는다 ----------
  let sourceMode = false;
  const linesBtn = $('btn-lines');

  async function showSource() {
    const g = gen;
    const keep = doc.classList.contains('source') ? page.scrollTop : 0; // 원문 보기 중 파일이 바뀐 경우 위치 유지
    const f = await invoke('get_source');
    if (g !== gen) return; // 그 사이 다른 문서로 바뀜
    if (!f || f.error) { notice((f && f.error) || tr('cannotRead')); sidebar.rebuildToc(); return; }
    doc.classList.remove('notice');
    doc.classList.add('source');
    doc.replaceChildren(mdSource.build(f.text));
    page.scrollTop = keep;
    sidebar.rebuildToc();
    find.reapply();
  }

  linesBtn.addEventListener('click', async () => {
    sourceMode = !sourceMode;
    linesBtn.classList.toggle('on', sourceMode);
    linesBtn.setAttribute('aria-pressed', String(sourceMode));
    if (sourceMode) rememberScroll(); // 켤 때의 렌더 위치를 기억해 두었다가, 끌 때 그 자리로 돌아간다
    if (state.active == null) return;
    // 켜고 끌 때마다 활성 탭을 다시 받아 그린다(끌 때는 렌더가 필요하므로).
    applyView(await invoke('activate_tab', { id: state.active, force: false }), { restore: !sourceMode });
  });

  // ---------- 상태 표시줄: 줄 수·글자 수·인코딩(문서), 화면 비율(글자 크기 ÷ 16) ----------
  const sbInfo = $('sb-info');
  const sbZoom = $('sb-zoom');
  function setInfo(f) {
    if (!f || f.error || f.too_large != null) { sbInfo.textContent = ''; return; }
    const n = (x) => x.toLocaleString(mdI18n.locale());
    sbInfo.textContent = `${tr(f.lines === 1 ? 'oneLine' : 'nLines', { n: n(f.lines) })} · ${tr(f.chars === 1 ? 'oneChar' : 'nChars', { n: n(f.chars) })} · ${f.encoding || 'UTF-8'}`;
  }
  function paintZoom() {
    sbZoom.textContent = `${Math.round((settings.font_size / 16) * 100)}%`;
  }
  sbZoom.addEventListener('click', () => stepFont(16 - settings.font_size));

  function show(f) {
    gen += 1;
    shownTab = null; // 그대로 둘 수 있는 화면(렌더한 문서)일 때만 아래에서 다시 정한다(D45)
    shownInfo = null;
    setInfo(f);
    if (!f) {
      document.title = 'Markdown Viewer';
      notice(tr('emptyHint'));
      sidebar.rebuildToc();
      return;
    }
    document.title = f.name + ' - Markdown Viewer';
    if (f.error) {
      notice(f.error);
      sidebar.rebuildToc();
      return;
    }
    if (f.too_large != null) {
      const mb = (f.too_large / 1048576).toFixed(1);
      notice(tr('largeFile', { mb }), tr('openAnyway'), async () => {
        applyView(await invoke('activate_tab', { id: state.active, force: true }), { restore: false });
      });
      sidebar.rebuildToc();
      return;
    }
    if (sourceMode) { showSource(); return; }
    doc.classList.remove('notice', 'source');
    doc.innerHTML = f.html; // Rust(ammonia)가 정화한 HTML
    window.mdRender(doc);
    resolveDocument();
    const notes = [];
    if (f.warning) notes.push(f.warning);
    if (notes.length) doc.prepend(banner(notes.join(' · ')));
    shownTab = state.active;
    shownInfo = { name: f.name, lines: f.lines, chars: f.chars, encoding: f.encoding };
    sidebar.rebuildToc();
    find.reapply();
  }

  // ---------- 최근 탭 화면 유지(D45) ----------
  // 최근에 본 탭 3개(활성 탭 포함)는 탭을 바꿀 때 본문 DOM을 DocumentFragment로 옮겨 두었다가 되돌린다.
  // 노드를 그대로 두므로 스크롤·펼친 콜아웃·details·그린 수식·Mermaid가 남는다. 렌더한 문서만 둔다(오류·큰 파일 안내·원문 보기는 아님).
  // 숨긴 동안 파일이 바뀌거나 없어지면(stale) 다시 보일 때 지금처럼 다시 읽는다. 색인이 바뀌면(recheck) 다시 보일 때 다시 확인한다.
  const KEEP = 3;
  const kept = new Map(); // 탭 → { frag, top, info, stale, recheck }
  let recent = []; // 최근에 본 탭(앞이 최근)
  let shownTab = null; // 지금 #doc의 화면이 그대로 둘 수 있는 것이면 그 탭
  let shownInfo = null;

  function stash() {
    if (shownTab == null || !shownInfo) return;
    const top = page.scrollTop; // 옮기기 전에 읽는다(비우면 0이 된다)
    const frag = document.createDocumentFragment();
    while (doc.firstChild) frag.appendChild(doc.firstChild);
    kept.set(shownTab, { frag, top, info: shownInfo, stale: false, recheck: false });
    shownTab = null;
    shownInfo = null;
  }

  function unstash(id) {
    const k = kept.get(id);
    kept.delete(id);
    gen += 1;
    doc.classList.remove('notice', 'source');
    doc.replaceChildren(k.frag);
    shownTab = id;
    shownInfo = k.info;
    setInfo(k.info);
    document.title = k.info.name + ' - Markdown Viewer';
    page.scrollTop = k.top;
    requestAnimationFrame(() => { page.scrollTop = k.top; });
    sidebar.rebuildToc();
    find.reapply();
    if (k.recheck) recheckDocument();
  }

  // 지금 본 탭을 맨 앞으로 하고, 최근 3개 밖의 화면은 버린다. 닫힌 탭도 지운다.
  function touchRecent(id) {
    const open = new Set(state.tabs.map((t) => t.id));
    recent = [id, ...recent.filter((x) => x !== id)].filter((x) => x != null && open.has(x));
    const keep = new Set(recent.slice(0, KEEP));
    for (const t of [...kept.keys()]) if (!keep.has(t)) kept.delete(t);
  }

  // Rust에 알려 줄 "화면을 그대로 가진 탭"(그 탭으로 가면 파일을 읽지 않는다). 원문 보기 중에는 쓰지 않는다.
  function keepIds() {
    if (sourceMode) return [];
    const ids = [...kept].filter(([, k]) => !k.stale).map(([id]) => id);
    if (shownTab != null) ids.push(shownTab);
    return ids;
  }

  // Rust가 보낸 View(탭 목록·활성 탭·열린 문서)를 화면에 적용한다.
  function applyView(view, { restore = true } = {}) {
    state = { tabs: view.tabs, active: view.active };
    renderTabs();
    let reused = false;
    if (view.reused && view.active != null && view.active === shownTab) {
      reused = true; // 지금 보이는 화면 그대로(비활성 탭을 닫은 경우)
    } else {
      if (shownTab !== view.active) stash();
      if (view.reused && kept.has(view.active)) {
        unstash(view.active);
        reused = true;
      } else if (view.reused) {
        // 그 사이 화면을 버렸다(드문 경우): 파일을 읽어 다시 받는다.
        invoke('activate_tab', { id: view.active, force: false }).then((v) => applyView(v)).catch((err) => flash(String(err)));
        return;
      } else {
        if (view.active != null) kept.delete(view.active); // 새로 읽은 화면이 옛 화면을 대신한다
        show(view.opened);
      }
    }
    touchRecent(view.active);
    sidebar.tabChanged();
    if (reused) {
      // 스크롤은 unstash가 되돌렸다
    } else if (view.heading) {
      // 위키링크의 #제목: 저장해 둔 스크롤 위치 대신 그 제목으로 간다.
      scrollToHeading(view.heading);
      requestAnimationFrame(() => scrollToHeading(view.heading, true));
    } else if (restore && view.active != null) {
      const top = scrolls.get(view.active) || 0;
      page.scrollTop = top;
      requestAnimationFrame(() => { page.scrollTop = top; });
    }
    if (view.notice) flash(view.notice);
    focusPage();
  }

  // 열기·탭 전환 뒤 본문에 포커스(D41): 포커스가 body에 있으면 PageDown·↓가 안쪽 .page를 스크롤하지 못한다.
  // 찾기 입력란·글꼴 팝업처럼 사용자가 쓰고 있는 곳의 포커스는 뺏지 않는다.
  function focusPage() {
    const a = document.activeElement;
    if (a && a !== document.body && (a.matches('input, select, textarea') || a.closest('#findbar, #fontpop, #helppop'))) return;
    page.focus({ preventScroll: true });
  }

  function rememberScroll() {
    if (state.active != null) scrolls.set(state.active, page.scrollTop);
  }

  async function switchTo(id) {
    if (id === state.active) return;
    rememberScroll();
    applyView(await invoke('activate_tab', { id, force: false, keep: keepIds() }));
  }

  async function closeTab(id) {
    if (id === state.active) rememberScroll();
    scrolls.delete(id);
    kept.delete(id);
    if (shownTab === id) { shownTab = null; shownInfo = null; }
    applyView(await invoke('close_tab', { id, keep: keepIds() }));
  }

  async function openWikilink(target) {
    rememberScroll();
    const view = await invoke('open_wikilink', { tabId: state.active, target });
    if (view.active == null) { if (view.notice) flash(view.notice); return; }
    applyView(view);
  }

  // 사이드바에서 고른 파일: 번호만 보내면 Rust가 경로를 찾아 새 탭(이미 열려 있으면 그 탭)으로 연다.
  async function openFromSidebar(id) {
    rememberScroll();
    const view = await invoke('browse_open', { id });
    if (view.active == null) { if (view.notice) flash(view.notice); return; }
    applyView(view);
  }

  async function pickAndOpen() {
    rememberScroll();
    const view = await invoke('pick_and_open');
    if (view.active == null) return; // 취소
    applyView(view);
  }

  // 문서 안의 id는 모두 접두어가 붙어 있다(render.rs의 ID_PREFIX와 같은 값). 앱 화면 요소의 id와 겹치지 않게 하려는 것.
  // `#status` 링크는 `user-content-status`를 찾는다. 원래 id가 접두어로 시작하면 정화 단계가 접두어를 한 번 더 붙이지 않으므로
  // 그대로도 찾아 본다. 찾은 요소가 본문 밖(앱 화면)이면 쓰지 않는다.
  const ID_PREFIX = 'user-content-';
  function docTarget(id) {
    for (const cand of [ID_PREFIX + id, id]) {
      const t = cand.startsWith(ID_PREFIX) ? document.getElementById(cand) : null;
      if (t && doc.contains(t)) return t;
    }
    return null;
  }

  // ---------- 링크 클릭 ----------
  // 창 자체가 이동하지 않게 막고, 종류별로 처리한다.
  doc.addEventListener('click', (e) => {
    const a = e.target.closest('a');
    if (!a) return;
    e.preventDefault();
    const href = a.getAttribute('href') || '';
    if (a.hasAttribute('data-wikilink')) {
      openWikilink(safeDecode(href)).catch((err) => flash(String(err)));
    } else if (href.startsWith('#')) {
      const t = docTarget(safeDecode(href.slice(1)));
      if (t) t.scrollIntoView();
    } else if (/^https?:\/\//i.test(href)) {
      invoke('open_external', { url: href }).catch((err) => flash(String(err)));
    }
    // 그 밖의 주소 형식(file:, javascript: 등)은 열지 않는다.
  });

  // ---------- 메모장 열기: 단추, Ctrl+E, 탭 오른쪽 단추 메뉴. 경로는 Rust가 기억한 활성 탭의 것 ----------
  async function openInNotepad() {
    hideMenu();
    try {
      await invoke('open_in_notepad');
    } catch (e) {
      flash(String(e));
    }
  }

  function hideMenu() { ctx.hidden = true; }

  document.getElementById('btn-notepad').addEventListener('click', openInNotepad);
  document.getElementById('new-tab').addEventListener('click', () => pickAndOpen().catch((err) => flash(String(err))));
  document.getElementById('ctx-notepad').addEventListener('click', async () => {
    const id = ctxTab;
    hideMenu();
    if (id != null && id !== state.active) await switchTo(id); // 그 탭의 파일을 메모장으로 열려면 먼저 활성화
    openInNotepad();
  });

  // 인쇄는 하지 않는다(D15): 기본 오른쪽 단추 메뉴(인쇄·다른 이름으로 저장·공유 포함)를 막는다. 탭의 메뉴는 자체 처리기가 따로 연다.
  document.addEventListener('contextmenu', (e) => e.preventDefault());

  document.addEventListener('keydown', (e) => {
    if (e.ctrlKey && !e.altKey && e.key.toLowerCase() === 'p') {
      e.preventDefault(); // 인쇄 막기(D15)
    } else if (e.ctrlKey && !e.shiftKey && !e.altKey && e.key.toLowerCase() === 'e') {
      e.preventDefault();
      openInNotepad();
    } else if (e.ctrlKey && !e.shiftKey && !e.altKey && e.key.toLowerCase() === 'o') {
      e.preventDefault(); // 파일 열기(D48): + 단추와 같은 대화상자
      pickAndOpen().catch((err) => flash(String(err)));
    } else if (e.ctrlKey && !e.shiftKey && !e.altKey && e.key.toLowerCase() === 'w') {
      e.preventDefault();
      if (state.active != null) closeTab(state.active);
    } else if (e.ctrlKey && e.key === 'Tab') {
      e.preventDefault();
      const n = state.tabs.length;
      if (n > 1) {
        const i = state.tabs.findIndex((t) => t.id === state.active);
        switchTo(state.tabs[(i + (e.shiftKey ? n - 1 : 1)) % n].id);
      }
    } else if (e.ctrlKey && !e.shiftKey && !e.altKey && e.key.toLowerCase() === 'b') {
      e.preventDefault();
      sidebar.toggle();
    } else if (e.ctrlKey && !e.altKey && (e.key === '=' || e.key === '+' || e.code === 'Equal' || e.code === 'NumpadAdd')) {
      e.preventDefault();
      stepFont(1);
    } else if (e.ctrlKey && !e.altKey && (e.key === '-' || e.code === 'Minus' || e.code === 'NumpadSubtract')) {
      e.preventDefault();
      stepFont(-1);
    } else if (e.ctrlKey && !e.altKey && (e.key === '0' || e.code === 'Digit0' || e.code === 'Numpad0')) {
      e.preventDefault();
      stepFont(16 - settings.font_size);
    } else if (e.ctrlKey && e.shiftKey && !e.altKey && e.key.toLowerCase() === 'b') {
      e.preventDefault();
      sidebar.toggleToc();
    } else if (e.ctrlKey && !e.shiftKey && !e.altKey && e.key.toLowerCase() === 'f') {
      e.preventDefault();
      find.open();
    } else if (e.key === 'F1') {
      e.preventDefault();
      help.toggle();
    } else if (e.key === 'Escape') {
      hideMenu();
      if (help.isOpen()) help.hide();
      else if (fontPanel.isOpen()) fontPanel.hide();
      else if (find.isOpen()) find.close();
    }
  });
  document.addEventListener('pointerdown', (e) => { if (!ctx.contains(e.target)) hideMenu(); });
  addEventListener('blur', hideMenu);

  // ---------- 수정 반영: 활성 탭의 파일이 바뀌면 전체를 다시 그리고 스크롤 위치를 지킨다 ----------
  let userScrolled = false;
  for (const ev of ['wheel', 'keydown', 'pointerdown']) {
    page.addEventListener(ev, () => { userScrolled = true; }, { passive: true });
  }

  function refresh(f) {
    if (f.too_large != null) {
      // 커진 파일은 자동으로 읽지 않는다. 화면은 그대로 두고 안내만 보인다.
      // 안내는 하나만 둔다: 저장할 때마다 새로 붙이지 않고 있던 것을 바꾼다(크기는 최신 값).
      const mb = (f.too_large / 1048576).toFixed(1);
      const b = banner(tr('largeRefresh', { mb }), tr('reload'), async () => {
        applyView(await invoke('activate_tab', { id: state.active, force: true }), { restore: false });
      });
      b.classList.add('large-refresh');
      const old = doc.querySelector(':scope > .banner.large-refresh');
      if (old) old.replaceWith(b); else doc.prepend(b);
      invoke('report_refresh_done');
      return;
    }
    const top = page.scrollTop;
    userScrolled = false;
    show(f);
    page.scrollTop = top;
    requestAnimationFrame(() => {
      page.scrollTop = top;
      invoke('report_refresh_done');
    });
    // 수식·다이어그램이 나중에 그려져 높이가 바뀔 수 있으니, 사용자가 움직이지 않았다면 한 번 더 맞춘다.
    setTimeout(() => { if (!userScrolled) page.scrollTop = top; }, 400);
  }

  listen('file-changed', (e) => {
    const { tab_id, file } = e.payload;
    setMissing(tab_id, false);
    if (tab_id === state.active && file) refresh(file); // 비활성 탭은 활성화할 때 다시 읽는다
    else if (kept.has(tab_id)) kept.get(tab_id).stale = true; // 숨겨 둔 화면은 다시 보일 때 새로 읽는다(D45)
  });
  listen('index-ready', () => {
    for (const k of kept.values()) k.recheck = true;
    recheckDocument();
  });
  listen('file-missing', (e) => {
    if (kept.has(e.payload.tab_id)) kept.get(e.payload.tab_id).stale = true;
    setMissing(e.payload.tab_id, true);
  });
  // 두 번째 실행(탐색기에서 다른 .md를 연 경우)이 이 창의 새 탭으로 들어온다.
  listen('view-changed', (e) => {
    rememberScroll();
    applyView(e.payload);
    requestAnimationFrame(() => invoke('report_refresh_done')); // 열기 시간 기록용
  });

  // 처음 상태: 설정을 먼저 적용해 첫 그리기부터 저장된 글꼴·사이드바 상태로 보이게 한다.
  const first = await invoke('get_state');
  mdI18n.set(first.lang);
  mdI18n.apply();
  if (first.default_font) defaultFont = first.default_font;
  settings = first.settings;
  fillAbout(first.about);
  mdSettings.applyCss(settings);
  paintZoom();
  sidebar.apply(settings.sidebar_open, settings.toc_open);
  syncMaximized();
  performance.mark('state-received');
  applyView(first);
  performance.mark('doc-inserted');
  requestAnimationFrame(() => {
    sidebar.start(); // 첫 화면이 보인 뒤에야 사이드바 목록을 읽는다
  });
  reportFirstPaint();

  // 첫 화면 지표(D47): 본문이 실제로 화면에 칠해진 시각을 보고한다. rAF는 본문을 넣은 직후(칠하기 전)에 불려
  // 실제보다 30~60ms 이르게 잡혔다. 본문(#doc) 안 요소의 LCP renderTime을 쓰고, 1초 안에 없으면 rAF 시각으로 대신한다.
  // `now`(보내는 시각)도 함께 보내 Rust가 프로세스 시작 기준 시각으로 바꾼다.
  function reportFirstPaint() {
    let done = false;
    let rafAt = 0;
    const send = (ms, how) => {
      if (done) return;
      done = true;
      obs.disconnect();
      invoke('report_first_paint', { ms, now: performance.now(), how }).catch(() => {});
    };
    const obs = new PerformanceObserver((list) => {
      const e = list.getEntries().find((x) => x.element && doc.contains(x.element));
      if (e) send(e.renderTime || e.startTime, 'lcp');
    });
    try { obs.observe({ type: 'largest-contentful-paint', buffered: true }); } catch { /* 지원하지 않으면 rAF 시각 */ }
    requestAnimationFrame(() => { rafAt = performance.now(); });
    setTimeout(() => send(rafAt || performance.now(), 'raf'), 1000);
  }
})();
