//! 다듬은 글 덩이 → 한 장짜리 페이지(server/readable.py 의 doc_html). 앱의 보기 창과 웹 창이 그대로 띄운다.
use super::blocks::lang_name;
use super::plain::{grp, has, rx, sub};
use crate::util::*;
use serde_json::Value;
use std::sync::LazyLock;

/// AI가 파일에 담는 양식과 앱에서 바로 여는 글은 같은 원본을 쓴다.
static SHEET: LazyLock<String> = LazyLock::new(|| crate::web::text("look/document.css").unwrap_or_default());

pub fn sheet() -> &'static str {
    &SHEET
}

const COPY: &str = r#"<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="9" y="9" width="13" height="13" rx="2"/><path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1"/></svg>"#;
/// 도식을 그리는 것은 화면(server/web)의 것 하나뿐이다
const GLANCE_JS: &str = include_str!("../../../../server/web/glance.js");
const GLANCE_CSS: &str = include_str!("../../../../server/web/glance.css");
/// 짧은 첫 칸은 이름으로 보고 읽을 너비를 남긴다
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
    let (mut style, mut script) = (sheet().to_string(), String::new());
    if blocks.iter().any(|b| b["t"] == "code") {
        script += include_str!("page.js");
    }
    if blocks.iter().any(|b| !b["glance"].is_null()) {
        style += GLANCE_CSS;
        style += ".gl-box{--gl-ink:var(--ink);--gl-bg:var(--desk);margin:var(--space) 0}@media screen and (prefers-color-scheme:dark){.gl-box{--gl-a:8%;--gl-b:12%}}";
        script += GLANCE_JS;
        script += "document.querySelectorAll('[data-glance]').forEach(n=>n.replaceWith(glance.make(JSON.parse(n.dataset.glance))));";
    }
    if blocks.iter().any(|b| b["t"] == "table" && b["glance"].is_null() && truthy(&b["head"])) {
        script += &crate::web::text("look/document.js").unwrap_or_default();
    }
    let script = if script.is_empty() { script } else { format!("<script>{script}</script>") };
    format!(
        r#"<!doctype html><html lang="ko"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>{title}</title><style>{style}</style></head><body><main>{head}{body}</main>{script}</body></html>"#
    )
}

fn block(b: &Value) -> String {
    match st(&b["t"]) {
        "h" => format!("<h{0}>{1}</h{0}>", int(&b["level"]).clamp(1, 3), escape(st(&b["text"]))),
        "p" | "cards" => format!("<p>{}</p>", inline(&b["text"]).replace('\n', "<br>")),
        "li" => match b["done"].as_bool() {
            Some(done) => format!(
                r#"<li class="task d{}"><label><input type="checkbox" disabled{}><span>{}</span></label></li>"#,
                int(&b["depth"]),
                if done { " checked" } else { "" },
                inline(&b["text"])
            ),
            None => format!(r#"<li class="d{}">{}</li>"#, int(&b["depth"]), inline(&b["text"])),
        },
        "quote" => format!("<blockquote>{}</blockquote>", inline(&b["text"])),
        "callout" => format!(
            r#"<div class="callout co-{}"><span class="co-tag">{}</span><div class="co-body">{}</div></div>"#,
            escape(st(&b["kind"])),
            escape(st(&b["label"])),
            inline(&b["text"])
        ),
        "code" => format!(
            r#"<div class="code-card"><div class="code-hd"><span class="code-lang">{}</span><button type="button" class="copy-btn">{COPY}<span aria-live="polite">복사</span></button></div><pre tabindex="0"><code>{}</code></pre></div>"#,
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
    let with_head = truthy(&b["head"]);
    let rows = &b["rows"];
    let words = |c: &Value| sub(&MARKS, st(c), |_| String::new());
    let short = list(rows).all(|r| words(&r[0]).chars().count() <= KEY_COLUMN);
    let labels: Vec<_> = list(&rows[0]).map(|c| escape(&sub(&LINK, &words(c), |m| grp(m, 1).to_string()))).collect();
    // 한 줄에서 여러 칸에 긴 글이 이어질 때만 폰에서 세로로 읽는다. 짧은 시간표와 수치표는 열을 유지한다.
    let stack = with_head && labels.len() >= 3 && list(rows).any(|r| list(r).filter(|c| words(c).chars().count() > 6).count() >= 2);
    let row = |r: &Value, tag: &str| {
        let cells = list(r).enumerate().map(|(i, c)| {
            let value = inline(c);
            if stack && tag == "td" {
                let label = labels.get(i).map_or("", String::as_str);
                return format!(r#"<td data-label="{label}"><span>{value}</span></td>"#);
            }
            format!("<{tag}>{value}</{tag}>")
        });
        format!("<tr>{}</tr>", cells.collect::<String>())
    };
    let head = if with_head { format!("<thead>{}</thead>", row(&rows[0], "th")) } else { String::new() };
    let body: String = list(rows).skip(with_head as usize).map(|r| row(r, "td")).collect();
    let layout = if stack { " by-row" } else { "" };
    format!(r#"<div class="tbl-wrap{layout}" tabindex="0"><table class="{}">{head}<tbody>{body}</tbody></table></div>"#, if short { "k" } else { "" })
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
    fn a_document_keeps_its_checkmarks_and_emphasis_without_scripts() {
        let html = page("목록", &blocks("# 준비\n\n> [!핵심] 종이\n\n- [x] 자\n- [ ] **연필**\n- 그냥", false, None));
        assert!(html.contains("<main><h1>준비</h1>") && !html.contains("<h1>목록"));
        assert!(html.contains("callout co-key") && html.contains("corner-shape: squircle"));
        assert!(html.contains("disabled checked><span>자</span>") && html.contains("disabled><span><strong>연필</strong>"));
        assert!(html.contains(r#"<li class="d0">그냥</li>"#) && !html.contains("<script"));
    }

    #[test]
    fn only_prose_tables_repeat_their_safe_column_labels_on_small_screens() {
        let html = page("", &blocks("| 항목 | **이전** | \"수업\" |\n|---|---|---|\n| 미술 | 소개 글 세 줄을 쓴다 | **구도** 두 개를 비교한다 |", false, None));
        assert!(html.contains(r#"class="tbl-wrap by-row""#));
        assert!(html.contains(&crate::web::text("look/document.js").unwrap()));
        assert!(html.contains(r#"data-label="이전""#) && html.contains(r#"data-label="&quot;수업&quot;"><span><strong>구도</strong>"#));
        let simple = page("", &blocks("| 이름 | 수 | 금 |\n|---|---|---|\n| 미술 | 1 | 2 |", false, None));
        assert!(!simple.contains(r#"class="tbl-wrap by-row""#) && simple.contains("<td>미술</td>"));
    }

    #[test]
    fn a_picture_is_drawn_by_the_screen_and_leaves_its_words() {
        let html = page("", &blocks("```한눈에 전후\n바뀐 것\n가 & 나 | 6초 | 1초\n```\n\n```flow\n받기 -> 하기\n  - 급하면 | 바로\n```", false, None));
        assert!(html.contains(r#"<div data-glance="{&quot;"#) && html.contains("const glance=") && html.contains(".gl-box{"));
        assert!(html.contains("<td>가 &amp; 나</td>") && html.contains("<li>하기<ul><li>급하면: 바로</li></ul></li>"));
    }
}
