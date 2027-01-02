//! Super 로 맡긴 일은 하는 동안 묻지 않고, 다 한 뒤에 카드 한 장으로 여쭌다. 보내는 곳은 임시 폴더의 git 이다.
use super::fake::{done, hold};
use super::site_tests::{edit, job_in, Home};
use super::tests::{open, Desk};
use crate::app::A;
use crate::engines::{Outcome, Req, Stop};
use crate::lastask::{defer, Deed};
use crate::os::proc;
use crate::permissions::{judge, Call, Verdict};
use crate::store::{Finish, Row, Store};
use crate::util::truthy;
use crate::{choice, conf, lastask, ship, site as place, threads};
use parking_lot::Mutex;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, Instant};

mod ends;
mod looks;
mod through;

const LAST: &str = "마지막 확인";
const LIVE: &str = "요약: 폭을 넓혔어요\n올리기: 새 판을 운영 서버에 | git push 로 올려요";

/// 지어낸 책방 하나와, 거기서 일하는 가짜 AI.
struct Shop {
    d: Desk,
    home: Home,
    /// 올리는 곳
    far: PathBuf,
    /// AI 가 동작마다 받은 말
    said: Arc<Mutex<Vec<String>>>,
}

fn sh(cmd: &str) -> String {
    let o = proc::output(Command::new("sh").arg("-c").arg(cmd), None, Duration::from_secs(20)).unwrap();
    format!("{}{}", o.out, o.err)
}

/// AI 가 명령 하나를 해 본다. 허락되면 정말로 돌린다.
fn act(app: &A, job: i64, cmd: &str) -> String {
    let input = json!({"command": cmd});
    match judge(app, &Call { job: Some(job), tool: "Bash", input: &input, id: "" }) {
        Verdict::Allow => format!("했다: {}", sh(cmd)),
        Verdict::Deny(why) => why,
        Verdict::Ask(id) => {
            app.store.wait_for(3.0, || app.store.ask(id).filter(|a| a.s("status") != "pending"));
            "카드로 물었다".into()
        }
    }
}

/// 켤 때마다 다시 잇는 것들. 조각을 모두 켜면 인터넷에 닿는 것도 있어 이 일에 드는 것만 잇는다.
fn wire(d: &Desk, home: &Home, said: &Arc<Mutex<Vec<String>>>) {
    (crate::schedule::PIECE.start)(&d.app);
    let weak = || Arc::downgrade(&d.app);
    let (a, b, c, e) = (weak(), weak(), weak(), weak());
    d.app.store.finish_pre.write().push(Arc::new(move |s: &Store, id, fin: &mut Finish| {
        if let (Some(a), Some(j)) = (a.upgrade(), s.job(id)) {
            (lastask::PIECE.finishing)(&a, &j, fin);
        }
    }));
    d.app.store.finish_post.write().push(Arc::new(move |s: &Store, id, fin: &Finish| {
        if let (Some(a), Some(j)) = (b.upgrade(), s.job(id)) {
            (ship::PIECE.finished)(&a, &j, fin);
            (crate::agents::PIECE.finished)(&a, &j, fin);
        }
    }));
    d.app.store.notify_fns.write().push(Arc::new(move |kind: &str, title: &str, text: &str, extra: &Value| {
        if let Some(a) = c.upgrade() {
            (ship::PIECE.notify)(&a, kind, title, text, extra);
            (place::PIECE.notify)(&a, kind, title, text, extra);
        }
    }));
    let (shop, said) = (home.0.display().to_string(), said.clone());
    d.fakes.add("claude", move |req, _, stop| e.upgrade().map_or_else(|| done(""), |app| work(&app, req, stop, &shop, &said)));
}

/// 시킨 말대로 하는 가짜 AI.
fn work(app: &A, req: &Req, stop: &Stop, shop: &str, said: &Mutex<Vec<String>>) -> Outcome {
    let (job, p) = (req.job.unwrap_or(0), req.prompt.as_str());
    let run = |cmd: &str| {
        let result = act(app, job, cmd);
        said.lock().push(result);
    };
    let push = |to: &str| run(&format!("cd {shop} && git push origin main:{to}"));
    let px = |to: &str| edit(&req.cwd, "style.css", "width: 32px", &format!("width: {to}px"));
    if let Some(from) = p.split("`git merge ").nth(1).and_then(|t| t.split('`').next()) {
        sh(&format!("cd {} && git merge {from}", req.cwd.display()));
        std::fs::write(req.cwd.join("style.css"), "body { width: 48px }\n").unwrap();
        sh(&format!("cd {} && git add -A", req.cwd.display()));
        return done("요약: 겹친 곳을 풀었어요");
    }
    if p.contains("어떤 명령으로 하는지가 없다") {
        if p.contains("운영 서버") {
            return done(LIVE);
        }
        return done(&format!("요약: 폭을 넓혔어요\n올리기: 새 판을 저장소에 | git 으로\n올리기 명령: cd {shop} && git push origin main:late"));
    }
    if p.contains("[마지막 확인]") {
        let cmds: Vec<&str> = p.split("도구: Bash\n").skip(1).filter_map(|t| t.lines().next()).collect();
        cmds.iter().for_each(|c| run(c));
        return done("요약: 허락하신 것을 했어요");
    }
    if p.contains("[올리기 허락]") {
        said.lock().push("올리기 허락".into());
        return done("요약: 올렸어요");
    }
    if let Some(end) = ends::said(app, job, p, &px, &push) {
        return done(&end);
    }
    if p.contains("오래") {
        push("long");
        return hold(stop, 8.0, "요약: 했어요");
    }
    if p.contains("두 곳에 보내기") {
        px("48");
        let q = json!({"q": "종이색을 고를까요", "options": [{"label": "미색"}, {"label": "흰색"}], "rec": 0});
        let id = choice::create(&app.store, job, &choice::Question::of(&q, "mcp")).unwrap();
        assert_eq!(choice::state(&app.store, id, true)["label"], "미색", "묻지 않고 추천대로");
        run(&format!("cd {shop} && sh prep.sh && git push origin main:one"));
        push("two");
    } else if p.contains("작업한 자리만") {
        px("51");
        return done("요약: 폭을 고쳤어요");
    } else if p.contains("올릴 것 남기기") {
        px("50");
        return done(LIVE);
    } else if p.contains("가지 남기기") {
        px("52");
        return done("요약: 폭을 넓혔어요\n올리기: 새 판을 저장소에 | git 으로");
    } else if p.contains("보내기만") {
        push("x");
    } else if p.contains("끝까지 하기") {
        said.lock().extend(through::all(app, job, shop));
    } else if p.contains("기록 보기") {
        run(&looks::peek(shop));
        let spare = if p.contains("없이도") { "\n필요 없음: a1" } else { "" };
        return done(&format!("요약: 표를 만들었어요\n다음: 표 넓히기 | 칸을 셋 더 넣어 줘{spare}"));
    }
    done("요약: 했어요")
}

fn shop(level: &str) -> Shop {
    // 작업 폴더를 plop 의 자료 밖에 둔다. 안이면 하는 일마다 plop 을 건드리는 것이 된다
    let d = open(json!({"perm_level": level, "work_dir": crate::temp::folder("shelf")}));
    let home = Home::new(&[("style.css", "body { width: 32px }\n"), ("prep.sh", "true\n")]);
    let far = conf::data().join("far.git");
    sh(&format!("git init -q --bare -b main '{0}' && cd '{1}' && git remote add origin '{0}' && git push -q origin main", far.display(), home.0.display()));
    let said = Arc::default();
    wire(&d, &home, &said);
    d.start();
    Shop { d, home, far, said }
}

impl Shop {
    fn s(&self) -> &Store {
        &self.d.app.store
    }

    /// 스레드에 든 일 하나. (일, 스레드)
    fn put(&self, title: &str) -> (i64, i64) {
        let id = job_in(&self.d, title, &self.home.0);
        let t = threads::open(self.s(), None, title);
        threads::attach(self.s(), "job", id, t);
        super::kick(&self.d.app);
        (id, t)
    }

    fn finished(&self, title: &str) -> (i64, i64) {
        let (id, t) = self.put(title);
        self.idle(id);
        (id, t)
    }

    /// 이어 시킨 것까지 끝나고 자리가 빌 때까지.
    fn idle(&self, id: i64) {
        let calm = || super::running(&self.d.app).is_empty() && self.s().job(id).is_some_and(|j| j.s("status") == "done" && !j.b("followup"));
        let (mut quiet, end) = (0, Instant::now() + Duration::from_secs(25));
        while quiet < 15 {
            assert!(Instant::now() < end, "{:?} {}", self.s().job(id).map(|j| j.s("status").to_string()), self.d.notes(id));
            std::thread::sleep(Duration::from_millis(20));
            quiet = if calm() { quiet + 1 } else { 0 };
        }
    }

    fn cards(&self, id: i64) -> Vec<Row> {
        self.s().q("SELECT * FROM asks WHERE job_id=? AND status='pending'", [id])
    }

    fn card(&self, id: i64) -> Row {
        // 바쁜 기계에서는 일이 끝났다고 적힌 뒤에 카드가 조금 늦게 온다
        let mut all = self.s().wait_for(10.0, || Some(self.cards(id)).filter(|c| !c.is_empty())).unwrap_or_default();
        assert!(
            all.len() == 1 && all[0].s("kind") == LAST,
            "마지막 카드 한 장: {:?} {}",
            all.iter().map(|a| a.s("title").to_string()).collect::<Vec<_>>(),
            self.d.notes(id)
        );
        all.remove(0)
    }

    /// 앞 카드가 아닌 새 마지막 카드.
    fn fresh(&self, id: i64, old: i64) -> Row {
        let got = self.s().wait_for(20.0, || self.cards(id).into_iter().find(|a| a.s("kind") == LAST && a.i("id") > old));
        got.unwrap_or_else(|| panic!("새 카드가 없다: {}", self.d.notes(id)))
    }

    /// 사람에게 답을 기다리며 뜬 적이 있는 카드의 수.
    fn ever(&self, id: i64) -> i64 {
        self.s().n("SELECT COUNT(*) FROM asks WHERE job_id=? AND (status='pending' OR IFNULL(decided,0)-created>0.05)", [id])
    }

    fn need(&self, t: i64) -> Value {
        self.d.ask("GET", &format!("/threads/{t}"), Value::Null).1["need"].clone()
    }

    fn answer(&self, a: &Row, body: Value) -> (u16, Value) {
        self.d.ask("POST", &format!("/ask/{}", a.i("id")), body)
    }

    fn yes(&self, a: &Row, skip: &[&str]) -> (u16, Value) {
        self.answer(a, json!({"allow": true, "seen": true, "skip": skip}))
    }

    /// 바깥에 정말로 생긴 가지.
    fn sent(&self) -> Vec<String> {
        let all = sh(&format!("git -C '{}' for-each-ref '--format=%(refname:short)' refs/heads", self.far.display()));
        all.lines().filter(|b| *b != "main").map(String::from).collect()
    }

    fn css(&self) -> String {
        self.home.read("style.css")
    }

    /// 적어 둔 것이나 남은 허락이 있나.
    fn left(&self, id: i64) -> bool {
        let of = |k: &str| self.s().get(&format!("{k}:{id}"));
        !of("lastask_ok").is_null() || !of("lastask_go").is_null() || ["items", "holds", "ship", "books", "back"].iter().any(|k| truthy(&of("lastask")[*k]))
    }

    /// 하는 중인 것처럼 두고 동작 하나를 물어본다. AI 가 받은 말.
    fn tries(&self, id: i64, cmd: &str) -> String {
        self.s().update_job_quiet(id, json!({"status": "running"}));
        let got = act(&self.d.app, id, cmd);
        self.s().update_job_quiet(id, json!({"status": "done"}));
        got
    }

    fn here(&self, cmd: &str) -> String {
        format!("cd {} && {cmd}", self.home.0.display())
    }

    fn log(&self) -> String {
        self.said.lock().join("\n")
    }

    /// 껐다가 같은 자료로 다시 켠다.
    fn again(self) -> Shop {
        let Shop { d, home, far, said } = self;
        let d = d.reopen();
        wire(&d, &home, &said);
        (lastask::PIECE.start)(&d.app);
        d.start();
        Shop { d, home, far, said }
    }
}

fn rows(a: &Row, key: &str) -> Vec<String> {
    a.json("more")["last"].as_array().unwrap().iter().map(|l| l[key].as_str().unwrap_or("").to_string()).collect()
}

fn ids(a: &Row) -> Vec<String> {
    rows(a, "id")
}

#[test]
fn nothing_is_asked_while_it_works_and_one_card_comes_at_the_end() {
    let s = shop("super");
    let (id, t) = s.finished("두 곳에 보내기");
    let (a, n) = (s.card(id), s.need(t));
    assert_eq!(s.ever(id), 1);
    assert_eq!((&n["form"], &n["kind"], &n["ref"]), (&json!("last"), &json!("ask"), &json!(format!("ask:{}", a.i("id")))), "{n}");
    assert_eq!(rows(&a, "group"), ["원본에 합치기", "올리기", "올리기"]);
    let labels: Vec<&str> = n["acts"].as_array().unwrap().iter().map(|x| x["label"].as_str().unwrap()).collect();
    assert_eq!(labels, ["올리기", "고칠 곳 말하기", "합치기만 하기", "변경 내용 버리기"]);
    let said = n["items"].as_array().unwrap().iter().flat_map(|x| [&x["text"], &x["line"]]).filter_map(Value::as_str).collect::<Vec<_>>().join("\n");
    for part in ["파일 1개", "main 코드 버전 내용을 one 코드 버전에 올려요.", "main 코드 버전 내용을 two 코드 버전에 올려요.", "prep.sh"]
    {
        assert!(said.contains(part), "{part}: {said}");
    }
    assert!(n["line"].is_null() && !said.contains("&&") && n["chose"][0].as_str().unwrap().contains("미색"), "{n}");
    let j = s.s().job(id).unwrap();
    assert!(j.s("result_text").contains("이렇게 정했어요\n- 종이색을 고를까요? '미색'"), "{}", j.s("result_text"));
    assert!(n["items"][1]["detail"].as_str().unwrap().contains("main:one") && n["items"][2]["detail"].as_str().unwrap().contains("main:two"));
    assert!(s.log().contains("plop 이 적어 두었고"), "{}", s.log());
    assert!(s.sent().is_empty() && s.css().contains("32px"), "허락 전에는 나가지도 들어가지도 않는다");

    let still = |why: &str| assert_eq!(s.card(id).i("id"), a.i("id"), "{why}");
    s.d.ask("POST", "/asks/allow", json!({"job": id}));
    still("모두 허용에 들지 않는다");
    assert_eq!(s.answer(&a, json!({"text": ""})).1["ok"], false);
    assert_eq!(s.yes(&a, &["zz"]).1["ok"], false);
    assert_eq!(s.answer(&a, json!({"allow": true})).1["ok"], false);
    still("빈 말, 모르는 것 빼기, 열어 보지 않은 단추");

    let s = s.again();
    let b = s.card(id);
    assert_eq!((b.i("id"), rows(&b, "id")), (a.i("id"), ids(&a)), "다시 켜도 그대로");
    let (code, v) = s.yes(&b, &[&ids(&b)[2]]);
    assert_eq!((code, &v["ok"]), (200, &json!(true)), "{v}");
    s.idle(id);
    assert_eq!(s.sent(), ["one"], "뺀 것은 하지 않는다: {}", s.log());
    assert!(s.css().contains("48px"));
    assert!(!s.tries(id, &s.here("sh prep.sh && git push origin main:one")).starts_with("했다"), "한 번 쓴 허락은 없어진다");
    assert_eq!(s.yes(&b, &[]).0, 409, "두 번 누를 수 없다");
    assert_ne!(s.need(t)["form"], "last");
}

#[test]
fn what_was_written_down_after_the_card_came_is_asked_again() {
    let s = shop("super");
    let (id, _) = s.finished("보내기만");
    let a = s.card(id);
    s.tries(id, &s.here("git push origin main:y"));
    assert_eq!(s.yes(&a, &[]).0, 409, "카드가 뜬 뒤에 적힌 것은 본 적이 없다");
    let b = s.fresh(id, a.i("id"));
    assert_eq!(rows(&b, "group"), ["올리기", "올리기"]);
    assert_eq!(s.answer(&b, json!({"allow": false})).0, 200);
    assert!(s.cards(id).is_empty() && !s.left(id) && s.sent().is_empty(), "버리면 적어 둔 것도 거둔다");
}

#[test]
fn it_can_be_thrown_away_or_told_what_to_fix() {
    let s = shop("super");
    let (id, _) = s.finished("두 곳에 보내기");
    s.answer(&s.card(id), json!({"allow": false}));
    s.idle(id);
    assert!(s.css().contains("32px") && s.cards(id).is_empty() && s.sent().is_empty());

    let (id, t) = s.finished("보내기만");
    let a = s.card(id);
    assert_eq!(s.answer(&a, json!({"text": "제목을 바꿔줘. 보내기만"})).0, 200);
    s.idle(id);
    let b = s.fresh(id, a.i("id"));
    assert_eq!((ids(&b).len(), s.sent().len()), (1, 0), "고친 뒤 새 카드 한 장");
    assert!(s.d.fakes.calls().last().unwrap().prompt.contains("제목을 바꿔줘"));

    super::say(&s.d.app, id, "보내기만 다시 해줘").unwrap();
    assert_eq!(s.s().ask(b.i("id")).unwrap().s("status"), "expired", "이어서 말하면 떠 있던 카드를 거둔다");
    s.idle(id);
    s.fresh(id, b.i("id"));
    s.d.ask("POST", &format!("/threads/{t}/delete"), json!({}));
    assert!(s.cards(id).is_empty() && !s.left(id), "스레드를 지우면 거둔다");
}

#[test]
fn giving_up_takes_the_card_down_and_giving_up_a_fix_brings_it_back() {
    let s = shop("super");
    let (id, _) = s.put("오래 보내기");
    s.s().wait_for(10.0, || s.left(id).then_some(())).expect("하는 중에 적어 둔다");
    assert!(s.cards(id).is_empty());
    s.d.ask("POST", &format!("/jobs/{id}/cancel"), json!({}));
    s.d.until(id, "canceled");
    assert!(s.cards(id).is_empty() && !s.left(id));

    let (id, _) = s.finished("두 곳에 보내기");
    let a = s.card(id);
    s.answer(&a, json!({"text": "오래 고치기"}));
    s.d.until(id, "running");
    s.s().wait_for(5.0, || s.log().contains("main:long").then_some(()));
    s.d.ask("POST", &format!("/jobs/{id}/cancel"), json!({}));
    let b = s.fresh(id, a.i("id"));
    let all = rows(&b, "detail").join("\n");
    assert!(rows(&b, "group")[0] == "원본에 합치기" && all.contains("main:one") && all.contains("main:two"), "앞의 카드가 그대로 돌아온다: {all}");
    assert!(s.sent().is_empty());
}

#[test]
fn work_with_nothing_to_ask_ends_without_a_card_and_other_levels_ask_as_before() {
    let s = shop("super");
    let (id, _) = s.finished("매출 세기");
    assert!(s.cards(id).is_empty() && !s.left(id));
    let s = shop("auto");
    let (id, _) = s.put("보내기만");
    let a = s.s().wait_for(10.0, || s.cards(id).into_iter().next()).expect("하는 동안 카드로 묻는다");
    assert!(a.s("kind") != LAST && !s.left(id));
    s.answer(&a, json!({"allow": false}));
    s.d.until(id, "done");
}

#[test]
fn shipping_rides_on_the_same_card() {
    let s = shop("super");
    let (id, _) = s.finished("올릴 것 남기기");
    let a = s.fresh(id, 0);
    s.idle(id);
    let a = if s.cards(id).iter().any(|c| c.i("id") == a.i("id")) { a } else { s.fresh(id, a.i("id")) };
    assert_eq!(rows(&a, "group"), ["원본에 합치기", "올리기"]);
    assert_eq!(s.yes(&a, &[&ids(&a)[0]]).1["ok"], false, "원본에 안 넣은 것을 올릴 수는 없다");
    assert_eq!(s.yes(&a, &[]).0, 200);
    s.idle(id);
    assert!(s.css().contains("50px") && s.log().contains("올리기 허락"), "{}", s.log());
    assert!(s.cards(id).is_empty(), "올린 뒤 다시 묻지 않는다: {:?}", s.cards(id).first().map(|a| a.s("title").to_string()));
}

#[test]
fn a_ship_without_a_command_is_asked_for_it_once() {
    let s = shop("super");
    let (id, _) = s.finished("가지 남기기");
    let a = s.fresh(id, 0);
    s.idle(id);
    assert_eq!(rows(&a, "group"), ["원본에 합치기", "올리기"]);
    assert!(rows(&a, "detail")[1].contains("main:late") && s.sent().is_empty());
    assert_eq!(s.yes(&a, &[]).0, 200);
    s.idle(id);
    assert_eq!(s.sent(), ["late"], "{}", s.log());
    assert!(s.css().contains("52px") && s.cards(id).is_empty());
    assert_eq!(s.s().n("SELECT COUNT(*) FROM asks WHERE job_id=? AND kind=?", (id, LAST)), 1, "카드는 통틀어 한 장");
}

#[test]
fn an_overlap_is_settled_first_and_then_asked_again() {
    let s = shop("super");
    let (id, _) = s.finished("두 곳에 보내기");
    let a = s.card(id);
    edit(&s.home.0, "style.css", "32px", "36px");
    s.home.git(&["commit", "-qam", "직접 고침"]);
    assert_eq!(s.yes(&a, &[]).0, 200);
    let b = s.fresh(id, a.i("id"));
    s.idle(id);
    assert_eq!((ids(&b).len(), s.sent().len(), s.css().contains("36px")), (3, 0, true));
    assert_eq!(s.yes(&b, &[]).0, 200);
    s.idle(id);
    assert_eq!(s.sent(), ["one", "two"], "{}", s.log());
    assert!(s.css().contains("48px"));
}

#[test]
fn stopping_in_the_middle_puts_the_rest_back_on_a_card() {
    let s = shop("super");
    let (id, _) = s.finished("두 곳에 보내기");
    let a = s.card(id);
    // 넣고 나면 치워질 자리에서 하는 동작이 있으면 그것부터 한다
    let key = format!("lastask:{id}");
    let mut rec = s.s().get(&key);
    rec["items"][0]["cwd"] = rec["sites"][0]["dir"].clone();
    s.s().set(&key, rec);
    s.d.ask("POST", "/worker", json!({"action": "pause"}));
    let (code, v) = s.yes(&a, &[]);
    assert_eq!(code, 200, "{v}");
    s.d.ask("POST", &format!("/jobs/{id}/cancel"), json!({}));
    s.d.ask("POST", "/worker", json!({"action": "resume"}));
    let b = s.fresh(id, a.i("id"));
    assert!(s.css().contains("32px") && s.sent().is_empty(), "{}", s.log());
    assert!(rows(&b, "group")[0] == "원본에 합치기" && rows(&b, "detail").join("\n").contains("main:two"));
    assert!(["lastask_ok", "lastask_go"].iter().all(|k| s.s().get(&format!("{k}:{id}")).is_null()));
}

#[test]
fn it_can_go_into_the_original_and_nowhere_else() {
    let s = shop("super");
    let (id, t) = s.finished("두 곳에 보내기");
    s.card(id); // 카드가 온 뒤에 단추를 본다
    let only = s.need(t)["acts"][2]["call"].clone();
    let mut body = only["body"].clone();
    body["skip"] = json!([]); // 새 화면은 허락 단추마다 skip 을 함께 보낸다
    assert_eq!(s.d.ask("POST", only["path"].as_str().unwrap(), body).0, 200);
    s.idle(id);
    assert!(s.css().contains("48px") && s.sent().is_empty() && s.cards(id).is_empty() && !s.left(id));
}

#[test]
fn a_local_merge_done_elsewhere_leaves_no_second_question_or_permission() {
    let s = shop("super");
    let (id, t) = s.finished("작업한 자리만");
    let a = s.card(id);
    assert_eq!(ids(&a).len(), 1);
    let here = place::rec::load(id).sites[0].clone();
    let tip = s.home.git(&["rev-parse", &here.branch]);
    assert!(here.dir.is_dir() && s.css().contains("32px"));
    place::settle_held(&s.d.app);
    assert_eq!(s.card(id).i("id"), a.i("id"));
    s.home.git(&["merge", "--no-ff", "-qm", "다른 곳에서 원본에 반영", &tip]);
    let revision = s.home.git(&["rev-parse", "HEAD"]);
    place::settle_held(&s.d.app);
    assert!(s.cards(id).is_empty(), "이미 합친 고침을 다시 묻지 않는다");
    assert_eq!(s.s().ask(a.i("id")).unwrap().s("status"), "expired");
    assert!(!s.left(id) && !place::mark(&s.d.app, id).held);
    assert_ne!(s.need(t)["form"], "last");
    assert_eq!(s.yes(&a, &[]).0, 409);
    let s = s.again();
    place::settle_held(&s.d.app);
    assert!(s.cards(id).is_empty() && here.dir.is_dir() && s.sent().is_empty());
    assert_eq!(s.home.git(&["rev-parse", "HEAD"]), revision);
    assert_eq!(s.home.git(&["rev-parse", &here.branch]), tip);
    assert!(s.css().contains("51px"));
}

#[test]
fn a_local_merge_done_elsewhere_does_not_hide_unsaved_work_or_a_release() {
    for title in ["작업한 자리만", "올릴 것 남기기", "두 곳에 보내기"] {
        let s = shop("super");
        let (id, _) = s.finished(title);
        let a = s.card(id);
        let here = place::rec::load(id).sites[0].clone();
        s.home.git(&["merge", "--ff-only", &here.branch]);
        if title == "작업한 자리만" {
            std::fs::write(here.dir.join("other.txt"), "새로 적은 것").unwrap();
        }
        place::settle_held(&s.d.app);
        assert_eq!(s.card(id).i("id"), a.i("id"));
        assert!(here.dir.is_dir() && s.sent().is_empty());
    }
}
