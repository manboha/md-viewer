// 글꼴·크기·폭·줄 간격 설정 팝업(Aa)과, 설정값을 본문 CSS 변수로 옮기는 함수.
(() => {
  // 글꼴 목록은 언어별 고정 목록(D55, 기본값이 맨 앞). 없는 글꼴은 CSS의 대체 글꼴(영어 Segoe UI, 한글 맑은 고딕)로 보인다.
  // 설치 여부 감지는 시작 때 비용이 들어 두지 않는다. 영어 화면에서는 "맑은 고딕"을 영문 이름으로 보인다(값은 그대로).
  const FONTS = {
    ko: ['Pretendard', '맑은 고딕', 'Segoe UI', 'Arial'],
    en: ['Segoe UI', 'Georgia', 'Arial', 'Malgun Gothic'],
  };
  const EN_NAMES = { '맑은 고딕': 'Malgun Gothic' };
  const DEFAULTS = { font_size: 16, width: 720, line_height: 1.7 }; // 글꼴 기본값은 Rust가 언어별로 정해 보낸다(defaultFont)

  // 값은 Rust가 범위와 글자를 걸러서 준다. 그래도 CSS에는 setProperty로만 넣는다(문자열을 이어 붙인 스타일 코드를 만들지 않음).
  function applyCss(s) {
    const st = document.documentElement.style;
    st.setProperty('--doc-font', `"${s.font}"`);
    st.setProperty('--doc-size', `${s.font_size}px`);
    st.setProperty('--doc-width', `${s.width}px`);
    st.setProperty('--doc-line', String(s.line_height));
  }

  function create({ pop, button, font, size, sizeDn, sizeUp, width, widthV, line, lineV, reset, get, onChange, defaultFont }) {
    function sync() {
      const s = get();
      const en = window.mdI18n.lang() === 'en';
      const list = [...FONTS[en ? 'en' : 'ko']];
      if (!list.includes(s.font)) list.push(s.font); // settings.json에 직접 적은 글꼴·다른 언어 목록의 글꼴도 보이게
      font.replaceChildren(...list.map((f) => {
        const o = document.createElement('option');
        o.value = f;
        o.textContent = (en && EN_NAMES[f]) || f;
        return o;
      }));
      font.value = s.font;
      size.textContent = `${s.font_size}px`;
      width.value = s.width;
      widthV.textContent = `${s.width}px`;
      line.value = s.line_height;
      lineV.textContent = s.line_height.toFixed(1);
    }

    function show() { sync(); pop.hidden = false; button.classList.add('on'); }
    function hide() { pop.hidden = true; button.classList.remove('on'); }

    button.addEventListener('click', () => (pop.hidden ? show() : hide()));
    font.addEventListener('change', () => { onChange({ font: font.value }); sync(); });
    sizeDn.addEventListener('click', () => { onChange({ font_size: get().font_size - 1 }); sync(); });
    sizeUp.addEventListener('click', () => { onChange({ font_size: get().font_size + 1 }); sync(); });
    width.addEventListener('input', () => { onChange({ width: Number(width.value) }); sync(); });
    line.addEventListener('input', () => { onChange({ line_height: Number(line.value) }); sync(); });
    reset.addEventListener('click', () => { onChange({ ...DEFAULTS, font: defaultFont() }); sync(); });
    document.addEventListener('pointerdown', (e) => {
      if (!pop.hidden && !pop.contains(e.target) && !button.contains(e.target)) hide();
    });

    return { hide, isOpen: () => !pop.hidden, sync: () => { if (!pop.hidden) sync(); } };
  }

  window.mdSettings = { applyCss, create };
})();
