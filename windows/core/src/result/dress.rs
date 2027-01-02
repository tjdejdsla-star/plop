//! 말풍선의 글을 화면에 맞춘다: 기호 없는 글(text), 꾸밈이 있으면 꾸민 글(rich)과 덩이(blocks).
//! 저장한 글은 그대로다. 웹은 rich 를, 앱은 blocks 를 그린다(server/readable.py 의 md_rich·decorate_talk).
use super::{blocks::*, plain::*};
use crate::rich;
use crate::store::Store;
use crate::util::{cut, one_line};
use serde_json::{json, Value};

/// 말풍선 하나에 그릴 덩이의 수.
const MOST: usize = 400;

rx!(
    RICH,
    r"(?m)\*\*[^*\n]+?\*\*|`[^`\n]+?`|\[[^\]\n]+\]\(https?://|^\s*(?:```|~~~)|^\s{0,3}#{1,6}\s+\S|^\s*\|.+\|\s*$|^\s*>\s*|https?://(?:www\.|m\.)?(?:youtu\.be/|youtube\.com/)\S|^\s*(?:[-*+•]|\d{1,3}[.)])\s+\S"
);

// 색 값(#333 색)과 순서(3번째)는 일 번호가 아니다
rx!(
    JOB_NO,
    r"(?<![\w&/=])(?:(일|작업|요청)\s*)?#\s?(\d{2,5})(?![A-Za-z0-9_]|\.\d)(?:\s*번)?(?:\s*(?:일|작업))?(?!\s*(?:색|컬러|번째))|(?<![\w#])(\d{2,5})\s*번\s*(?:일|작업|요청)"
);
rx!(WHICH, r"(앞|뒤|같은|이전|다음|끝난|그|이|새)\s*$");
rx!(PARTICLE, r"」\s+(에서|에게|으로|에|의|을|를|은|는|이|가|로|와|과|도)(?=[\s.,!?)]|$)");

/// 글에 든 일 번호(#493, 500번 일)를 그 일의 제목으로. 번호만으로는 무슨 일인지 모른다. 없는 일의 번호는 그대로 둔다.
pub fn titled(s: &Store, text: &str) -> String {
    if !has(&JOB_NO, text) {
        return text.into();
    }
    let named = sub(&JOB_NO, text, |c| {
        let no: i64 = grp(c, if c.get(2).is_some() { 2 } else { 3 }).parse().unwrap_or(0);
        let title = one_line(s.one("SELECT title FROM jobs WHERE id=?", [no]).unwrap_or_default().s("title"));
        if title.is_empty() {
            return grp(c, 0).into();
        }
        let which = c.get(1).filter(|w| has(&WHICH, &text[..w.start()])); // "앞 일 #493"의 "일"은 남긴다
        format!("{}「{}」", which.map_or(String::new(), |w| format!("{} ", w.as_str())), cut(&title, 24))
    });
    sub(&PARTICLE, &named, |c| format!("」{}", grp(c, 1)))
}

/// 보고의 글과 덩이에 든 것까지.
pub fn title_all(s: &Store, v: &mut Value) {
    match v {
        Value::String(t) => *t = titled(s, t),
        Value::Array(list) => list.iter_mut().for_each(|x| title_all(s, x)),
        Value::Object(map) => map.values_mut().for_each(|x| title_all(s, x)),
        _ => {}
    }
}

/// plop 의 말 한 줄에 화면이 그릴 글을 넣는다. asked 는 바로 앞에 사용자가 한 말(자리를 물었으면 파일 위치를 그대로 둔다).
pub fn dress(s: &Store, row: &mut Value, asked: &str) {
    let found = row.as_object_mut().and_then(|r| r.shift_remove(rich::FOUND));
    let Some(raw) = row["text"].as_str().map(|t| titled(s, t)) else { return };
    let places = asks_place(asked);
    row["text"] = json!(md_plain(&raw, places));
    if has(&RICH, &raw) {
        row["rich"] = json!(marked(&raw, places));
        let mut list: Vec<Value> = blocks(&raw, places, None).into_iter().take(MOST).collect();
        rich::links(&mut list);
        if let Some(found) = found {
            rich::fill(&mut list, &found);
        }
        row["blocks"] = json!(list);
    }
}

/// 제목·표·코드·목록·인용은 살리고 파일 위치와 태그만 다듬은 글.
fn marked(text: &str, places: bool) -> String {
    let (mut out, mut code) = (Vec::<String>::new(), false);
    for line in rich::flatten(&text.replace("\r\n", "\n")).split('\n') {
        let fence = has(&FENCE, line);
        code ^= fence;
        out.push(if fence || code || (line.contains('|') && has(&TABLE_SEP, line)) { line.trim_end().into() } else { rich_line(line, places) });
        // 빈 줄은 하나까지
        if !code && out.len() > 1 && out[out.len() - 2..].iter().all(String::is_empty) {
            out.pop();
        }
    }
    out.join("\n").trim().to_string()
}

fn rich_line(line: &str, places: bool) -> String {
    let say = |s: &str| inline_rich(s, places);
    if is_row(line) {
        return format!("| {} |", cells(line).into_iter().map(say).collect::<Vec<_>>().join(" | "));
    }
    let s = line.trim();
    if let Ok(Some(c)) = HEADING.captures(line) {
        let deep = s.len() - s.trim_start_matches('#').len();
        return format!("{} {}", &"###"[..deep.clamp(1, 3)], inline(grp(&c, 1), places).trim());
    }
    if has(&QUOTE, line) {
        let body = sub(&QUOTE, line, |_| String::new());
        return match CALLOUT.captures(body.trim()) {
            Ok(Some(c)) => format!("> [!{}] {}", grp(&c, 1), say(grp(&c, 2))),
            _ => format!("> {}", say(&body)),
        };
    }
    if let Ok(Some(c)) = BULLET.captures(line) {
        let mark = c.get(2).map_or(String::new(), |m| format!("[{}] ", m.as_str()));
        return format!("{}- {mark}{}", grp(&c, 1), say(grp(&c, 3)));
    }
    if let Ok(Some(c)) = NUMBERED.captures(line) {
        return format!("{}{}. {}", grp(&c, 1), grp(&c, 2), say(grp(&c, 3)));
    }
    say(line).trim_end().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::memory_store;
    use crate::util::st;

    fn dressed(text: &str, asked: &str) -> Value {
        let mut row = json!({"text": text});
        dress(&memory_store(), &mut row, asked);
        row
    }

    #[test]
    fn plain_words_stay_as_they_are() {
        assert_eq!(dressed("내일 세 시로 옮겼어요.", ""), json!({"text": "내일 세 시로 옮겼어요."}));
    }

    #[test]
    fn a_job_is_called_by_its_name() {
        let s = memory_store();
        s.x("INSERT INTO jobs(id,title,status,created) VALUES(493,'로그인 고치기','done',1)", []);
        assert_eq!(titled(&s, "일 #493 에서 이었어요. 500번 일은 없어요."), "「로그인 고치기」에서 이었어요. 500번 일은 없어요.");
        assert_eq!(titled(&s, "앞 일 #493 과 같은 #493 색"), "앞 일 「로그인 고치기」과 같은 #493 색");
    }

    #[test]
    fn a_table_keeps_its_shape_and_loses_its_places() {
        let d = dressed("## 비교한 것\n\n\n\n| 이름 | 파일 |\n|---|---|\n| **가** | `drafts/a.md` |\n\n1) 첫째\n```\n## 그대로\n```", "둘을 비교해 줘");
        assert_eq!(d["text"], "비교한 것\n\n이름 · 파일\n가 · 글\n\n1) 첫째\n## 그대로");
        assert_eq!(d["rich"], "## 비교한 것\n\n| 이름 | 파일 |\n|---|---|\n| **가** | 글 |\n\n1. 첫째\n```\n## 그대로\n```");
        let kinds: Vec<&str> = d["blocks"].as_array().unwrap().iter().map(|b| st(&b["t"])).collect();
        assert_eq!(&kinds[..2], ["h", "table"]);
    }

    #[test]
    fn a_place_stays_when_it_was_asked_for() {
        assert_eq!(dressed("`drafts/a.md` 에 있어요", "그 파일 어디에 있어?")["rich"], "`drafts/a.md` 에 있어요");
    }
}
