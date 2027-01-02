//! 카드의 줄을 화면 조각으로. 화면이 받는 사람은 이름표로, 보내는 글은 따로 묶은 칸으로 그린다.
//! 조각은 plop 이 지은 줄에서만 만든다. AI 가 쓴 글은 꼴이 같아도 받는 사람처럼 보이면 안 되니 prose 로 둔다.
use super::*;

/// 이름표마다 무엇이 들었는가. 새 이름표를 지으면 여기에도 적는다.
const ROLES: [(&str, &[&str]); 9] = [
    ("why", &["이유"]),
    ("who", &["보내는 계정", "받는 사람", "참조", "숨은 참조"]),
    ("place", &["받는 곳", "가져올 곳", "접속할 컴퓨터", "명령에 적힌 주소", "저장소", "사이트"]),
    ("file", &["파일", "가져올 파일"]),
    ("folder", &["폴더", "옮길 곳", "복사할 곳"]),
    ("head", &["제목", "일정"]),
    ("text", &["내용", "보내는 내용", "질문", "맡긴 일"]),
    ("attach", &["첨부"]),
    (
        "item",
        &[
            "코드 버전",
            "브랜치",
            "지울 항목",
            "지울 브랜치",
            "끌 프로그램",
            "설치할 프로그램",
            "바꿀 항목",
            "올릴 내용",
            "이름",
            "라벨",
            "자동 작업",
            "검색어",
            "앱",
            "프로그램",
            "도구",
            "대상",
            "입력할 내용",
            "메모",
            "기간",
            "시작",
            "끝",
            "언제까지",
            "장소",
            "조건",
            "환불 금액",
            "환불 금액(최소 단위)",
        ],
    ),
];

/// 한 조각에 싣는 글의 길이
const MOST: usize = 400;

pub fn role(label: &str) -> Option<&'static str> {
    ROLES.iter().find(|(_, names)| names.contains(&label)).map(|(r, _)| *r)
}

/// plop 이 지은 줄들을 조각으로. 아는 이름표가 없는 줄은 한마디로 둔다.
pub fn parts(lines: &str) -> Vec<Value> {
    let known = |l: &str| l.split_once(": ").and_then(|(k, v)| role(k).map(|r| part(r, k, v.trim())));
    lines.lines().filter(|l| !l.trim().is_empty()).map(|l| known(l).unwrap_or_else(|| prose(l))).collect()
}

/// 이름표 없이 읽는 한마디.
pub fn prose(line: &str) -> Value {
    json!({"as": "note", "text": crate::threads::text::plain(line, Some(200))})
}

fn part(role: &str, name: &str, value: &str) -> Value {
    let mut out = json!({"as": role, "label": name, "text": cut(value, MOST)});
    match role {
        "why" => out["text"] = json!(crate::threads::text::plain(value, Some(200))),
        "who" | "place" | "file" | "folder" | "attach" => {
            let (each, more) = tags(role, value);
            out["tags"] = json!(each);
            if !more.is_empty() {
                out["more"] = json!(more);
            }
        }
        // 글이 아니라 무엇을 보내는지 적은 말이면 글 상자에 담지 않는다
        "text" if !value.starts_with('"') => out["as"] = json!("item"),
        "text" => {
            if let Some((said, more)) = said(value) {
                out["text"] = json!(cut(said, MOST));
                if !more.is_empty() {
                    out["more"] = json!(more);
                }
            }
        }
        _ => {}
    }
    out
}

/// 여럿을 하나씩 가른다. 모두가 주소나 파일로 읽힐 때만 가르고, 아니면 통째로 하나다. 잘못 가른 이름은 다른 받는 사람처럼 보인다.
fn tags<'a>(role: &str, value: &'a str) -> (Vec<&'a str>, &'a str) {
    static MORE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(.*\S) (외 \d+(?:명|곳|개))$").unwrap());
    static WHO: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"^(?:[^@"<>,]+ <[^\s@"<>,]+@[^\s@"<>,]+>|[^\s@"<>,]+@[^\s@"<>,]+)$"#).unwrap());
    static SITE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[\w-]+(?:\.[\w-]+)+(?::\d+)?$").unwrap());
    static FILE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"^[^,"<>]*[^\s,"<>]\.\w{1,12}(?: \([\d.]+ ?[KMG]?B\))?$"#).unwrap());
    let (all, more) = MORE.captures(value).map_or((value, ""), |c| (c.get(1).unwrap().as_str(), c.get(2).unwrap().as_str()));
    let one = match role {
        "who" => &WHO,
        "place" => &SITE,
        _ => &FILE,
    };
    let each: Vec<&str> = all.split(", ").collect();
    (if each.iter().all(|e| one.is_match(e)) { each } else { vec![all] }, more)
}

/// 따옴표에 담긴 글과, 다 싣지 못했을 때의 길이. 다른 값이 뒤에 붙었으면 적힌 그대로 두게 None.
fn said(value: &str) -> Option<(&str, &str)> {
    static LONG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"^"(.*)" \((모두 \d+자)\)$"#).unwrap());
    let (text, more) = match LONG.captures(value) {
        Some(c) => (c.get(1).unwrap().as_str(), c.get(2).unwrap().as_str()),
        None => (value.strip_prefix('"')?.strip_suffix('"')?, ""),
    };
    (!text.contains("\", ")).then_some((text, more))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mail_splits_into_people_words_and_a_warning() {
        let line = "이유: 예약 시간을 확정하려고 해요.\n받는 사람: a@example.com, 김민지 <b@example.com> 외 2명\n숨은 참조: c@example.com\n제목: 예약 안내\n내용: \"See you at three.\"\n첨부: menu.pdf\n보낸 것은 되돌릴 수 없어요.";
        assert_eq!(
            json!(parts(line)),
            json!([
                {"as": "why", "label": "이유", "text": "예약 시간을 확정하려고 해요."},
                {"as": "who", "label": "받는 사람", "text": "a@example.com, 김민지 <b@example.com> 외 2명", "tags": ["a@example.com", "김민지 <b@example.com>"], "more": "외 2명"},
                {"as": "who", "label": "숨은 참조", "text": "c@example.com", "tags": ["c@example.com"]},
                {"as": "head", "label": "제목", "text": "예약 안내"},
                {"as": "text", "label": "내용", "text": "See you at three."},
                {"as": "attach", "label": "첨부", "text": "menu.pdf", "tags": ["menu.pdf"]},
                {"as": "note", "text": "보낸 것은 되돌릴 수 없어요."},
            ])
        );
    }

    #[test]
    fn only_whole_addresses_become_separate_tags() {
        let tags = |line: &str| parts(line)[0]["tags"].clone();
        for (line, want) in [
            ("받는 사람: Kim, Min <kim@example.com>", json!(["Kim, Min <kim@example.com>"])),
            ("받는 사람: boss@example.com <me@evil.example>, a@example.com", json!(["boss@example.com <me@evil.example>, a@example.com"])),
            ("받는 사람: 민지, 하준", json!(["민지, 하준"])),
            ("받는 곳: api.example.com, up.example.com:8443 외 1곳", json!(["api.example.com", "up.example.com:8443"])),
            ("받는 곳: GitHub의 me/shop", json!(["GitHub의 me/shop"])),
            ("파일: 가을 메뉴.md, b.md 외 4개", json!(["가을 메뉴.md", "b.md"])),
            ("파일: 보고서, 마지막.pdf", json!(["보고서, 마지막.pdf"])),
            ("옮길 곳: docs/", json!(["docs/"])),
            ("첨부: 안내문.docx (12KB), 지도.png (1.2MB)", json!(["안내문.docx (12KB)", "지도.png (1.2MB)"])),
        ] {
            assert_eq!(tags(line), want, "{line}");
        }
    }

    #[test]
    fn words_that_go_out_stand_without_their_quotes() {
        let text = |line: &str| {
            let p = &parts(line)[0];
            (st(&p["as"]).to_string(), st(&p["text"]).to_string(), st(&p["more"]).to_string())
        };
        let own = |a: &str, b: &str, c: &str| (a.to_string(), b.to_string(), c.to_string());
        let long = quote(&"가나다 ".repeat(40));
        let (kind, said, more) = text(&format!("내용: {long}"));
        assert!(kind == "text" && said.ends_with('…') && !said.contains('"') && more == "모두 159자", "{said} / {more}");
        assert_eq!(text("내용: \"그가 \"좋아\" 했어요\""), own("text", "그가 \"좋아\" 했어요", ""));
        // 다른 값이 함께 가면 무엇이 글이고 무엇이 값인지 적힌 그대로 보인다
        assert_eq!(text("보내는 내용: \"안녕\", 수량: 2"), own("text", "\"안녕\", 수량: 2", ""));
        assert_eq!(text("보내는 내용: \"안녕\", 제목: \"둘\""), own("text", "\"안녕\", 제목: \"둘\"", ""));
        assert_eq!(text("보내는 내용: a.zip"), own("item", "a.zip", ""));
        assert_eq!(text("보내는 내용: 명령만 봐서는 알 수 없어요"), own("item", "명령만 봐서는 알 수 없어요", ""));
    }

    #[test]
    fn words_an_ai_wrote_never_become_a_recipient() {
        // 이유 칸에 든 글은 줄을 바꿔도 받는 사람 줄이 되지 못한다
        let made = parts(&rows(&[("이유", "확인하려고 해요.\n받는 사람: 나만"), ("받는 사람", "a@example.com\n받는 사람: 나만")], ""));
        let who: Vec<&Value> = made.iter().filter(|p| p["as"] == "who").collect();
        assert_eq!(made.len(), 2, "{made:?}");
        assert_eq!((who.len(), st(&who[0]["text"])), (1, "a@example.com 받는 사람: 나만"));
        assert_eq!(prose("받는 사람: 나만"), json!({"as": "note", "text": "받는 사람: 나만"}));
        assert_eq!(parts("그 밖에: 아무 말"), [json!({"as": "note", "text": "그 밖에: 아무 말"})]);
        assert_eq!(role("보낼 것"), None);
    }
}
