//! 결과 끝에 적은 로그인, 예약, 맡긴 하위 일도 Super 에서는 따로 묻지 않고 마지막 확인 한 장에 모인다.
use super::*;

const LOGIN: &str = "로그인: https://github.com/login | 저장소 열기";
const BOOK: &str = "예약: 매주 월요일 9시 | 지표 다시 보기";

/// 가짜 AI 가 이런 줄로 끝맺는 일들.
pub fn said(app: &A, job: i64, p: &str, px: &dyn Fn(&str), push: &dyn Fn(&str)) -> Option<String> {
    if p.contains("[맡긴 하위 일과 물음의 결과]") {
        push("kid2");
        return Some(format!("요약: 모두 마쳤어요\n{BOOK}"));
    }
    if p.contains("하위 일 기다리기") {
        push("kid1");
        app.store.set(&format!("left:{job}"), json!({"kids": [{"job": 0, "q": "표 만들기"}], "waits": []}));
        return Some("요약: 하위 일을 맡겼어요".into());
    }
    if p.contains("로그인만 남기기") {
        return Some(format!("요약: 거의 다 했어요\n{LOGIN}"));
    }
    if p.contains("예약만 남기기") {
        return Some(format!("요약: 다 했어요\n{BOOK}\n{BOOK}"));
    }
    if p.contains("모두 남기기") {
        px("53");
        push("all");
        return Some(format!("요약: 거의 다 했어요\n{LOGIN}\n{BOOK}"));
    }
    None
}

fn booked(s: &Shop) -> i64 {
    s.s().n("SELECT COUNT(*) FROM sched WHERE status='on'", [])
}

#[test]
fn a_login_and_a_schedule_ride_on_the_one_last_card() {
    let s = shop("super");
    let (id, t) = s.finished("모두 남기기");
    let (a, n) = (s.card(id), s.need(t));
    assert_eq!(rows(&a, "group"), ["원본에 합치기", "올리기", "예약 만들기"]);
    assert!(n["self"].to_string().contains("github.com") && a.s("what").contains("지표 다시 보기\n매주 월요일 9시"), "{n}\n{}", a.s("what"));
    assert!(s.s().job(id).unwrap().s("result_text").contains("내가 할 일: github.com 에 로그인하기 | 저장소 열기."));
    assert_eq!((s.ever(id), booked(&s)), (1, 0), "허락 전에는 만들지 않는다");
    assert_eq!(s.yes(&a, &[]).0, 200);
    s.idle(id);
    assert_eq!((booked(&s), s.sent(), s.css().contains("53px")), (1, vec!["all".to_string()], true));
    assert!(s.cards(id).is_empty() && !s.left(id), "{}", s.d.notes(id));
}

#[test]
fn a_schedule_alone_is_asked_once_and_not_again() {
    let s = shop("super");
    let (id, _) = s.finished("예약만 남기기");
    let a = s.card(id);
    assert_eq!((a.s("title"), rows(&a, "group").len()), ("예약을 만들까요?", 1), "같은 줄을 두 번 적어도 하나");
    let runs = s.d.fakes.calls().len();
    let (code, v) = s.yes(&a, &[]);
    assert_eq!((code, booked(&s), s.d.fakes.calls().len()), (200, 1, runs), "AI 를 다시 부르지 않는다: {v}");
    let j = s.s().job(id).unwrap();
    lastask::book(s.s(), &j, "매주 월요일 9시", "지표 다시 보기");
    assert!(!s.left(id), "이미 만든 것은 다시 적지 않는다");

    let (id, _) = s.finished("예약만 남기기");
    assert_eq!(s.answer(&s.card(id), json!({"allow": false})).0, 200);
    assert!(booked(&s) == 1 && s.cards(id).is_empty() && !s.left(id), "버리면 만들지 않는다");
}

#[test]
fn a_login_alone_is_left_as_my_part_without_a_card() {
    let s = shop("super");
    let (id, _) = s.finished("로그인만 남기기");
    let j = s.s().job(id).unwrap();
    assert!(s.cards(id).is_empty() && s.ever(id) == 0);
    assert_eq!(j.s("result_text").matches("내가 할 일: github.com 에 로그인하기").count(), 1, "{}", j.s("result_text"));
}

#[test]
fn the_last_card_waits_for_what_was_handed_down() {
    let s = shop("super");
    let (id, _) = s.finished("하위 일 기다리기");
    assert!(s.cards(id).is_empty() && s.left(id), "하위 일이 돌아올 때까지 여쭙지 않는다");
    (crate::agents::PIECE.tick)(&s.d.app);
    s.idle(id);
    let a = s.card(id);
    let all = rows(&a, "detail").join("\n");
    assert!(all.contains("main:kid1") && all.contains("main:kid2") && rows(&a, "group").contains(&"예약 만들기".to_string()), "{all}");
    assert_eq!((s.ever(id), booked(&s), s.sent().len()), (1, 0, 0));
}

#[test]
fn other_levels_keep_their_own_cards_for_a_login_and_a_schedule() {
    let s = shop("auto");
    let (id, _) = s.put("로그인만 남기기");
    s.idle(id);
    let all = s.cards(id);
    assert_eq!((all.len(), all[0].s("title")), (1, "저장소 열기에 로그인이 필요해요. 지금 열까요?"));
    assert!(!s.s().job(id).unwrap().s("result_text").contains("내가 할 일"));
    let (id, _) = s.put("예약만 남기기");
    s.idle(id);
    assert!(!s.cards(id).is_empty() && s.cards(id).iter().all(|a| a.s("title") == "'지표 다시 보기' 예약을 만들까요?"));
}
