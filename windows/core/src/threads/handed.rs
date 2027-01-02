//! 다른 일이 맡기거나 물은 말과, 다른 스레드로 옮겼다는 말: 어디에서 왔고, 무엇을, 왜.
//! 저장된 글에 적힌 일 번호는 일하는 AI 가 따라가는 것이라 그대로 두고, 화면에 보일 때만 이름과 까닭으로 바꾼다.
use super::card::row;
use super::text::{asked, bubble, plain, rx};
use crate::permissions::plain::{named, reason, rows, stack};
use crate::prelude::*;

rx!(ASKED, r"(?s)^\[plop 일 #(\d+) 이 묻는 말\]\s*(.*)$");
rx!(GIVEN, r"(?s)^(.*?)\s*\(맡긴 곳: plop 일 #(\d+)\)\s*$");
rx!(BESIDE, r"(?s)^같은 스레드의 다른 일이 물었어\..*?물음: (.*?)(?:\s*\[그 일의 결과\].*)?$");

/// 맡기는 글 끝에 붙이는, 일하는 AI 에게만 주는 말
pub const SHORT: &str = "끝나면 맡긴 일이 이어받도록 결과를 짧고 분명하게 적어 줘.";
/// 카드에 보일 맡긴 말의 길이
const MOST: usize = 400;
/// 옮긴 줄에 넣을 이름의 길이. 아이폰은 그 줄을 두 줄까지만 보여, 이름이 길면 '옮겼어요' 가 잘린다
const NAME: usize = 24;

/// 다른 일에서 온 말 하나: 묻는 말인지, 보낸 일, 그 일이 한 말.
struct Word<'a> {
    asks: bool,
    from: i64,
    what: &'a str,
}

fn read(text: &str) -> Option<Word<'_>> {
    if let Some(c) = ASKED.captures(text) {
        return Some(Word { asks: true, from: c[1].parse().ok()?, what: c.get(2)?.as_str() });
    }
    let c = GIVEN.captures(text)?;
    let (from, what) = (c[2].parse().ok()?, c.get(1)?.as_str());
    let asks = BESIDE.captures(what).and_then(|c| c.get(1));
    Some(Word { asks: asks.is_some(), from, what: asks.map_or_else(|| what.trim_end_matches(SHORT).trim_end(), |q| q.as_str()) })
}

/// 화면에 보일 말: 한 덩이 글과, 이름표와 칸으로 그릴 조각들. 사람이 한 말에는 조각이 없다.
#[derive(Debug, PartialEq)]
pub struct Said {
    pub text: String,
    pub parts: Vec<Value>,
}

impl Said {
    pub fn own(text: String) -> Said {
        Said { text, parts: vec![] }
    }

    /// 답에 싣는다. 조각을 모르는 앱은 글을 그대로 보인다.
    pub fn on(self, mut it: Value, text: &str, parts: &str) -> Value {
        it[text] = json!(self.text);
        if !self.parts.is_empty() {
            it[parts] = json!(self.parts);
        }
        it
    }
}

/// 보낸 일의 이름과, 눌러서 열 스레드. 다른 스레드에서 왔으면 목록에 보이는 그 스레드의 이름을 쓴다.
fn origin(s: &Store, from: i64, here: Option<i64>) -> (String, Option<i64>) {
    let there = crate::turn::thread_of(s, from).filter(|t| Some(*t) != here).and_then(|t| row(s, t));
    let there = there.map(|t| (named(t.s("title")), t.i("id"))).filter(|(name, _)| !name.is_empty());
    match there {
        Some((name, id)) => (name, Some(id)),
        None => (s.job(from).map(|j| named(j.s("title"))).unwrap_or_default(), None),
    }
}

impl Word<'_> {
    /// 어디에서 왔나 / 질문이나 맡긴 일 / 이유. here 는 이 말이 보이는 스레드다.
    fn shown(&self, s: &Store, why: &str, what: &str, here: Option<i64>) -> Said {
        let (name, thread) = origin(s, self.from, here);
        let label = if self.asks { "질문" } else { "맡긴 일" };
        // 이름은 이름표로 따로 그려서, 뒤에 붙는 말도 따로 싣는다
        let say = if self.asks { "에서 물었어요" } else { "에서 맡겼어요" };
        let who = if name.is_empty() { format!("다른 일{say}") } else { format!("'{name}'{say}") };
        let mut from = json!({"as": "from", "text": who});
        if !name.is_empty() {
            (from["title"], from["say"]) = (json!(name), json!(say));
        }
        if let Some(id) = thread {
            from["thread"] = json!(id);
        }
        let why = reason(why, None);
        let mut parts = vec![from];
        if !why.is_empty() {
            parts.push(json!({"as": "why", "label": "이유", "text": why}));
        }
        parts.push(json!({"as": "text", "label": label, "text": what.trim()}));
        Said { text: stack(&[who, format!("{label}: {}", what.trim()), rows(&[("이유", &why)], "")]), parts }
    }
}

/// 다른 일에서 온 말이면 화면에 보일 모습으로. 아니면 None.
pub fn shown(s: &Store, text: &str, why: &str, here: Option<i64>) -> Option<Said> {
    read(&bubble(text)).map(|word| word.shown(s, why, word.what, here))
}

/// 내 자리의 말풍선(talk 한 줄)에 보일 말.
pub fn line(s: &Store, r: &Row) -> Said {
    let why = r.json("extra")["handed"]["why"].clone();
    shown(s, r.s("text"), st(&why), super::of(s, "talk", r.i("id"))).unwrap_or_else(|| Said::own(bubble(r.s("text"))))
}

/// 일 카드에 보일, 맡긴 말.
pub fn of_job(s: &Store, j: &Row) -> Said {
    let (text, id) = (asked(j.s("raw")), j.i("id"));
    match read(&text) {
        Some(word) => word.shown(s, &crate::agents::why(s, id), &head(word.what, MOST), super::of(s, "job", id)),
        None => Said::own(head(&text, MOST)),
    }
}

/// 맡긴 말만. 어느 일에서 왔는지와 일하는 AI 에게만 주는 말은 뗀다.
pub fn bare(text: &str) -> &str {
    read(text).map_or(text, |word| word.what)
}

/// 부탁을 옮긴 까닭의 갈래: 있던 스레드에 이어지는 일, 거기서 앞 일을 기다리는 일, 다른 프로젝트의 일, 하던 일과 다른 일
pub const NEXT: &str = "next";
pub const WAITS: &str = "waits";
pub const HOME: &str = "home";
pub const APART: &str = "apart";

/// 다른 스레드로 옮겼다는 한 줄. 까닭을 적기 전의 기록(why 가 빈 것)은 간 곳만 알린다.
pub fn moved(why: &str, title: &str, home: &str) -> String {
    let [title, home] = [title, home].map(|name| clip(&named(name), NAME));
    match why {
        _ if title.is_empty() => "이 부탁은 다른 스레드로 옮겼어요".into(),
        NEXT => format!("이 부탁은 '{title}'에 이어지는 일이라 그 스레드로 옮겼어요"),
        WAITS => format!("이 부탁은 '{title}'에서 앞 일이 끝나면 시작해요"),
        HOME if !home.is_empty() => format!("이 부탁은 '{home}'에 관한 일이라 '{title}' 스레드로 옮겼어요"),
        APART => format!("이 부탁은 하던 일과 달라서 '{title}' 스레드로 옮겼어요"),
        _ => format!("이 부탁은 '{title}' 스레드로 옮겼어요"),
    }
}

/// 다른 스레드로 간 말 바로 뒤에 놓는 줄: 왜, 어디로 갔는지. 보고 있는 스레드(here)로 온 것이면 없다.
pub fn gone(s: &Store, it: &Value, here: i64) -> Option<Value> {
    let at = &it["relocated"];
    let to = Some(int(&at["thread"])).filter(|to| *to > 0 && *to != here)?;
    let t = row(s, to)?;
    let title = plain(t.s("title"), Some(40));
    let text = moved(st(&at["why"]), &title, t.os("project").or(t.os("cand")).unwrap_or(""));
    let mut line = json!({"kind": "moved", "to": {"id": to, "title": title}, "text": text, "at": it["at"]});
    crate::result::lead::saved(&mut line, to);
    Some(line)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{memory_store, NewJob};
    use crate::testing::without_english;

    /// 숙소를 찾는 일 하나가 있는 저장소와 그 번호.
    fn store() -> (Store, i64) {
        let s = memory_store();
        let from = s.add_job(NewJob { title: "동선에 맞는 숙소 찾기".into(), raw: "숙소 찾기".into(), ..NewJob::default() });
        (s, from)
    }

    fn said(s: &Store, text: &str, why: &str) -> String {
        shown(s, text, why, None).unwrap().text
    }

    #[test]
    fn a_question_from_another_job_says_who_what_and_why() {
        let (s, from) = store();
        let text = format!("[plop 일 #{from} 이 묻는 말] 둘째 날 저녁에 어디에 있어요?");
        let want = "'동선에 맞는 숙소 찾기'에서 물었어요\n질문: 둘째 날 저녁에 어디에 있어요?\n이유: 걸어서 갈 거리에 숙소를 정하려고 해요.";
        assert_eq!(said(&s, &text, "걸어서 갈 거리에 숙소를 정하려고"), want);
        // 까닭을 적기 전의 기록은 아는 것만 보인다
        assert_eq!(said(&s, &text, ""), "'동선에 맞는 숙소 찾기'에서 물었어요\n질문: 둘째 날 저녁에 어디에 있어요?");
    }

    #[test]
    fn work_handed_over_says_who_what_and_why() {
        let (s, from) = store();
        let text = format!("취소 규정을 찾아 줘\n(맡긴 곳: plop 일 #{from}) (프로젝트: 가을 여행)");
        let want = "'동선에 맞는 숙소 찾기'에서 맡겼어요\n맡긴 일: 취소 규정을 찾아 줘\n이유: 취소가 되는 곳만 남기려고 해요.";
        assert_eq!(said(&s, &text, "취소가 되는 곳만 남기려고"), want);
        // 일하는 AI 에게만 주는 말은 보이지 않는다
        let left = format!("취소 규정을 찾아 줘 {SHORT}\n(맡긴 곳: plop 일 #{from})");
        assert_eq!(said(&s, &left, ""), "'동선에 맞는 숙소 찾기'에서 맡겼어요\n맡긴 일: 취소 규정을 찾아 줘");
    }

    #[test]
    fn a_question_to_a_job_beside_it_reads_as_a_question() {
        let (s, from) = store();
        let text = format!(
            "같은 스레드의 다른 일이 물었어. 아무것도 고치지 말고, 일 #7 '자료 찾기'의 결과를 바탕으로 답만 해 줘. 물음: 자료가 몇 개였나요? [그 일의 결과] 일곱 개예요.\n(맡긴 곳: plop 일 #{from})"
        );
        assert_eq!(said(&s, &text, ""), "'동선에 맞는 숙소 찾기'에서 물었어요\n질문: 자료가 몇 개였나요?");
        assert_eq!(bare(&text), "자료가 몇 개였나요?");
    }

    #[test]
    fn a_word_from_a_job_that_is_gone_still_reads_plainly() {
        let (s, _) = store();
        assert_eq!(said(&s, "[plop 일 #999 이 묻는 말] 어디예요?", ""), "다른 일에서 물었어요\n질문: 어디예요?");
        assert_eq!(said(&s, "찾아 줘\n(맡긴 곳: plop 일 #999)", ""), "다른 일에서 맡겼어요\n맡긴 일: 찾아 줘");
    }

    #[test]
    fn what_a_person_said_is_left_alone() {
        let (s, _) = store();
        for text in ["숙소를 찾아 줘", "[plop 일 이 묻는 말] 이 뭐예요?", "왜 '(맡긴 곳: plop 일 #1)' 이라고 떠요?"] {
            assert_eq!(shown(&s, text, "까닭", None), None, "{text}");
            assert_eq!(bare(text), text);
        }
    }

    #[test]
    fn the_reason_stays_when_the_work_is_long() {
        let (s, from) = store();
        let raw = format!("{}\n(맡긴 곳: plop 일 #{from})", "긴 부탁 ".repeat(300));
        let kid = s.add_job(NewJob { title: "긴 부탁".into(), raw, ..NewJob::default() });
        s.set(&format!("plop_job:{kid}"), json!({"parent": from, "why": "빠진 것이 없게 하려고"}));
        let said = of_job(&s, &s.job(kid).unwrap()).text;
        assert!(said.ends_with("\n이유: 빠진 것이 없게 하려고 해요.") && said.chars().count() < 480, "{said}");
    }

    #[test]
    fn a_word_from_another_thread_names_the_thread_it_opens() {
        let (s, from) = store();
        let [trip, stay] = ["가을 여행", "취소 규정"].map(|t| crate::threads::open(&s, None, t));
        crate::threads::attach(&s, "job", from, trip);
        let text = format!("찾아 줘\n둘 다 봐 줘\n(맡긴 곳: plop 일 #{from})");
        let there = shown(&s, &text, "비교하려고", Some(stay)).unwrap();
        assert_eq!(there.text, "'가을 여행'에서 맡겼어요\n맡긴 일: 찾아 줘\n둘 다 봐 줘\n이유: 비교하려고 해요.");
        assert_eq!(
            json!(there.parts),
            json!([
                {"as": "from", "text": "'가을 여행'에서 맡겼어요", "title": "가을 여행", "say": "에서 맡겼어요", "thread": trip},
                {"as": "why", "label": "이유", "text": "비교하려고 해요."},
                {"as": "text", "label": "맡긴 일", "text": "찾아 줘\n둘 다 봐 줘"},
            ])
        );
        // 보고 있는 스레드에서 온 말은 그 안의 어느 일인지 알린다
        let near = shown(&s, &text, "", Some(trip)).unwrap();
        assert_eq!((st(&near.parts[0]["title"]), &near.parts[0]["thread"], near.parts.len()), ("동선에 맞는 숙소 찾기", &Value::Null, 2));
    }

    #[test]
    fn a_line_says_why_the_request_moved() {
        assert_eq!(moved(NEXT, "가을 여행 짐", ""), "이 부탁은 '가을 여행 짐'에 이어지는 일이라 그 스레드로 옮겼어요");
        assert_eq!(moved(WAITS, "가을 여행 짐", "여행"), "이 부탁은 '가을 여행 짐'에서 앞 일이 끝나면 시작해요");
        assert_eq!(moved(HOME, "간판 바꾸기", "가게"), "이 부탁은 '가게'에 관한 일이라 '간판 바꾸기' 스레드로 옮겼어요");
        assert_eq!(moved(APART, "간판 바꾸기", ""), "이 부탁은 하던 일과 달라서 '간판 바꾸기' 스레드로 옮겼어요");
        assert_eq!(moved("", "간판 바꾸기", "가게"), "이 부탁은 '간판 바꾸기' 스레드로 옮겼어요", "까닭을 적기 전의 기록");
        let long = moved(NEXT, "가을 신메뉴 사진을 누리집 첫 화면에 크게 올리고 값 고치기", "");
        assert_eq!(long, "이 부탁은 '가을 신메뉴 사진을 누리집 첫 화면에 크게…'에 이어지는 일이라 그 스레드로 옮겼어요", "폰의 두 줄 안에 끝까지 들어간다");
    }

    #[test]
    fn every_line_reads_in_english() {
        let s = memory_store();
        let from = s.add_job(NewJob { title: "Find a stay".into(), raw: "Find a stay".into(), ..NewJob::default() });
        let mut all = vec![
            said(&s, &format!("[plop 일 #{from} 이 묻는 말] Where?"), "to stay close"),
            said(&s, &format!("Look it up\n(맡긴 곳: plop 일 #{from})"), "to stay close"),
            said(&s, "[plop 일 #999 이 묻는 말] Where?", ""),
            said(&s, "Look it up\n(맡긴 곳: plop 일 #999)", ""),
        ];
        // 화면은 이름표와 그 옆의 말을 따로 그린다
        all.extend(["에서 물었어요", "에서 맡겼어요", "이유", "질문", "맡긴 일"].map(String::from));
        for why in [NEXT, WAITS, HOME, APART, ""] {
            let line = moved(why, "Packing", "Trip");
            all.extend([format!("{line}."), line]);
        }
        assert_eq!(without_english(&all), Vec::<String>::new());
    }
}
