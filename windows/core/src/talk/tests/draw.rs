//! 대화에서 바로 그리는 그림. 그리는 AI 는 정해 준 대로 하는 가짜(fakes/agy_draw.py)다.
use super::super::draw;
use super::*;
use crate::engines::fake;
use crate::result::files::tests::{room, Room};
use crate::testing::without_english;
use std::path::{Path, PathBuf};

struct Studio {
    app: A,
    plan: PathBuf,
    room: Room,
    /// 대화하는 AI 가 받은 (지시문, 글)
    heard: Arc<std::sync::Mutex<Vec<(String, String)>>>,
}

fn studio() -> Studio {
    let room = room();
    let home = temp::folder("draw");
    let plan = home.join("plan.json");
    let mut c = (*conf::get()).clone();
    c["engines"] = json!({"gemini": {"bin": fake("agy_draw.py"), "env": {"HOME": home, "PLAN": plan}}});
    conf::save(c).unwrap();
    Studio { app: room.app(), plan, room, heard: Default::default() }
}

impl Studio {
    fn steps(&self, steps: &[&str]) {
        std::fs::write(&self.plan, json!({"steps": steps, "seen": []}).to_string()).unwrap();
    }

    /// 그리는 AI 가 받은 인자들.
    fn seen(&self) -> Vec<Vec<String>> {
        let plan: Value = serde_json::from_slice(&std::fs::read(&self.plan).unwrap()).unwrap();
        serde_json::from_value(plan["seen"].clone()).unwrap()
    }

    /// 이렇게 답하는 대화 AI 에게 말한다 → (보일 답, 붙은 것)
    fn say(&self, here: Value, answer: &str) -> (String, Vec<Value>) {
        let s = &self.app.store;
        let me = s.add_talk("me", "그려 줘", true, json!({}));
        let reply = s.add_talk("hub", "", false, json!({"reply_to": me}));
        let (heard, answer) = (self.heard.clone(), answer.to_string());
        let who = ai("one", move |req, _, _| {
            heard.lock().unwrap().push((req.system.clone(), req.prompt.clone()));
            Outcome { text: answer.clone(), session: Some("one-1".into()), ..Default::default() }
        });
        let t = Turn { me, reply, text: "그려 줘".into(), src: "hub".into(), here, ..Default::default() };
        reply::answer(&self.app, &t, vec![seat(who)]);
        let r = s.one("SELECT * FROM talk WHERE id=?", [reply]).unwrap();
        assert!(r.b("done"));
        (r.s("text").into(), r.json("extra")["media"].as_array().cloned().unwrap_or_default())
    }

    fn file(&self, item: &Value) -> PathBuf {
        crate::threads::find::behind(st(&item["url"])).unwrap()
    }
}

#[test]
fn a_picture_asked_for_in_a_talk_is_drawn_and_changed_there() {
    let s = studio();
    s.steps(&["ok"]);
    let began = Instant::now();
    let (text, pics) = s.say(json!({}), "[보여주기] 그리기: 창가 고양이 | 비 오는 창가의 회색 고양이");
    assert_eq!((text.as_str(), pics.len(), &pics[0]["caption"]), ("그렸어요.", 1, &json!("창가 고양이")));
    assert!(began.elapsed() < Duration::from_secs(15), "맺는말은 기다리지 않는다");
    let first = s.file(&pics[0]);
    assert_eq!(std::fs::read(&first).unwrap(), b"pic1");
    assert!(first.starts_with(s.room.join("작업실/첨부/그림").canonicalize().unwrap()) && st(&pics[0]["name"]).starts_with("창가-고양이-"), "{first:?}");
    let args = &s.seen()[0];
    let after = |k: &str| &args[args.iter().position(|a| a == k).unwrap() + 1];
    assert_eq!(after("--agent"), "plop-draw");
    let agent = std::fs::read_to_string(Path::new(after("--add-dir")).join(".agents/agents/plop-draw.md")).unwrap();
    assert!(agent.contains("tools: [generate_image]"), "{agent}");

    s.steps(&["ok"]);
    let (text, pics) = s.say(json!({}), "모자를 씌워 볼게요.\n[보여주기] 그리기: 모자 쓴 고양이 | 빨간 털모자를 씌운다 | 앞 그림");
    assert_eq!((text.as_str(), pics.len()), ("고쳤어요.", 1));
    let at = first.to_string_lossy().into_owned();
    assert!(s.seen()[0][0].contains(&at) && s.file(&pics[0]) != first);
    let told = s.heard.lock().unwrap().last().unwrap().1.clone();
    assert!(told.contains(&format!("- 창가 고양이 (plop 이 그린 그림, 파일은 {at})")), "{told}");

    // 가벼운 AI 는 "앞 그림" 자리에 파일을 적기도 한다
    s.steps(&["ok"]);
    assert_eq!(s.say(json!({}), &format!("[보여주기] 그리기: 고양이 | 모자를 씌운다 | {at}")).1.len(), 1);
    assert!(s.seen()[0][0].contains(&at));
    // 그린 것이 아닌 파일과 다른 대화의 그림은 내보내지 않는다
    s.steps(&["ok"]);
    for (here, which) in [(json!({}), "/etc/secret.png"), (json!({"thread": 3}), "앞 그림")] {
        let (text, pics) = s.say(here, &format!("[보여주기] 그리기: 사진 | 밝게 | {which}"));
        assert!(pics.is_empty() && text.contains("찾지 못했어요") && s.seen().is_empty(), "{text}");
    }
}

#[test]
fn a_picture_that_can_not_be_drawn_is_told_why() {
    let s = studio();
    const FULL: &str = "HTTP 503: No capacity available for model";
    s.steps(&[FULL, "ok"]);
    assert_eq!(s.say(json!({}), "[보여주기] 그리기: 달을 보는 토끼").1.len(), 1, "붐비면 다시 해 본다");
    s.steps(&[FULL; 5]);
    let (text, pics) = s.say(json!({}), "토끼 그림이에요.\n[보여주기] 그리기: 토끼 | 달을 보는 토끼");
    assert!(pics.is_empty() && text.starts_with("그림 그리는 곳이 지금 붐벼서") && s.seen().len() == 3, "{text}");
    s.steps(&["no"]);
    let (refused, _) = s.say(json!({}), "[보여주기] 그리기: 무엇");
    assert!(refused.contains("그리지 않아요") && s.app.store.get("draw_rest").is_null(), "{refused}");

    s.steps(&["HTTP 429: You have exhausted your capacity on this model. Your quota will reset after 87h32m6s."]);
    let (full, _) = s.say(json!({}), "[보여주기] 그리기: 토끼 | 달을 보는 토끼");
    let left = num(&s.app.store.get("draw_rest")["gemini"]) - now();
    assert!((left - 315126.0).abs() < 30.0 && s.seen().len() == 1, "{left}");
    s.say(json!({}), "네.");
    let system = s.heard.lock().unwrap().last().unwrap().0.clone();
    assert!(system.contains(&full) && !system.contains("그리기: 짧은 제목"), "쉬는 동안은 그렇게 알리게 한다");
    s.app.store.set("draw_rest", json!({"gemini": now() + 60.0}));
    let (soon, _) = s.say(json!({}), "[보여주기] 그리기: 토끼");
    assert!(soon.contains("잠시 뒤에"), "{soon}");
    s.app.store.set("draw_rest", json!({}));
    assert!(draw::aid(&s.app).contains("그리기: 짧은 제목"));

    // API 열쇠로는 그리지 않는다
    let mut c = (*conf::get()).clone();
    c["engines"]["gemini"]["env"]["GEMINI_API_KEY"] = json!("x");
    conf::save(c.clone()).unwrap();
    assert_eq!(draw::aid(&s.app), "");
    let (nobody, _) = s.say(json!({}), "[보여주기] 그리기: 토끼");
    c["engines"]["gemini"]["env"].as_object_mut().unwrap().shift_remove("GEMINI_API_KEY");
    c["talk_draw"] = json!(false);
    conf::save(c).unwrap();
    assert_eq!(draw::aid(&s.app), "");
    let fixed = ["그림 그리는 중", "그림 고치는 중", "그렸어요.", "고쳤어요."].into_iter().chain(draw::SAID).map(String::from);
    let korean = without_english(fixed.chain([text, refused, full, soon, nobody]));
    assert!(korean.is_empty(), "{korean:#?}");
}
