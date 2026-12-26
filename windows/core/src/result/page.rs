//! 다듬은 글 덩이 → 한 장짜리 페이지(server/readable.py 의 doc_html). 앱의 보기 창과 웹 창이 그대로 띄운다.
use super::blocks::lang_name;
use super::plain::{grp, has, rx, sub};
use crate::util::*;
use serde_json::Value;

const COPY: &str = r#"<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="9" y="9" width="13" height="13" rx="2"/><path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1"/></svg>"#;
/// 도식을 그리는 것은 화면(server/web)의 것 하나뿐이다
const GLANCE_JS: &str = include_str!("../../../../server/web/glance.js");
const GLANCE_CSS: &str = include_str!("../../../../server/web/glance.css");
/// 첫 칸이 이보다 짧은 표는 첫 칸을 줄바꿈하지 않는다
const KEY_COLUMN: usize = 12;

rx!(CODE, r"`([^`\n]+?)`");
rx!(BOLD, r"\*\*([^*\n]+?)\*\*");
rx!(LINK, r"\[([^\[\]\n]{1,100})\]\((https?://(?:(?!&(?:lt|gt|quot|#x27);)[^\s()])+)\)");
rx!(MARKS, r"\*\*|`");

pub fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#x27;"),
            c => out.push(c),
        }
    }
    out
}

/// 글자를 모두 막은 뒤 **굵게**, `코드`, [링크](https) 만 태그로 살린다.
fn inline(v: &Value) -> String {
    let s = sub(&CODE, &escape(st(v)), |c| format!(r#"<code class="ic">{}</code>"#, grp(c, 1)));
    let s = sub(&BOLD, &s, |c| format!("<strong>{}</strong>", grp(c, 1)));
    sub(&LINK, &s, |c| format!(r#"<a href="{}" target="_blank" rel="noopener noreferrer">{}</a>"#, grp(c, 2), grp(c, 1)))
}

fn list(v: &Value) -> impl Iterator<Item = &Value> {
    v.as_array().into_iter().flatten()
}

pub fn page(title: &str, blocks: &[Value]) -> String {
    let mut body = String::new();
    let mut open = ""; // 열려 있는 목록(ul, ol)
    for b in blocks {
        let want = match (st(&b["t"]), b["n"].is_null()) {
            ("li", true) => "ul",
            ("li", false) => "ol",
            _ => "",
        };
        if open != want {
            if !open.is_empty() {
                body += &format!("</{open}>");
            }
            if !want.is_empty() {
                body += &format!("<{want}>");
            }
            open = want;
        }
        body += &block(b);
    }
    if !open.is_empty() {
        body += &format!("</{open}>");
    }
    let title = escape(if title.is_empty() { "결과" } else { title });
    let head = if blocks.first().is_some_and(|b| b["t"] == "h") { String::new() } else { format!("<h1>{title}</h1>") };
    let (mut style, mut script) = (include_str!("page.css").to_string(), String::new());
    if blocks.iter().any(|b| b["t"] == "code") {
        script += include_str!("page.js");
    }
    if blocks.iter().any(|b| !b["glance"].is_null()) {
        style += GLANCE_CSS;
        style += ".gl-box{--gl-ink:var(--ink);--gl-bg:var(--bg);margin:26px 0}@media (prefers-color-scheme:dark){.gl-box{--gl-a:8%;--gl-b:12%}}";
        script += GLANCE_JS;
        script += "document.querySelectorAll('[data-glance]').forEach(n=>n.replaceWith(glance.make(JSON.parse(n.dataset.glance))));";
    }
    let script = if script.is_empty() { script } else { format!("<script>{script}</script>") };
    format!(
        r#"<!doctype html><html lang="ko"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>{title}</title><style>{style}</style></head><body>{head}{body}{script}</body></html>"#
    )
}

fn block(b: &Value) -> String {
    match st(&b["t"]) {
        "h" => format!("<h{0}>{1}</h{0}>", int(&b["level"]).clamp(1, 3), escape(st(&b["text"]))),
        "p" | "cards" => format!("<p>{}</p>", inline(&b["text"]).replace('\n', "<br>")),
        "li" => format!(r#"<li class="d{}">{}</li>"#, int(&b["depth"]), inline(&b["text"])),
        "quote" => format!("<blockquote>{}</blockquote>", inline(&b["text"])),
        "callout" => format!(
            r#"<div class="callout co-{}"><span class="co-tag">{}</span><div class="co-body">{}</div></div>"#,
            escape(st(&b["kind"])),
            escape(st(&b["label"])),
            inline(&b["text"])
        ),
        "code" => format!(
            r#"<div class="code-card"><div class="code-hd"><span class="code-lang">{}</span><button type="button" class="copy-btn" aria-label="복사">{COPY}<span>복사</span></button></div><pre><code>{}</code></pre></div>"#,
            escape(&lang_name(st(&b["lang"]))),
            escape(st(&b["text"]))
        ),
        "flow" => drawn(&b["glance"], format!("<ol>{}</ol>", list(&b["steps"]).map(step).collect::<String>())),
        "table" => drawn(&b["glance"], table(b)),
        "img" => format!(r#"<img src="{}" alt="{}">"#, escape(st(&b["url"])), escape(st(&b["alt"]))),
        _ => String::new(),
    }
}

/// 도식 자리. 화면과 같은 glance.js 가 그리고, 그리지 못하는 곳에는 안에 둔 글이 남는다.
fn drawn(g: &Value, plain: String) -> String {
    if g.is_null() {
        return plain;
    }
    format!(r#"<div data-glance="{}">{plain}</div>"#, escape(&g.to_string()))
}

fn step(s: &Value) -> String {
    let one = |v: &Value| [escape(st(&v["title"])), inline(&v["sub"])].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(": ");
    let kids: String = list(&s["branch"]).map(|b| format!("<li>{}</li>", one(b))).collect();
    format!("<li>{}{}</li>", one(s), if kids.is_empty() { kids } else { format!("<ul>{kids}</ul>") })
}

fn table(b: &Value) -> String {
    let row = |r: &Value, tag: &str| format!("<tr>{}</tr>", list(r).map(|c| format!("<{tag}>{}</{tag}>", inline(c))).collect::<String>());
    let with_head = truthy(&b["head"]);
    let short = list(&b["rows"]).all(|r| sub(&MARKS, st(&r[0]), |_| String::new()).chars().count() <= KEY_COLUMN);
    let head = if with_head { format!("<thead>{}</thead>", row(&b["rows"][0], "th")) } else { String::new() };
    let body: String = list(&b["rows"]).skip(with_head as usize).map(|r| row(r, "td")).collect();
    format!(r#"<div class="tbl-wrap"><table class="{}">{head}<tbody>{body}</tbody></table></div>"#, if short { "k" } else { "" })
}

/// 글이 페이지로 다듬어 보일 만한 형식인가(아니면 날 글 그대로 둔다)
pub fn is_written(name: &str) -> bool {
    has(&WRITTEN, name)
}

rx!(WRITTEN, r"(?i)\.(md|markdown|txt)$");

#[cfg(test)]
mod tests {
    use super::super::blocks::blocks;
    use super::*;

    #[test]
    fn a_page_shows_text_and_hides_tags() {
        let b = blocks("첫 문단 **굵게** <script>alert(1)</script>\n\n- 하나\n- 둘\n\n1. 순서\n\n|가|나|\n|---|---|\n|1|2|\n\n```py\nprint('<b>')\n```\n[링크](https://a.com/?q=1)", false, None);
        let html = page("제목 <b>", &b);
        assert!(html.contains("<h1>제목 &lt;b&gt;</h1>"));
        assert!(html.contains("<strong>굵게</strong>") && !html.contains("<script>alert"));
        assert!(html.contains(r#"<ul><li class="d0">하나</li><li class="d0">둘</li></ul><ol><li class="d0">순서</li></ol>"#));
        assert!(html.contains("<thead><tr><th>가</th><th>나</th></tr></thead><tbody><tr><td>1</td><td>2</td></tr></tbody>"));
        assert!(html.contains("print(&#x27;&lt;b&gt;&#x27;)") && html.contains(r#"<span class="code-lang">Python</span>"#));
        assert!(html.contains(r#"<a href="https://a.com/?q=1""#));
    }

    #[test]
    fn a_page_without_code_needs_no_script() {
        assert!(!page("", &blocks("## 머리\n글", false, None)).contains("<script"));
    }

    #[test]
    fn a_picture_is_drawn_by_the_screen_and_leaves_its_words() {
        let html = page("", &blocks("```한눈에 전후\n바뀐 것\n가 & 나 | 6초 | 1초\n```\n\n```flow\n받기 -> 하기\n  - 급하면 | 바로\n```", false, None));
        assert!(html.contains(r#"<div data-glance="{&quot;"#) && html.contains("const glance=") && html.contains(".gl-box{"));
        assert!(html.contains("<td>가 &amp; 나</td>") && html.contains("<li>하기<ul><li>급하면: 바로</li></ul></li>"));
    }
}
