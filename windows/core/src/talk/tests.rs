//! 가짜 AI 로 한 줄이 끝까지 가는 길을 돌려 본다. 진짜 AI 는 부르지 않는다: 일은 멈춰 두고, 나누기는 정해 준 것만 부른다.
use super::reply::Seat;
use super::*;
use crate::engines::{Auth, Engine, Event, Fail, Outcome, Req, E};
use crate::store::shared_store;
use crate::temp;
use crate::threads;
use parking_lot::Mutex;
use std::sync::{Arc, LazyLock};
use std::time::{Duration, Instant};

mod answers;
mod council;
mod doing;
#[cfg(unix)] // 가짜 AI 는 윈도우에서 .cmd 로만 켜지고, .cmd 로는 그리지 않는다
mod draw;
mod moves;
mod old_drafts;
mod own;

type Act = Box<dyn Fn(&Req, &mut dyn FnMut(Event), &Stop) -> Outcome + Send + Sync>;

struct Fake(&'static str, Act, bool);

impl Engine for Fake {
    fn cut_off(&self) -> bool {
        self.2
    }
    fn name(&self) -> &str {
        self.0
    }
    fn kind(&self) -> &str {
        "fake"
    }
    fn label(&self) -> String {
        self.0.to_uppercase()
    }
    fn auth(&self) -> Auth {
        Auth::Subscription
    }
    fn available(&self) -> bool {
        true
    }
    fn place(&self) -> Option<String> {
        None
    }
    fn run(&self, _: &A, req: &Req, on: &mut dyn FnMut(Event), stop: &Stop) -> Outcome {
        (self.1)(req, on, stop)
    }
}

fn ai(name: &'static str, act: impl Fn(&Req, &mut dyn FnMut(Event), &Stop) -> Outcome + Send + Sync + 'static) -> E {
    Arc::new(Fake(name, Box::new(act), false))
}

/// 인터넷이 끊겨 멈추라고 할 때까지 아무 말이 없는 AI.
fn unreached(name: &'static str) -> Seat {
    let act: Act = Box::new(|_, _, stop| {
        while !stop.is() {
            std::thread::sleep(Duration::from_millis(10));
        }
        Outcome::failed(Fail::Stopped, "")
    });
    seat(Arc::new(Fake(name, act, true)))
}

fn seat(e: E) -> Seat {
    Seat { ai: e, model: String::new(), effort: String::new(), why: String::new(), link: None }
}

/// 글자를 나눠 보내며 이 글로 답하는 AI.
fn says(name: &'static str, text: &'static str) -> Seat {
    seat(ai(name, move |_, on, _| {
        on(Event::Session(format!("{name}-1")));
        for part in text.split_inclusive(' ') {
            on(Event::Delta(part.into()));
        }
        Outcome { text: text.into(), session: Some(format!("{name}-1")), ..Default::default() }
    }))
}

fn app() -> &'static A {
    static APP: LazyLock<(tokio::runtime::Runtime, A)> = LazyLock::new(|| {
        let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(1).enable_all().build().unwrap();
        let app = App::with(rt.handle().clone(), shared_store());
        held::tables(&app.store);
        app.store.set("paused", true);
        (rt, app)
    });
    temp::shared_data("talk");
    &APP.1
}

/// 새 스레드에서 이렇게 말했다.
fn asked(text: &str) -> Turn {
    let s = &app().store;
    let thread = threads::open(s, None, text);
    let me = s.add_talk("me", text, true, json!({}));
    let reply = s.add_talk("hub", "", false, json!({"reply_to": me}));
    Turn { me, reply, text: text.into(), src: "hub".into(), here: json!({"thread": thread}), ..Default::default() }
}

fn line(id: i64) -> Row {
    app().store.one("SELECT * FROM talk WHERE id=?", [id]).unwrap()
}

fn jobs_of(t: &Turn) -> Vec<Row> {
    let s = &app().store;
    let find = || {
        let rows = s.q("SELECT j.* FROM jobs j JOIN entries e ON e.id=j.entry_id WHERE e.text=? ORDER BY j.id", [&t.text]);
        (!rows.is_empty() && rows.iter().all(|j| j.s("status") == "queued" || j.s("kind") == "project")).then_some(rows)
    };
    s.wait_for(5.0, find).expect("일이 줄에 서지 않았다")
}

#[test]
fn a_question_is_answered_and_the_talk_goes_on() {
    let t = asked("고래는 왜 물을 뿜어?");
    reply::answer(app(), &t, vec![says("one", "숨을 쉬는 거예요.")]);
    let r = line(t.reply);
    assert_eq!((r.s("text"), r.b("done"), r.b("failed"), r.s("engine")), ("숨을 쉬는 거예요.", true, false, "one"));
    let goes = seat(ai("one", |req, _, _| Outcome { text: format!("{:?} {}", req.resume, req.prompt), ..Default::default() }));
    let next = Turn { reply: app().store.add_talk("hub", "", false, json!({})), text: "그럼 상어는?".into(), ..t };
    reply::answer(app(), &next, vec![goes]);
    let said = line(next.reply);
    assert!(said.s("text").starts_with(r#"Some("one-1")"#) && said.s("text").ends_with("[받은 말]\n그럼 상어는?"), "{}", said.s("text"));
    assert!(!said.s("text").contains("숨을 쉬는"), "이미 아는 말은 다시 보내지 않는다");
}

#[test]
fn what_i_asked_to_look_up_is_looked_up() {
    let t = asked("오늘 여는 전시 찾아봐 줘");
    let lazy = seat(Arc::new(Fake(
        "claude",
        Box::new(|req: &Req, _: &mut dyn FnMut(Event), _: &Stop| {
            let again = req.prompt.contains("지금 인터넷에서 찾고");
            Outcome { text: if again { "두 곳이 열어요." } else { "저는 몰라요." }.into(), ..Default::default() }
        }),
        false,
    )));
    reply::answer(app(), &t, vec![lazy]);
    assert_eq!(line(t.reply).s("text"), "두 곳이 열어요.", "찾지 않은 답은 받지 않고 한 번 더 시킨다");
}

#[test]
fn whoever_takes_over_says_why() {
    let t = asked("고래는 몇 년을 살아?");
    let out = |fail: Fail| seat(ai(if fail == Fail::Login { "two" } else { "one" }, move |_, _, _| Outcome::failed(fail, "")));
    reply::answer(app(), &t, vec![out(Fail::Down), out(Fail::Login), says("three", "여든 해쯤이요.")]);
    let r = line(t.reply);
    assert_eq!((r.s("text"), r.s("engine")), ("여든 해쯤이요.", "three"));
    assert!(r.s("why").starts_with("TWO 로그인이 풀려 ") && r.s("why").ends_with("이어받았어요."), "{}", r.s("why"));
}

#[test]
fn a_mixed_line_is_answered_and_the_rest_becomes_a_job() {
    let t = asked("둘째 줄이 뭐야? 비교표도 만들어 줘");
    reply::answer(app(), &t, vec![says("one", "글씨체 자료예요.\n\n[일로 넘김] 글씨체 자료 비교표 만들기")]);
    assert_eq!(line(t.reply).s("text"), "글씨체 자료예요.");
    let jobs = jobs_of(&t);
    assert_eq!(jobs.iter().map(|j| j.s("raw")).collect::<Vec<_>>(), ["글씨체 자료 비교표 만들기"]);
    assert_eq!(threads::of(&app().store, "job", jobs[0].i("id")), t.here["thread"].as_i64(), "보고 있던 스레드에 들어간다");
}

#[test]
fn a_line_that_is_only_a_job_gets_one_short_reply() {
    let t = asked("표지 다시 만들어 줘");
    reply::answer(app(), &t, vec![says("one", "[일로 넘김]")]);
    let r = line(t.reply);
    assert_eq!(r.s("text"), split::START);
    let id = jobs_of(&t)[0].i("id");
    assert_eq!(int(&r.json("extra")["moved"]["jobs"][0]["id"]).max(int(&r.json("extra")["moved"]["jobs"][0])), id);
}

#[test]
fn a_job_that_leaves_the_thread_keeps_the_picked_effort() {
    let mut t = asked("이 화면에서 한 말이지만 명함도 만들어 줘");
    t.here["effort"] = json!("high");
    reply::answer(app(), &t, vec![says("one", "[일로 넘김] [따로] 명함 만들기")]);
    assert_eq!(jobs_of(&t)[0].s("effort"), "high");
}

#[test]
fn the_next_ai_takes_over_when_one_is_out_of_quota() {
    let t = asked("오늘 며칠이야?");
    let tired = seat(ai("tired", |_, _, _| Outcome::failed(Fail::Limit, "usage limit reached")));
    reply::answer(app(), &t, vec![tired, says("two", "23일이에요.")]);
    let r = line(t.reply);
    assert_eq!((r.s("text"), r.s("engine"), r.b("failed")), ("23일이에요.", "two", false));
    assert!(crate::engines::resting(app(), "tired").is_some());
}

#[test]
fn a_lost_connection_is_told_without_waiting() {
    let t = asked("오늘 비 와?");
    let began = Instant::now();
    reply::answer(app(), &t, vec![unreached("far"), unreached("away")]);
    let r = line(t.reply);
    assert_eq!((r.s("text"), r.b("failed")), ("인터넷이 끊겨 FAR 에 연결하지 못했어요. 인터넷을 확인하고 다시 해 주세요.", true));
    assert!(began.elapsed() < Duration::from_secs(5), "닿지 못하는 다른 AI 까지 기다리지 않는다");
}

#[test]
fn an_ai_on_this_computer_answers_when_the_connection_is_lost() {
    let t = asked("상추는 언제 심어?");
    reply::answer(app(), &t, vec![unreached("far"), says("near", "봄이에요.")]);
    let r = line(t.reply);
    assert_eq!((r.s("text"), r.s("engine"), r.b("failed")), ("봄이에요.", "near", false));
}

#[test]
fn an_answer_from_a_resting_ai_ends_its_rest() {
    let t = asked("이제 돼?");
    crate::engines::rest(app(), "waker", now() + 900.0, "usage limit reached");
    crate::engines::rest_model(app(), "waker", "big", now() + 900.0);
    reply::answer(app(), &t, vec![says("waker", "네, 돼요.")]);
    assert_eq!(line(t.reply).s("text"), "네, 돼요.");
    assert!(crate::engines::resting(app(), "waker").is_none(), "기다리던 말과 일도 이어 간다");
    assert_eq!(crate::engines::resting_models(app(), "waker").len(), 1, "모델만의 한도는 따로 센다");
}

#[test]
fn an_answer_can_be_stopped_in_the_middle() {
    let t = asked("긴 이야기 해 줘");
    let slow = seat(ai("slow", |_, on, stop| {
        on(Event::Delta("옛날 옛적에".into()));
        let end = Instant::now() + Duration::from_secs(5);
        while !stop.is() && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(5));
        }
        Outcome::failed(Fail::Stopped, "")
    }));
    let reply = t.reply;
    let stopper = std::thread::spawn(move || {
        let shown = app().store.wait_for(5.0, || Some(line(reply)).filter(|r| r.s("text") == "옛날 옛적에"));
        assert!(shown.is_some_and(|r| !r.b("done")), "쓰는 동안 화면에 보인다");
        app().of::<Talks>().runs.lock()[&reply].now();
    });
    reply::answer(app(), &t, vec![slow]);
    stopper.join().unwrap();
    let r = line(t.reply);
    assert!(r.b("done") && r.s("text").starts_with("옛날 옛적에\n\n멈췄어요"), "{}", r.s("text"));
}

#[test]
fn words_are_kept_when_there_is_no_ai() {
    let t = asked("AI 가 없을 때 보낸 말");
    reply::answer(app(), &t, vec![]);
    let r = line(t.reply);
    assert!(r.b("done") && !r.b("failed") && r.s("text").starts_with("받아 뒀어요."), "{}", r.s("text"));
    assert_eq!(app().store.n("SELECT COUNT(*) FROM held WHERE reply=? AND state='wait'", [t.reply]), 1);
}

/// 받은 글 하나를 AI 가 둘로 나눈 뒤의 일들.
fn planned(t: &Turn, src: &str) -> Vec<Row> {
    planned_as(
        t,
        src,
        json!([
            {"raw": "표지 만들고", "title": "표지 만들기", "size": "light", "plan": ["그리기", "살피기"]},
            {"raw": "목차도 정리해 줘", "title": "목차 정리하기", "size": "light", "uses": ["web"]}]),
    )
}

/// 받은 글 하나를 AI 가 items 로 나눈 뒤의 일들.
fn planned_as(t: &Turn, src: &str, items: Value) -> Vec<Row> {
    let from = tasks::From { text: t.text.clone(), src, want: t.want.as_deref(), here: &t.here, handed: false };
    let new = tasks::add(app(), &from, std::slice::from_ref(&t.text));
    let planner = ai("planner", move |_, _, _| Outcome { data: Some(json!({"items": items})), ..Default::default() });
    plan::run(app(), new.entry, vec![(planner, String::new())]);
    plan::line_up(app(), new.entry, &t.here);
    jobs_of(t)
}

#[test]
fn the_plan_splits_a_line_into_jobs() {
    let jobs = planned(&asked("표지 만들고 목차도 정리해 줘"), "hub");
    assert_eq!(jobs.iter().map(|j| j.s("title")).collect::<Vec<_>>(), ["표지 만들기", "목차 정리하기"]);
    assert_eq!((jobs[0].json("plan")[1]["t"].clone(), jobs[1].s("uses")), (json!("살피기"), "web"));
}

#[test]
fn a_big_new_thing_is_asked_about_before_its_missions_start() {
    let t = asked("모임 사진을 모아 보는 앱을 만들어 줘");
    let from = tasks::From { text: t.text.clone(), src: "hub", want: None, here: &t.here, handed: false };
    let new = tasks::add(app(), &from, std::slice::from_ref(&t.text));
    let planner = ai("planner", |_, _, _| Outcome {
        data: Some(json!({"items": [{"raw": "앱을 만들어 줘", "title": "사진 앱 만들기", "size": "heavy", "need": "code", "make": true, "side": false,
            "brief": {"goal": "사진을 날짜별로 보는 앱이 생겨요"},
            "missions": [{"title": "자료 모으기", "body": "모은다"}, {"title": "만들기", "body": "만든다", "after": [1]}]}]})),
        ..Default::default()
    });
    plan::run(app(), new.entry, vec![(planner, String::new())]);
    plan::line_up(app(), new.entry, &t.here);
    let s = &app().store;
    let j = s.one("SELECT * FROM jobs WHERE entry_id=? AND parent IS NULL", [new.entry]).unwrap();
    let asked = s.one("SELECT * FROM asks WHERE job_id=?", [j.i("id")]).unwrap();
    assert_eq!((asked.s("kind"), asked.s("status"), s.children(j.i("id")).len()), (crate::permissions::START, "pending", 2));
    assert!(asked.s("what").starts_with("끝나면 생기는 것: 사진을 날짜별로 보는 앱이 생겨요\n걸리는 시간: "), "{}", asked.s("what"));
}

#[test]
fn each_step_goes_to_the_ai_the_person_named_for_it() {
    let steps = json!([{"title": "홍보 영상", "size": "light", "missions": [{"title": "분석", "who": "Gemini"}, {"title": "만들기", "who": "Claude"}]}]);
    let mut t = asked("이 영상 제미나이로 분석하고 클로드로 홍보 영상 만들어 줘");
    let split = planned_as(&t, "hub", steps.clone());
    let kids = app().store.children(split[0].i("id"));
    assert_eq!(kids.iter().map(|k| k.s("want")).collect::<Vec<_>>()[..2], ["gemini", "claude"], "작은 일이어도 걸음대로 나눈다");
    t = asked("이 영상 제미나이로 분석하고 클로드로 비슷한 영상 만들어 줘");
    t.want = Some("codex".into());
    let whole = planned_as(&t, "hub", steps.clone());
    assert_eq!((whole[0].s("want"), whole[0].s("kind")), ("codex", ""), "화면에서 고른 AI 가 통째로 맡는다");
    let plain = planned_as(&asked("홍보 영상 하나 만들어 줘"), "hub", steps);
    assert_eq!((plain[0].s("want"), plain[0].s("kind")), ("", ""), "사람이 말하지 않은 이름은 믿지 않는다");
}

#[test]
fn words_from_outside_stay_one_job_as_written() {
    let t = asked("바깥에서 온 글: 표지 만들고 목차도 정리해 줘");
    let jobs = planned(&t, "signal");
    assert_eq!(jobs.iter().map(|j| j.s("raw")).collect::<Vec<_>>(), [t.text.as_str()]);
}

/// 이 스레드에서 끝낸 일.
fn finished(thread: i64) -> i64 {
    let s = &app().store;
    let id = s.add_job(crate::store::NewJob { title: "표지".into(), raw: "표지 만들어 줘".into(), status: "done".into(), ..Default::default() });
    s.update_job_quiet(id, json!({"summary": "만들었어요"}));
    threads::attach(s, "job", id, thread);
    id
}

#[test]
fn a_reply_keeps_what_was_picked_for_it() {
    let s = &app().store;
    let mut t = asked("더 크게 해 줘");
    let id = finished(t.here["thread"].as_i64().unwrap());
    t.here["perm"] = json!("read");
    t.want = Some("codex".into());
    reply::answer(app(), &t, vec![says("one", "[일로 넘김] 표지를 더 크게 하기")]);
    let j = s.job(id).unwrap();
    assert_eq!((j.s("status"), j.s("want")), ("queued", "codex"));
    assert_eq!(crate::permissions::round::of(s, id).and_then(|r| r.0), Some(crate::permissions::levels::Level::Read));
}

#[test]
fn a_reply_for_another_folder_is_new_work_in_the_same_thread() {
    let s = &app().store;
    let mut t = asked("이 폴더에서도 만들어 줘");
    let thread = t.here["thread"].as_i64().unwrap();
    let id = finished(thread);
    let dir = std::env::temp_dir().join("plop-another-folder");
    t.here["folder"] = json!({"path": dir.to_string_lossy()});
    reply::answer(app(), &t, vec![says("one", "[일로 넘김] 표지 하나 더 만들기")]);
    let new = jobs_of(&t)[0].i("id");
    assert_eq!(s.job(id).unwrap().s("status"), "done", "끝난 일은 그대로 둔다");
    assert_eq!(threads::of(s, "job", new), Some(thread));
    assert_eq!(crate::work::home_of(app(), &s.job(new).unwrap()), dir);
}

#[test]
fn words_that_become_a_job_answer_the_waiting_choice() {
    let s = &app().store;
    let t = asked("파란색으로 하고 마저 넘겨 줘");
    let thread = t.here["thread"].as_i64().unwrap();
    let old = s.add_job(crate::store::NewJob { title: "표지".into(), status: "running".into(), ..Default::default() });
    threads::attach(s, "job", old, thread);
    let q = json!({"q": "무슨 색으로 할까요", "options": ["빨강", "파랑"]});
    let card = crate::choice::create(s, old, &crate::choice::Question::of(&q, "mcp")).unwrap();
    reply::answer(app(), &t, vec![says("one", "파랑으로 할게요.\n[일로 넘김] 표지를 파란색으로 마무리하기")]);
    jobs_of(&t);
    let now = crate::choice::state(s, card, false);
    assert_eq!((&now["status"], &now["words"]), (&json!("answered"), &json!("표지를 파란색으로 마무리하기")));
}

#[test]
fn several_ais_answer_side_by_side_and_the_talk_goes_on_with_the_chosen_one() {
    let s = &app().store;
    let thread = threads::open(s, None, "나란히");
    let line =
        Line { text: "둘 다한테 물어봐. 고래는 물고기야?".into(), src: "hub".into(), here: json!({"thread": thread}), ..Default::default() };
    let tired = seat(ai("down", |_, _, _| Outcome::failed(Fail::Other, "x")));
    let out = many::ask(
        app(),
        &line,
        "고래는 물고기야?",
        vec![says("left", "아니에요."), says("right", "젖먹이 동물이에요."), tired],
        &["Codex 는 지금 쓸 수 없어서 뺐어요.".into()],
    );
    let ids: Vec<i64> = out["replies"].as_array().unwrap().iter().map(int).collect();
    s.wait_for(5.0, || ids.iter().all(|i| line_done(*i)).then_some(())).unwrap();
    let (left, right) = (self::line(ids[0]), self::line(ids[1]));
    assert_eq!((left.s("text"), right.s("text"), left.s("engine")), ("아니에요.", "젖먹이 동물이에요.", "left"));
    assert_eq!(right.json("many"), json!({"id": ids[0], "n": 2, "of": 3}));
    assert!(self::line(ids[2]).b("failed"), "못 한 AI 는 다른 AI 로 넘기지 않는다");
    let pick = |id: i64| {
        let rq = Rq::new("POST", &format!("/talk/{id}/pick"), Default::default(), Default::default(), crate::http::Peer::Phone("t".into()));
        match crate::http::handle(app(), rq) {
            crate::http::Reply::Json(v) => (200, v),
            crate::http::Reply::Code(c, v) => (c, v),
            _ => (0, Value::Null),
        }
    };
    assert_eq!(pick(ids[2]).0, 404);
    assert_eq!(pick(ids[0]).0, 200);
    assert_eq!(pick(ids[1]).1["engine"], "right");
    assert_eq!((self::line(ids[0]).json("many")["picked"].clone(), self::line(ids[1]).json("many")["picked"].clone()), (Value::Null, json!(true)));
    assert_eq!(s.q("SELECT engine FROM marks WHERE job_id=?", [-ids[0]]).iter().map(|r| r.s("engine").to_string()).collect::<Vec<_>>(), ["right"]);
    assert_eq!(s.get(&session::key(&line.here))["sid"], "right-1", "고른 AI 와 이어 말한다");
}

fn line_done(id: i64) -> bool {
    line(id).b("done")
}
