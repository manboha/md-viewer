// 화면 문구 표(D55). 언어는 Rust가 윈도 표시 언어로 정해 get_state의 `lang`으로 보낸다("ko"/"en", 시험용 MDV_LANG).
// index.html은 문구 대신 키를 단다: data-t(글자), data-t-title(툴팁), data-t-aria(aria-label). 한국어 원문은 이 파일에만 둔다.
// 매개변수는 {이름}. 영어 표에 없는 키는 한국어로 대신하고 콘솔에 경고한다. Rust가 보내는 문구는 src-tauri/src/i18n.rs.
(() => {
  const ko = {
    // 탭 바·창 단추
    sideToggle: '사이드바 열고 닫기 (Ctrl+B)',
    sideTip: '사이드바 (Ctrl+B)',
    openFile: '파일 열기 (Ctrl+O)',
    lines: '행번호(원문 보기)',
    find: '찾기 (Ctrl+F)',
    fontTip: '글꼴과 본문 폭',
    notepad: '메모장에서 열기',
    notepadTip: '메모장에서 열기 (Ctrl+E)',
    tocTip: '목차 (Ctrl+Shift+B)',
    minimize: '최소화',
    maximize: '최대화/이전 크기',
    close: '닫기',
    closeTab: '탭 닫기 (Ctrl+W)',
    tabMissing: '파일 없음',
    // 사이드바·목차
    parentFolder: '상위 폴더',
    files: '파일',
    toc: '목차',
    loading: '불러오는 중…',
    folderHint: '파일을 열면 그 폴더가 여기에 보입니다',
    noMd: '.md 파일이 없습니다',
    folderFailed: '폴더를 불러오지 못했습니다',
    noHeadings: '제목이 없습니다',
    // 찾기
    findLabel: '찾기',
    findPrev: '이전 결과',
    findNext: '다음 결과',
    findClose: '찾기 닫기 (Esc)',
    // 상태 표시줄
    zoomTip: '글자 크기 비율(누르면 100%)',
    helpTip: '도움말 (F1)',
    oneLine: '{n}줄',
    nLines: '{n}줄',
    oneChar: '{n}자',
    nChars: '{n}자',
    // 글꼴 팝업(Aa)
    fpFont: '글꼴',
    fpSize: '크기',
    fpSmaller: '글자 작게',
    fpLarger: '글자 크게',
    fpWidth: '본문 폭',
    fpLine: '줄 간격',
    fpReset: '기본값으로',
    // 도움말(D54)
    hkOpen: '파일 열기',
    hkClose: '탭 닫기 (탭을 휠 단추로 눌러도 됨)',
    hkTab: '다음 탭 (Shift를 더하면 이전 탭)',
    hkNotepad: '메모장에서 열기',
    hkFind: '찾기 (Enter 다음 · Shift+Enter 이전)',
    hkSide: '사이드바',
    hkToc: '목차',
    hkZoom: '글자 크게 · 작게 · 100% (Ctrl+휠)',
    hkHelp: '도움말',
    hkEsc: '팝업·찾기 닫기',
    hkDbl: '두 번 누르기',
    hkDblWhat: '탭 바 빈 곳: 최대화 · 이전 크기',
    settingsFile: '설정 파일',
    // 본문 안내
    emptyHint: '파일을 열려면 .md를 이 앱으로 열거나 + 단추를 누르세요.',
    cannotRead: '파일을 읽을 수 없음',
    largeFile: '파일이 큽니다({mb} MB). 열면 느릴 수 있습니다.',
    openAnyway: '그래도 열기',
    largeRefresh: '파일이 3MB를 넘어({mb} MB) 자동 갱신하지 않음. 바뀐 내용을 보려면 다시 읽으세요.',
    reload: '다시 읽기',
    headingNotFound: '제목을 찾을 수 없음: {name}',
    // 이미지
    remoteBlocked: '원격 이미지 차단됨',
    imageBlocked: '이미지 차단됨',
    loadImage: '이미지 불러오기',
    embedNotFound: '이미지를 찾을 수 없음: {ref}',
    outsideImage: '폴더 밖이거나 없는 이미지: {ref}',
    cannotLoadImage: '이미지를 불러올 수 없음: {ref}',
    imageLoadFailed: '이미지를 불러오지 못함: {ref}',
    // 수식·다이어그램
    diagramError: '다이어그램 오류: {msg}',
    scriptLoadFailed: '{src} 불러오기 실패',
  };

  const en = {
    sideToggle: 'Show or hide sidebar (Ctrl+B)',
    sideTip: 'Sidebar (Ctrl+B)',
    openFile: 'Open file (Ctrl+O)',
    lines: 'Line numbers (source view)',
    find: 'Find (Ctrl+F)',
    fontTip: 'Font and text width',
    notepad: 'Open in Notepad',
    notepadTip: 'Open in Notepad (Ctrl+E)',
    tocTip: 'Outline (Ctrl+Shift+B)',
    minimize: 'Minimize',
    maximize: 'Maximize / Restore',
    close: 'Close',
    closeTab: 'Close tab (Ctrl+W)',
    tabMissing: 'Missing',
    parentFolder: 'Parent folder',
    files: 'Files',
    toc: 'Outline',
    loading: 'Loading…',
    folderHint: 'Open a file to see its folder here',
    noMd: 'No .md files',
    folderFailed: 'Could not load the folder',
    noHeadings: 'No headings',
    findLabel: 'Find',
    findPrev: 'Previous match',
    findNext: 'Next match',
    findClose: 'Close find (Esc)',
    zoomTip: 'Text zoom (click for 100%)',
    helpTip: 'Help (F1)',
    oneLine: '{n} line',
    nLines: '{n} lines',
    oneChar: '{n} char',
    nChars: '{n} chars',
    fpFont: 'Font',
    fpSize: 'Size',
    fpSmaller: 'Smaller text',
    fpLarger: 'Larger text',
    fpWidth: 'Text width',
    fpLine: 'Line spacing',
    fpReset: 'Reset to defaults',
    hkOpen: 'Open file',
    hkClose: 'Close tab (or middle-click the tab)',
    hkTab: 'Next tab (add Shift for previous)',
    hkNotepad: 'Open in Notepad',
    hkFind: 'Find (Enter next · Shift+Enter previous)',
    hkSide: 'Sidebar',
    hkToc: 'Outline',
    hkZoom: 'Larger · smaller · 100% text (Ctrl+wheel)',
    hkHelp: 'Help',
    hkEsc: 'Close popup or find bar',
    hkDbl: 'Double-click',
    hkDblWhat: 'Empty part of the tab bar: maximize · restore',
    settingsFile: 'Settings file',
    emptyHint: 'To view a file, open a .md file with this app or press the + button.',
    cannotRead: 'Cannot read the file',
    largeFile: 'This file is large ({mb} MB). Opening it may be slow.',
    openAnyway: 'Open anyway',
    largeRefresh: 'The file is over 3 MB ({mb} MB), so it is not refreshed automatically. Reload to see the changes.',
    reload: 'Reload',
    headingNotFound: 'Heading not found: {name}',
    remoteBlocked: 'Remote image blocked',
    imageBlocked: 'Image blocked',
    loadImage: 'Load image',
    embedNotFound: 'Image not found: {ref}',
    outsideImage: 'Image outside the folder or missing: {ref}',
    cannotLoadImage: 'Cannot load image: {ref}',
    imageLoadFailed: 'Failed to load image: {ref}',
    diagramError: 'Diagram error: {msg}',
    scriptLoadFailed: 'Failed to load {src}',
  };

  let cur = 'ko';

  function t(key, vars) {
    let s = cur === 'en' && key in en ? en[key] : ko[key];
    if (s == null) return key;
    if (vars) s = s.replace(/\{(\w+)\}/g, (m, k) => (k in vars ? String(vars[k]) : m));
    return s;
  }

  function set(lang) {
    cur = lang === 'en' ? 'en' : 'ko';
    document.documentElement.lang = cur;
    if (cur === 'en') {
      const missing = Object.keys(ko).filter((k) => !(k in en));
      if (missing.length) console.warn('i18n: en에 없는 키', missing);
    }
  }

  // root 안의 data-t·data-t-title·data-t-aria를 지금 언어로 채운다.
  function apply(root = document) {
    for (const el of root.querySelectorAll('[data-t]')) el.textContent = t(el.dataset.t);
    for (const el of root.querySelectorAll('[data-t-title]')) el.title = t(el.dataset.tTitle);
    for (const el of root.querySelectorAll('[data-t-aria]')) el.setAttribute('aria-label', t(el.dataset.tAria));
  }

  window.mdI18n = {
    t, set, apply,
    lang: () => cur,
    locale: () => (cur === 'en' ? 'en-US' : 'ko-KR'),
    tables: { ko, en },
  };
})();
