//! 답을 기다리는 필수 질문이 있는 스레드에서 한 말. 답인지는 AI 가 적은 판단으로만 가린다.
use super::*;
use crate::choice;

/// 장소를 묻고 멈춘 일의 스레드에서 이렇게 말했다 → (그 말, 일, 질문).
fn waiting(text: &str) -> (Turn, i64, i64) {
    let s = &app().store;
    let t = asked(text);
    let job =
        s.add_job(crate::store::NewJob { title: "초대장 쓰기".into(), raw: "초대장을 써 줘".into(), status: "queued".into(), ..Default::default() });
    threads::attach(s, "job", job, t.here["thread"].as_i64().unwrap());
    let q = json!({"q": "모임 장소는 어디인가요", "options": ["도서관", "교실"], "hold": true});
    let card = choice::create(s, job, &choice::Question::of(&q, "mcp")).unwrap();
    (t, job, card)
}

/// 차례대로 이렇게 답하고, 받은 글을 적어 두는 AI.
fn speaks(answers: &'static [&'static str]) -> (Seat, Arc<Mutex<Vec<String>>>) {
    let heard = Arc::new(Mutex::new(Vec::new()));
    let log = heard.clone();
    let act = move |req: &Req, _: &mut dyn FnMut(Event), _: &Stop| {
        let mut log = log.lock();
        log.push(req.prompt.clone());
        Outcome { text: answers[(log.len() - 1).min(answers.len() - 1)].into(), session: Some("one-1".into()), ..Default::default() }
    };
    (seat(ai("one", act)), heard)
}

#[test]
fn words_that_do_not_decide_keep_the_work_waiting() {
    let (t, job, card) = waiting("장소는 설문 조사 중입니다");
    let (ai, heard) = speaks(&["[답] 아직\n설문이 끝나면 알려 주세요. 정해진 곳으로 초대장을 이어서 쓸게요."]);
    reply::answer(app(), &t, vec![ai]);
    let prompt = heard.lock()[0].clone();
    assert!(prompt.contains("모임 장소는 어디인가요?") && prompt.contains("2. 교실") && prompt.contains("장소는 설문 조사 중입니다"), "{prompt}");
    assert_eq!(line(t.reply).s("text"), "설문이 끝나면 알려 주세요. 정해진 곳으로 초대장을 이어서 쓸게요.");
    assert!(choice::waiting_for_reply(&app().store, job));
    assert_eq!(choice::state(&app().store, card, false)["status"], "pending");
}

#[test]
fn a_decided_answer_resumes_with_everything_that_was_said() {
    let s = &app().store;
    let text = "2번 교실로 할게요. 모임 시간은 나중에 정하죠";
    let (t, job, card) = waiting(text);
    let say = "교실로 초대장을 이어서 쓸게요. 모임 시간은 정해지면 넣을게요.";
    reply::answer(app(), &t, vec![says("one", "[답] 보기 2\n교실로 초대장을 이어서 쓸게요. 모임 시간은 정해지면 넣을게요.")]);
    assert_eq!(choice::state(s, card, false)["label"], "교실");
    assert!(!choice::waiting_for_reply(s, job));
    assert!(s.job(job).unwrap().s("followup").contains(text), "시간은 나중이라는 말도 일이 안다");
    let r = line(t.reply);
    assert_eq!((r.s("text"), &r.json("extra")["answers"]["job"]), (say, &json!(job)));

    let (t, job, card) = waiting("학교 강당이 좋겠어요");
    reply::answer(app(), &t, vec![says("one", "[답] 다른 답: 학교 강당")]);
    assert_eq!(choice::state(s, card, false)["words"], "학교 강당");
    assert!(!choice::waiting_for_reply(s, job));
    assert_eq!(line(t.reply).s("text"), "‘학교 강당’ 답을 받았어요. 이어서 할게요.");
}

#[test]
fn a_question_asked_by_a_part_of_the_work_is_read_too() {
    let s = &app().store;
    let (t, _, own) = waiting("2번 교실로 할게요. 모임 시간은 나중에 정하죠");
    let big = s.ask(own).unwrap().i("job_id");
    choice::answer(s, own, &choice::Reply::Pick(0), "card");
    let part = s.add_job(crate::store::NewJob { title: "장소 정하기".into(), status: "queued".into(), parent: Some(big), ..Default::default() });
    let q = json!({"q": "어느 교실인가요", "options": ["1반 교실", "2반 교실"], "hold": true});
    let card = choice::create(s, part, &choice::Question::of(&q, "mcp")).unwrap();
    let (ai, heard) = speaks(&["[답] 보기 2"]);
    reply::answer(app(), &t, vec![ai]);
    assert!(heard.lock()[0].contains("어느 교실인가요?\n1. 1반 교실"));
    assert_eq!(choice::state(s, card, false)["label"], "2반 교실");
    assert!(!choice::waiting_for_reply(s, part));
}

#[test]
fn what_was_said_while_waiting_goes_with_the_answer() {
    let s = &app().store;
    let (t, job, card) = waiting("시작은 3시가 좋겠네요. 장소는 도서관 공사를 봐야 해요");
    reply::answer(app(), &t, vec![says("one", "[답] 아직\n시작은 3시로 적어 둘게요. 장소가 정해지면 알려 주세요.")]);
    assert!(choice::waiting_for_reply(s, job));
    choice::answer(s, card, &choice::Reply::Pick(1), "card");
    let told = s.job(job).unwrap().s("followup").to_string();
    assert!(told.contains("'교실'") && told.contains("시작은 3시가 좋겠네요"), "{told}");
}

#[test]
fn one_line_can_answer_several_questions_and_leave_the_rest() {
    let s = &app().store;
    let (t, job, place) = waiting("교실에서 3시에 모여요. 준비물은 좀 더 볼게요");
    let more = |q: &str, a: &str, b: &str| choice::create(s, job, &choice::Question::of(&json!({"q": q, "options": [a, b], "hold": true}), "mcp")).unwrap();
    let (time, things) = (more("몇 시인가요", "3시", "4시"), more("준비물은요", "책", "공책"));
    let (ai, heard) = speaks(&["[답] 질문 1: 보기 2\n[답] 질문 2: 보기 1\n[답] 질문 3: 아직"]);
    reply::answer(app(), &t, vec![ai]);
    let prompt = heard.lock()[0].clone();
    assert!(prompt.contains("질문 1. 모임 장소는 어디인가요?\n1. 도서관") && prompt.contains("질문 3. 준비물은요?"), "{prompt}");
    assert_eq!((&choice::state(s, place, false)["label"], &choice::state(s, time, false)["label"]), (&json!("교실"), &json!("3시")));
    assert_eq!(choice::state(s, things, false)["status"], "pending");
    assert!(choice::waiting_for_reply(s, job), "남은 질문의 답도 받아야 이어 간다");
    assert_eq!(line(t.reply).s("text"), "‘교실’, ‘3시’ 답을 받았어요. 이어서 할게요.");
    let followup = s.job(job).unwrap().s("followup").to_string();
    assert_eq!(followup.matches("좀 더 볼게요").count(), 1, "{followup}");
}

#[test]
fn without_a_verdict_it_is_asked_once_more_and_then_waits() {
    let s = &app().store;
    let (t, job, _) = waiting("교실이요, 아마도요");
    let (ai, heard) = speaks(&["교실로 할게요.", "[답] 아직\n교실로 정해지면 알려 주세요."]);
    reply::answer(app(), &t, vec![ai]);
    assert_eq!(heard.lock().len(), 2);
    assert!(heard.lock()[1].contains("판단 한 줄부터 다시 적는다"));
    assert_eq!(line(t.reply).s("text"), "교실로 정해지면 알려 주세요.");
    assert!(choice::waiting_for_reply(s, job));

    let (t, job, _) = waiting("교실이 나으려나");
    let (ai, heard) = speaks(&["교실도 좋아요."]);
    reply::answer(app(), &t, vec![ai]);
    assert_eq!((heard.lock().len(), line(t.reply).s("text")), (2, "교실도 좋아요."));
    assert!(choice::waiting_for_reply(s, job), "판단이 없으면 답으로 치지 않는다");
}

#[test]
fn an_answer_waits_to_be_read_while_no_ai_can_read_it() {
    let s = &app().store;
    let (t, job, _) = waiting("교실로 하고 초대장을 마저 써 줘");
    reply::answer(app(), &t, vec![]);
    assert!(line(t.reply).s("text").starts_with("받아 뒀어요."), "{}", line(t.reply).s("text"));
    assert!(choice::waiting_for_reply(s, job));
}

#[test]
fn a_request_said_with_the_answer_goes_on_too() {
    let s = &app().store;
    let (t, job, card) = waiting("교실로 하고 준비물 표는 빼 줘");
    reply::answer(app(), &t, vec![says("one", "[답] 보기 2\n교실로 쓰고 준비물 표는 뺄게요.\n[일로 넘김] 초대장에서 준비물 표 빼기")]);
    assert_eq!(choice::state(s, card, false)["label"], "교실");
    let more = jobs_of(&t);
    assert_eq!((more.len(), more[0].s("raw")), (1, "초대장에서 준비물 표 빼기"));
    let followup = s.job(job).unwrap().s("followup").to_string();
    assert!(followup.contains("교실") && !followup.contains("준비물"), "같은 부탁을 두 번 하지 않는다: {followup}");
    assert!(!choice::waiting_for_reply(s, job));
}

#[test]
fn a_verdict_mark_without_a_question_is_only_text() {
    let t = asked("답이 뭐야?");
    reply::answer(app(), &t, vec![says("one", "[답] 3번이에요.")]);
    assert_eq!(line(t.reply).s("text"), "답: 3번이에요.");
}

#[test]
fn the_answer_is_shown_between_what_was_said_and_the_reply() {
    let text = "2번 교실로 할게요. 모임 시간은 나중에 정하죠";
    let (t, job, _) = waiting(text);
    app().store.x("UPDATE jobs SET created=created-60 WHERE id=?", [job]); // 맡긴 것이 먼저다
    let thread = t.here["thread"].as_i64().unwrap();
    [t.me, t.reply].iter().for_each(|id| threads::attach(&app().store, "talk", *id, thread));
    let say = "교실로 초대장을 이어서 쓸게요. 모임 시간은 정해지면 넣을게요.";
    reply::answer(app(), &t, vec![says("one", "[답] 보기 2\n교실로 초대장을 이어서 쓸게요. 모임 시간은 정해지면 넣을게요.")]);
    let rq = Rq::new("GET", &format!("/threads/{thread}?steps=3&cards=3"), Default::default(), Default::default(), crate::http::Peer::Phone("t".into()));
    let crate::http::Reply::Json(page) = crate::http::handle(app(), rq) else { panic!("스레드를 읽지 못했다") };
    let of = |want: &dyn Fn(&Value) -> bool| page["items"].as_array().unwrap().iter().position(want);
    let (mine, picked, told) = (of(&|i| i["text"] == text), of(&|i| i["kind"] == "answer" && i["pick"] == "교실"), of(&|i| i["text"] == say));
    assert!(mine.is_some() && mine < picked && picked < told, "{:#}", page["items"]);
}
