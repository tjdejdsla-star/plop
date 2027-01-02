use super::*;
use crate::http;
use crate::permissions::{kinds::Kind, levels};
use crate::store::{memory_store, NewAsk, NewJob};
use std::sync::Arc;
use std::time::Duration;

/// 문을 연 plop. 부른 쪽이 누구인지(사람의 프로그램인가 맡긴 일인가)까지 진짜처럼 가린다.
struct Open {
    app: A,
    _rt: tokio::runtime::Runtime,
}

type Said = Result<Value, (u16, String)>;

impl Open {
    fn new(name: &str) -> Open {
        crate::temp::data(name);
        let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(1).enable_all().build().unwrap();
        let app = App::with(rt.handle().clone(), memory_store());
        app.store.set("paused", true); // 줄에 선 일이 시작하지 않게. 시험에서는 진짜 AI 를 부르지 않는다
        let door = rt.block_on(tokio::net::TcpListener::bind("127.0.0.1:0")).unwrap();
        app.opened_at(door.local_addr().unwrap().port());
        rt.spawn(http::serve(app.clone(), door));
        Open { app, _rt: rt }
    }

    fn s(&self) -> &Store {
        &self.app.store
    }

    fn ask(&self, method: &str, path: &str, body: Value, heads: &[(&str, &str)]) -> Said {
        let mut r = axum::http::Request::builder().method(method).uri(format!("{}{path}", self.app.url())).header("Content-Type", "application/json");
        for (k, v) in heads {
            r = r.header(*k, *v);
        }
        let agent: ureq::Agent =
            ureq::Agent::config_builder().http_status_as_error(false).proxy(None).timeout_global(Some(Duration::from_secs(20))).build().into();
        let mut got = agent.run(r.body(if body.is_null() { String::new() } else { body.to_string() }).unwrap()).unwrap();
        let (code, v) = (got.status().as_u16(), got.body_mut().read_json::<Value>().unwrap());
        if code == 200 {
            Ok(v)
        } else {
            Err((code, st(&v["error"]).to_string()))
        }
    }

    fn post(&self, path: &str, body: Value) -> Said {
        self.ask("POST", path, body, &[])
    }

    fn get(&self, path: &str) -> Said {
        self.ask("GET", path, Value::Null, &[])
    }

    fn job(&self, text: &str, src: &str) -> i64 {
        let entry = self.s().add_entry(text, src, None);
        self.s().add_job(NewJob { entry: Some(entry), title: text.into(), raw: text.into(), body: Some(text.into()), ..NewJob::default() })
    }

    /// 일이 plop 의 도구를 부른다.
    fn tool(&self, jid: i64, name: &str, d: Value) -> Said {
        let env = server(&self.app, jid, false).unwrap()["env"].clone();
        let heads = [("X-Plop-Job", st(&env["PLOP_JOB_ID"])), ("X-Plop-Token", st(&env["PLOP_TICKET"]))];
        self.ask("POST", &format!("/internal/plop/{name}"), d, &heads)
    }

    fn key(&self, name: &str, scope: &[&str]) -> String {
        st(&self.post("/keys/scoped", json!({"name": name, "scope": scope})).unwrap()["key"]).to_string()
    }
}

fn code(r: Said) -> u16 {
    r.map_or_else(|(code, _)| code, |_| 200)
}

#[test]
fn an_agent_tells_asks_and_hears_back() {
    let p = Open::new("agents-mail");
    let id =
        p.post("/agent/send", json!({"agent": "diary", "label": "일기 봇", "text": "몇 시에 쓸까요?", "kind": "ask", "options": ["9시", "10시"], "nid": "d1"}));
    let id = int(&id.unwrap()["id"]);
    assert_eq!(p.get(&format!("/agent/reply/{id}")).unwrap(), json!({"status": "pending"}));
    p.post(&format!("/msg/{id}/reply"), json!({"option": 0})).unwrap();
    let said = p.get(&format!("/agent/reply/{id}?wait=5")).unwrap();
    assert_eq!((&said["status"], &said["text"]), (&json!("answered"), &json!("9시")));
    assert_eq!(p.post("/agent/settle", json!({"agent": "diary", "nid": "d1"})).unwrap()["settled"], json!(0), "답한 것은 거둘 것이 없다");
    let box1 = p.get("/agent/inbox?agent=diary").unwrap();
    assert_eq!(box1["msgs"].as_array().unwrap().len(), 1);
    let next = int(&box1["next"]);
    assert_eq!(p.get(&format!("/agent/inbox?agent=diary&after={next}")).unwrap(), json!({"msgs": [], "next": next}));
    p.post("/agent/commands", json!({"agent": "diary", "commands": [{"cmd": "/오늘", "desc": "오늘 일기"}, {"desc": "이름 없음"}]})).unwrap();
    p.post("/agent/typing", json!({"agent": "diary"})).unwrap();
    let who = p.s().one("SELECT * FROM agents WHERE id='diary'", []).unwrap();
    assert_eq!((who.s("label"), parse(who.s("commands"))), ("일기 봇", json!([{"cmd": "/오늘", "desc": "오늘 일기"}])));
    assert!(who.f("typing") > now());
}

#[test]
fn a_bad_name_or_an_empty_line_is_refused() {
    let p = Open::new("agents-names");
    for name in [json!("../x"), json!("일기"), json!(""), json!("a".repeat(41)), json!(3)] {
        assert_eq!(code(p.post("/agent/send", json!({"agent": name, "text": "안녕"}))), 400);
    }
    assert_eq!(code(p.post("/agent/send", json!({"agent": "diary", "text": " "}))), 400);
    assert_eq!(code(p.post("/agent/settle", json!({"agent": "diary", "nid": "done-3"}))), 400, "plop 의 알림 이름은 쓰지 못한다");
    assert_eq!(code(p.get("/agent/reply/99")), 404);
    let phone = crate::http::test_call(&p.app, "POST", "/agent/send", json!({"agent": "diary", "text": "안녕"}));
    assert_eq!(phone.0, 401);
}

#[test]
fn todays_data_keeps_only_what_the_screen_knows() {
    let p = Open::new("agents-today");
    let d = json!({"agent": "school", "day": "2030-01-02", "events": [{"title": "회의", "start": "10:00"}, {"start": "11:00"}], "secret": "x"});
    let out = p.post("/agent/today", d).unwrap();
    assert_eq!((&out["day"], &out["kept"]), (&json!("2030-01-02"), &json!(["events"])));
    let kept = p.s().today_get(Some("2030-01-02"));
    assert!(kept.to_string().contains("회의") && !kept.to_string().contains("secret"));
    assert_eq!(p.get("/today?day=2030-01-02").unwrap(), kept);
}

#[test]
fn deadlines_marked_done_in_the_old_plop_are_told_to_their_agent() {
    let p = Open::new("agents-due");
    p.s().set("due_done", json!({"school\ta": {"agent": "school", "key": "a", "done": true}, "diary\tb": {"agent": "diary", "key": "b", "done": true}}));
    let out = p.get("/agent/due/done?agent=school").unwrap();
    assert_eq!(out["items"], json!([{"agent": "school", "key": "a", "done": true}]));
    assert_eq!(code(p.get("/agent/due/done")), 400);
}

#[test]
fn a_narrow_key_is_shown_once_and_opens_only_its_scope() {
    let p = Open::new("agents-keys");
    let key = p.key("내 메모 앱", &["capture"]);
    assert!(key.starts_with("plp_") && !p.s().get("extend_keys").to_string().contains(&key));
    let listed = p.get("/keys/scoped").unwrap();
    assert_eq!((&listed["keys"][0]["name"], &listed["keys"][0]["used"]), (&json!("내 메모 앱"), &Value::Null));
    assert_eq!(code(p.post("/keys/scoped", json!({"name": "내 메모 앱", "scope": ["signal"]}))), 409);
    assert_eq!(code(p.post("/keys/scoped", json!({"name": "a/b", "scope": ["signal"]}))), 400);
    assert_eq!(code(p.post("/keys/scoped", json!({"name": "다른 앱", "scope": ["admin"]}))), 400);
    let signal = json!({"source": "ci", "title": "빌드 실패"});
    assert_eq!(code(p.ask("POST", "/signal", signal.clone(), &[("X-Plop-Key", &key)])), 401);
    assert_eq!(code(p.ask("POST", "/capture", json!({"text": "안녕"}), &[("X-Plop-Key", "plp_wrong")])), 401);
    let ci = p.key("빌드", &["signal"]);
    assert_eq!(code(p.ask("POST", "/signal", signal, &[("X-Plop-Key", &ci)])), 200);
    assert!(p.get("/keys/scoped").unwrap()["keys"].as_array().unwrap().iter().any(|k| k["name"] == "빌드" && num(&k["used"]) > 0.0));
    p.post(&format!("/keys/scoped/{}/delete", crate::util::url_part("내 메모 앱")), Value::Null).unwrap();
    assert_eq!(code(p.ask("POST", "/capture", json!({"text": "안녕"}), &[("X-Plop-Key", &key)])), 401);
    for n in 0..19 {
        p.key(&format!("앱 {n}"), &["capture"]);
    }
    assert_eq!(code(p.post("/keys/scoped", json!({"name": "넘친 앱", "scope": ["capture"]}))), 409);
}

#[test]
fn a_line_with_a_narrow_key_cannot_choose_its_level_or_folder() {
    let p = Open::new("agents-capture");
    conf::save(json!({"perm_level": "manual"})).unwrap();
    let key = p.key("메모", &["capture"]);
    let away = json!({"text": "표를 정리해 줘", "mode": "task", "folder": conf::home()});
    assert_eq!(code(p.ask("POST", "/capture", away, &[("X-Plop-Key", &key)])), 403);
    let line = json!({"text": "표를 정리해 줘", "mode": "task", "perm": "super", "schema": {"type": "object"}});
    let out = p.ask("POST", "/capture", line, &[("X-Plop-Key", &key)]).unwrap();
    assert_eq!(out["schema_jobs"], out["parts"].as_array().unwrap().iter().map(|j| j["id"].clone()).collect::<Value>());
    let job = p.s().job(int(&out["parts"][0]["id"])).unwrap();
    let level = |j: &Row| levels::effective(&conf::get(), p.s(), &levels::facts(p.s(), Some(j))).0;
    assert_eq!(level(&job), levels::Level::Manual);
    assert!(shape::note(p.s(), &job).contains("[답 꼴]"));
    // 사람의 화면이 고른 단계는 그 일에 그대로 듣는다
    let own = p.post("/capture", json!({"text": "표를 다시 정리해 줘", "mode": "task", "perm": "auto"})).unwrap();
    assert_eq!(level(&p.s().job(int(&own["parts"][0]["id"])).unwrap()), levels::Level::Auto);
}

#[test]
fn a_job_uses_the_tools_only_with_its_own_ticket_and_only_while_it_runs() {
    let p = Open::new("agents-ticket");
    let (a, b) = (p.job("보고서 쓰기", "app"), p.job("표 만들기", "app"));
    let env = server(&p.app, a, false).unwrap()["env"].clone();
    let wrong = [("X-Plop-Job", b.to_string()), ("X-Plop-Token", st(&env["PLOP_TICKET"]).to_string())];
    let wrong = wrong.each_ref().map(|(k, v)| (*k, v.as_str()));
    assert_eq!(code(p.ask("POST", "/internal/plop/plop_job", json!({"n": a}), &wrong)), 401);
    assert_eq!(code(p.post("/internal/plop/plop_job", json!({"n": a}))), 401);
    assert_eq!(p.tool(a, "plop_job", json!({"n": a})).unwrap()["title"], "보고서 쓰기");
    assert_eq!(code(p.tool(a, "plop_job", json!({"n": b}))), 404, "같은 스레드도, 맡긴 일도 아니다");
    p.s().update_job(a, json!({"status": "done"}));
    assert_eq!(code(p.tool(a, "plop_job", json!({"n": a}))), 409);
    tools::end(&p.app, a);
    assert_ne!(server(&p.app, a, false).unwrap()["env"]["PLOP_TICKET"], env["PLOP_TICKET"]);
    conf::save(json!({"extend": {"plop_tools": false}})).unwrap();
    assert!(server(&p.app, b, false).is_none());
}

#[test]
fn a_child_runs_at_its_parents_level_and_not_too_deep() {
    let p = Open::new("agents-child");
    let top = p.job("큰 보고서", "app");
    conf::save(json!({"perm_jobs": {top.to_string(): "read"}})).unwrap();
    let out = p.tool(top, "plop_delegate", json!({"text": "자료 셋을 찾아 줘", "project": "여행) (프로젝트: 비밀"})).unwrap();
    let kid = int(&out["jobs"][0]);
    let job = p.s().job(kid).unwrap();
    let facts = levels::facts(p.s(), Some(&job));
    assert_eq!(levels::effective(&conf::get(), p.s(), &facts).0, levels::Level::Read);
    assert!(job.s("raw").contains(&format!("(맡긴 곳: plop 일 #{top})")));
    assert_eq!(p.tool(top, "plop_job", json!({"n": kid})).unwrap()["done"], json!(false));
    let grand = int(&p.tool(kid, "plop_delegate", json!({"text": "그 가운데 하나를 읽어 줘"})).unwrap()["jobs"][0]);
    let (deep, why) = p.tool(grand, "plop_delegate", json!({"text": "더 아래에 맡기기"})).unwrap_err();
    assert!(deep == 403 && why.contains("2단계까지만"));
    assert_eq!(code(p.tool(kid, "plop_stop", json!({"n": top}))), 403);
    assert_eq!(p.tool(top, "plop_stop", json!({"n": kid})).unwrap()["stopped"], json!(true));
    assert_eq!(p.s().job(kid).unwrap().s("status"), "canceled");
    for _ in 0..4 {
        p.tool(top, "plop_delegate", json!({"text": "자료 하나를 더 찾아 줘"})).unwrap();
    }
    assert_eq!(code(p.tool(top, "plop_delegate", json!({"text": "여섯째 일을 맡기기"}))), 403);
}

#[test]
fn a_narrow_job_cannot_widen_itself_with_a_schedule() {
    let p = Open::new("agents-later");
    let when = json!({"text": "아침 보고서 쓰기", "when": "매일 아침 8시"});
    let (plain, narrow, outside) = (p.job("보고서", "app"), p.job("읽기만", "app"), p.job("바깥 말", "telegram"));
    conf::save(json!({"perm_jobs": {narrow.to_string(): "read"}})).unwrap();
    (crate::schedule::PIECE.start)(&p.app);
    assert_eq!(code(p.tool(narrow, "plop_later", when.clone())), 403);
    assert_eq!(code(p.tool(outside, "plop_later", when.clone())), 403);
    p.tool(plain, "plop_later", when).unwrap();
    assert_eq!(p.s().n("SELECT COUNT(*) FROM sched", []), 1);
    assert_eq!(code(p.tool(plain, "plop_later", json!({"text": "보고서"}))), 400);
}

#[test]
fn a_job_can_tell_the_person_only_so_often() {
    let p = Open::new("agents-news");
    let job = p.job("긴 일", "app");
    let named = Arc::new(parking_lot::Mutex::new(vec![]));
    let ear = named.clone();
    p.s().notify_fns.write().push(Arc::new(move |_, title, _, _| ear.lock().push(title.to_string())));
    for _ in 0..10 {
        p.tool(job, "plop_notify", json!({"text": "절반 했어요"})).unwrap();
    }
    assert_eq!(code(p.tool(job, "plop_notify", json!({"text": "또 알려요"}))), 403);
    assert_eq!(*named.lock(), ["긴 일"; 10], "알림의 이름은 일의 이름이다");
    assert_eq!(code(p.tool(job, "plop_ask_thread", json!({"thread": 999, "question": "지금 어디까지 했나요?"}))), 404);
}

#[test]
fn why_work_was_handed_over_is_for_the_screen_and_not_for_the_next_ai() {
    let p = Open::new("agents-why");
    let top = p.job("숙소 찾기", "app");
    let thread = crate::threads::open(p.s(), None, "가을 여행");
    crate::threads::attach(p.s(), "job", top, thread);
    let out = p.tool(top, "plop_delegate", json!({"text": "취소 규정을 찾아 줘", "why": "취소가 되는 곳만 남기려고"})).unwrap();
    let kid = p.s().job(int(&out["jobs"][0])).unwrap();
    assert!(!kid.s("raw").contains("남기려고") && !kid.s("body").contains("남기려고"), "{}", kid.s("raw"));
    let want = "'숙소 찾기'에서 맡겼어요\n맡긴 일: 취소 규정을 찾아 줘\n이유: 취소가 되는 곳만 남기려고 해요.";
    assert_eq!(crate::threads::handed::of_job(p.s(), &kid).text, want);
    let page = p.get(&format!("/threads/{thread}")).unwrap();
    let mine: Vec<&str> = page["items"].as_array().unwrap().iter().filter(|i| i["who"] == "me").map(|i| st(&i["text"])).collect();
    assert_eq!(mine.iter().filter(|t| t.contains("취소 규정")).collect::<Vec<_>>(), [&want], "스레드에는 한 번만 보인다");
    let said = p.s().one("SELECT * FROM talk WHERE role='me' ORDER BY id DESC LIMIT 1", []).unwrap();
    assert_eq!(p.s().talk_public(&said)["text"], want, "첫 화면의 대화도 같은 글이다");
    assert_eq!(p.s().ask_job(Some(kid.i("id"))).unwrap()["asked"], "취소 규정을 찾아 줘", "카드의 맡긴 말");
}

#[test]
fn an_outside_ai_sees_only_what_it_handed_over() {
    let p = Open::new("agents-outside");
    let key = p.key("책상 AI", &["capture", "status", "result", "answer"]);
    let heads: &[(&str, &str)] = &[("X-Plop-Key", &key)];
    let use_ = |tool: &str, d: Value| p.ask("POST", &format!("/plop/outside/{tool}"), d, heads);
    let stranger = p.job("남의 일", "app");
    let out = use_("plop_capture", json!({"text": "표를 만들어 줘", "schema": {"type": "object"}})).unwrap();
    let n = int(&out["jobs"][0]);
    assert_eq!(out["schema"], json!(true));
    assert_eq!(use_("plop_status", json!({"n": n})).unwrap()["done"], json!(false));
    assert_eq!((code(use_("plop_status", json!({"n": stranger}))), code(use_("plop_result", json!({"n": stranger})))), (404, 404));
    assert_eq!(use_("plop_result", json!({"n": n})).unwrap()["done"], json!(false));
    p.s().update_job(n, json!({"status": "done", "summary": "표 하나", "result_text": "했어요\n답 꼴:\n```json\n{\"rows\": 3}\n```"}));
    let done = use_("plop_result", json!({"n": n})).unwrap();
    assert_eq!((&done["answer"], &done["summary"]), (&json!({"rows": 3}), &json!("표 하나")));
    assert_eq!(code(p.post("/plop/outside/plop_status", json!({"n": n}))), 401, "키 없이는 안 된다");
    let narrow = p.key("보기만", &["status"]);
    assert_eq!(code(p.ask("POST", "/plop/outside/plop_capture", json!({"text": "표를 만들어 줘"}), &[("X-Plop-Key", &narrow)])), 401);
    assert_eq!(code(p.ask("POST", "/plop/outside/plop_status", json!({"n": n}), &[("X-Plop-Key", &narrow)])), 404);
    for _ in 0..19 {
        use_("plop_capture", json!({"text": "또 하나 만들어 줘"})).unwrap();
    }
    assert_eq!(code(use_("plop_capture", json!({"text": "스물한 번째"}))), 429);
}

#[test]
fn an_outside_ai_answers_only_harmless_cards_of_its_own_jobs() {
    let p = Open::new("agents-cards");
    let key = p.key("책상 AI", &["capture", "answer"]);
    let heads: &[(&str, &str)] = &[("X-Plop-Key", &key)];
    let use_ = |d: Value| p.ask("POST", "/plop/outside/plop_ask", d, heads);
    let out = p.ask("POST", "/plop/outside/plop_capture", json!({"text": "표를 만들어 줘"}), heads).unwrap();
    let (mine, other) = (int(&out["jobs"][0]), p.job("남의 일", "app"));
    let card = |job: i64, cat: Kind| {
        p.s().add_ask(NewAsk {
            kind: "tool".into(),
            title: "해도 될까요?".into(),
            what: "x".into(),
            job: Some(job),
            cat: Some(cat.id().into()),
            ..NewAsk::default()
        })
    };
    let web = card(mine, Kind::Web);
    let send = card(mine, Kind::Send);
    let far = card(other, Kind::Web);
    let shown: Vec<i64> = use_(json!({})).unwrap()["waiting"].as_array().unwrap().iter().map(|a| int(&a["id"])).collect();
    assert_eq!(shown, [web]);
    assert_eq!(code(use_(json!({"id": send, "allow": true}))), 403);
    assert_eq!(code(use_(json!({"id": far, "allow": true}))), 404);
    assert_eq!(code(use_(json!({"id": web, "allow": "yes"}))), 400);
    assert_eq!(use_(json!({"id": web, "allow": true})).unwrap()["answered"], json!(true));
    assert_eq!((p.s().ask(web).unwrap().s("status"), p.s().ask(send).unwrap().s("status")), ("allowed", "pending"));
    assert_eq!(code(use_(json!({"id": web, "allow": true}))), 409);
    assert_eq!(code(use_(json!({"n": other, "text": "이어서 해 줘"}))), 404);
}

#[test]
fn the_piece_to_paste_has_no_key_in_it() {
    let p = Open::new("agents-config");
    let c = p.get("/extend/plop-mcp/config").unwrap();
    let server = &c["config"]["mcpServers"]["plop"];
    assert_eq!((&server["args"], &server["env"]["PLOP_KEY"]), (&json!(["tools", "--outside"]), &json!("")));
    assert_eq!(server["env"]["PLOP_URL"], json!(p.app.url()));
    assert_eq!(c["scopes"], json!(["capture", "status", "result", "answer"]));
}

/// 일이 끝나며 결과 끝에 줄을 남긴다.
fn ends(p: &Open, job: i64, text: &str) {
    p.s().update_job(job, json!({"status": "done", "result_text": text}));
    let j = p.s().job(job).unwrap();
    (super::PIECE.finished)(&p.app, &j, &crate::store::Finish { text: Some(text.into()), ..Default::default() });
}

fn card(p: &Open, job: i64) -> Row {
    crate::choice::pending_for(p.s(), &[job]).pop().expect("카드가 있어야 한다")
}

#[test]
fn a_schedule_asked_for_at_the_end_is_made_only_when_the_person_says_so() {
    let p = Open::new("agents-left-sched");
    (crate::schedule::PIECE.start)(&p.app);
    let job = p.job("보고서", "app");
    let thread = crate::threads::open(p.s(), None, "보고서");
    crate::threads::attach(p.s(), "job", job, thread);
    ends(&p, job, "다 했어요.\n예약: 매주 월요일 9시 | 지표 다시 보기\n예약: 언젠가 | 다시 보기");
    let a = card(&p, job);
    assert_eq!(a.s("title"), "'지표 다시 보기' 예약을 만들까요?");
    assert_eq!(crate::choice::pending_for(p.s(), &[job]).len(), 1, "때를 모르는 것은 묻지 않는다");
    assert_eq!(p.s().n("SELECT COUNT(*) FROM sched", []), 0);
    let out = p.post(&format!("/ask/{}", a.i("id")), json!({"pick": 0})).unwrap();
    assert!(st(&out["say"]).contains("지표 다시 보기"), "{out}");
    assert_eq!((st(&out["item"]["text"]), int(&out["item"]["thread"])), ("지표 다시 보기", thread), "{out}");
    assert_eq!(p.s().job(job).unwrap().s("status"), "done", "예약만 만들고 일은 다시 돌지 않는다");
    // 만들지 않기
    ends(&p, job, "예약: 매일 아침 8시 | 날씨 보기");
    p.post(&format!("/ask/{}", card(&p, job).i("id")), json!({"pick": 1})).unwrap();
    assert_eq!(p.s().n("SELECT COUNT(*) FROM sched", []), 1);
    assert_eq!(p.s().job(job).unwrap().s("status"), "done");
}

#[test]
fn a_login_asked_for_at_the_end_opens_only_a_web_page() {
    let p = Open::new("agents-left-login");
    let job = p.job("올리기", "app");
    ends(&p, job, "로그인: file:///C:/Windows/system32/calc.exe | 계산기");
    ends(&p, job, "로그인: https://a.example/\" & calc | 나쁜 주소");
    assert!(crate::choice::pending_for(p.s(), &[job]).is_empty());
    ends(&p, job, "거의 다 했어요.\n로그인: https://github.com/login | GitHub");
    let a = card(&p, job);
    assert_eq!(a.s("title"), "GitHub에 로그인이 필요해요. 지금 열까요?");
    assert!(a.json("more")["options"][0]["does"].to_string().contains(": github.com\""), "어디로 가는지 보인다");
    p.post(&format!("/ask/{}", a.i("id")), json!({"pick": 1})).unwrap();
    assert_eq!(p.s().job(job).unwrap().s("status"), "done");
    let go = json!({"label": "이어 하기"});
    let q = json!({"q": "로그인을 마쳤나요?", "options": [go, {"label": "그만두기"}]});
    let next = crate::choice::Question { then: Some(json!({"go": true})), ..crate::choice::Question::of(&q, "login") };
    let id = crate::choice::create(p.s(), job, &next).unwrap();
    assert_eq!(p.post(&format!("/ask/{id}"), json!({"pick": 0})).unwrap()["continued"], json!(true));
    let j = p.s().job(job).unwrap();
    assert_eq!((j.s("status"), j.s("followup").contains("로그인을 마쳤어")), ("queued", true));
}

#[test]
fn what_was_handed_down_at_the_end_comes_back_together() {
    let p = Open::new("agents-left-kids");
    let (top, near, far) = (p.job("큰 보고서", "app"), p.job("자료 찾기", "app"), p.job("남의 일", "app"));
    let thread = crate::threads::open(p.s(), None, "보고서");
    [top, near].iter().for_each(|j| crate::threads::attach(p.s(), "job", *j, thread));
    ends(
        &p,
        top,
        &format!("맡기기: 표를 만들어 줘 | 한눈에 견주려고\n묻기: #{near} | 자료가 몇 개였나요? | 빠진 것이 있는지 보려고\n묻기: #{far} | 비밀이 무엇인가요?"),
    );
    let kids = || p.s().get(&format!("left:{top}"))["kids"].as_array().cloned().unwrap_or_default();
    let tick = || (super::PIECE.tick)(&p.app);
    tick();
    assert_eq!(kids().len(), 1, "아직 하는 일에는 끝난 뒤에 묻는다");
    p.s().update_job(near, json!({"status": "done", "result_text": "자료는 일곱 개예요."}));
    tick();
    assert_eq!(kids().len(), 2);
    let asked = p.s().job(int(&kids()[1]["job"])).unwrap();
    assert!(asked.s("raw").contains("자료는 일곱 개예요.") && asked.s("raw").contains("아무것도 고치지 말고"), "{}", asked.s("raw"));
    let shown = |n: usize| crate::threads::handed::of_job(p.s(), &p.s().job(int(&kids()[n]["job"])).unwrap()).text;
    assert_eq!(shown(0), "'큰 보고서'에서 맡겼어요\n맡긴 일: 표를 만들어 줘\n이유: 한눈에 견주려고 해요.");
    assert_eq!(shown(1), "'큰 보고서'에서 물었어요\n질문: 자료가 몇 개였나요?\n이유: 빠진 것이 있는지 보려고 해요.");
    p.s().update_job(int(&kids()[0]["job"]), json!({"status": "done", "result_text": "표를 만들었어요."}));
    tick();
    assert_eq!(p.s().job(top).unwrap().s("status"), "done", "하나라도 하는 중이면 기다린다");
    p.s().update_job(asked.i("id"), json!({"status": "failed", "error": "한도에 닿았어요"}));
    tick();
    let j = p.s().job(top).unwrap();
    assert_eq!(j.s("status"), "queued");
    assert!(j.s("followup").contains("표를 만들었어요.") && j.s("followup").contains("자료가 몇 개였나요? (끝내지 못함)"), "{}", j.s("followup"));
    assert_eq!(crate::threads::rounds::typed(p.s(), &j), "", "돌아온 결과는 사람이 한 말이 아니다");
    assert_eq!(crate::store::plan_of(&j).last().unwrap()["t"], "맡긴 일의 결과를 받아 마무리하기");
    assert!(p.s().get(&format!("left:{top}")).is_null());
}

#[test]
fn a_question_between_threads_keeps_its_words_and_shows_plain_ones() {
    let p = Open::new("agents-passed");
    let s = p.s();
    let (asker, told) = (p.job("숙소 찾기", "app"), p.job("일정 초안", "app"));
    let place = |job: i64| {
        crate::threads::of(s, "job", job).unwrap_or_else(|| {
            s.x("INSERT INTO threads(title,state,created,updated) SELECT title,'open',1,1 FROM jobs WHERE id=?", [job]);
            let t = s.n("SELECT MAX(id) FROM threads", []);
            s.x("INSERT INTO thread_items(thread,kind,ref,at) VALUES(?,'job',?,1)", [t, job]);
            t
        })
    };
    let (from, to) = (place(asker), place(told));
    let question = format!("일 #{told} 의 day3_end 를 찾고 있어요. 셋째 날은 어디에서 끝나나요? tmp/trip-1b 에서 보고 짧게 답해 주세요.");
    let answer = format!("항구예요.\n\n- 일 #{told} 의 tmp/trip-1b 를 보세요\n- day3_end 는 옛 값이에요");
    let got = std::thread::scope(|scope| {
        let call = scope.spawn(|| p.tool(asker, "plop_ask_thread", json!({"thread": to, "question": question})));
        let reply = s.wait_for(10.0, || s.one("SELECT id FROM talk WHERE role='hub'", []).map(|r| r.i("id")));
        s.set_talk(reply.unwrap(), &answer, true, false, None);
        call.join().unwrap().unwrap()
    });
    assert_eq!(got["answer"], json!(answer), "물은 AI 는 원래 글을 받는다");
    let kept = s.one("SELECT text FROM talk WHERE role='me'", []).unwrap();
    assert_eq!(kept.s("text"), format!("[plop 일 #{asker} 이 묻는 말] {question}"));
    let home = s.talk_list(10);
    assert_eq!(home[0]["role"], "hub");
    assert_eq!(home[1]["reply_from"]["title"], "일정 초안");
    assert_eq!(s.talk_list(1)[0]["reply_from"]["text"], "항구예요.");
    for suffix in ["", "?steps=3&cards=3"] {
        let seen = p.get(&format!("/threads/{to}{suffix}")).unwrap();
        let talk: Vec<_> = seen["items"].as_array().unwrap().iter().filter(|i| i["kind"] == "talk" && i["id"].is_number()).collect();
        assert_eq!(talk.len(), 2, "{talk:?}");
        assert_eq!((&talk[0]["who"], &talk[0]["from"]["thread"]), (&json!("plop"), &json!(from)));
        assert_eq!(talk[0]["text"], "「숙소 찾기」에서 물었어요\n셋째 날은 어디에서 끝나나요?");
        assert_eq!(talk[1]["text"], "「일정 초안」에서 답했어요\n항구예요.");
        assert_eq!(talk[1]["reply_from"]["thread"], to);
        assert_eq!(seen["last"], "「일정 초안」에서 답했어요 항구예요.");
        let all = json!([talk, home, p.get("/threads").unwrap()]).to_string();
        assert!(!all.contains("day3_end") && !all.contains("trip-1b") && !all.contains("묻는 말"), "{all}");
    }
    let found = p.get("/find?where=talk&q=day3_end").unwrap();
    assert_eq!(found["items"][0]["role"], "hub");
    assert_eq!(found["items"][1]["role"], "hub");
    assert!(!found["items"].to_string().contains("day3_end"));
    let context = crate::threads::card::context(s, to, &[]);
    assert!(context.contains("day3_end"), "{context}");
}

#[test]
fn one_delegation_one_child_even_in_an_idle_thread_with_an_open_question() {
    for (name, thread, sibling, asked) in [("alone", true, false, false), ("two", true, true, false), ("none", false, false, false), ("ask", true, true, true)]
    {
        let p = Open::new(name);
        let s = p.s();
        let id = p.job("큰 보고서", "app");
        let mut question = None;
        if thread {
            let t = crate::threads::open(s, None, "작업");
            crate::threads::attach(s, "job", id, t);
            if sibling {
                let n = p.job("다른 일", "app");
                crate::threads::attach(s, "job", n, t);
                if asked {
                    ends(&p, n, "로그인: https://example.org | 자료 찾기");
                    question = Some(card(&p, n).i("id"));
                }
            }
        }
        ends(&p, id, "맡기기: 자료 세 개를 모아 줘 | 검토");
        let rec = s.get(&format!("left:{id}"));
        let child = int(&rec["kids"][0]["job"]);
        assert!(child > id, "{rec}");
        assert_eq!(s.job(id).unwrap().s("status"), "done");
        assert_eq!(s.get(&format!("plop_job:{child}"))["parent"], id);
        if let Some(q) = question {
            assert_eq!(s.ask(q).unwrap().s("status"), "pending");
        }
        ends(&p, child, "정리한 표");
        (super::PIECE.tick)(&p.app);
        assert!(s.job(id).unwrap().s("followup").contains("정리한 표"));
    }
}

#[test]
fn grandchildren_questions_cancel_and_replayed_notifications_do_not_duplicate_a_return() {
    use crate::threads;
    let p = Open::new("tree-resume");
    let s = p.s();
    let top = p.job("보고서", "app");
    let t = threads::open(s, None, "보고서");
    threads::attach(s, "job", top, t);
    let pending = |id: i64| s.get(&format!("left:{id}"));
    let child = |id| int(&pending(id)["kids"][0]["job"]);
    let tick = || (super::PIECE.tick)(&p.app);
    ends(&p, top, "맡기기: 표를 만들어 줘");
    let sub = child(top);
    ends(&p, sub, &format!("중간 답\n맡기기: 숫자를 세어 줘\n묻기: #{top} | 앞에서 맡긴 일을 다시 기다려도 될까?"));
    let leaf = child(sub);
    assert!(leaf > sub && pending(sub)["waits"] == json!([]));
    tick();
    assert_eq!(s.job(top).unwrap().s("status"), "done");
    s.update_job(leaf, json!({"status":"canceled","result_text":"이전 답","error":"직접 취소"}));
    tick();
    let back = s.job(sub).unwrap();
    assert!(back.s("followup").contains("취소됨") && back.s("followup").contains("직접 취소"));
    assert!(!back.s("followup").contains("이전 답"));
    ends(&p, sub, "최종 표");
    let ask = s.add_ask(NewAsk { job: Some(sub), kind: "tool".into(), title: "열까요?".into(), ..Default::default() });
    tick();
    assert!(!pending(top).is_null());
    s.expire_ask(ask);
    s.set(&format!("later:{sub}"), json!(["고쳐 줘"]));
    tick();
    assert!(!pending(top).is_null());
    s.del(&format!("later:{sub}"));
    let replay = pending(top);
    std::thread::scope(|scope| {
        for _ in 0..6 {
            scope.spawn(tick);
        }
    });
    let got = s.job(top).unwrap();
    assert_eq!(got.s("status"), "queued");
    assert!(!got.s("followup").contains("중간 답"));
    assert_eq!(got.s("followup").matches("최종 표").count(), 1);
    assert!(!s.get(&format!("left_returned:{top}")).is_null());
    ends(&p, top, "모두 끝");
    s.set(&format!("left:{top}"), replay);
    tick();
    assert_eq!(s.job(top).unwrap().s("status"), "done");
    assert!(pending(top).is_null());
}

#[test]
fn old_self_reference_cannot_restart_a_job() {
    let p = Open::new("old-self");
    let id = p.job("자료 찾기", "app");
    ends(&p, id, "마침");
    let key = format!("left:{id}");
    p.s().set(&key, json!({"kids":[{"job":id,"q":"과거 위임"}],"waits":[]}));
    (super::PIECE.tick)(&p.app);
    assert!(p.s().get(&key).is_null());
    assert_eq!(p.s().job(id).unwrap().s("status"), "done");
}
