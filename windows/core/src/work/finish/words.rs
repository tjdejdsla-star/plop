//! 완주하는 AI 들에게 건네는 말(prompts/finish.md)과, 그 답에서 읽는 것.
use super::book::Book;
use crate::prompts;
use crate::result::plain::inline;
use crate::threads::text::rx;
use crate::util::*;
use regex::Captures;

rx!(SLOT, r"\{(\w+)\}");
rx!(SUMMARY, r"(?m)^[ \t]*요약\s*[:：]");
// 끝맺는 줄 뒤에 올 수 있는 줄: 빈 줄, 울타리, [제목], "이름:", 목록
rx!(END_ROW, r"^\s*(?:$|```|-{3,}\s*$|\[[^\]]+\]|[가-힣][가-힣 ]{0,11}[:：]|(?:[-*•]|\d+[.)])\s+\S)");
// plop 에게만 하는 말
rx!(SIGNS, r"(?m)^[ \t]*(?:\[(?:단계\s*\d+|검토|보고)\]|\[이어 계획\].*|(?:틀린 기준|고친 것)\s*[:：].*)[ \t]*$\n?");
rx!(WRONG, r"(?m)^\s*틀린 기준\s*[:：]\s*(\d+)");
rx!(NOTHING, r"(?m)^\s*고친 것\s*[:：]\s*없");

/// finish.md 의 덩이 하나에 말을 채운다. 채운 말 속의 {…} 는 다시 채우지 않는다.
pub fn say(part: &str, put: &[(&str, &str)]) -> String {
    let fill = |c: &Captures<'_>| put.iter().find(|p| p.0 == &c[1]).map_or(c[0].to_string(), |p| p.1.to_string());
    SLOT.replace_all(&prompts::part("finish.md", part), fill).into_owned()
}

/// 번호를 붙인 기준들. 하신 말씀은 바로 위에 원문이 있어 되풀이하지 않는다. how 면 앞서 해 본 것까지.
pub fn crits(b: &Book, only: Option<&[String]>, how: bool) -> String {
    let rows = b.rows();
    let picked = rows.iter().filter(|r| only.is_none_or(|k| k.iter().any(|k| k == r.key)));
    let line = |r: &super::book::Line<'_>| {
        let what = if r.key == "0" { "사용자의 말에 든 것이 빠짐없이 되고, 원래 되던 것이 그대로다".into() } else { one_line(r.text) };
        let seen = match b.why.get(r.key) {
            _ if !how => String::new(),
            Some(w) => format!("\n   해 보니: {}", w.how),
            None => "\n   방금 새로 하신 말씀이라 아직 하지 않았다.".into(),
        };
        format!("{}. {what}{seen}", r.no)
    };
    picked.map(line).collect::<Vec<_>>().join("\n")
}

/// 답의 첫 문장. 먼저 보여 주는 요약으로 쓴다. 꾸밈은 자르기 전에 걷는다: 링크가 가운데서 잘리면 주소 조각이 글로 보인다.
pub fn first(text: &str) -> String {
    let line = text.lines().map(|l| inline(l.trim_matches([' ', '#', '*', '-', '>', '`']), true)).find(|l| !l.is_empty()).unwrap_or_default();
    let ends = |(i, c): (usize, char)| (".!?。".contains(c) && line[i + c.len_utf8()..].starts_with(char::is_whitespace)).then_some(i + c.len_utf8());
    head(&line[..line.char_indices().find_map(ends).unwrap_or(line.len())], 160)
}

/// 답 → (본문, 끝맺는 줄). 끝맺는 줄은 마지막 "요약:" 부터다. 그 뒤에 다른 글이 더 있으면 본문 속의 요약이다.
pub fn split(text: &str) -> (String, String) {
    let at = SUMMARY.find_iter(text).last().map_or(text.len(), |m| m.start());
    let ends = &text[at..];
    if ends.lines().all(|l| END_ROW.is_match(l)) {
        (text[..at].trim().into(), ends.trim().into())
    } else {
        (text.trim().into(), String::new())
    }
}

/// plop 에게만 하는 말을 뺀 답.
pub fn plain(text: &str) -> String {
    SIGNS.replace_all(text, "").trim().to_string()
}

/// 사람에게 전하는 글이면 그 표시를 앞에 단다. 결과 화면이 그 글을 그대로 보인다.
pub fn marked(said: &str, told: bool) -> String {
    format!("{}{said}", if told { "[보고]\n" } else { "" })
}

/// 고친 것이 없다고 했나.
pub fn untouched(text: &str) -> bool {
    NOTHING.is_match(text)
}

/// 만드는 AI 가 틀렸다고 한 기준의 번호들.
pub fn wrong(text: &str) -> Vec<usize> {
    WRONG.captures_iter(text).filter_map(|c| c[1].parse().ok()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_put_in_is_not_filled_again() {
        let said = say("circle", &[("what", "echo {crits}")]);
        assert!(said.contains("(echo {crits})"), "{said}");
        assert!(say("way", &[("n", "2")]).contains("{tries}"), "채우지 않은 자리는 그대로");
    }

    #[test]
    fn the_first_sentence_is_the_summary() {
        assert_eq!(first("\n## **장바구니를 고쳤어요.** 이제 0.5초예요."), "장바구니를 고쳤어요.");
        assert_eq!(first("- 값은 1.5배예요. 둘째 문장"), "값은 1.5배예요.");
        assert_eq!(first("  \n\n"), "");
        let far = "/Users/a/".to_string() + &"먼곳/".repeat(60);
        assert_eq!(
            first(&format!("![표지]({far}a.png)\n[더하기.py]({far}더하기.py)로 더한 **107**을 [합계.txt]({far}합계.txt)에 적었어요.")),
            "더하기.py로 더한 107을 합계.txt에 적었어요."
        );
    }

    #[test]
    fn the_end_lines_are_cut_off_the_answer() {
        assert_eq!(
            split("본문\n\n요약: 했어요\n바뀐 것: 가 → 나\n- 둘째\n파일: 없음"),
            ("본문".into(), "요약: 했어요\n바뀐 것: 가 → 나\n- 둘째\n파일: 없음".into())
        );
        let inside = "요약: 회의 내용\n이번 주에는 두 가지를 정했어요";
        assert_eq!(split(inside), (inside.into(), String::new()), "본문 속의 요약");
        assert_eq!(split("끝맺는 줄이 없는 글").1, "");
    }

    #[test]
    fn words_for_plop_are_read_and_taken_out() {
        let t = "[단계 2]\n버튼을 고쳤어요.\n틀린 기준: 3 | 말씀과 달라요\n고친 것: 없음";
        assert_eq!((plain(t).as_str(), wrong(t), untouched(t)), ("버튼을 고쳤어요.", vec![3], true));
    }
}
