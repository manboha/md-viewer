// 수식·코드 강조·Mermaid를 "화면 근처에 온 것만" 그린다.
// 라이브러리(vendor/)는 그 종류가 문서에 있고 처음 필요할 때만 불러온다.
(() => {
  const scripts = new Map();
  function load(src) {
    if (!scripts.has(src)) {
      scripts.set(src, new Promise((resolve, reject) => {
        const s = document.createElement('script');
        s.src = src;
        s.onload = resolve;
        s.onerror = () => reject(new Error(window.mdI18n.t('scriptLoadFailed', { src })));
        document.head.append(s);
      }));
    }
    return scripts.get(src);
  }

  const oneLine = (e) => String((e && e.message) || e).split('\n')[0].slice(0, 200);

  async function drawMath(el) {
    const src = el.textContent;
    try {
      await load('vendor/katex/katex.min.js');
      window.katex.render(src, el, {
        displayMode: el.dataset.mathStyle === 'display',
        throwOnError: true,
        trust: false,
        output: 'html',
      });
    } catch (e) {
      el.textContent = src; // 부분 결과가 남지 않게 원문으로 되돌림
      el.classList.add('math-error');
      el.title = oneLine(e);
    }
  }

  async function drawCode(code) {
    try {
      await load('vendor/hljs/highlight.min.js');
      const lang = (/language-([\w-]+)/.exec(code.className) || [])[1];
      // 공용 묶음에 없는 언어 중 이 PC에서 자주 쓰는 것만 따로 넣어 두었다.
      if (lang === 'powershell') await load('vendor/hljs/languages/powershell.min.js');
      if (lang && window.hljs.getLanguage(lang)) window.hljs.highlightElement(code);
    } catch (e) { /* 강조 실패는 원문 그대로 둔다 */ }
  }

  let mermaidReady = null;
  let mermaidSeq = 0;
  function initMermaid() {
    if (!mermaidReady) {
      mermaidReady = load('vendor/mermaid/mermaid.min.js').then(() => {
        const dark = matchMedia('(prefers-color-scheme: dark)').matches;
        window.mermaid.initialize({ startOnLoad: false, securityLevel: 'strict', theme: dark ? 'dark' : 'default' });
      });
    }
    return mermaidReady;
  }

  async function drawMermaid(code) {
    const pre = code.closest('pre') || code;
    const src = code.textContent;
    const id = 'mmd-' + (++mermaidSeq);
    // Mermaid가 계산용으로 body에 만드는 임시 요소(성공·실패 모두 남을 수 있음)를 지운다.
    const cleanup = () => {
      document.getElementById(id)?.remove();
      document.getElementById('d' + id)?.remove();
    };
    try {
      await initMermaid();
      const { svg } = await window.mermaid.render(id, src);
      cleanup(); // 결과 SVG를 넣기 전에 지워야 같은 id의 새 SVG를 지우지 않는다
      const out = document.createElement('div');
      out.className = 'mermaid-out';
      out.innerHTML = svg; // securityLevel strict: Mermaid가 정화한 SVG
      pre.replaceWith(out);
    } catch (e) {
      cleanup();
      const err = document.createElement('div');
      err.className = 'diagram-error';
      err.textContent = window.mdI18n.t('diagramError', { msg: oneLine(e) });
      pre.after(err); // 원문 코드 블록은 그대로 둔다
    }
  }

  window.mdRender = function (root) {
    const scroller = root.closest('.page') || null;
    const kind = (el) => {
      if (el.matches('span[data-math-style]')) return drawMath;
      if (el.classList.contains('language-mermaid')) return drawMermaid;
      return drawCode;
    };
    const io = new IntersectionObserver((entries) => {
      for (const en of entries) {
        if (!en.isIntersecting) continue;
        io.unobserve(en.target);
        const t = en.target;
        // 다 그린 뒤(실패 포함)에야 찾기 대상이 된다(D21). Mermaid는 성공하면 원래 요소가 바뀌어 없어진다.
        kind(t)(t).finally(() => t.removeAttribute('data-pending'));
      }
    }, { root: scroller, rootMargin: '600px 0px' });
    const targets = root.querySelectorAll('span[data-math-style], pre > code[class*="language-"]');
    for (const t of targets) {
      t.setAttribute('data-pending', ''); // 아직 안 그림: 찾기(find.js)가 건너뛴다. 정화 단계가 문서의 data-pending은 지우므로 화면만 붙인다
      io.observe(t);
    }
    return io;
  };
})();
