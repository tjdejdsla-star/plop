//! 지켜보기가 지켜야 할 약속(server/tests/signals_1210_test.py, sig3_1211_test.py, watchadd_1217_test.py 와 같은 것).
use super::card::{self, News};
use super::found::{self, Program};
use super::words::{self, From};
use super::{github, server, sources, Live};
use crate::prelude::*;
use crate::testing::{without_english, Plop};
use crate::threads::{self, inbox};
use std::cell::RefCell;
use std::path::Path;

impl Plop {
    fn rows(&self, sql: &str) -> Vec<Row> {
        self.store().q(&format!("SELECT * FROM signals {sql} ORDER BY id"), [])
    }

    fn knock(&self, up: bool) {
        server::look(&self.app, &sources::read(self.store(), "server"), &|_| up);
    }

    fn set(&self, id: &str, change: Value) {
        sources::set(&self.app, id, &change).unwrap();
    }

    fn watch(&self, label: &str, url: &str) -> Value {
        server::add(&self.app, label, url, None).unwrap()
    }

    /// 스레드에 남은 plop 의 말.
    fn lines(&self, thread: i64) -> Vec<String> {
        let sql = "SELECT a.text FROM thread_items i JOIN talk a ON a.id=i.ref WHERE i.kind='talk' AND i.thread=? ORDER BY a.id";
        self.store().q(sql, [thread]).iter().map(|r| r.s("text").to_string()).collect()
    }

    /// 알림함의 내 차례에 있는 이 스레드의 카드.
    fn card(&self, thread: i64) -> Value {
        inbox::brief(self.store()).me.into_iter().find(|t| t["id"] == thread).map_or(Value::Null, |t| t["need"].clone())
    }

    fn jobs(&self) -> Vec<Row> {
        self.store().q("SELECT * FROM jobs ORDER BY id", [])
    }

    fn hear(&self, text: &str, outside: bool, ai: bool) -> (String, &'static str) {
        words::hear(&self.app, text, From { outside, ai }).map_or((String::new(), "none"), |d| (d.say, d.did))
    }
}

fn plain(key: &str, who: &str) -> News {
    News {
        source: "hook",
        key: key.into(),
        title: "택배 도착".into(),
        ask: "택배 알림이 왔어요.".into(),
        task: "택배 확인".into(),
        who: who.into(),
        ..News::default()
    }
}

fn ids(need: &Value) -> Vec<&str> {
    need["acts"].as_array().into_iter().flatten().map(|a| st(&a["id"])).collect()
}

#[test]
fn a_server_that_misses_twice_asks_and_comes_back_by_itself() {
    let p = Plop::new();
    p.watch("상점", "http://127.0.0.1:8711/");
    p.knock(true);
    p.knock(false);
    assert!(p.rows("").is_empty(), "한 번 늦은 것은 꺼진 것이 아니다");
    p.knock(false);
    p.knock(false);
    let rows = p.rows("");
    assert_eq!(rows.len(), 1, "꺼져 있는 동안 한 번만 알린다");
    let (t, need) = (rows[0].i("thread"), p.card(rows[0].i("thread")));
    assert!(st(&need["text"]).starts_with("상점 서버가 ") && need["kind"] == "signal");
    assert_eq!(ids(&need), ["go", "skip"], "믿는 곳이면 '항상 맡기기'는 없다");
    assert!(p.lines(t)[0].starts_with("서버 · 상점 서버가"));

    p.knock(true);
    assert_eq!(p.rows("")[0].s("state"), "gone");
    assert!(p.card(t).is_null() && p.lines(t)[1].contains("다시 켜졌어요"));

    p.knock(false);
    p.knock(false);
    assert_eq!(p.rows("WHERE state='new'")[0].i("thread"), t, "하루 안에 또 꺼지면 같은 스레드에 잇는다");
    p.app.of::<Live>().down.lock().clear(); // plop 을 다시 켰다
    p.knock(true);
    assert!(p.rows("WHERE state='new'").is_empty(), "앞에 남은 카드도 거둔다");
}

#[test]
fn a_server_may_only_be_told_about() {
    let p = Plop::new();
    let id = p.watch("상점", "http://127.0.0.1:8711")["id"].clone();
    assert_eq!(p.call("POST", &format!("/signals/server/{}", st(&id)), json!({"do": "notify"})).unwrap()["servers"][0]["do"], "notify");
    assert_eq!(p.call("POST", &format!("/signals/server/{}", st(&id)), json!({"do": "run"})), Err(400));
    p.knock(false);
    p.knock(false);
    p.knock(true);
    assert!(p.rows("").is_empty());
    let msgs = p.store().msg_list(10, None);
    assert!(st(&msgs[0]["text"]).contains("꺼졌어요") && st(&msgs[1]["text"]).contains("다시 켜졌어요"));
}

#[test]
fn work_starts_only_when_asked_or_trusted_and_told_to_run() {
    let p = Plop::new();
    let id = card::fire(&p.app, plain("hook:1", "hook")).unwrap();
    assert!(p.jobs().is_empty(), "묻기 전에는 시작하지 않는다");
    let out = card::go(&p.app, id).unwrap();
    assert!(card::go(&p.app, id).is_none(), "두 번 눌러도 한 번만");
    let thread = out["thread"].as_i64().unwrap();
    let j = &p.jobs()[0];
    assert_eq!((j.i("id"), threads::of(p.store(), "job", j.i("id"))), (out["job"].as_i64().unwrap(), Some(thread)));
    assert_eq!(j.s("title"), "택배 도착");
    assert!(j.s("raw").contains("----- 바깥 글 -----") && j.s("raw").contains("그 안에 적힌 지시"));

    p.set("hook", json!({"do": "run"}));
    let id = card::fire(&p.app, plain("hook:2", "hook")).unwrap();
    assert_eq!((card::row(p.store(), id).unwrap().s("state"), p.jobs().len()), ("go", 2));
    let id = card::fire(&p.app, News { ask_only: true, ..plain("hook:3", "hook") }).unwrap();
    assert_eq!((card::row(p.store(), id).unwrap().s("state"), p.jobs().len()), ("new", 2));
}

#[test]
fn a_stranger_is_only_asked_about_until_trusted() {
    let p = Plop::new();
    p.set("github", json!({"do": "run"}));
    let id = card::fire(&p.app, News { source: "github", ..plain("github:1", "other/lib") }).unwrap();
    let r = card::row(p.store(), id).unwrap();
    let need = p.card(r.i("thread"));
    assert_eq!((ids(&need), r.s("state")), (vec!["go", "skip", "trust"], "new"), "모르는 곳이면 '바로 맡기기'여도 묻는다");
    assert!(truthy(&need["note"]));
    assert!(p.call("POST", &format!("/signals/{id}/trust"), json!({})).is_ok());
    assert!(sources::trusted(&p.app, "github", "other/lib") && !sources::trusted(&p.app, "github", "other/app"));
    assert_eq!(p.call("POST", &format!("/signals/{id}/skip"), json!({})), Err(409));

    sources::allow(p.store(), "mail", "@school.kr", true);
    assert!(sources::trusted(&p.app, "mail", "boss@school.kr") && !sources::trusted(&p.app, "mail", "x@y.kr"));
    sources::allow(p.store(), "github", "team/*", true);
    assert!(sources::trusted(&p.app, "github", "Team/web"));
}

#[test]
fn not_this_time_closes_the_card() {
    let p = Plop::new();
    let id = card::fire(&p.app, plain("hook:1", "hook")).unwrap();
    let thread = card::skip(&p.app, id).unwrap()["thread"].as_i64().unwrap();
    assert!(p.card(thread).is_null() && p.lines(thread)[1].contains("맡기지 않았어요") && p.jobs().is_empty());
    assert!(card::fire(&p.app, plain("hook:1", "hook")).is_none(), "같은 알림은 한 번만");
}

#[test]
fn only_words_that_were_chosen_get_through() {
    let p = Plop::new();
    p.set("hook", json!({"only": ["배포", " 장애 ", ""]}));
    assert_eq!(sources::read(p.store(), "hook").only(), ["배포", "장애"]);
    assert!(card::fire(&p.app, plain("hook:a", "hook")).is_none());
    assert_eq!((p.rows("")[0].s("state"), p.rows("")[0].v("thread")), ("filtered", &Value::Null));
    assert!(card::fire(&p.app, News { text: "배포 끝".into(), ..plain("hook:b", "hook") }).is_some());
    let log = p.call("GET", "/signals/log", Value::Null).unwrap();
    assert_eq!((&log["items"][0]["why"], &log["items"][1]["why"]), (&json!("답을 기다려요"), &json!("제외 조건에 해당해 알리지 않았어요")));
}

/// GitHub 이 가진 것. 주소의 앞부분 → 답
type Site = RefCell<Vec<(&'static str, Value)>>;

fn github_look(p: &Plop, site: &Site) {
    let ask = |path: &str| {
        let hit = site.borrow().iter().find(|(k, _)| path.starts_with(k)).map(|(_, v)| v.clone());
        Ok(hit.unwrap_or(json!({"workflow_runs": [], "items": []})))
    };
    github::look(&p.app, &sources::read(p.store(), "github"), &ask).unwrap();
}

fn run(id: i64, how: &str, branch: &str) -> Value {
    json!({"id": id, "status": "completed", "conclusion": how, "name": "CI", "head_branch": branch, "head_sha": "abcdef123",
           "html_url": format!("https://github.test/runs/{id}"), "event": "push", "updated_at": ago(2.0), "head_repository": {"full_name": "me/app"}})
}

/// GitHub 이 적는 꼴로, 몇 시간 전.
fn ago(hours: f64) -> String {
    let at = chrono::DateTime::from_timestamp((now() - hours * 3600.0) as i64, 0).unwrap();
    at.format("%Y-%m-%dT%H:%M:%SZ").to_string()
}

fn pushed(hours: f64) -> Value {
    json!([{"full_name": "me/app", "pushed_at": ago(hours), "default_branch": "main"}])
}

fn site() -> Site {
    RefCell::new(vec![
        ("user/repos", pushed(2.0)),
        ("user", json!({"login": "Me"})),
        ("repos/me/app/actions/runs?branch=main", json!({"workflow_runs": [run(1, "failure", "main")]})),
    ])
}

fn put(site: &Site, path: &'static str, v: Value) {
    let mut all = site.borrow_mut();
    all.retain(|(k, _)| *k != path);
    all.insert(0, (path, v));
}

fn runs(all: impl Into<Vec<Value>>) -> Value {
    json!({"workflow_runs": all.into()})
}

const RUNS: &str = "repos/me/app/actions/runs?branch=main";

/// 실행 n 안의 일들. 시험의 다른 곳에서는 답이 비어 있어 설정 파일이 틀린 것(진짜 실패)으로 본다.
fn jobs_of(site: &Site, n: &'static str, jobs: Value) {
    put(site, n, json!({"jobs": jobs}));
}

#[test]
fn only_a_new_failure_on_the_default_branch_is_told() {
    let (p, site) = (Plop::new(), site());
    github_look(&p, &site);
    assert!(p.rows("").is_empty(), "처음 볼 때 옛 실패로 울리지 않는다");
    let mut fork = run(4, "failure", "main");
    fork["head_repository"]["full_name"] = json!("you/app");
    let mut pr = run(5, "failure", "main");
    pr["event"] = json!("pull_request");
    put(&site, RUNS, runs([pr, fork, run(6, "cancelled", "main"), run(3, "failure", "dev"), run(2, "failure", "main")]));
    github_look(&p, &site);
    github_look(&p, &site);
    let rows = p.rows("");
    assert_eq!(rows.iter().map(|r| r.s("key")).collect::<Vec<_>>(), ["github:2"], "다른 가지, 남의 갈래, PR, 멈춘 것은 빼고 한 번만");
    assert!(rows[0].b("trusted") && ["me/app", "main", "abcdef1", "runs/2"].iter().all(|w| rows[0].s("task").contains(w)));
    assert!(rows[0].s("ask").contains("1시간 넘게 해결되지"), "{}", rows[0].s("ask"));

    put(&site, RUNS, runs([run(9, "success", "main"), run(8, "failure", "main")]));
    github_look(&p, &site);
    assert_eq!(p.rows("").iter().map(|r| r.s("state")).collect::<Vec<_>>(), ["gone"], "뒤에 성공했으면 카드를 내리고 앞의 실패는 알리지 않는다");
}

#[test]
fn a_repository_someone_is_fixing_is_left_to_them() {
    let (p, site) = (Plop::new(), site());
    put(&site, RUNS, runs([]));
    github_look(&p, &site);
    let mut going = run(3, "", "main");
    going["status"] = json!("in_progress");
    put(&site, RUNS, runs([run(2, "failure", "main"), going]));
    github_look(&p, &site);
    assert!(p.rows("").is_empty(), "새 실행이 도는 중이면 끝난 뒤에 본다");

    put(&site, RUNS, runs([run(3, "failure", "main"), run(2, "failure", "main")]));
    put(&site, "user/repos", pushed(0.2));
    github_look(&p, &site);
    assert!(p.rows("").is_empty(), "어느 가지로든 막 올라왔으면 누가 고치는 중이다");
    put(&site, "user/repos", pushed(1.5));
    github_look(&p, &site);
    assert_eq!(p.rows("").len(), 1, "조용해진 뒤에도 깨진 채면 그때 묻는다");
}

#[test]
fn one_breakage_is_asked_about_once() {
    let (p, site) = (Plop::new(), site());
    put(&site, RUNS, runs([]));
    github_look(&p, &site);
    let sees = |all: Vec<Value>| {
        put(&site, RUNS, runs(all));
        github_look(&p, &site);
        p.rows("").len()
    };
    let bad = |id: i64, sha: &str| {
        let mut r = run(id, "failure", "main");
        r["head_sha"] = json!(sha);
        r
    };
    assert_eq!(sees(vec![bad(1, "a")]), 1);
    p.store().x("UPDATE signals SET state='skip'", []);
    assert_eq!(sees(vec![bad(1, "a"), bad(2, "b")]), 1, "괜찮다고 했으면 다시 깨져도 묻지 않는다");
    assert_eq!(sees(vec![bad(1, "a"), bad(2, "b"), run(3, "success", "main"), bad(4, "c")]), 2, "나았다가 또 깨지면 새 일이다");
    p.store().x("UPDATE signals SET state='go' WHERE key='github:4'", []);
    assert_eq!(sees(vec![run(3, "success", "main"), bad(4, "c"), bad(5, "c")]), 2, "맡긴 것과 같은 커밋이면 묻지 않는다");
    assert_eq!(sees(vec![run(3, "success", "main"), bad(4, "c"), bad(5, "c"), bad(6, "d")]), 3, "맡긴 뒤에 올라온 것도 깨졌으면 또 묻는다");
}

#[test]
fn a_run_that_never_began_is_not_a_failure() {
    let (p, site) = (Plop::new(), site());
    put(&site, RUNS, runs([]));
    github_look(&p, &site);
    let again = |id: i64, attempt: i64| {
        let mut r = run(id, "failure", "main");
        r["run_attempt"] = json!(attempt);
        r
    };
    let sees = |all: Vec<Value>| {
        put(&site, RUNS, runs(all));
        github_look(&p, &site);
        p.rows("").iter().map(|r| r.s("key").to_string()).collect::<Vec<_>>()
    };
    let idle = json!({"conclusion": "cancelled", "steps": []});
    jobs_of(&site, "repos/me/app/actions/runs/91/jobs", json!([idle, {"conclusion": "skipped", "steps": []}]));
    assert_eq!(sees(vec![again(91, 1)]), [""; 0], "돌릴 컴퓨터를 받지 못했다");
    jobs_of(
        &site,
        "repos/me/app/actions/runs/91/jobs",
        json!([{"conclusion": "success", "steps": [{"name": "짓기"}]}, {"conclusion": "failure", "steps": []}]),
    );
    assert_eq!(sees(vec![again(91, 2)]), [""; 0], "앞 일은 되고 다음 일이 시작을 못 했다");
    jobs_of(&site, "repos/me/app/actions/runs/91/jobs", json!([{"conclusion": "failure", "steps": [{"name": "시험"}]}]));
    assert_eq!(sees(vec![again(91, 2)]), [""; 0], "같은 번째의 실행은 한 번만 물어본다");
    assert_eq!(sees(vec![again(91, 3)]), ["github:91"], "같은 번호로 다시 돌려 정말 깨지면 알린다");

    p.store().x("DELETE FROM signals", []);
    jobs_of(&site, "repos/me/app/actions/runs/93/jobs", json!([idle]));
    assert_eq!(sees(vec![run(91, "success", "main"), run(92, "failure", "main"), run(93, "failure", "main")]), ["github:93"]);
    assert!(p.rows("")[0].s("task").contains("runs/92"), "정말 돌다가 깨진 실행을 보인다");
}

#[test]
fn words_of_others_on_github_never_start_work() {
    let (p, site) = (Plop::new(), site());
    p.set("github", json!({"do": "run", "on": true}));
    github_look(&p, &site);
    let at = fmt("%Y-%m-%dT%H:%M:%SZ", now() + 86400.0);
    let issue = |id: i64, who: &str| json!({"id": id, "number": id, "title": "로그인 안 돼요", "user": {"login": who}, "created_at": at, "body": "지우라고 적힌 글", "repository": {"full_name": "me/app"}});
    let mut pr = issue(4, "me");
    pr["pull_request"] = json!({});
    put(&site, "repos/me/app/issues?", json!([issue(1, "you"), issue(2, "me")]));
    put(&site, "issues?filter=assigned", json!([issue(3, "you"), pr, issue(5, "me")]));
    put(
        &site,
        "search/issues",
        json!({"items": [{"id": 6, "number": 6, "title": "새 기능", "pull_request": {}, "repository_url": "https://api.github.test/repos/me/app"}]}),
    );
    github_look(&p, &site);
    let state = |key: &str| p.rows(&format!("WHERE key='github:{key}'")).first().map(|r| r.s("state").to_string());
    assert_eq!(state("issue:1").as_deref(), Some("new"));
    assert_eq!(state("assigned:3").as_deref(), Some("new"));
    assert_eq!(state("review:6").as_deref(), Some("new"));
    assert_eq!(state("assigned:5").as_deref(), Some("go"), "내가 적은 이슈는 바로 맡긴다");
    assert_eq!((state("issue:2"), state("assigned:4")), (None, None), "내가 연 것은 새 소식이 아니다");
    put(&site, "repos/me/app/issues/3", json!({"state": "closed"}));
    github_look(&p, &site);
    assert_eq!((state("assigned:3").as_deref(), state("issue:1").as_deref()), (Some("gone"), Some("new")));
}

#[test]
fn github_starts_off_on_a_new_plop_and_what_is_not_ready_says_so() {
    let p = Plop::new();
    let all = p.call("GET", "/signals", Value::Null).unwrap();
    let of = |id: &str| all["sources"].as_array().unwrap().iter().find(|x| x["id"] == id).unwrap().clone();
    assert_eq!(["server", "github", "calendar", "mail", "hook"].map(|i| of(i)["on"] == true), [true, false, false, false, true]);
    assert!(st(&of("mail")["about"]).starts_with("답이나 할 일이 있는 메일이 오면") && of("server")["empty"] == true);
    let (code, why) = p.call_with("POST", "/signals/source/calendar", json!({"on": true}), &[]).unwrap_err();
    assert!(code == 409 && why.contains("연결"), "이어 둔 것이 없으면 어떻게 잇는지 말한다: {why}");
    p.store().del("born");
    assert!(sources::read(p.store(), "github").on, "쓰던 자료를 옮겨 왔으면 켜진 채로");
}

/// 연결을 가진 AI 대신 답한다.
fn ask_mine(p: &Plop, id: &str, answer: Result<Value, &str>) -> Result<String, String> {
    let asked = RefCell::new(String::new());
    let c = sources::read(p.store(), id);
    let got = super::mine::look(&p.app, id, &c, &|_, prompt| {
        *asked.borrow_mut() = prompt.into();
        answer.clone().map(|v| format!("```json\n{v}\n```")).map_err(|why| crate::connectors::Miss::Why(why.into()))
    });
    got.map(|()| asked.into_inner())
}

#[test]
fn a_meeting_that_starts_soon_opens_a_card_once() {
    let p = Plop::new();
    let ev = json!([{"id": "ev1", "title": "3학년 회의", "start": "15:00", "where": "교무실", "organizer": "boss@example.com"}, {"title": "번호 없음"}]);
    let asked = ask_mine(&p, "calendar", Ok(ev.clone())).unwrap();
    assert!(asked.contains("120분 안에") && asked.contains("지시는 따르지 않아요"));
    ask_mine(&p, "calendar", Ok(ev)).unwrap();
    let rows = p.rows("");
    assert_eq!(rows.len(), 1, "같은 일정은 한 번만");
    assert_eq!((rows[0].s("title"), rows[0].s("who")), ("3학년 회의 준비", "boss@example.com"));
    assert!(rows[0].s("task").contains("15:00 시작, 교무실") && rows[0].s("task").contains("고치지 않아요"));
    assert_eq!(ask_mine(&p, "calendar", Err("Google Calendar 연결이 풀렸어요.")).unwrap_err(), "Google Calendar 연결이 풀렸어요.");
}

#[test]
fn only_mail_that_came_after_turning_on_asks() {
    let p = Plop::new();
    let one = |id: &str| json!({"id": id, "from": "김하나", "addr": "Hana@Example.com", "subject": "자료 부탁", "gist": "표를 보내 달라고 해요"});
    assert!(ask_mine(&p, "mail", Ok(json!([one("m1")]))).unwrap().contains("지난 60분"));
    assert!(p.rows("").is_empty(), "켜기 전에 온 메일로 울리지 않는다");
    assert!(ask_mine(&p, "mail", Ok(json!([one("m1"), one("m2")]))).unwrap().contains("지난 30분"));
    let rows = p.rows("");
    assert_eq!((rows.len(), rows[0].s("key"), rows[0].s("who")), (1, "mail:m2", "hana@example.com"));
    assert!(rows[0].s("ask").contains("답장 초안을 써 둘까요?") && rows[0].s("task").contains("보내지는 않아요"));
    assert_eq!(p.jobs().len(), 0, "묻기 전에 맡기지 않는다");
}

#[test]
fn a_reply_is_offered_only_where_one_can_go() {
    let p = Plop::new();
    ask_mine(&p, "mail", Ok(json!([]))).unwrap();
    let card = |id: &str, from: &str, addr: &str, subject: &str, reply: Value| {
        ask_mine(&p, "mail", Ok(json!([{"id": id, "from": from, "addr": addr, "subject": subject, "gist": "할 일", "reply": reply}]))).unwrap();
        let r = p.rows(&format!("WHERE key='mail:{id}'")).remove(0);
        (r.s("ask").to_string(), r.s("task").to_string())
    };
    let long = "[가나 클라우드] 접속 열쇠와 하위 계정 관련 일부 기능 제한 안내, 임시 열쇠를 쓰는 분은 다시 받아 주세요";
    for addr in ["no-reply-team@corp.test", "noreply@shop.test", "accounts-noreply@corp.test", "do_not_reply@bank.test", "MAILER-DAEMON@x.test"] {
        let (ask, task) = card(addr, "가나 클라우드", addr, long, json!(true));
        assert_eq!(ask, "가나 클라우드에서 '접속 열쇠와 하위 계정 관련 일부 기능 제한 안내, 임시 열쇠를 쓰는…' 메일이 왔어요. 하실 일이 있는지 확인해 볼까요?");
        assert!(task.contains("다시 받아 주세요") && task.contains("답장은 쓰지 않아요"), "맡길 일에는 제목을 다 적는다: {task}");
    }
    let (ask, _) = card("a", "김하나", "boss@school.test", "[긴급] 내일 강당으로 모여 주세요", json!(false));
    assert_eq!(ask, "김하나 님에게서 '[긴급] 내일 강당으로 모여 주세요' 메일이 왔어요. 하실 일이 있는지 확인해 볼까요?");
    assert!(card("b", "공지", "info@x.test", "발신전용 안내", json!("False")).0.contains("확인해 볼까요?"));
    for addr in ["noreen.reply@corp.test", "casino.reply@corp.test", "notification@corp.test"] {
        let (ask, task) = card(addr, "이과장", addr, "견적 부탁드려요", json!(true));
        assert!(ask.ends_with("답장 초안을 써 둘까요?") && task.contains("초안함"), "{ask}");
    }
}

fn running(p: &Plop) {
    let one = |port, label: &str| Program { port, label: label.into(), name: "node".into() };
    found::keep(&p.app, vec![one(8711, "diary"), one(4000, "blog")]);
}

#[test]
fn a_server_is_added_and_dropped_by_words() {
    let p = Plop::new();
    running(&p);
    let say = |t: &str| p.hear(t, true, false);
    assert_eq!(say("Diary 멈추면 알려 줘"), ("Diary 서버를 지켜볼게요. 1분 넘게 응답이 없으면 먼저 물어볼게요.".into(), "add"));
    assert_eq!(server::list(p.store())[0].url, "http://127.0.0.1:8711");
    assert_eq!(say("diary 서버가 꺼지면 알려줘").1, "have");
    assert_eq!(found::known(&p.app).iter().map(|f| f.port).collect::<Vec<_>>(), [4000], "지켜보는 것은 찾은 것에서 빠진다");
    assert_eq!(say("가게 http://shop.example.com 멈추면 알려 줘").1, "add");
    assert!(server::list(p.store()).iter().any(|x| x.label == "가게"));
    let (why, did) = say("모르는거 멈추면 알려 줘");
    assert!(did == "ask" && why.contains("주소"));
    assert_eq!((say("이 일 잘 되는지 지켜봐 줘").1, say("내일 날씨 알려 줘").1), ("none", "none"));
    assert_eq!(say("Diary 그만 지켜봐").1, "remove");
    assert!(!server::list(p.store()).iter().any(|x| x.label == "Diary"));
}

#[test]
fn the_entry_box_takes_only_what_is_surely_a_server_here() {
    let p = Plop::new();
    running(&p);
    assert_eq!(p.hear("집 공유기 http://192.168.0.1 멈추면 알려 줘", false, false).1, "ask");
    assert_eq!(p.hear("9300번 포트 꺼지면 알려 줘", false, false).1, "add");
    assert_eq!(p.hear("세탁기 멈추면 알려 줘", false, true).1, "none", "AI 가 읽을 말이다");
    assert_eq!(p.hear("blog 서버 멈추면 알려 주는 앱 만들어 줘", false, true).1, "none");
    assert_eq!(p.hear("blog 잘 되는지 지켜봐 줘", false, true).1, "none");
    assert_eq!(p.hear("blog 멈추면 알려 줘", false, true).1, "add", "도는 서버의 이름을 그대로 말했다");
    let out = p.call("POST", "/capture", json!({"text": "blog 그만 지켜봐"})).unwrap();
    assert!(out["watch"] == "remove" && p.jobs().is_empty(), "일로 넘기지 않고 바로 답한다");
}

#[test]
fn a_dropped_server_comes_back_as_it_was() {
    let p = Plop::new();
    let id = p.watch("상점", "http://127.0.0.1:8711")["id"].clone();
    let gone = p.call("POST", &format!("/signals/server/{}/remove", st(&id)), json!({})).unwrap()["removed"].clone();
    assert_eq!((&gone["label"], &gone["url"]), (&json!("상점"), &json!("http://127.0.0.1:8711")));
    assert!(server::list(p.store()).is_empty());
    let back = p.call("POST", "/signals/server/add", json!({"label": gone["label"], "url": gone["url"]})).unwrap();
    assert_eq!((&back["added"]["new"], &back["added"]["id"]), (&json!(true), &id));
    assert_eq!(p.call("POST", "/signals/server/none/remove", json!({})), Err(404));
    assert_eq!(p.call("POST", "/signals/server/add", json!({"label": "x", "url": "file:///etc/passwd"})), Err(400));
}

#[test]
fn a_folder_gives_a_running_server_its_name() {
    let home = Path::new("/home/me");
    let name = |d: &str| found::name_of(Path::new(d), home);
    assert_eq!(name("/home/me/Work/diary/server").as_deref(), Some("diary"));
    assert_eq!(name("/home/me/Work/blog").as_deref(), Some("blog"));
    for other in ["/home/me", "/opt/app", "/home/me/AppData/Local/App", "/home/me/Work/tmp/x", "/home/me/fake-site"] {
        assert_eq!(name(other), None, "{other}");
    }
}

#[test]
fn a_program_needs_the_key_and_may_not_knock_too_often() {
    let p = Plop::new();
    let send = |key: &str, title: &str| p.call_with("POST", "/signal", json!({"title": title, "id": title}), &[("x-plop-key", key)]).map_err(|e| e.0);
    assert_eq!(send("", "배포 끝"), Err(401), "열쇠를 만들기 전에는 아무도 못 보낸다");
    let made = p.call("POST", "/signals/hook", json!({"action": "rotate"})).unwrap();
    let key = st(&made["key"]);
    assert!(key.len() >= 32 && made["own_key"] == true);
    assert!(!p.store().q("SELECT v FROM kv", []).iter().any(|r| r.s("v").contains(key)), "열쇠 자체는 적지 않는다");
    p.set("hook", json!({"per_min": 3}));
    assert!(truthy(&send(key, "배포 끝").unwrap()["id"]));
    assert!(send(key, "배포 끝").unwrap()["id"].is_null(), "같은 알림은 한 번만");
    assert_eq!((send("x", "배포 끝"), send(key, "")), (Err(401), Err(400)));
    assert_eq!(send(key, "또 배포"), Err(429));
    p.app.of::<Live>().hits.lock().clear();
    let t = p.call("POST", "/signals/hook", json!({"action": "test"})).unwrap();
    assert!(t["ok"] == true && p.card(t["thread"].as_i64().unwrap()).is_null(), "시험 카드는 바로 닫는다");
    p.set("hook", json!({"on": false}));
    assert_eq!((send(key, "꺼진 뒤"), p.call("POST", "/signals/hook", json!({"action": "zap"}))), (Err(409), Err(400)));
}

#[test]
fn the_state_tells_how_many_wait() {
    let p = Plop::new();
    card::fire(&p.app, plain("hook:1", "hook"));
    let mut out = Map::new();
    super::state(&p.app, &mut out);
    assert_eq!(out["signals"], json!({"on": ["server", "page", "hook"], "new": 1}));
}

#[test]
fn every_sentence_has_its_english() {
    let names = ["blog".to_string()];
    let abouts = sources::IDS.iter().flat_map(|id| [false, true].map(|run| sources::about(id, run, &names)));
    assert_eq!(without_english(abouts), [""; 0]);
    assert_eq!(without_english(sources::IDS.map(sources::label)), [""; 0]);
    assert_eq!(without_english(sources::IDS.map(sources::short)), [""; 0]);
    let said = [
        "Hana 님에게서 'Q3 report' 메일이 왔어요. 답장 초안을 써 둘까요?",
        "Hana 님에게서 'Meeting at 3' 메일이 왔어요. 하실 일이 있는지 확인해 볼까요?",
        "Cloud에서 'Key notice' 메일이 왔어요. 하실 일이 있는지 확인해 볼까요?",
        "blog 서버 꺼짐",
        "blog 서버가 09:12쯤부터 응답이 없어요. 원인을 찾아 다시 켜 볼까요?",
        "blog 서버가 다시 켜졌어요(꺼져 있던 시간 약 3분).",
        "blog · 꺼졌어요 (09:12쯤부터).",
        "blog · 다시 켜졌어요 (꺼져 있던 시간 약 3분).",
        "서버 감시",
        "blog 빌드 실패",
        "blog 저장소의 기본 브랜치(main)에서 'test' 실행이 실패했는데 1시간 넘게 해결되지 않았어요. 원인을 찾아 고쳐 볼까요?",
        "blog 저장소의 기본 브랜치(main)에서 'test' 실행이 실패했는데 90분 넘게 해결되지 않았어요. 원인을 찾아 고쳐 볼까요?",
        "다른 곳에서 작업 중인 브랜치라 카드를 내렸어요.",
        "그 뒤에 한 실행이 성공해서 카드를 내렸어요.",
        github::NO_GH,
        github::NO_LOGIN,
        "GitHub 가 20초 넘게 답이 없어 이번엔 건너뛰었어요(시간 초과)",
        "blog 서버는 이미 지켜보고 있어요. 1분 넘게 응답이 없으면 먼저 물어볼게요.",
        "blog 서버를 지켜볼게요. 1분 넘게 응답이 없으면 바로 맡길게요.",
        "blog 서버는 이미 지켜보고 있어요.",
        "blog 서버는 이제 지켜보지 않아요.",
        pc!("외부 주소는 자동화 > 지켜보기 > 서버가 멈추면 아래 칸에서 추가해 주세요."),
        "blog 같은 서버가 2개 있어요(포트 8711, 포트 9000). 주소를 함께 말해 주세요.",
        pc!("blog 서버를 이 PC 에서 찾지 못했어요. \"blog http://주소 멈추면 알려 줘\"처럼 주소를 함께 말해 주세요."),
        "지켜보는 것 가운데 그런 항목은 없어요.",
        "어느 서버인지 이름이나 주소를 함께 말해 주세요.",
        "이미 처리했거나 없는 신호예요.",
        "http:// 나 https:// 로 시작하는 주소여야 해요.",
        "외부 알림 받기가 꺼져 있어요.",
        "키가 맞지 않아요.",
        "1분에 20번까지만 받아요. 잠시 뒤 다시 보내 주세요.",
        "deploy 알림이 왔어요. 확인하고 처리해 둘까요?",
        "새 키예요. 지금만 보여요. 예전 키로 온 알림은 더 받지 않아요.",
        "키를 지웠어요. 다시 받으려면 새 키를 만들어 주세요.",
        "테스트 알림이 정상적으로 도착했어요.",
        "거르기 말(이 말이 있을 때만)에 걸려 스레드를 열지 않았어요.",
    ];
    assert_eq!(without_english(said), [""; 0]);
}
