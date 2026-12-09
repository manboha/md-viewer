use ammonia::Builder;
use comrak::nodes::{Ast, AstNode, NodeHtmlBlock, NodeValue};
use comrak::{format_html, parse_document, Arena, Options};
use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::HashSet;

/// 문서 안 모든 id(제목·각주·원본 HTML)의 접두어. 앱 화면 요소의 id(`status`, `page`, `doc` …)와
/// 겹치지 않게 한다. GitHub와 같은 값. 화면(app.js의 `ID_PREFIX`)이 `#…` 링크를 찾을 때 같은 값을 붙인다.
pub const ID_PREFIX: &str = "user-content-";

pub const IMAGE_EXTS: [&str; 8] = ["png", "jpg", "jpeg", "gif", "webp", "svg", "bmp", "avif"];

pub fn is_image_name(name: &str) -> bool {
    name.rsplit_once('.')
        .is_some_and(|(_, e)| IMAGE_EXTS.contains(&e.to_ascii_lowercase().as_str()))
}

fn options() -> Options<'static> {
    let mut o = Options::default();
    o.extension.table = true;
    o.extension.tasklist = true;
    o.extension.strikethrough = true;
    o.extension.footnotes = true;
    o.extension.autolink = true;
    o.extension.math_dollars = true;
    // GitHub 알림(`> [!NOTE]`)도 옵시디언 콜아웃과 같은 경로(아래 callouts)로 처리한다.
    o.extension.alerts = false;
    o.extension.wikilinks_title_after_pipe = true;
    o.extension.front_matter_delimiter = Some("---".to_string());
    o.extension.header_ids = Some(String::new());
    // 원본 HTML을 통과시키고, 안전은 아래 ammonia 정화가 맡는다.
    o.render.unsafe_ = true;
    o
}

// ---------- 작은 도구 ----------

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn pct_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~#/".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

fn node<'a>(arena: &'a Arena<AstNode<'a>>, v: NodeValue) -> &'a AstNode<'a> {
    arena.alloc(AstNode::new(RefCell::new(Ast::new(v, (0, 0).into()))))
}

fn html_block<'a>(arena: &'a Arena<AstNode<'a>>, s: String) -> &'a AstNode<'a> {
    node(arena, NodeValue::HtmlBlock(NodeHtmlBlock { block_type: 6, literal: s }))
}

/// 노드 아래의 글자만 이어 붙인다(이미지 대체 글, 콜아웃 제목용).
fn plain_text<'a>(n: &'a AstNode<'a>) -> String {
    let mut s = String::new();
    for d in n.descendants() {
        match &d.data.borrow().value {
            NodeValue::Text(t) => s.push_str(t),
            NodeValue::Code(c) => s.push_str(&c.literal),
            _ => {}
        }
    }
    s
}

fn is_text<'a>(n: &'a AstNode<'a>) -> bool {
    matches!(n.data.borrow().value, NodeValue::Text(_))
}

// ---------- 임베드·이미지 HTML 만들기(순수 함수) ----------

/// 숫자만 너비로 인정한다.
fn width_attr(w: Option<&str>) -> String {
    match w.map(str::trim).filter(|w| !w.is_empty() && w.chars().all(|c| c.is_ascii_digit()) && w.len() <= 5) {
        Some(w) => format!(" width=\"{w}\""),
        None => String::new(),
    }
}

/// `![[대상|옵션]]`의 안쪽 글을 HTML로. 이미지면 img(src 없음), 아니면 위키링크와 같은 링크.
fn embed_html(inner: &str) -> String {
    let (target, opt) = match inner.split_once('|') {
        Some((t, o)) => (t.trim(), Some(o)),
        None => (inner.trim(), None),
    };
    if is_image_name(target) {
        format!("<img data-embed=\"{}\" alt=\"{}\"{}>", esc(target), esc(target), width_attr(opt))
    } else {
        let label = opt.map(str::trim).filter(|o| !o.is_empty() && !o.chars().all(|c| c.is_ascii_digit())).unwrap_or(target);
        format!("<a data-wikilink=\"true\" href=\"{}\">{}</a>", pct_encode(target), esc(label))
    }
}

enum Piece {
    Text(String),
    Html(String),
}

/// 글에서 `![[...]]`를 찾아 조각으로 나눈다. 없으면 빈 목록.
fn split_embeds(text: &str) -> Vec<Piece> {
    let mut out = Vec::new();
    let mut rest = text;
    let mut found = false;
    while let Some(start) = rest.find("![[") {
        let after = &rest[start + 3..];
        let Some(end) = after.find("]]") else { break };
        let inner = &after[..end];
        if inner.trim().is_empty() || inner.contains('\n') || inner.contains("[[") {
            out.push(Piece::Text(rest[..start + 3].to_string()));
            rest = after;
            continue;
        }
        found = true;
        if start > 0 {
            out.push(Piece::Text(rest[..start].to_string()));
        }
        out.push(Piece::Html(embed_html(inner)));
        rest = &after[end + 2..];
    }
    if !found {
        return Vec::new();
    }
    if !rest.is_empty() {
        out.push(Piece::Text(rest.to_string()));
    }
    out
}

/// 마크다운 이미지 하나의 HTML. src는 만들지 않는다(접속·파일 접근은 화면이 Rust에 물어서).
fn image_html(url: &str, alt: &str, title: &str) -> String {
    let (alt, width) = match alt.rsplit_once('|') {
        Some((a, w)) if !w.trim().is_empty() && w.trim().chars().all(|c| c.is_ascii_digit()) => (a, Some(w)),
        _ => (alt, None),
    };
    let which = if url.starts_with("http://") || url.starts_with("https://") { "data-remote" } else { "data-local" };
    let title = if title.is_empty() { String::new() } else { format!(" title=\"{}\"", esc(title)) };
    format!("<img {which}=\"{}\" alt=\"{}\"{}{}>", esc(url), esc(alt), width_attr(width), title)
}

// ---------- AST 변환 ----------

fn merge_text<'a>(root: &'a AstNode<'a>) {
    let parents: Vec<_> = root.descendants().collect();
    for p in parents {
        let mut cur = p.first_child();
        while let Some(c) = cur {
            if !is_text(c) {
                cur = c.next_sibling();
                continue;
            }
            let mut nx = c.next_sibling();
            while let Some(s) = nx {
                let t = match &s.data.borrow().value {
                    NodeValue::Text(t) => Some(t.clone()),
                    _ => None,
                };
                let Some(t) = t else { break };
                if let NodeValue::Text(a) = &mut c.data.borrow_mut().value {
                    a.push_str(&t);
                }
                nx = s.next_sibling();
                s.detach();
            }
            cur = nx;
        }
    }
}

fn embeds<'a>(root: &'a AstNode<'a>, arena: &'a Arena<AstNode<'a>>) {
    let texts: Vec<_> = root
        .descendants()
        .filter(|n| matches!(&n.data.borrow().value, NodeValue::Text(t) if t.contains("![[")))
        .collect();
    for t in texts {
        let text = match &t.data.borrow().value {
            NodeValue::Text(s) => s.clone(),
            _ => continue,
        };
        let pieces = split_embeds(&text);
        if pieces.is_empty() {
            continue;
        }
        for p in pieces {
            let v = match p {
                Piece::Text(s) => NodeValue::Text(s),
                Piece::Html(s) => NodeValue::HtmlInline(s),
            };
            t.insert_before(node(arena, v));
        }
        t.detach();
    }
}

fn images<'a>(root: &'a AstNode<'a>, arena: &'a Arena<AstNode<'a>>) {
    let imgs: Vec<_> = root
        .descendants()
        .filter(|n| matches!(n.data.borrow().value, NodeValue::Image(_)))
        .collect();
    for i in imgs {
        let (url, title) = match &i.data.borrow().value {
            NodeValue::Image(l) => (l.url.clone(), l.title.clone()),
            _ => continue,
        };
        let html = image_html(&url, &plain_text(i), &title);
        i.insert_before(node(arena, NodeValue::HtmlInline(html)));
        i.detach();
    }
}

/// comrak은 위키링크 href를 쓸 때 `%`를 그대로 둔다(이미 인코딩된 주소로 봄). 이름의 `%`를 `%25`로 바꿔 두어야
/// 화면이 href를 되돌릴 때 원래 이름이 나온다(`[[50% 할인]]` → `50%25%20…`).
fn wikilink_urls<'a>(root: &'a AstNode<'a>) {
    for n in root.descendants() {
        if let NodeValue::WikiLink(w) = &mut n.data.borrow_mut().value {
            if w.url.contains('%') {
                w.url = w.url.replace('%', "%25");
            }
        }
    }
}

/// 첫 줄 `[!종류]`, `[!종류]-`, `[!종류]+ 제목`을 해석한다. (종류, 접기, 제목)
fn parse_callout_line(line: &str) -> Option<(String, Option<bool>, String)> {
    let rest = line.strip_prefix("[!")?;
    let end = rest.find(']')?;
    let kind = rest[..end].trim().to_lowercase();
    if kind.is_empty() || !kind.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return None;
    }
    let mut after = &rest[end + 1..];
    let fold = match after.chars().next() {
        Some('-') => Some(false),
        Some('+') => Some(true),
        _ => None,
    };
    if fold.is_some() {
        after = &after[1..];
    }
    let title = after.trim();
    let title = if title.is_empty() { capitalize(&kind) } else { title.to_string() };
    Some((kind, fold, title))
}

fn callouts<'a>(root: &'a AstNode<'a>, arena: &'a Arena<AstNode<'a>>) {
    let quotes: Vec<_> = root
        .descendants()
        .filter(|n| matches!(n.data.borrow().value, NodeValue::BlockQuote))
        .collect();
    for bq in quotes {
        let Some(p) = bq.first_child() else { continue };
        if !matches!(p.data.borrow().value, NodeValue::Paragraph) {
            continue;
        }
        let mut line_nodes = Vec::new();
        let mut line = String::new();
        let mut brk = None;
        for c in p.children() {
            if matches!(c.data.borrow().value, NodeValue::SoftBreak | NodeValue::LineBreak) {
                brk = Some(c);
                break;
            }
            line.push_str(&plain_text(c));
            line_nodes.push(c);
        }
        let Some((kind, fold, title)) = parse_callout_line(line.trim()) else { continue };
        for n in line_nodes {
            n.detach();
        }
        if let Some(b) = brk {
            b.detach();
        }
        if p.first_child().is_none() {
            p.detach();
        }
        let (open, close) = match fold {
            Some(opened) => (
                format!(
                    "<details class=\"callout callout-{kind}\"{}><summary class=\"callout-title\">{}</summary><div class=\"callout-body\">\n",
                    if opened { " open" } else { "" },
                    esc(&title)
                ),
                "</div></details>\n".to_string(),
            ),
            None => (
                format!(
                    "<div class=\"callout callout-{kind}\"><div class=\"callout-title\">{}</div><div class=\"callout-body\">\n",
                    esc(&title)
                ),
                "</div></div>\n".to_string(),
            ),
        };
        bq.insert_before(html_block(arena, open));
        let kids: Vec<_> = bq.children().collect();
        let mut anchor = bq;
        for k in kids {
            k.detach();
            anchor.insert_after(k);
            anchor = k;
        }
        anchor.insert_after(html_block(arena, close));
        bq.detach();
    }
}

fn sanitizer() -> Builder<'static> {
    let mut b = Builder::default();
    b.add_tags(["details", "summary", "kbd", "mark", "span", "div", "sup", "sub", "input", "section"]);
    // img의 src는 만들지도 허용하지도 않는다. 화면이 data-* 이름을 Rust에 물어 볼트 안 파일만 연결한다.
    b.add_tag_attributes("img", ["alt", "title", "width", "height", "data-embed", "data-local", "data-remote"]);
    b.add_tag_attributes("input", ["type", "checked", "disabled"]);
    b.add_tag_attributes("details", ["open", "class"]);
    b.add_tag_attributes("summary", ["class"]);
    b.add_tag_attributes("td", ["align"]);
    b.add_tag_attributes("th", ["align"]);
    b.add_tag_attributes("span", ["class", "data-math-style"]);
    b.add_tag_attributes("div", ["class"]);
    b.add_tag_attributes("code", ["class"]);
    b.add_tag_attributes("pre", ["class"]);
    b.add_tag_attributes("section", ["class", "data-footnotes"]);
    b.add_tag_attributes("sup", ["class", "id"]);
    b.add_tag_attributes("li", ["id"]);
    b.add_tag_attributes("a", ["data-wikilink", "data-footnote-ref", "data-footnote-backref", "class", "id", "aria-label"]);
    for h in ["h1", "h2", "h3", "h4", "h5", "h6"] {
        b.add_tag_attributes(h, ["id"]);
    }
    b.url_schemes(["http", "https", "mailto"].into_iter().collect::<HashSet<_>>());
    // 문서 id가 앱 화면 요소의 id를 가리지 않게 모두 접두어를 붙인다(이미 접두어로 시작하면 그대로).
    b.id_prefix(Some(ID_PREFIX));
    b.set_tag_attribute_value("input", "disabled", "");
    b.attribute_filter(|tag, attr, value| -> Option<Cow<str>> {
        match (tag, attr) {
            ("img", "src") => None,
            ("input", "type") => (value == "checkbox").then(|| Cow::Borrowed(value)),
            ("span" | "pre" | "code" | "a" | "section" | "sup" | "div" | "details" | "summary", "class") => {
                let ok = value
                    .split_whitespace()
                    .all(|c| c.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_'));
                ok.then(|| Cow::Borrowed(value))
            }
            _ => Some(Cow::Borrowed(value)),
        }
    });
    b
}

/// 마크다운을 안전한 HTML 조각으로 바꾼다.
pub fn render(text: &str) -> String {
    let arena = Arena::new();
    let opts = options();
    let root = parse_document(&arena, text, &opts);
    merge_text(root);
    callouts(root, &arena);
    embeds(root, &arena);
    images(root, &arena);
    wikilink_urls(root);
    let mut buf: Vec<u8> = Vec::new();
    // 메모리에 쓰기는 실패하지 않는다.
    let _ = format_html(root, &opts, &mut buf);
    sanitizer().clean(&String::from_utf8_lossy(&buf)).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gfm_basics() {
        let h = render("| a | b |\n|---|---|\n| 1 | 2 |\n\n- [x] 완료\n- [ ] 할 일\n\n~~지움~~ 각주[^1]\n\n[^1]: 내용\n\nhttps://example.com");
        assert!(h.contains("<table>"), "{h}");
        assert!(h.contains("type=\"checkbox\""), "{h}");
        assert!(h.contains("disabled"), "{h}");
        assert!(h.contains("checked"), "{h}");
        assert!(h.contains("<del>"), "{h}");
        assert!(h.contains("footnote"), "{h}");
        assert!(h.contains("href=\"https://example.com\""), "{h}");
    }

    #[test]
    fn code_block_keeps_language() {
        let h = render("```rust\nfn main() {}\n```\n\n```mermaid\ngraph TD; A-->B\n```");
        assert!(h.contains("language-rust"), "{h}");
        assert!(h.contains("language-mermaid"), "{h}");
    }

    #[test]
    fn dangerous_html_removed() {
        let src = "<script>alert(1)</script>\n\n<img src=x onerror=alert(1)>\n\n[x](javascript:alert(1))\n\n<iframe src=\"https://e.com\"></iframe>\n\n<style>body{display:none}</style>\n\n<form action=\"/\"><input type=\"text\"></form>\n\n<object data=\"a\"></object><embed src=\"a\">\n\n<div onclick=\"x()\">ok</div>";
        let h = render(src);
        for bad in ["<script", "onerror", "javascript:", "<iframe", "<style", "<form", "<object", "<embed", "onclick", "alert(1)"] {
            assert!(!h.contains(bad), "{bad} 남음: {h}");
        }
        assert!(h.contains("ok"), "{h}");
        assert!(!h.contains("type=\"text\""), "{h}");
    }

    #[test]
    fn allowed_tags_kept() {
        let h = render("<details><summary>요약</summary>본문</details> <kbd>Ctrl</kbd> <mark>강조</mark> H<sub>2</sub>O x<sup>2</sup>");
        for t in ["<details>", "<summary>", "<kbd>", "<mark>", "<sub>", "<sup>"] {
            assert!(h.contains(t), "{t}: {h}");
        }
    }

    #[test]
    fn remote_and_local_images_get_no_src() {
        let h = render("![원격](https://example.com/a.png) ![로컬](img/a.png) ![d](data:image/png;base64,AAAA)");
        assert!(!h.contains(" src="), "{h}");
        assert!(h.contains("data-remote=\"https://example.com/a.png\""), "{h}");
        assert!(h.contains("data-local=\"img/a.png\""), "{h}");
        // 원본 HTML의 img도 src가 사라진다
        let h = render("<img src=\"https://example.com/b.png\" alt=\"x\">");
        assert!(!h.contains("src="), "{h}");
        assert!(!h.contains("example.com"), "{h}");
    }

    #[test]
    fn front_matter_hidden() {
        let h = render("---\ntitle: 비밀\ntags: [a]\n---\n\n# 제목");
        assert!(!h.contains("비밀"), "{h}");
        assert!(h.contains("제목"), "{h}");
    }

    #[test]
    fn math_marked() {
        let h = render("인라인 $a^2$ 와\n\n$$\nx = 1\n$$");
        assert!(h.contains("data-math-style"), "{h}");
    }

    #[test]
    fn math_source_survives_for_katex() {
        let h = render("식 $a < b \\& \\frac{1}{2}$\n\n$$\nx \\le y\n$$");
        assert!(h.contains("a &lt; b"), "{h}");
        assert!(h.contains("\\frac{1}{2}"), "{h}");
        assert!(h.contains("data-math-style=\"inline\""), "{h}");
        assert!(h.contains("data-math-style=\"display\""), "{h}");
    }

    #[test]
    fn mermaid_source_is_escaped_text() {
        let h = render("```mermaid\nflowchart LR\n  A --> B\n```");
        assert!(h.contains("<pre><code class=\"language-mermaid\">"), "{h}");
        assert!(h.contains("A --&gt; B"), "{h}");
    }

    #[test]
    fn odd_code_class_is_dropped() {
        let h = render("<pre><code class=\"language-x\\\" onmouseover=\\\"1\">a</code></pre>");
        assert!(!h.contains("onmouseover"), "{h}");
        let h = render("<span class=\"a b!\">x</span>");
        assert!(!h.contains("class="), "{h}");
    }

    #[test]
    fn wikilinks_render_as_links() {
        let h = render("[[노트]] [[노트|보일 이름]] [[노트#제목]]");
        assert_eq!(h.matches("data-wikilink").count(), 3, "{h}");
        assert!(h.contains("보일 이름"), "{h}");
        assert!(h.contains("%EB%85%B8%ED%8A%B8#%EC%A0%9C%EB%AA%A9"), "{h}");
    }

    #[test]
    fn wikilink_with_percent_round_trips() {
        // `%`가 그대로 남으면 화면의 decodeURIComponent가 URIError를 던진다(인계.md 전체 검토 1번).
        let h = render("[[50% 할인]] [[100%]] [[50% 할인|별칭]]");
        assert_eq!(h.matches("data-wikilink").count(), 3, "{h}");
        assert!(h.contains("href=\"50%25%20%ED%95%A0%EC%9D%B8\""), "{h}");
        assert!(h.contains("href=\"100%25\""), "{h}");
    }

    #[test]
    fn callout_kinds_titles_and_folding() {
        let h = render("> [!note]\n> 내용 **굵게**\n\n> [!tip] 제목 있음\n> 본문\n\n> [!warning]- 접힘\n> a\n\n> [!faq]+ 펼침\n> b");
        assert!(h.contains("callout callout-note"), "{h}");
        assert!(h.contains(">Note</div>"), "{h}");
        assert!(h.contains("<strong>굵게</strong>"), "{h}");
        assert!(h.contains(">제목 있음</div>"), "{h}");
        assert!(h.contains("<details class=\"callout callout-warning\"><summary"), "{h}");
        assert!(h.contains("<details class=\"callout callout-faq\" open"), "{h}");
        assert!(!h.contains("[!"), "{h}");
    }

    #[test]
    fn github_alert_uses_callout_path() {
        let h = render("> [!NOTE]\n> 알림");
        assert!(h.contains("callout callout-note"), "{h}");
        assert!(!h.contains("markdown-alert"), "{h}");
    }

    #[test]
    fn callout_with_only_title_and_plain_quote() {
        let h = render("> [!info] 제목만\n\n> 그냥 인용");
        assert!(h.contains("callout-info"), "{h}");
        assert!(h.contains("<blockquote>"), "{h}");
        assert!(!h.contains("callout-body\">\n<p></p>"), "{h}");
    }

    #[test]
    fn callout_title_is_escaped() {
        let h = render("> [!note] <script>alert(1)</script> & x\n> 내용");
        assert!(!h.contains("<script"), "{h}");
        assert!(h.contains("&amp; x"), "{h}");
    }

    #[test]
    fn image_embed_with_width() {
        let h = render("![[그림.png|300]] 와 ![[b.JPG]]");
        assert!(h.contains("data-embed=\"그림.png\""), "{h}");
        assert!(h.contains("width=\"300\""), "{h}");
        assert!(h.contains("data-embed=\"b.JPG\""), "{h}");
        assert!(!h.contains(" src="), "{h}");
    }

    #[test]
    fn embed_width_must_be_digits() {
        let h = render("![[a.png|300\" onerror=\"x]]");
        assert!(!h.contains("onerror"), "{h}");
        assert!(!h.contains("width="), "{h}");
    }

    #[test]
    fn embed_inside_code_is_untouched() {
        let h = render("`![[a.png]]`\n\n```\n![[a.png]]\n```");
        assert!(!h.contains("data-embed"), "{h}");
        assert_eq!(h.matches("![[a.png]]").count(), 2, "{h}");
    }

    #[test]
    fn note_embed_becomes_link() {
        let h = render("![[노트]] ![[노트|별칭]]");
        assert_eq!(h.matches("data-wikilink").count(), 2, "{h}");
        assert!(!h.contains("<img"), "{h}");
        assert!(h.contains("별칭"), "{h}");
    }

    #[test]
    fn document_ids_get_prefix_so_they_never_clash_with_app_ids() {
        // 앱 화면 요소의 id(status, page, doc …)와 같은 제목·원본 HTML id·각주 id도 접두어가 붙는다.
        let h = render("## Status\n\n## doc\n\n<h2 id=\"page\">x</h2>\n\n각주[^1]\n\n[^1]: 내용");
        for id in ["status", "doc", "page", "fn-1", "fnref-1"] {
            assert!(h.contains(&format!("id=\"{ID_PREFIX}{id}\"")), "{id}: {h}");
            assert!(!h.contains(&format!("id=\"{id}\"")), "접두어 없는 {id} 남음: {h}");
        }
        // 링크(href)는 그대로 두고, 화면이 누를 때 접두어를 붙여 찾는다.
        assert!(h.contains("href=\"#status\""), "{h}");
        assert!(h.contains("href=\"#fn-1\""), "{h}");
    }

    #[test]
    fn markdown_image_width_syntax() {
        let h = render("![설명|200](img/a.png)");
        assert!(h.contains("width=\"200\"") && h.contains("alt=\"설명\""), "{h}");
    }
}