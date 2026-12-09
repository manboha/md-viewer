// 왼쪽 사이드바(폴더 탐색기식: 현재 폴더의 하위 폴더와 .md 파일, D35)와 오른쪽 "목차"(제목 목록, 지금 읽는 제목 강조) 패널.
// 파일 목록은 Rust가 주는 행(이름·번호)만 쓰고, 경로는 화면에 오지 않는다.
(() => {
  const tr = (k) => window.mdI18n.t(k);
  const CHEVRON_CLOSED = '<svg width="10" height="10" viewBox="0 0 10 10" fill="currentColor" aria-hidden="true"><path d="M3 1v8l5-4z"/></svg>';

  // 제목 목록(수준만 필요)에서 들여쓰기 단계를 구한다: 가장 얕은 수준이 0.
  function tocDepths(levels) {
    const min = Math.min(...levels);
    return levels.map((l) => l - min);
  }

  // 스크롤 위치(top)보다 위에 있거나 걸친 마지막 제목의 번호. 아직 아무 제목도 지나지 않았으면 0.
  function currentHeading(tops, line) {
    let cur = 0;
    for (let i = 0; i < tops.length; i++) {
      if (tops[i] <= line) cur = i;
      else break;
    }
    return cur;
  }

  // 좁은 창(D46): 본문 영역이 이보다 좁아지면 목차 → 사이드바 순서로 자동으로 접는다.
  const MIN_CONTENT = 560;

  // 자동 접힘 계산. bodyW: 두 패널과 본문을 담은 폭, sw·tw: 패널 폭, open·tocOpen: 저장된 열림 설정,
  // force*: 자동으로 접혔어도 사용자가 단추로 펼친 패널(D51). 반환: 자동으로 접을 패널.
  function autoCollapse({ bodyW, sw, tw, open, tocOpen, forceSide, forceToc }) {
    let avail = bodyW - (open ? sw : 0) - (tocOpen ? tw : 0);
    let toc = false;
    let side = false;
    if (tocOpen && !forceToc && avail < MIN_CONTENT) { toc = true; avail += tw; }
    if (open && !forceSide && avail < MIN_CONTENT) { side = true; avail += sw; }
    return { side, toc };
  }

  function create({ el, filesEl, headEl, upBtn, tocPanel, tocEl, doc, page, button, tocButton, invoke, onOpenFile, onChange }) {
    let open = false; // 저장된 열림 설정(D25). 자동 접힘은 이 값을 바꾸지 않는다
    let tocOpen = false;
    let auto = { side: false, toc: false }; // 창이 좁아 자동으로 접힌 패널(D46)
    let forceSide = false; // 자동으로 접혔어도 단추로 펼친 패널(D51). 창 폭이 바뀌면 풀린다
    let forceToc = false;
    const body = el.parentElement;
    let bodyW = -1;
    const px = (e) => parseFloat(getComputedStyle(e).width) || 260; // 숨긴 패널도 지정 폭을 돌려준다
    const sideVisible = () => open && !auto.side;
    const tocVisible = () => tocOpen && !auto.toc;
    let list = null; // { name, full, can_up, rows, current, error }
    let loadGen = 0;
    let ready = false; // 첫 화면이 보인 뒤에 목록을 읽는다(시작 속도를 지키려고)
    let headings = [];
    let tocRows = [];
    let curHeading = -1;
    let raf = 0;

    function layout() {
      auto = autoCollapse({ bodyW: body.clientWidth, sw: px(el), tw: px(tocPanel), open, tocOpen, forceSide, forceToc });
    }

    function paintShell() {
      el.hidden = !sideVisible();
      button.classList.toggle('on', sideVisible());
      tocPanel.hidden = !tocVisible();
      tocButton.classList.toggle('on', tocVisible());
    }

    function empty(target, text) {
      const d = document.createElement('div');
      d.className = 'side-empty';
      d.textContent = text;
      target.replaceChildren(d);
    }

    // ----- 파일(폴더 탐색기식: 현재 폴더의 하위 폴더와 .md 파일. 경로는 화면에 오지 않고 번호만 오간다) -----
    function paintHead() {
      headEl.textContent = list ? list.name : '';
      headEl.title = list ? list.full : '';
      upBtn.disabled = !list || !list.can_up;
    }

    function paintFiles() {
      paintHead();
      if (!list) { empty(filesEl, tr('loading')); return; }
      if (list.error) { empty(filesEl, list.error); return; }
      if (!list.name) { empty(filesEl, tr('folderHint')); return; }
      if (!list.rows.length) { empty(filesEl, tr('noMd')); return; }
      const frag = document.createDocumentFragment();
      for (const r of list.rows) {
        const row = document.createElement('button');
        row.type = 'button';
        const name = document.createElement('span');
        name.textContent = r.name;
        if (r.dir) {
          row.className = 'row dir';
          row.innerHTML = CHEVRON_CLOSED;
          row.append(name);
          row.title = r.name;
          row.addEventListener('click', () => load('browse_enter', { id: r.id }));
        } else {
          row.className = 'row file' + (r.id === list.current ? ' current' : '');
          row.title = r.name;
          row.append(name);
          row.addEventListener('click', () => onOpenFile(r.id));
        }
        frag.append(row);
      }
      filesEl.replaceChildren(frag);
      const cur = filesEl.querySelector('.row.current');
      if (cur) cur.scrollIntoView({ block: 'nearest' });
    }

    async function load(command, args) {
      const g = ++loadGen;
      let res = null;
      try { res = await invoke(command, args); } catch { res = null; }
      if (g !== loadGen) return; // 그 사이 다른 요청이 시작됨
      list = res || { name: '', full: '', can_up: false, rows: [], current: null, error: tr('folderFailed') };
      paintFiles();
    }

    function refreshFiles() { return load('browse_list'); }
    upBtn.addEventListener('click', () => load('browse_up'));

    // ----- 목차 -----
    function rebuildToc() {
      headings = [...doc.querySelectorAll('h1,h2,h3,h4,h5,h6')].filter((h) => h.textContent.trim());
      curHeading = -1;
      if (!headings.length) { tocRows = []; empty(tocEl, tr('noHeadings')); return; }
      const depths = tocDepths(headings.map((h) => Number(h.tagName[1])));
      const frag = document.createDocumentFragment();
      tocRows = headings.map((h, i) => {
        const row = document.createElement('button');
        row.type = 'button';
        row.className = 'row heading';
        row.style.setProperty('--d', depths[i]);
        row.title = h.textContent.trim();
        const t = document.createElement('span');
        t.textContent = h.textContent.trim();
        row.append(t);
        row.addEventListener('click', () => { h.scrollIntoView(); markCurrent(i); });
        frag.append(row);
        return row;
      });
      tocEl.replaceChildren(frag);
      updateCurrent();
    }

    function markCurrent(i) {
      if (i === curHeading) return;
      if (tocRows[curHeading]) tocRows[curHeading].classList.remove('current');
      curHeading = i;
      if (tocRows[i]) {
        tocRows[i].classList.add('current');
        if (tocVisible()) tocRows[i].scrollIntoView({ block: 'nearest' });
      }
    }

    function updateCurrent() {
      raf = 0;
      if (!headings.length) return;
      const top = page.getBoundingClientRect().top;
      markCurrent(currentHeading(headings.map((h) => h.getBoundingClientRect().top - top), 24));
    }

    page.addEventListener('scroll', () => {
      if (!tocVisible() || raf) return;
      raf = requestAnimationFrame(updateCurrent);
    }, { passive: true });

    // ----- 상태 -----
    // 보이는 상태가 바뀐 패널만 처리한다(목록 읽기·현재 제목 표시).
    function repaint() {
      const wasSide = !el.hidden;
      layout();
      paintShell();
      if (sideVisible() && !wasSide && ready) refreshFiles();
      if (tocVisible()) updateCurrent();
    }

    function setState(o, t, { quiet = false } = {}) {
      const changed = o !== open || t !== tocOpen;
      open = o;
      tocOpen = t;
      repaint();
      if (!quiet && changed) onChange(open, tocOpen);
    }

    // 단추·단축키: 보이는 패널은 닫고(설정도 닫음), 안 보이는 패널은 펼친다. 창이 좁아 자동으로 접힐 자리여도
    // 누른 패널은 펼친다(D51, 창 폭이 바뀌면 다시 자동 기준). 펼칠 때 저장 설정이 이미 열림이면 설정은 그대로다.
    function toggleSide() {
      if (sideVisible()) { forceSide = false; setState(false, tocOpen); } else { forceSide = true; setState(true, tocOpen); }
    }
    function toggleTocPanel() {
      if (tocVisible()) { forceToc = false; setState(open, false); } else { forceToc = true; setState(open, true); }
    }

    button.addEventListener('click', toggleSide);
    tocButton.addEventListener('click', toggleTocPanel);

    // 창 폭이 바뀌면 단추로 펼친 것을 풀고 자동 기준으로 다시 정한다.
    new ResizeObserver(() => {
      const w = body.clientWidth;
      if (w === bodyW) return;
      if (bodyW >= 0) { forceSide = false; forceToc = false; }
      bodyW = w;
      repaint();
    }).observe(body);

    return {
      apply: (o, t) => setState(o, t, { quiet: true }),
      toggle: toggleSide,
      toggleToc: toggleTocPanel,
      isOpen: () => open,
      // 문서가 새로 그려졌을 때(탭 전환·파일 갱신): 목차를 다시 만든다. 파일 목록은 탭이 바뀔 때만 다시 받는다.
      rebuildToc,
      tabChanged() { if (sideVisible() && ready) refreshFiles(); },
      // 첫 화면이 보인 뒤 한 번 부른다: 그때부터 목록을 읽는다.
      start() { ready = true; if (sideVisible()) refreshFiles(); },
    };
  }
  window.mdSidebar = { create, tocDepths, currentHeading, autoCollapse, MIN_CONTENT };
})();
