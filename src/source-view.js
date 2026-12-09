// 원문 보기: 렌더 대신 원문을 줄 번호 칸과 함께 보여 준다(Notepad++식 행번호).
// 원문은 textContent로만 넣는다(HTML로 해석하지 않음). 번호 칸·원문 모두 요소는 하나씩이라 줄 수에 비용이 거의 늘지 않는다.
(() => {
  // 줄 나누기는 메모장·Notepad++와 같게: CRLF·LF·CR, 마지막 개행 뒤의 빈 줄도 한 줄로 센다.
  function lineCount(text) {
    return text.split(/\r\n|\n|\r/).length;
  }

  function build(text) {
    const n = lineCount(text);
    const gutter = document.createElement('pre');
    gutter.className = 'gutter';
    gutter.setAttribute('aria-hidden', 'true');
    const nums = new Array(n);
    for (let i = 0; i < n; i++) nums[i] = i + 1;
    gutter.textContent = nums.join('\n');
    const code = document.createElement('pre');
    code.className = 'code';
    code.textContent = text.replace(/\r\n|\r/g, '\n'); // 줄바꿈 표시를 하나로 맞춰 번호 칸과 줄 수가 어긋나지 않게
    const wrap = document.createElement('div');
    wrap.className = 'src';
    wrap.append(gutter, code);
    return wrap;
  }

  window.mdSource = { build, lineCount };
})();
