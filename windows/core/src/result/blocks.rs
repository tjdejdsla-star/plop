//! 글을 덩이로(제목, 문단, 목록, 표, 코드, 흐름 …) 나누고 한 장짜리 페이지로 만든다(server/readable.py 의 doc_blocks·doc_html).
//! 화면(web 과 앱)은 이 덩이를 그대로 그린다. 여기서 만든 페이지는 결과 글을 새 창에서 볼 때 쓴다.
use super::plain::*;
use crate::util::*;
use serde_json::{json, Value};

const MAX: usize = 400;
const FLOW_LANGS: [&str; 5] = ["flow", "diagram", "steps", "구조도", "흐름도"];
/// 코드 덩이 머리에 보일 이름.
const LANGS: [(&str, &str); 14] = [
    ("Plaintext", "text txt plaintext plain"),
    ("Prompt", "prompt"),
    ("Bash", "bash"),
    ("Shell", "sh shell"),
    ("PowerShell", "powershell ps1 pwsh"),
    ("Python", "py python"),
    ("JavaScript", "js javascript"),
    ("TypeScript", "ts typescript"),
    ("Swift", "swift"),
    ("JSON", "json"),
    ("Markdown", "md markdown"),
    ("YAML", "yaml yml"),
    ("XML", "xml"),
    ("Rust", "rust rs"),
];

rx!(CALLOUT, r"(?i)^\[!\s*(핵심|주의|경고|팁|참고|요약|tip|note|warning|important|caution|info)\s*\]\s*(.*)$");
rx!(FENCE_LANG, r"^\s*(?:```|~~~)\s*([A-Za-z0-9_+#.\-가-힣]*)");
rx!(NUMBERED, r"^(\s*)(\d{1,3})[.)]\s+(.*)$");
rx!(IMAGE_LINE, r#"^!\[([^\]]*)\]\(\s*<?([^)>]+?)>?(?:\s+"[^"]*")?\s*\)$"#);
rx!(STEP_ARROW, r"\s*(?:->|→|=>|▶)\s*");
rx!(STEP_LEAD, r"^(?:->|→|=>|▶)?\s*(?:\d{1,2}[.)]\s+|[①②③④⑤⑥⑦⑧⑨⑩]\s*)?");
rx!(STEP_COLON, r"^([^:：]{1,28}?)\s*[:：]\s+(.+)$");
rx!(BRANCH, r"^(?:[ \t]{2,})?[-*+]\s+(.+)$");
rx!(FOLD_HEAD, r"(기술|개발|코드|자세한)\s*(메모|기록|설명|내용|노트)|바꾼\s*(코드|파일)|고친\s*(코드|파일)|^\s*(코드|파일)\s*(목록|자리)\s*$");
rx!(CODEISH, r"코드|설정|글|화면|폴더|파일|없음|그대로|[\s,·/()\-–~=+*:;.]+");
rx!(HANGUL, r"[가-힣]");

/// 글 안의 그림 자리 → 보일 주소. 없으면 그림은 뺀다.
pub type ImageOf<'a> = &'a dyn Fn(&str) -> Option<String>;

/// 글 → 덩이. places 면 파일 위치를 그대로 둔다.
pub fn blocks(text: &str, places: bool, image: Option<ImageOf>) -> Vec<Value> {
    let text = text.replace("\r\n", "\n");
    let mut r = Reader { lines: text.split('\n').collect(), at: 0, out: vec![], para: vec![], item: None, places, image };
    while r.at < r.lines.len() && r.out.len() < MAX {
        r.step();
    }
    r.flush();
    r.out.retain(|b| truthy(&b["text"]) || ["table", "img", "flow", "cards"].contains(&st(&b["t"])));
    if places {
        r.out
    } else {
        tidy(r.out)
    }
}

struct Reader<'a> {
    lines: Vec<&'a str>,
    at: usize,
    out: Vec<Value>,
    para: Vec<&'a str>,
    /// 바로 앞이 목록 항목이던 줄. 들여 쓴 다음 줄은 그 항목에 잇는다
    item: Option<usize>,
    places: bool,
    image: Option<ImageOf<'a>>,
}

impl<'a> Reader<'a> {
    fn rich(&self, s: &str) -> String {
        inline_rich(s, self.places).trim().to_string()
    }

    /// 모아 둔 문단을 낸다. 문단 안 줄바꿈은 살린다(줄로 쓴 글이 한 덩어리가 되지 않게).
    fn flush(&mut self) {
        if !self.para.is_empty() {
            let t = self.para.iter().map(|x| x.trim()).collect::<Vec<_>>().join("\n");
            self.para.clear();
            self.out.push(json!({"t": "p", "text": self.rich(&t)}));
        }
    }

    fn step(&mut self) {
        let line = self.lines[self.at];
        if let Ok(Some(c)) = FENCE_LANG.captures(line) {
            self.flush();
            return self.code(line, grp(&c, 1));
        }
        if line.trim().is_empty() || has(&RULE, line) || has(&HEADING_BARE, line) {
            self.flush();
            self.at += 1;
            return;
        }
        if let Ok(Some(c)) = HEADING.captures(line) {
            self.flush();
            let level = line.trim().chars().take_while(|c| *c == '#').count().clamp(1, 3);
            self.out.push(json!({"t": "h", "level": level, "text": inline(grp(&c, 1), self.places).trim()}));
            self.at += 1;
            return;
        }
        if is_row(line) {
            self.flush();
            return self.table();
        }
        if let Ok(Some(c)) = IMAGE_LINE.captures(line.trim()) {
            self.flush();
            if let Some(url) = self.image.and_then(|f| f(grp(&c, 2).trim())) {
                self.out.push(json!({"t": "img", "url": url, "alt": inline(grp(&c, 1), self.places)}));
            } else {
                self.para.push(line); // 인터넷의 그림은 링크로 남고, 나머지는 빈 글이 되어 빠진다
                self.flush();
            }
            self.at += 1;
            return;
        }
        if has(&QUOTE, line) {
            self.flush();
            return self.quote();
        }
        if !self.list(line) {
            self.para.push(line);
        }
        self.at += 1;
    }

    fn code(&mut self, top: &str, lang: &str) {
        let from = self.at + 1;
        let len = self.lines[from..].iter().take_while(|l| !has(&FENCE, l)).count();
        let body: Vec<&str> = self.lines[from..from + len].iter().map(|l| l.trim_end()).collect();
        self.at = from + len + 1;
        if body.is_empty() {
            return;
        }
        if let Some(b) = crate::rich::block(top, &body.join("\n")) {
            return self.out.push(b);
        }
        let flow = FLOW_LANGS.contains(&lang.to_lowercase().as_str());
        if let Some(f) = flow.then(|| flow_of(&body, self.places)).flatten() {
            return self.out.push(f);
        }
        let mut b = json!({"t": "code", "text": body.join("\n")});
        if !flow && !lang.is_empty() {
            b["lang"] = json!(lang);
        }
        self.out.push(b);
    }

    fn table(&mut self) {
        let (mut rows, mut head) = (Vec::<Vec<String>>::new(), false);
        while let Some(line) = self.lines.get(self.at).filter(|l| l.trim().starts_with('|')) {
            if has(&TABLE_SEP, line.trim()) {
                head = rows.len() == 1;
            } else {
                rows.push(cells(line).into_iter().map(|c| self.rich(c)).collect());
            }
            self.at += 1;
        }
        rows.truncate(60);
        if !rows.is_empty() {
            self.out.push(json!({"t": "table", "rows": rows, "head": head}));
        }
    }

    fn quote(&mut self) {
        let mut body: Vec<String> = vec![];
        while let Some(line) = self.lines.get(self.at).filter(|l| !l.trim().is_empty() && has(&QUOTE, l)) {
            body.push(sub(&QUOTE, line, |_| String::new()).trim().to_string());
            self.at += 1;
        }
        let first = body.first().cloned().unwrap_or_default();
        let Ok(Some(c)) = CALLOUT.captures(first.as_str()) else {
            return self.out.push(json!({"t": "quote", "text": self.rich(&body.join("\n"))}));
        };
        let (kind, label) = match grp(&c, 1).to_lowercase().as_str() {
            "핵심" | "요약" | "important" => ("key", "핵심"),
            "주의" | "경고" | "warning" | "caution" => ("warn", "주의"),
            "팁" | "tip" => ("tip", "팁"),
            _ => ("note", "참고"),
        };
        let rest = [grp(&c, 2).trim()].into_iter().chain(body[1..].iter().map(String::as_str)).filter(|x| !x.is_empty());
        let t = self.rich(&rest.collect::<Vec<_>>().join(" "));
        if !t.is_empty() {
            self.out.push(json!({"t": "callout", "kind": kind, "label": label, "text": t}));
        }
    }

    /// 목록 한 줄이거나 그 항목에 이어지는 줄이면 처리하고 true.
    fn list(&mut self, line: &str) -> bool {
        let found = match (BULLET.captures(line), NUMBERED.captures(line)) {
            (Ok(Some(c)), _) => Some((grp(&c, 1).to_string(), grp(&c, 3).to_string(), None, c.get(2).map(|m| m.as_str() != " "))),
            (_, Ok(Some(c))) => Some((grp(&c, 1).to_string(), grp(&c, 3).to_string(), grp(&c, 2).parse::<i64>().ok(), None)),
            _ => None,
        };
        if let Some((pad, body, n, done)) = found {
            self.flush();
            let mut b = json!({"t": "li", "text": self.rich(&body), "depth": (pad.replace('\t', "    ").len() / 2).min(2)});
            if let Some(n) = n {
                b["n"] = json!(n);
            }
            if let Some(done) = done {
                b["done"] = json!(done); // 할 일 목록의 칸
            }
            self.out.push(b);
            self.item = Some(self.at);
            return true;
        }
        let next = self.item.is_some_and(|i| i + 1 == self.at) && self.para.is_empty() && line.starts_with("  ");
        if !next {
            return false;
        }
        let more = self.rich(line.trim());
        if let Some(b) = self.out.last_mut().filter(|b| b["t"] == "li") {
            b["text"] = json!(format!("{} {more}", st(&b["text"])).trim());
        }
        self.item = Some(self.at);
        true
    }
}

// ---------------------------------------------------------------- 흐름(```flow)
fn step_of(raw: &str, places: bool) -> Option<Value> {
    let s = sub(&STEP_LEAD, raw.trim(), |_| String::new());
    let s = s.trim();
    let (title, more) = match s.split_once('|') {
        Some((a, b)) => (a.to_string(), b.to_string()),
        None => match STEP_COLON.captures(s) {
            Ok(Some(c)) if !["http", "https"].contains(&grp(&c, 1)) && grp(&c, 1).parse::<u8>().is_err() => (grp(&c, 1).into(), grp(&c, 2).into()),
            _ => (s.to_string(), String::new()),
        },
    };
    let title = inline(title.trim(), places).trim().to_string();
    if title.is_empty() {
        return None;
    }
    let mut d = json!({"title": title});
    let more = inline_rich(more.trim(), places).trim().to_string();
    if !more.is_empty() {
        d["sub"] = json!(more);
    }
    Some(d)
}

/// 단계와 갈래. 단계가 둘이 안 되고 갈래도 없으면 흐름이 아니다.
fn flow_of(lines: &[&str], places: bool) -> Option<Value> {
    let mut steps: Vec<Value> = vec![];
    for raw in lines.iter().filter(|l| !l.trim().is_empty()) {
        if let (Ok(Some(c)), Some(last)) = (BRANCH.captures(*raw), steps.last_mut()) {
            if raw.starts_with([' ', '\t']) || !(raw.contains("->") || raw.contains('→')) {
                if let Some(b) = step_of(grp(&c, 1), places) {
                    match last["branch"].as_array_mut() {
                        Some(a) => a.push(b),
                        None => last["branch"] = json!([b]),
                    }
                }
                continue;
            }
        }
        steps.extend(STEP_ARROW.split(raw.trim()).flatten().filter_map(|p| step_of(p, places)));
    }
    if steps.len() < 2 && steps.iter().all(|s| s["branch"].is_null()) {
        return None;
    }
    steps.truncate(12);
    let text = steps.iter().map(|s| st(&s["title"])).collect::<Vec<_>>().join(" → ");
    let glance = crate::rich::flow(&steps);
    let mut out = json!({"t": "flow", "steps": steps, "text": text});
    if let Some(g) = glance {
        out["glance"] = g;
    }
    Some(out)
}

// ---------------------------------------------------------------- 정돈: 코드 자리뿐인 표 열 빼기, 기술 메모 접기
fn codeish(cell: &str) -> bool {
    let s = cell.trim();
    if s.is_empty() || ["없음", "-", "—"].contains(&s) {
        return true;
    }
    let rest = sub(&CODEISH, s, |_| String::new());
    !has(&HANGUL, &rest) && (!rest.is_empty() || ["코드", "설정", "파일", "폴더"].iter().any(|w| s.contains(w)))
}

fn tidy(list: Vec<Value>) -> Vec<Value> {
    let mut fold: Option<i64> = None;
    let mut out = vec![];
    for mut b in list {
        if b["t"] == "h" {
            let level = int(&b["level"]);
            if fold.is_some_and(|f| level <= f) {
                fold = None;
            }
            if fold.is_none() && has(&FOLD_HEAD, st(&b["text"])) {
                b["fold"] = json!(true);
                fold = Some(level);
                out.push(b);
                continue;
            }
        }
        if b["t"] == "table" {
            drop_code_columns(&mut b);
        }
        if fold.is_some() {
            b["in_fold"] = json!(true);
        }
        out.push(b);
    }
    out
}

fn drop_code_columns(b: &mut Value) {
    let rows: Vec<Vec<String>> = serde_json::from_value(b["rows"].clone()).unwrap_or_default();
    let body = &rows[(truthy(&b["head"]) as usize).min(rows.len())..];
    let n = rows.iter().map(Vec::len).max().unwrap_or(0);
    if body.len() < 2 {
        return;
    }
    let drop: Vec<usize> = (1..n).filter(|k| body.iter().all(|r| codeish(r.get(*k).map(String::as_str).unwrap_or("")))).collect();
    if !drop.is_empty() && drop.len() + 1 < n {
        let kept: Vec<Vec<&String>> = rows.iter().map(|r| r.iter().enumerate().filter(|(k, _)| !drop.contains(k)).map(|x| x.1).collect()).collect();
        b["rows"] = json!(kept);
    }
}

pub(super) fn lang_name(lang: &str) -> String {
    let k = lang.trim().to_lowercase();
    if let Some((name, _)) = LANGS.iter().find(|(_, ks)| ks.split(' ').any(|x| x == k)) {
        return name.to_string();
    }
    match k.chars().count() {
        0 => "Plaintext".into(),
        1..=4 => k.to_uppercase(),
        _ => k.chars().take(1).flat_map(char::to_uppercase).chain(k.chars().skip(1)).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(b: &[Value]) -> Vec<&str> {
        b.iter().map(|x| st(&x["t"])).collect()
    }

    #[test]
    fn text_is_split_into_blocks() {
        let b = blocks("# 제목\n첫 줄\n둘째 줄\n\n- 하나\n  이어서\n1. 순서\n\n> [!주의] 조심해요\n\n| 이름 | 뜻 |\n|---|---|\n| 가 | 나 |\n", false, None);
        assert_eq!(kinds(&b), ["h", "p", "li", "li", "callout", "table"]);
        assert_eq!(b[1]["text"], "첫 줄\n둘째 줄");
        assert_eq!(b[2]["text"], "하나 이어서");
        assert_eq!(b[3]["n"], 1);
        assert_eq!(b[4]["label"], "주의");
        assert_eq!(b[5]["head"], true);
    }

    #[test]
    fn a_flow_becomes_steps() {
        let b = blocks("```flow\n받기: 글을 읽어요 -> 나누기 -> 하기\n  - 급하면 | 바로 해요\n```", false, None);
        assert_eq!(b[0]["steps"].as_array().unwrap().len(), 3);
        assert_eq!(b[0]["steps"][0], json!({"title": "받기", "sub": "글을 읽어요"}));
        assert_eq!(b[0]["steps"][2]["branch"][0]["title"], "급하면");
        assert_eq!(kinds(&blocks("```bash\nls\n```", false, None)), ["code"]);
    }

    #[test]
    fn columns_of_code_places_go_away() {
        let b = blocks("| 무엇 | 자리 | 까닭 |\n|---|---|---|\n| 단추 | a.py | 안 눌림 |\n| 글 | b.py:3 | 틀림 |\n\n## 기술 메모\n자세히", false, None);
        assert_eq!(b[0]["rows"][1], json!(["단추", "안 눌림"]));
        assert_eq!(b[1]["fold"], true);
        assert_eq!(b[2]["in_fold"], true);
    }

    #[test]
    fn a_picture_needs_a_real_place() {
        let img = |s: &str| (s == "a.png").then(|| "/x".to_string());
        let b = blocks("![그림](a.png)\n![없음](b.png)", false, Some(&img));
        assert_eq!(b, vec![json!({"t": "img", "url": "/x", "alt": "그림"})]);
        assert_eq!(blocks("![간판](https://a.com/b.png)", false, None), vec![json!({"t": "p", "text": "[간판](https://a.com/b.png)"})]);
    }

    #[test]
    fn a_checklist_keeps_its_boxes() {
        let b = blocks("- [x] 재료비\n- [ ] 인건비\n- 그냥", false, None);
        assert_eq!(
            b.iter().map(|x| (st(&x["text"]), x["done"].as_bool())).collect::<Vec<_>>(),
            [("재료비", Some(true)), ("인건비", Some(false)), ("그냥", None)]
        );
    }
}
