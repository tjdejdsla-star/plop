//! 받아 둔 말의 시험.
use super::*;
use crate::store::memory_store;

fn store() -> Store {
    let s = memory_store();
    tables(&s);
    s
}

fn told(s: &Store, text: &str, why: &Why, ago: f64) -> Turn {
    let t = Turn { forced: false, ..open(s, &Line { text: text.into(), src: "hub".into(), ..Default::default() }) };
    add(s, &t, why, now() - ago);
    s.set_talk(t.reply, "받아 뒀어요.", true, false, None);
    t
}

/// 묶음을 보낸 것처럼 적고 새 답 자리를 준다.
fn sent(s: &Store) -> i64 {
    let g = order::groups(waiting(s)).remove(0);
    let reply = s.add_talk("hub", "", false, json!({"held_send": g.id}));
    s.x("UPDATE held SET state='sent', sent=?, updated=? WHERE grp=?", (reply, now(), g.id));
    reply
}

fn states(s: &Store) -> Vec<String> {
    s.q("SELECT state FROM held ORDER BY id", []).iter().map(|r| r.s("state").to_string()).collect()
}

#[test]
fn waiting_words_are_put_in_order_once() {
    let s = store();
    let limit = Why::Limit { ai: "Claude".into(), until: None };
    told(&s, "앱 화면 만들어 줘", &limit, 5000.0);
    told(&s, "https://a.kr/x 요약해 줘", &limit, 4000.0);
    told(&s, "https://a.kr/x", &Why::Join, 3000.0);
    told(&s, "10분 뒤 알려 줘", &limit, 2000.0);
    let said = arrange(&s, waiting(&s));
    assert_eq!(states(&s), ["wait", "wait", "merged", "skipped"]);
    let lines: Vec<&str> = said.lines().collect();
    assert_eq!(lines[0], "한도가 풀려서 대기 중이던 메시지 4개를 2묶음으로 정리했어요. 이 순서대로 할게요.");
    assert_eq!(lines[1..3], ["1. 「링크 요약해 줘」", "2. 「앱 화면 만들어 줘」"]);
    assert!(lines[4].starts_with("때가 지난 말 1개는 건너뛰었어요: 「10분 뒤 알려 줘」."), "{said}");
    assert!(waiting(&s).iter().all(|r| r.b("batch")));
}

#[test]
fn one_word_is_answered_without_a_notice() {
    let s = store();
    told(&s, "고래는 왜 물을 뿜어?", &Why::NoAi, 5.0);
    assert_eq!(arrange(&s, waiting(&s)), "");
}

#[test]
fn a_failed_answer_is_asked_again_three_times() {
    let s = store();
    told(&s, "고래는 왜 물을 뿜어?", &Why::NoAi, 5.0);
    for want in ["wait", "wait", "failed"] {
        let reply = sent(&s);
        settle(&s);
        assert_eq!(states(&s), ["sent"], "아직 답하는 중");
        s.set_talk(reply, "답하지 못했어요.", true, true, None);
        settle(&s);
        assert_eq!(states(&s), [want]);
    }
}

#[test]
fn an_answer_below_is_told_at_the_old_place() {
    let s = store();
    let t = told(&s, "고래는 왜 물을 뿜어?", &Why::NoAi, 5.0);
    let reply = sent(&s);
    s.set_talk(reply, "숨을 쉬는 거예요.", true, false, None);
    settle(&s);
    settle(&s);
    assert_eq!(states(&s), ["done"]);
    assert_eq!(s.one("SELECT text FROM talk WHERE id=?", [t.reply]).unwrap().s("text"), format!("받아 뒀어요.\n\n{BELOW}"));
}

#[test]
fn a_restart_keeps_what_was_cut() {
    let s = store();
    told(&s, "묻던 말", &Why::NoAi, 5.0);
    let reply = sent(&s);
    let cut = open(&s, &Line { text: "끊긴 말".into(), att: format!("{ATT_MARK}- 사진: 1.png"), ..Default::default() });
    s.set_talk(cut.reply, &format!("{CUT}. 다시 물어봐 주세요."), true, true, None);
    restore(&s);
    restore(&s);
    assert_eq!(states(&s), ["wait", "wait"]);
    assert!(s.one("SELECT id FROM talk WHERE id=?", [reply]).is_none(), "묻던 자리는 거둔다");
    assert_eq!(waiting(&s)[1].s("text"), format!("끊긴 말{ATT_MARK}- 사진: 1.png"));
}

#[test]
fn a_parcel_needs_its_own_numbers() {
    let of = |v: Value| parcel(&v).map(|p| p.len()).map_err(|b| b.msg);
    assert_eq!(of(json!([{"text": "하나", "at": 1.0, "rid": "phone-0001"}, {"text": "둘", "at": 2.0, "rid": "phone-0002"}])), Ok(2));
    assert!(of(json!([{"text": "하나", "rid": "phone-0001"}, {"text": "둘", "rid": "phone-0001"}])).is_err());
    assert!(of(json!([{"text": " "}])).is_err());
    assert!(of(json!([])).is_err());
}
