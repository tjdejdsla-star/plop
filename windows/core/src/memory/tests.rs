//! 기억이 지켜야 할 약속(server/tests/memsheet_1210_test.py 와 같은 것).
use super::book::{self, Put};
use super::say::{command, Cmd};
use super::{give, say, sheet};
use crate::app::App;
use crate::http::{handle, Peer, Reply, Rq};
use crate::prelude::*;
use crate::store::memory_store;
use axum::body::Bytes;
use axum::http::HeaderMap;

/// 저마다의 빈 저장소로 켠 plop. 끝나면 자료 폴더를 지운다.
struct Plop {
    app: A,
    _rt: tokio::runtime::Runtime,
}

impl Plop {
    fn new() -> Plop {
        let rt = tokio::runtime::Builder::new_current_thread().build().unwrap();
        let app = App::with(rt.handle().clone(), memory_store());
        app.store.x("INSERT INTO projects(name,state,created,updated) VALUES('상점','on',1,1)", []);
        Plop { app, _rt: rt }
    }

    fn add(&self, text: &str) -> Put {
        book::change(&self.app, |b| (b.put(text, "said", None, 60), true))
    }

    fn texts(&self) -> Vec<String> {
        book::read(&self.app).items.iter().map(|i| i.text.clone()).collect()
    }

    fn file(&self) -> String {
        std::fs::read_to_string(sheet::me_path(&self.app.store)).unwrap()
    }

    fn write(&self, text: &str) {
        std::fs::write(sheet::me_path(&self.app.store), text).unwrap();
    }

    fn call(&self, method: &str, path: &str, body: Value) -> Result<Value, u16> {
        let raw = Bytes::from(if body.is_null() { String::new() } else { body.to_string() });
        match handle(&self.app, Rq::new(method, path, HeaderMap::new(), raw, Peer::Phone("시험".into()))) {
            Reply::Json(v) => Ok(v),
            Reply::Code(code, _) => Err(code),
            _ => panic!("JSON 이어야 한다"),
        }
    }

    fn write_first(&self, text: &str) {
        std::fs::create_dir_all(sheet::me_path(&self.app.store).parent().unwrap()).unwrap();
        self.write(text);
    }
}

impl Drop for Plop {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.app.store.dir);
    }
}

#[test]
fn the_file_is_the_original_and_people_may_edit_it() {
    let b = Plop::new();
    b.add("날씨는 서울 기준");
    b.add("답은 짧게 해 줘");
    let id = book::read(&b.app).items[0].id;
    let t = b.file();
    assert!(t.find("## 기준") < t.find("- 날씨는 서울 기준") && t.find("- 날씨는 서울 기준") < t.find("## 답하는 방식"));

    b.write(
        &t.replace("서울 기준", "서울 기준으로")
            .replace("- 답은 짧게 해 줘\n", "")
            .replace("## 그 밖\n", "## 그 밖\n- 아침 회의는 8시 40분\n자차로 다녀요\n- 비밀번호는 abc123\n- 회사 일은 회사 프로젝트로 (고정)\n"),
    );
    let now = book::read(&b.app);
    let of = |t: &str| now.items.iter().find(|i| i.text == t);
    assert_eq!(of("날씨는 서울 기준으로").map(|i| i.id), Some(id), "고쳐 쓴 줄은 번호를 잇는다");
    assert!(of("답은 짧게 해 줘").is_none() && of("자차로 다녀요").is_some());
    assert!(of("회사 일은 회사 프로젝트로").is_some_and(|i| i.pin && i.src == "sheet"));
    assert!(!now.items.iter().any(|i| i.text.contains("abc123")) && now.sheet_skipped.len() == 1);
    assert!(b.file().contains("abc123"), "편집기가 열어 둔 파일은 곧바로 다시 쓰지 않는다");

    let back = book::change(&b.app, |b| (b.undo("forget"), true));
    assert_eq!(back.iter().map(|i| i.text.as_str()).collect::<Vec<_>>(), ["답은 짧게 해 줘"]);
    assert!(b.file().contains("- 답은 짧게 해 줘") && !b.file().contains("abc123"));
}

#[test]
fn nothing_is_written_before_there_is_something_to_keep() {
    let b = Plop::new();
    assert_eq!(b.call("GET", "/memory", Value::Null).unwrap()["sheets"][0]["n"], 0);
    assert!(b.call("GET", "/memory/me", Value::Null).unwrap()["text"].as_str().unwrap().starts_with("# 나"));
    assert!(!sheet::me_path(&b.app.store).exists());
}

#[test]
fn a_sheet_is_saved_whole_and_a_late_save_is_refused() {
    let b = Plop::new();
    b.add("날씨는 서울 기준");
    let one = b.call("GET", "/memory/me", Value::Null).unwrap();
    let key = format!("sk-{}", "abcdefgh".repeat(4));
    let text = st(&one["text"]).replace("## 기준\n", &format!("## 기준\n- 돈은 원화 기준\n- 열쇠 {key}\n"));
    let out = b.call("POST", "/memory/me", json!({"text": text, "ver": one["ver"]})).unwrap();
    assert_eq!(out["skipped"][0]["line"], "(비밀처럼 보이는 줄)");
    assert!(b.texts().contains(&"돈은 원화 기준".to_string()) && !b.file().contains(&key));
    assert_eq!(b.call("POST", "/memory/me", json!({"text": text, "ver": one["ver"]})).unwrap_err(), 409);
    assert_eq!(b.call("POST", "/memory/me", json!({"ver": "x"})).unwrap_err(), 400);
    assert_eq!(b.call("GET", "/memory/p-0000000000", Value::Null).unwrap_err(), 404);
}

#[test]
fn a_project_sheet_goes_only_to_that_project() {
    let b = Plop::new();
    let list = b.call("GET", "/memory", Value::Null).unwrap();
    let id = st(&list["sheets"][1]["id"]).to_string();
    let one = b.call("GET", &format!("/memory/{id}"), Value::Null).unwrap();
    assert!(st(&one["text"]).starts_with("# 상점") && one["n"] == 0 && sheet::note(&b.app.store, "상점").is_empty());

    let text = format!("{}\n## 지킬 것\n- 운영 반영은 허락한 뒤\n- 접속 암호 1234\n", st(&one["text"]));
    let out = b.call("POST", &format!("/memory/{id}"), json!({"text": text, "ver": one["ver"]})).unwrap();
    assert_eq!((out["skipped"].as_array().map(Vec::len), &out["n"]), (Some(1), &json!(1)));
    assert!(sheet::add(&b.app, "상점", "회원 이름은 결과에 쓰지 않는다"));
    assert!(!sheet::add(&b.app, "상점", "회원 이름은 결과에 쓰지 않는다"), "같은 말은 한 번만");
    assert!(!sheet::add(&b.app, "상점", "관리자 비밀번호는 0000"));

    let work = give::for_work(&b.app, "표지 고쳐 줘", Some("상점"));
    assert!(work.contains("[프로젝트 '상점' 기억]") && work.contains("운영 반영은 허락한 뒤\n\n## plop 이 알아챈 것\n- 회원 이름은"));
    assert!(!work.contains("1234") && !work.contains("<!--"));
    assert!(give::for_work(&b.app, "표지 고쳐 줘", None).is_empty());
}

#[test]
fn a_project_name_becomes_a_safe_file_name() {
    let b = Plop::new();
    let name = |n: &str| sheet::project_path(&b.app.store, n).file_name().unwrap().to_string_lossy().into_owned();
    assert_eq!((name("a/b:c"), name("CON"), name(" .. ")), ("a-b-c.md".into(), "CON_.md".into(), "이름없음.md".into()));
}

#[test]
fn what_the_ai_noticed_is_kept_and_told() {
    let b = Plop::new();
    b.add("날씨는 서울 기준");
    let id = book::read(&b.app).items[0].id;
    let learn = |lines: &[&str], said: &str| give::learn(&b.app, &lines.iter().map(|l| l.to_string()).collect::<Vec<_>>(), said, Some("상점"));
    let told = learn(&["[기억 프로젝트] 앱 원본은 앱 담당만 고친다", "[기억] 아침에는 짧게 답한다"], "아침엔 바빠");
    assert_eq!(told, ["'상점' 기억에 적어 둘게요: 앱 원본은 앱 담당만 고친다", "기억해 둘게요: 아침에는 짧게 답한다\n(아니면 \"방금 거 잊어 줘\")"]);
    assert_eq!(
        learn(&[&format!("[기억 {id}] 날씨는 부산 기준")], "앞으로 날씨는 부산으로"),
        ["기억을 바꿨어요: 날씨는 부산 기준\n(앞의 \"날씨는 서울 기준\" 대신)"]
    );
    assert_eq!(learn(&["[기억] 통장 비밀번호는 1234"], "비밀번호 기억해 줘"), ["비밀번호나 개인정보처럼 보이는 것은 기억하지 않아요."]);
    let id = book::read(&b.app).items.iter().find(|i| i.text.contains("부산")).unwrap().id;
    assert_eq!(learn(&[&format!("[기억 {id}] 지우기")], "부산 얘기는 잊어 줘"), ["잊었어요: 날씨는 부산 기준"]);
}

#[test]
fn a_forgotten_line_ends_the_talk_that_still_holds_it() {
    let b = Plop::new();
    b.add("날씨는 서울 기준");
    let g = give::for_talk(&b.app, "내일 날씨 어때", None);
    assert!(g.text.contains("- (1) 날씨는 서울 기준") && g.text.contains("[기억 남기기]") && !g.text.contains("[기억 프로젝트]"));
    assert!(give::still(&b.app, &g.ids));
    book::change(&b.app, |b| (b.forget(|_| true), true));
    assert!(!give::still(&b.app, &g.ids) && give::still(&b.app, &[]));
}

#[test]
fn only_a_bare_order_is_done_without_the_ai() {
    let c = |t: &str| command(t, false);
    assert_eq!(c("기억해 줘: 날씨는 서울 기준"), Some(Cmd::Add("날씨는 서울 기준".into())));
    assert_eq!(c("나는 커피를 안 마신다고 기억해 줘"), Some(Cmd::Add("나는 커피를 안 마신다고".into())));
    assert_eq!(c("내일 3시 치과 기억해 줘"), Some(Cmd::Todo("내일 3시 치과".into())));
    assert_eq!(
        (c("방금 거 잊어 줘"), c("기억한 거 다 지워 줘"), c("3번 잊어 줘")),
        (Some(Cmd::ForgetLast), Some(Cmd::ForgetAll), Some(Cmd::Forget("3번".into())))
    );
    assert_eq!((c("뭘 기억하고 있어?"), c("기억 되돌려 줘")), (Some(Cmd::List), Some(Cmd::Undo)));
    assert_eq!((c("이거 기억하나요?"), c("표지 만들어 줘"), c("응")), (None, None, None));
    assert_eq!(command("응 기억해 줘", true), Some(Cmd::Keep));
}

#[test]
fn spoken_orders_change_the_same_sheet() {
    let b = Plop::new();
    let say = |t: &str| say::at_once(&b.app, t, true);
    let done = say("기억해 줘: 날씨는 서울 기준").unwrap();
    assert_eq!(done, ("add", "기억해 둘게요: 날씨는 서울 기준".to_string()));
    assert_eq!(say("매번 로그인해야 하는데 고쳐 줘"), None, "앞뒤를 봐야 아는 말은 AI 가 읽는다");
    let list = say("뭘 기억하고 있어?").unwrap().1;
    assert!(list.starts_with("기억하고 있는 것 1가지예요.\n1. 날씨는 서울 기준"));
    b.app.store.add_talk("hub", &list, true, json!({}));
    assert_eq!(say("1번 잊어 줘").unwrap().1, "잊었어요: 날씨는 서울 기준");
    assert_eq!(say("기억 되돌려 줘").unwrap().1, "되돌렸어요: 날씨는 서울 기준");
    assert!(b.file().contains("- 날씨는 서울 기준"));
}

#[test]
fn doubled_lines_are_merged_and_can_come_back() {
    let b = Plop::new();
    b.write_first("## 그 밖\n- 회의록은 표로 정리한다\n- 회의록은 표로 정리한다요\n- 우유는 저지방\n");
    let plan = b.call("POST", "/memory/tidy", json!({})).unwrap();
    assert_eq!((&plan["n"], plan["groups"].as_array().map(Vec::len), &plan["suggest"]), (&json!(3), Some(1), &json!(false)));
    assert_eq!(b.call("POST", "/memory/tidy", json!({"apply": true})).unwrap()["dropped"], 1);
    assert_eq!(b.texts().len(), 2);
    assert_eq!(b.call("POST", "/memory/tidy/undo", json!({})).unwrap()["back"], 1);
    assert_eq!(b.texts().len(), 3);
}
