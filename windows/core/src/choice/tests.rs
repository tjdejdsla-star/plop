use super::*;
use crate::store::memory_store;
use crate::store::NewJob;

fn store_with_job() -> (Store, i64) {
    let s = memory_store();
    let j = s.add_job(NewJob { raw: "설정 정리".into(), title: "설정 정리".into(), ..NewJob::default() });
    (s, j)
}

fn asked(s: &Store, job: i64, more: Value) -> i64 {
    let mut d = json!({"q": "어디로 옮길까요", "options": [{"label": "계정", "does": "계정 화면에 둬요"}, {"label": "일반"}], "rec": 1});
    for (k, v) in more.as_object().into_iter().flatten() {
        d[k] = v.clone();
    }
    create(s, job, &Question::of(&d, "mcp")).unwrap()
}

#[test]
fn a_question_needs_two_different_choices() {
    let (s, j) = store_with_job();
    let one = json!({"q": "어디로?", "options": ["가", "가"]});
    assert!(create(&s, j, &Question::of(&one, "mcp")).is_err());
    let none = json!({"options": ["가", "나"]});
    assert!(create(&s, j, &Question::of(&none, "mcp")).is_err());
}

#[test]
fn putting_the_work_off_is_never_the_choice_to_take() {
    let (s, j) = store_with_job();
    let rec = |list: Value| {
        let id = asked(&s, j, json!({"q": format!("{list} 가운데 어느 것?"), "options": list, "rec": 0}));
        s.ask(id).unwrap().json("more")["rec"].clone()
    };
    assert_eq!(rec(json!(["나중에 하기", "지금 고치기"])), 1);
    assert_eq!(rec(json!(["그만두기", "안 할래요"])), 0, "모두 미루는 것이면 고른 대로 둔다");
    assert_eq!(rec(json!(["취향대로 고르기", "그대로 두기"])), 0);
}

#[test]
fn the_same_question_is_one_card() {
    let (s, j) = store_with_job();
    assert_eq!(asked(&s, j, json!({})), asked(&s, j, json!({})));
    let a = s.ask(asked(&s, j, json!({}))).unwrap();
    assert_eq!(a.s("title"), "어디로 옮길까요?");
    assert_eq!(a.s("what"), "1. 계정 · 계정 화면에 둬요\n2. 일반");
    assert!(!a.b("blocking"));
}

#[test]
fn an_answer_is_kept_and_seen_once() {
    let (s, j) = store_with_job();
    let id = asked(&s, j, json!({}));
    assert_eq!(state(&s, id, false)["status"], "pending");
    assert!(answer(&s, id, &Reply::Pick(0), "card"));
    assert!(!answer(&s, id, &Reply::Pick(1), "card"), "두 번 답할 수 없다");
    let v = state(&s, id, true);
    assert_eq!((v["status"].as_str(), v["pick"].as_i64(), v["label"].as_str()), (Some("answered"), Some(0), Some("계정")));
    assert!(s.ask(id).unwrap().json("more")["acked"].is_number());
}

#[test]
fn a_question_outlives_its_job_unless_the_job_was_stopped() {
    let (s, j) = store_with_job();
    let id = asked(&s, j, json!({}));
    assert!(!s.decide(id, true, None), "허용으로는 닫히지 않는다");
    s.update_job(j, json!({"status": "done"}));
    s.cancel_asks_of(j);
    assert_eq!(s.ask(id).unwrap().s("status"), "pending", "끝난 뒤에도 답할 수 있다");
    s.update_job(j, json!({"status": "canceled"}));
    s.cancel_asks_of(j);
    let a = s.ask(id).unwrap();
    assert_eq!((a.s("status"), a.s("note")), ("expired", STOPPED));
}

#[test]
fn the_card_of_a_thread_shows_every_choice() {
    let (s, j) = store_with_job();
    let need = need_of(&s.ask(asked(&s, j, json!({"why": "덜 놀라요"}))).unwrap());
    assert_eq!(need["form"], "choose");
    assert_eq!(need["acts"][0]["sub"], "계정 화면에 둬요");
    assert_eq!(need["acts"][1]["rec"], true);
    assert_eq!(need["acts"][1]["call"]["body"], json!({"pick": 1}));
    assert_eq!(need["note"], "덜 놀라요");
}

#[test]
fn whether_to_do_it_is_two_buttons_with_doing_it_first() {
    let pair = |names: &[&str], rec: i64| yes_no(&json!({"rec": rec, "options": names.iter().map(|n| json!({"label": n})).collect::<Vec<_>>()}));
    assert_eq!(
        (pair(&["나중에", "지금 올리기"], 1), pair(&["No", "Yes, send it"], 1), pair(&["예약 만들기", "만들지 않기"], 0)),
        (Some((1, 0)), Some((1, 0)), Some((0, 1)))
    );
    let kept = [
        (vec!["보내기", "보내지 않기"], 1),
        (vec!["파란 배경", "검은 배경"], 0),
        (vec!["Notes app", "Files app"], 0),
        (vec!["구독 유지", "구독 취소"], 0),
        (vec!["보내기", "고쳐서 보내기", "보내지 않기"], 0),
    ];
    for (names, rec) in kept {
        assert_eq!(pair(&names, rec), None, "{names:?}");
    }
    let (s, j) = store_with_job();
    let options = json!([{"label": "만들지 않기", "does": "카드를 내려요."}, {"label": "예약 만들기", "does": "월요일마다 해요."}]);
    let need = need_of(&s.ask(asked(&s, j, json!({"options": options, "rec": 1}))).unwrap());
    assert!(need["form"].is_null() && need["acts"][0]["sub"].is_null(), "{need}");
    assert_eq!(
        (&need["acts"][0]["label"], &need["acts"][0]["call"]["body"], &need["note"]),
        (&json!("예약 만들기"), &json!({"pick": 1}), &json!("월요일마다 해요."))
    );
}

#[test]
fn the_followup_says_what_was_chosen() {
    let m =
        json!({"say": "어디로 옮길까요?", "options": [{"label": "계정", "does": "계정 화면에 둬요"}, {"label": "일반", "does": ""}], "rec": 1, "picked": 0});
    let t = carry::followup_text(&m);
    assert!(t.contains("'계정'을 골랐어요 (계정 화면에 둬요).") && t.contains("추천안 '일반'"), "{t}");
    let m = json!({"say": "어디로?", "options": [{"label": "가"}, {"label": "나"}], "rec": 0, "words": "다른 데"});
    assert!(carry::followup_text(&m).contains("보기 대신 이렇게 답했어요: 다른 데"));
}

#[test]
fn a_line_in_the_result_becomes_a_card() {
    let (s, j) = store_with_job();
    let text = "다 했어요.\n고르기: {\"q\": \"색을 고를까요\", \"options\": [\"파랑\", \"초록\"], \"rec\": 0}\n";
    assert_eq!(carry::from_result(&s, j, text), 1);
    assert_eq!(carry::from_result(&s, j, "고르기: 없음"), 0);
}

#[test]
fn card_extra_is_short() {
    let m = json!({"yes_label": "아주아주 긴 단추 이름이에요", "no_label": " ", "brief": [{"k": "할 일", "v": "가"}, {"k": "빈 줄", "v": ""}]});
    let got: Map<String, Value> = card_extra(&m).into_iter().collect();
    assert_eq!(got["yes_label"].as_str().unwrap().chars().count(), 12);
    assert!(!got.contains_key("no_label"));
    assert_eq!(got["brief"], json!([{"k": "할 일", "v": "가"}]));
}

#[test]
fn words_in_the_thread_answer_the_newest_card() {
    let (s, j) = store_with_job();
    let t = crate::threads::open(&s, None, "설정 정리");
    crate::threads::attach(&s, "job", j, t);
    let old = asked(&s, j, json!({}));
    let id = asked(&s, j, json!({"q": "색은요"}));
    assert!(question(&s, t).contains("색은요?\n1. 계정 - 계정 화면에 둬요\n2. 일반 (추천)"));
    let here = json!({"thread": t});
    said_in_thread(&s, &here, &[]);
    assert_eq!(s.ask(id).unwrap().s("status"), "pending", "일이 되지 않은 말은 답이 아니다");
    s.update_job(j, json!({"status": "queued", "followup": "초록으로 해 줘"}));
    let part = [json!({"id": j, "raw": "초록으로 해 줘", "followup": true})];
    said_in_thread(&s, &json!({"thread": t, "capped": true}), &part);
    assert_eq!(s.ask(id).unwrap().s("status"), "pending", "일 AI 는 제가 띄운 카드에 스스로 답하지 못한다");
    assert_eq!(lead(&s, &here, j), "(앞서 물었던 '색은요?'에 대한 답이에요) ");
    assert_eq!((lead(&s, &here, j + 1), lead(&s, &json!({"thread": t, "capped": true}), j)), (String::new(), String::new()));
    said_in_thread(&s, &here, &part);
    assert_eq!(state(&s, id, false)["words"], "초록으로 해 줘");
    assert_eq!(s.ask(old).unwrap().s("status"), "pending");
}

#[test]
fn the_thread_keeps_what_the_person_chose() {
    let (s, j) = store_with_job();
    let card = |q: &str| asked(&s, j, json!({"q": q}));
    let (picked, worded, typed, late) = (card("색은요"), card("크기는요"), card("글꼴은요"), card("위치는요"));
    answer(&s, picked, &Reply::Pick(0), "card");
    answer(&s, worded, &Reply::Words("반으로"), "card");
    answer(&s, typed, &Reply::Words("명조로"), "thread");
    drop_card(&s, late, "답이 없어 추천대로 뒀어요");
    drop_card(&s, card("언제요"), STOPPED);
    let told: Vec<_> = lines(&s, &[j]).iter().map(|l| (st(&l["t"]).to_string(), st(&l["pick"]).to_string())).collect();
    let want = [("색은요? · 계정", "계정 선택"), ("크기는요? · 반으로", "반으로"), ("위치는요? · 추천대로 둠", "")];
    assert_eq!(told, want.map(|(t, p)| (t.to_string(), p.to_string())));
}
