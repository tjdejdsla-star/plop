//! 답에 적힌 스레드 이름을 누르는 이름표로. 화면이 names=1 로 부르면 이름을 [이름](plop:thread/번호) 로 바꾸어 준다.
//! 흔한 낱말 하나뿐인 이름("장부")은 이름으로 적은 것이 분명할 때만 바꾼다: 묶음표나 굵은 글씨 안, 줄의 맨 앞에서 쌍점 앞.
use super::text::key;
use crate::prelude::*;
use crate::result::blocks::blocks;

/// 이만큼(글자) 길고 띄어쓰기가 있는 이름은 글 가운데 있어도 이름으로 본다.
const PLAIN: usize = 5;
const PAIRS: [(&str, &str); 6] = [("「", "」"), ("『", "』"), ("“", "”"), ("‘", "’"), ("\"", "\""), ("'", "'")];

/// 이 프로젝트의 스레드 이름. 긴 이름부터, 같은 이름은 새것 하나만.
pub fn titles(s: &Store, room: &str) -> Vec<(i64, String)> {
    let sql = "SELECT id, title FROM threads WHERE deleted_at IS NULL AND REPLACE(LOWER(IFNULL(project,'')),' ','')=? ORDER BY LENGTH(title) DESC, id DESC";
    let mut out: Vec<(i64, String)> = s.q(sql, [key(room)]).iter().map(|t| (t.i("id"), t.s("title").trim().to_string())).collect();
    out.retain(|(_, t)| t.chars().count() > 1 && !t.contains(['[', ']', '|', '`', '*', '\n']));
    out.dedup_by(|a, b| a.1 == b.1);
    out
}

/// 답 하나의 덩이마다 이름을 바꾼다. 꾸밈이 없어 덩이가 없던 답은 이름이 있을 때만 덩이를 만든다.
pub fn link(it: &mut Value, names: &[(i64, String)]) {
    let had = it["blocks"].is_array();
    let mut list = if had { it["blocks"].take() } else { json!(blocks(st(&it["text"]), true, None)) };
    let mut found = false;
    for b in list.as_array_mut().into_iter().flatten() {
        match st(&b["t"]) {
            "p" | "li" | "h" | "quote" | "callout" => found |= put(&mut b["text"], names),
            "table" => b["rows"].as_array_mut().into_iter().flatten().filter_map(Value::as_array_mut).flatten().for_each(|c| found |= put(c, names)),
            _ => {}
        }
    }
    if had || found {
        it["blocks"] = list;
    }
}

fn put(v: &mut Value, names: &[(i64, String)]) -> bool {
    let Some(text) = v.as_str() else { return false };
    let new = named(text, names);
    let changed = new != text;
    if changed {
        *v = json!(new);
    }
    changed
}

/// 글 한 덩이. 이름마다 처음 나온 자리 하나만 바꾼다.
fn named(text: &str, names: &[(i64, String)]) -> String {
    let mut out = text.to_string();
    for (id, title) in names {
        let Some((from, to)) = place(&out, title) else { continue };
        out.replace_range(from..to, &format!("[{title}](plop:thread/{id})"));
    }
    out
}

/// 이름으로 적힌 자리. 묶음표로 싸였으면 묶음표까지.
fn place(text: &str, title: &str) -> Option<(usize, usize)> {
    let long = title.contains(' ') && title.chars().count() >= PLAIN;
    text.match_indices(title).find_map(|(at, _)| {
        let end = at + title.len();
        let (before, after) = (&text[..at], &text[end..]);
        let cut_off = title.ends_with(|c: char| c.is_ascii_alphanumeric()) && after.starts_with(|c: char| c.is_ascii_alphanumeric()); // 영어 낱말의 가운데
        if cut_off || inside(before, after) {
            return None;
        }
        if let Some((l, r)) = PAIRS.iter().find(|(l, r)| before.ends_with(l) && after.starts_with(r)) {
            return Some((at - l.len(), end + r.len()));
        }
        let bold = before.ends_with("**") && after.starts_with("**");
        let first = before.trim().is_empty() && (after.trim().is_empty() || after.trim_start().starts_with([':', '：']));
        let apart = !before.chars().next_back().is_some_and(char::is_alphanumeric);
        (bold || first || long && apart).then_some((at, end))
    })
}

/// 이미 링크나 코드의 안인가.
fn inside(before: &str, after: &str) -> bool {
    let open = |l: char, r: char| before.rfind(l).is_some_and(|i| !before[i..].contains(r));
    before.matches('`').count() % 2 == 1 || open('[', ']') && after.contains("](") || before.rfind("](").is_some_and(|i| !before[i..].contains(')'))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names() -> Vec<(i64, String)> {
        vec![(7, "메뉴판 새로 쓰기".into()), (3, "간판 고치기".into()), (4, "장부".into())]
    }

    #[test]
    fn a_name_is_linked_where_it_is_written_as_a_name() {
        let say = |t: &str| named(t, &names());
        assert_eq!(say("간판 고치기: 지금 만들어요"), "[간판 고치기](plop:thread/3): 지금 만들어요");
        assert_eq!(say("「장부」는 끝났고 메뉴판 새로 쓰기는 남았어요"), "[장부](plop:thread/4)는 끝났고 [메뉴판 새로 쓰기](plop:thread/7)는 남았어요");
        assert_eq!(say("**장부**: 합계"), "**[장부](plop:thread/4)**: 합계");
    }

    #[test]
    fn a_common_word_a_link_and_code_stay_as_they_are() {
        for t in ["오늘 장부를 폈어요", "[간판 고치기](https://a.com/b)", "`간판 고치기` 를 쳐요", "새간판 고치기", "Fix the signs"]
        {
            let names = [names(), vec![(9, "Fix the sign".into())]].concat();
            assert_eq!(named(t, &names), t);
        }
    }

    #[test]
    fn a_plain_answer_gets_blocks_only_when_a_name_is_in_it() {
        let mut it = json!({"text": "간판 고치기부터 해요"});
        link(&mut it, &names());
        assert_eq!(it["blocks"], json!([{"t": "p", "text": "[간판 고치기](plop:thread/3)부터 해요"}]));
        let mut it = json!({"text": "좋아요"});
        link(&mut it, &names());
        assert!(it["blocks"].is_null());
    }
}
