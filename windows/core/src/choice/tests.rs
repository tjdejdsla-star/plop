use super::*;
use crate::store::memory_store;
use crate::store::NewJob;

fn store_with_job() -> (Store, i64) {
    let s = memory_store();
    let j = s.add_job(NewJob { raw: "설정 정리".into(), title: "설정 정리".into(), ..NewJob::default() });
    crate::permissions::round::open(&s, j, Some(crate::permissions::levels::Level::Basic));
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
fn required_question_survives_parking_and_resumes_with_the_answer() {
    let (s, job) = store_with_job();
    s.update_job(job, json!({"status":"running"}));
    let id = asked(&s, job, json!({"hold":true}));
    s.cancel_asks_of(job);
    s.update_job(job, json!({"status":"queued"}));
    assert!(waiting_for_reply(&s, job));
    assert!(!answer(&s, id, &Reply::Words("\u{200b}"), "thread"));
    assert!(waiting_for_reply(&s, job));
    assert!(answer(&s, id, &Reply::Pick(0), "card"));
    assert!(!waiting_for_reply(&s, job));
    assert!(s.job(job).unwrap().s("followup").contains("계정"));
}

/// 답을 기다리는 일이 있는 스레드 → (일, 스레드, 질문).
fn waiting(s: &Store, project: Option<&str>) -> (i64, i64, i64) {
    let j = s.add_job(NewJob { title: "초대장".into(), raw: "초대장을 써 줘".into(), status: "queued".into(), ..Default::default() });
    crate::permissions::round::open(s, j, Some(crate::permissions::levels::Level::Basic));
    let t = crate::threads::open(s, project, "초대장");
    crate::threads::attach(s, "job", j, t);
    (j, t, asked(s, j, json!({"hold": true, "q": "모임 장소는 어디인가요?", "options": ["도서관", "교실"]})))
}

// 여기에는 말을 읽을 AI 가 없다. 낱말이 어떻게 생겼든 뜻을 읽기 전에는 답이 되지 않는다.
const UNREAD: [&str; 9] = [
    "장소는 설문 조사 중입니다",
    "장소는 결과가 나오는 대로 알려 드릴게요",
    "장소는 다음 주에 정할 예정입니다",
    "교실은 어떨지 애들한테 물어볼게요",
    "2번은 좀 좁지 않을까요?",
    "도서관이 되면 도서관으로요",
    "장소는 학교 강당이에요",
    "2번 교실로 할게요. 모임 시간은 나중에 정하죠",
    "아직 몰라요",
];

#[test]
fn no_wording_answers_a_required_question_before_it_is_read() {
    let p = crate::testing::Plop::new();
    let s = p.store();
    let (j, t, id) = waiting(s, None);
    said_in_thread(s, &json!({"thread": t}), &[json!({"id": j, "raw": "문장을 줄여 줘", "followup": true})]);
    for text in UNREAD {
        let talk = p.call("POST", "/capture", json!({"thread": t, "text": text})).unwrap();
        assert!(talk["picked"].is_null() && talk["talk"].is_object(), "{text} {talk}");
        let card = p.call("POST", &format!("/ask/{id}"), json!({"text": text})).unwrap();
        assert_eq!((&card["reading"], &card["thread"]), (&json!(true), &json!(t)), "{text} {card}");
        assert!(waiting_for_reply(s, j), "{text}");
    }
    assert_eq!(state(s, id, false)["status"], "pending");
}

#[test]
fn a_bare_option_resumes_at_once_from_the_thread_and_the_card() {
    for (project, tag) in [(None, ""), (Some("독서 모임 소식지"), "\n(프로젝트: 독서 모임 소식지)")] {
        let p = crate::testing::Plop::new();
        let s = p.store();
        let (j, t, id) = waiting(s, project);
        s.set("queue_waits", json!({(j.to_string()): "답을 기다리고 있어요"}));
        let send = |words: &str| p.call("POST", "/capture", json!({"thread": t, "text": format!("{words}{tag}")}));
        let page = || p.call("GET", &format!("/threads/{t}?steps=3&cards=3"), Value::Null).unwrap();
        assert_eq!(send("\u{200b}"), Err(400));
        assert_eq!(page()["need"]["ref"], format!("ask:{id}"));
        assert_eq!(send("2번 교실").unwrap()["picked"], 1);
        assert!(!waiting_for_reply(s, j));
        let resumed = page();
        assert_ne!(resumed["need"]["ref"], format!("ask:{id}"));
        assert!(!resumed["items"].to_string().contains("답을 기다리고 있어요"), "{resumed}");
        s.update_job(j, json!({"status":"done", "summary":"초대장을 썼어요."}));
        s.x("INSERT INTO done(job_id,title,at,summary) VALUES(?,'초대장',?,'초대장을 썼어요.')", (j, now()));
        let d = page();
        let items = d["items"].as_array().unwrap();
        assert_eq!(items.iter().find(|it| it["kind"] == "answer").unwrap()["pick"], "교실");
        assert_eq!(items.last().unwrap()["kind"], "result", "{items:?}");
    }
    let p = crate::testing::Plop::new();
    let (j, _, id) = waiting(p.store(), None);
    assert_eq!(p.call("POST", &format!("/ask/{id}"), json!({"text": "교실"})).unwrap()["picked"], 1);
    assert!(!waiting_for_reply(p.store(), j));
    assert_eq!(state(p.store(), id, false)["label"], "교실");
}

#[test]
fn super_never_waits_and_leaves_what_cannot_be_undone_for_the_end() {
    let s = memory_store();
    let j = s.add_job(NewJob { raw: "설정 정리".into(), title: "설정 정리".into(), status: "running".into(), ..NewJob::default() });
    crate::permissions::round::open(&s, j, Some(crate::permissions::levels::Level::Super));
    let ordinary = asked(&s, j, json!({}));
    assert_eq!(state(&s, ordinary, false)["status"], "answered");
    let required = asked(&s, j, json!({"hold": true}));
    assert_eq!(state(&s, required, false)["status"], "held");
    assert_eq!(s.get(&format!("lastask:{j}"))["holds"].as_array().map(Vec::len), Some(1));
    assert_eq!(s.n("SELECT COUNT(*) FROM asks WHERE status='pending'", []), 0);
}

#[test]
fn a_required_answer_survives_reopening_and_only_a_real_answer_resumes() {
    let p = crate::testing::Plop::new();
    let s = p.store();
    let j = s.add_job(NewJob { title: "설정 정리".into(), raw: "설정 정리".into(), status: "done".into(), ..NewJob::default() });
    crate::permissions::round::open(s, j, Some(crate::permissions::levels::Level::Basic));
    let t = crate::threads::open(s, None, "설정 정리");
    crate::threads::attach(s, "job", j, t);
    let id = asked(s, j, json!({"hold": true, "why": "설정 화면을 확인해 주세요."}));
    let page = || p.call("GET", &format!("/threads/{t}?steps=3&cards=3"), Value::Null).unwrap();
    let send = |body| p.call("POST", &format!("/ask/{id}"), body);
    assert!(s.ask(id).unwrap().of("expires").is_none());
    let need = page()["need"].clone();
    assert!(need.to_string().contains("어디로 옮길까요?"), "{need}");
    assert!(need.to_string().contains("답을 주시면"), "{need}");
    assert_eq!(send(json!({"text": "  \n", "allow": true})), Err(400));
    assert_eq!(send(json!({"text": ""})), Err(400));
    for text in ["\u{200b}", " \u{2060}\u{200d}\u{feff}", "\u{3164}"] {
        assert_eq!(send(json!({"text": text})), Err(400), "{text:?}");
        assert!(!answer(s, id, &Reply::Words(text), "thread"));
    }
    assert_eq!(p.call("POST", "/capture", json!({"text":"\u{200b}", "thread":t})), Err(400));
    p.call("POST", "/capture", json!({"text":"장소는 아직 몰라요", "thread":t})).unwrap();
    assert_eq!(s.job(j).unwrap().s("status"), "done");
    assert!(!answer(s, id, &Reply::Words(" ** "), "thread"));
    said_in_thread(s, &json!({"thread": t}), &[json!({"id": j + 1, "raw": "다른 일도 해 줘"})]);
    assert_eq!(state(s, id, false)["status"], "pending");
    assert_eq!(page()["need"]["id"], need["id"]);
    assert_eq!(send(json!({"pick": 0})).unwrap()["continued"], true);
    assert_eq!(state(s, id, false)["pick"], 0);
    assert_ne!(page()["need"], need);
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

/// 초대장 일이 나눠 맡긴 작은 일 → (작은 일, 그 질문들).
fn part_asks(s: &Store, big: i64, more: &[Value]) -> (i64, Vec<i64>) {
    let j = s.add_job(NewJob { title: "장소 정하기".into(), status: "queued".into(), parent: Some(big), ..Default::default() });
    (j, more.iter().map(|m| asked(s, j, m.clone())).collect())
}

#[test]
fn words_in_the_thread_reach_the_question_a_part_of_the_work_asked() {
    let p = crate::testing::Plop::new();
    let s = p.store();
    let (big, t, own) = waiting(s, None);
    answer(s, own, &Reply::Pick(0), "card");
    let (part, ids) = part_asks(
        s,
        big,
        &[
            json!({"hold": true, "q": "몇 층인가요", "options": ["1층", "2층"]}),
            json!({"hold": true, "q": "언제인가요", "options": ["3시", "4시"]}),
            json!({"q": "색은요", "options": ["초록", "파랑"]}),
        ],
    );
    let need = || p.call("GET", &format!("/threads/{t}"), Value::Null).unwrap()["need"]["ref"].clone();
    // 화면에 보이는 질문과 대화가 답하는 질문이 같다. 일을 멈춰 둔 것이 먼저, 그 안에서는 오래된 것이 먼저다
    for (i, (word, label)) in [("2번", "2층"), ("4시", "4시")].into_iter().enumerate() {
        assert_eq!(need(), format!("ask:{}", ids[i]));
        assert!(waiting_for_reply(s, part));
        let out = p.call("POST", "/capture", json!({"thread": t, "text": word})).unwrap();
        assert_eq!(out["picked"], 1, "{out}");
        assert_eq!(state(s, ids[i], false)["label"], label);
    }
    assert!(!waiting_for_reply(s, part));
    let told = s.job(part).unwrap().s("followup").to_string();
    assert!(told.contains("2층") && told.contains("4시"), "{told}");
    assert_eq!(need(), format!("ask:{}", ids[2]));
    assert!(question(s, t).contains("색은요?"));
    assert_eq!(lead(s, &json!({"thread": t}), big), "(앞서 물었던 '색은요?'에 대한 답이에요) ");
}

#[test]
fn taking_every_recommendation_covers_the_parts_of_the_work() {
    let p = crate::testing::Plop::new();
    let s = p.store();
    let (big, t, _) = waiting(s, None);
    let (part, _) = part_asks(s, big, &[json!({"hold": true})]);
    let v = p.call("POST", &format!("/threads/{t}/auto"), json!({})).unwrap();
    assert_eq!((v["answered"].as_array().unwrap().len(), &v["left"]), (2, &json!(0)), "{v}");
    assert!(!waiting_for_reply(s, big) && !waiting_for_reply(s, part));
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
