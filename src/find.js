// 문서 안 찾기. 이미 그려진 DOM의 글자만 찾는다(D21). 아직 그려지지 않은 수식·Mermaid·코드 원문은
// render-visible.js가 [data-pending]으로 표시해 두므로 건너뛴다(그 블록이 그려지면 내용이 바뀌어 표시가 떨어져 나감).
(() => {
  const LIMIT = 2000;

  // 대소문자를 무시하고 겹치지 않는 일치 위치(시작 인덱스) 목록을 돌려준다.
  function findMatches(text, query) {
    if (!query) return [];
    let hay = text.toLowerCase();
    let needle = query.toLowerCase();
    if (hay.length !== text.length) { hay = text; needle = query; } // 소문자로 바꾸면 길이가 달라지는 글자가 있으면 그대로 비교
    const out = [];
    for (let i = hay.indexOf(needle); i !== -1; i = hay.indexOf(needle, i + needle.length)) out.push(i);
    return out;
  }

  function create({ doc, page, box, input, count, prev, next, close, button }) {
    let marks = [];
    let cur = -1;
    let timer = 0;

    function clear() {
      for (const m of doc.querySelectorAll('mark.find')) m.replaceWith(document.createTextNode(m.textContent));
      doc.normalize();
      marks = [];
      cur = -1;
    }

    function textNodes() {
      const out = [];
      const w = document.createTreeWalker(doc, NodeFilter.SHOW_TEXT, {
        acceptNode(n) {
          if (!n.nodeValue || !n.nodeValue.trim()) return NodeFilter.FILTER_REJECT;
          const p = n.parentElement;
          if (!p || p.closest('script,style,.katex-mathml,.banner,.gutter,[data-pending]')) return NodeFilter.FILTER_REJECT;
          return NodeFilter.FILTER_ACCEPT;
        },
      });
      for (let n = w.nextNode(); n; n = w.nextNode()) out.push(n);
      return out;
    }

    function label() {
      if (!input.value) count.textContent = '';
      else if (!marks.length) count.textContent = '0/0';
      else count.textContent = `${cur + 1}/${marks.length}${marks.length >= LIMIT ? '+' : ''}`;
    }

    function go(i, scroll = true) {
      if (!marks.length) { cur = -1; label(); return; }
      if (cur >= 0 && marks[cur]) marks[cur].classList.remove('current');
      cur = (i + marks.length) % marks.length;
      marks[cur].classList.add('current');
      if (scroll) marks[cur].scrollIntoView({ block: 'center', inline: 'nearest' });
      label();
    }

    function run(scroll = true) {
      clear();
      const q = input.value;
      if (q) {
        let total = 0;
        for (const n of textNodes()) {
          if (total >= LIMIT) break;
          const at = findMatches(n.nodeValue, q).slice(0, LIMIT - total);
          total += at.length;
          for (let k = at.length - 1; k >= 0; k--) { // 뒤에서부터 감싸야 앞쪽 위치가 변하지 않는다
            const r = document.createRange();
            r.setStart(n, at[k]);
            r.setEnd(n, at[k] + q.length);
            const m = document.createElement('mark');
            m.className = 'find';
            r.surroundContents(m);
          }
        }
        marks = [...doc.querySelectorAll('mark.find')];
      }
      go(0, scroll && marks.length > 0);
      label();
    }

    function open() {
      box.hidden = false;
      button.classList.add('on');
      input.focus();
      input.select();
      if (input.value) run(false);
    }

    function hide() {
      if (box.hidden) return;
      box.hidden = true;
      button.classList.remove('on');
      clear();
      count.textContent = '';
    }

    input.addEventListener('input', () => {
      clearTimeout(timer);
      timer = setTimeout(() => { timer = 0; run(); }, 120);
    });
    input.addEventListener('keydown', (e) => {
      if (e.key === 'Enter') {
        e.preventDefault();
        if (timer) { clearTimeout(timer); timer = 0; run(); return; }
        go(cur + (e.shiftKey ? -1 : 1));
      }
    });
    prev.addEventListener('click', () => go(cur - 1));
    next.addEventListener('click', () => go(cur + 1));
    close.addEventListener('click', hide);

    return {
      open,
      close: hide,
      isOpen: () => !box.hidden,
      toggle: () => (box.hidden ? open() : hide()),
      // 문서를 다시 그린 뒤(탭 전환·파일 갱신) 같은 검색어로 다시 표시한다.
      reapply() { if (!box.hidden && input.value) run(false); else marks = []; },
    };
  }

  window.mdFind = { create, findMatches };
})();
