//! 끝난 일의 가지를 올리고 PR 을 만들고 합치기까지. GitHub 은 부르지 않는다: 가짜 gh 와 이 컴퓨터 안의 빈 저장소만 쓴다.
use super::fake::done;
use super::site_tests::{edit, job_in, Home, README};
use super::tests::{open, Desk};
use super::*;
use crate::conf;
use crate::gitpr::Gh;
use serde_json::Value;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

/// 부른 말을 gh.log 에 적고 정해 둔 답을 하는 gh.
const GH: &str = r#"#!/bin/sh
cd "$(dirname "$0")"
echo "$*" >> gh.log
case "$1 $2" in
  "auth status") exit 0 ;;
  "api user") case "$*" in *--jq*) echo kim ;; *) echo '{"id": 77, "login": "kim"}' ;; esac ;;
  "repo view") cat repo.json ;;
  "pr create") cat > body.txt; echo "https://github.com/kim/app/pull/12" ;;
  "pr view") cat view.json ;;
  "pr merge") case "$*" in *--author-email*) [ ! -f no-hiding ] || { echo "GraphQL: The author email is not valid" >&2; exit 1; } ;; esac ;;
  "run list") echo '[{"databaseId": 5, "conclusion": "failure"}]' ;;
  "run view") printf 'test\tstep\texpected 14 prices, got 13\n' ;;
  "run rerun") exit 0 ;;
  "api search"*) echo '{"items": [{"html_url": "https://github.com/kim/app/issues/3", "title": "문이 안 열려요"}, {"html_url": "https://github.com/kim/app/pull/5", "title": "문 고치기"}]}' ;;
  "api graphql") echo '{"data": {"revertPullRequest": {"revertPullRequest": {"number": 13, "url": "https://github.com/kim/app/pull/13"}}}}' ;;
  *) exit 1 ;;
esac
"#;
pub const VIEW: &str = r#"{"number": 12, "url": "https://github.com/kim/app/pull/12", "state": "OPEN", "mergeable": "MERGEABLE", "latestReviews": [], "statusCheckRollup": [{"conclusion": "SUCCESS"}]}"#;

/// GitHub 에 있는 척하는 저장소. 받는 주소만 이 컴퓨터 안의 빈 저장소다.
pub struct Hub {
    pub at: PathBuf,
}

impl Hub {
    pub fn new(d: &Desk, home: &Home) -> Hub {
        let at = conf::data().join("hub");
        fs::create_dir_all(&at).unwrap();
        let hub = Hub { at };
        for (name, text) in [("gh", GH), ("repo.json", r#"{"isFork": false}"#), ("view.json", VIEW)] {
            fs::write(hub.at.join(name), text).unwrap();
        }
        fs::set_permissions(hub.at.join("gh"), fs::Permissions::from_mode(0o755)).unwrap();
        let bare = hub.at.join("app.git").to_string_lossy().into_owned();
        home.git(&["init", "-q", "--bare", &bare]);
        home.git(&["remote", "add", "origin", "https://github.com/kim/app.git"]);
        home.git(&["remote", "set-url", "--push", "origin", &bare]);
        *d.app.of::<Gh>().program.lock() = Some(hub.at.join("gh"));
        hub
    }

    pub fn said(&self) -> String {
        fs::read_to_string(self.at.join("gh.log")).unwrap_or_default()
    }

    fn branches(&self, home: &Home) -> String {
        home.git(&["ls-remote", "--heads", &self.at.join("app.git").to_string_lossy()])
    }
}

/// 한 줄을 고쳐 끝난 일 하나.
pub fn finished(d: &Desk, home: &Home) -> i64 {
    d.fakes.add("claude", |req, _, _| {
        if req.cwd.join("README.md").is_file() {
            edit(&req.cwd, "README.md", "끝\n", "한 줄 더\n끝\n");
        }
        done(&format!("요약: {} 에 한 줄을 더했어요.\n파일: 없음", req.cwd.join("README.md").display()))
    });
    let id = job_in(d, "한 줄 더하기", &home.0);
    d.start();
    d.until(id, "done");
    // 끝난 것으로 적힌 뒤에도 잠깐은 자리에 앉아 있다
    d.app.store.wait_for(5.0, || running(&d.app).is_empty().then_some(())).unwrap();
    id
}

fn card(d: &Desk, id: i64) -> Value {
    d.ask("GET", &format!("/jobs/{id}?cards=3"), Value::Null).1["job"]["card"].clone()
}

fn by_id(list: &Value, id: &str) -> Option<Value> {
    list.as_array().into_iter().flatten().find(|x| x["id"] == id).cloned()
}

/// 결과 카드의 PR 한 줄.
fn line(d: &Desk, id: i64) -> Value {
    by_id(&card(d, id)["lines"], "pr").unwrap_or_default()
}

#[test]
fn a_finished_job_becomes_a_pull_request_and_is_merged_without_the_personal_mail() {
    let d = open(json!({}));
    let home = Home::new(&[("README.md", README)]);
    let hub = Hub::new(&d, &home);
    let id = finished(&d, &home);
    let t = crate::threads::open(&d.app.store, None, "한 줄 더하기");
    crate::threads::attach(&d.app.store, "job", id, t);
    assert_eq!(d.ask("GET", "/gh", Value::Null).1["state"], "ready"); // 단추는 GitHub 에 로그인한 것을 본 뒤에 선다
    crate::result::changes::finished(&d.app, &d.app.store.job(id).unwrap());
    d.app.store.wait_for(10.0, || by_id(&card(&d, id)["more"], "x_pr").map(|_| ())).expect("PR 만들기 단추가 서지 않는다");
    let before = card(&d, id);
    assert!(
        before["lines"].as_array().unwrap().iter().any(|l| l["open"] == "changes" && [&l["note"], &l["text"]].contains(&&json!("바뀐 파일 1개"))),
        "{before}"
    );
    assert_eq!((by_id(&before["more"], "x_pr").unwrap()["label"].clone(), line(&d, id)), (json!("PR 만들기"), Value::Null));
    assert_eq!(hub.branches(&home), "", "누르기 앞에는 아무것도 올리지 않는다");
    let pr = format!("/site/{id}/pr");
    assert_eq!(d.ask("POST", &pr, json!({})).0, 400, "묻지 않고는 올리지 않는다");

    let (code, v) = d.ask("POST", &pr, json!({"confirm": true}));
    assert_eq!((code, &v["ok"], &v["made"], &v["number"]), (200, &json!(true), &json!(true), &json!(12)), "{v}");
    assert!(hub.branches(&home).contains(&format!("refs/heads/plop-{id}")), "{}", hub.branches(&home));
    let body = fs::read_to_string(hub.at.join("body.txt")).unwrap();
    assert!(body.contains("- README.md (+1 -0)") && !body.contains(&*home.0.to_string_lossy()) && !body.contains("plop-sites"), "{body}");

    let (code, v) = d.ask("GET", &pr, Value::Null);
    assert_eq!((code, &v["state"], &v["checks"], &v["mergeable"]), (200, &json!("open"), &json!("pass"), &json!(true)));
    assert!(st(&v["mail"]).contains("메일"), "합치기 앞에 메일 이야기를 한다");
    let l = line(&d, id);
    assert_eq!((&l["text"], &l["note"], &l["open"], &l["acts"]), (&json!("GitHub에 PR을 올렸어요"), &json!("#12"), &json!("pr"), &json!([])), "{l}");
    assert_eq!(by_id(&card(&d, id)["more"], "x_pr"), None, "만든 뒤에는 만들기 단추가 없다");
    for page in ["/threads", "/desktop"] {
        let v = d.ask("GET", page, Value::Null).1;
        let rows = v["threads"].as_array().or(v["items"].as_array()).unwrap();
        assert_eq!(rows.iter().find(|r| r["id"] == t).unwrap()["pr"], json!({"number": 12, "state": "open", "checks": "pass"}), "{page}");
    }
    let picks = d.ask("GET", "/links/pick", Value::Null).1;
    let picks: Vec<_> = picks["items"].as_array().unwrap().iter().map(|x| (int(&x["number"]), st(&x["kind"]), st(&x["repo"]))).collect();
    assert_eq!(picks, [(3, "issue", "kim/app"), (5, "pr", "kim/app")]);
    let (code, v) = d.ask("POST", &pr, json!({"confirm": true}));
    assert_eq!((code, &v["made"], hub.said().matches("pr create").count()), (200, &json!(false), 1), "두 번 만들지 않는다: {v}");

    // 가린 메일로 안 되면 그대로 합치지 않고 다시 묻는다
    fs::write(hub.at.join("no-hiding"), "").unwrap();
    for act in ["merge", "revert"] {
        let (code, v) = d.ask("POST", &format!("{pr}/{act}"), json!({"confirm": true, "number": 11}));
        assert!(code == 409 && v["error"].as_str().unwrap().contains("보고 있던 PR"), "화면이 보던 PR 이 아니다: {v}");
    }
    assert!(!hub.said().contains("pr merge"));
    let (code, v) = d.ask("POST", &format!("{pr}/merge"), json!({"confirm": true, "number": 12}));
    assert_eq!((code, &v["mail"]), (409, &json!(true)), "{v}");
    assert!(hub.said().contains("--author-email 77+kim@users.noreply.github.com"), "{}", hub.said());
    assert_eq!(d.ask("POST", &format!("{pr}/merge"), json!({"confirm": true, "mail": true})).0, 200);
    assert_eq!(line(&d, id)["text"], "GitHub에서 PR을 합쳤어요");
}

#[test]
fn a_fork_is_asked_about_and_a_place_without_a_site_is_refused() {
    let d = open(json!({}));
    let home = Home::new(&[("README.md", README)]);
    let hub = Hub::new(&d, &home);
    fs::write(hub.at.join("repo.json"), r#"{"isFork": true, "parent": {"name": "app", "owner": {"login": "team"}}}"#).unwrap();
    let id = finished(&d, &home);
    let pr = format!("/site/{id}/pr");
    let (code, v) = d.ask("POST", &pr, json!({"confirm": true}));
    assert_eq!((code, &v["fork"], &v["parent"]), (409, &json!(true), &json!("team/app")));
    assert_eq!(hub.branches(&home), "", "고르기 앞에는 올리지 않는다");
    assert_eq!(d.ask("POST", &pr, json!({"confirm": true, "to": "parent"})).0, 200);
    assert!(hub.said().contains(&format!("pr create --repo team/app --head kim:plop-{id}")), "{}", hub.said());

    let other = d.add("저장소가 없는 일");
    d.until(other, "done");
    assert_eq!(d.ask("POST", &format!("/site/{other}/pr"), json!({"confirm": true})).0, 409);
    assert_eq!(d.ask("GET", &format!("/site/{other}/pr"), Value::Null).0, 404);
}

#[test]
fn without_the_program_the_branch_is_sent_and_the_page_is_opened() {
    let d = open(json!({}));
    let home = Home::new(&[("README.md", README)]);
    let hub = Hub::new(&d, &home);
    *d.app.of::<Gh>().program.lock() = None; // 시험을 돌리는 컴퓨터의 gh 도 찾지 않게 PLOP_GH 가 없는 자리를 가리킨다
    std::env::set_var("PLOP_GH", "/nowhere/gh");
    let id = finished(&d, &home);
    let (code, v) = d.ask("POST", &format!("/site/{id}/pr"), json!({"confirm": true}));
    assert_eq!((code, &v["made"]), (200, &json!(false)), "{v}");
    assert_eq!(v["url"], format!("https://github.com/kim/app/compare/main...plop-{id}?expand=1"));
    assert!(hub.branches(&home).contains(&format!("plop-{id}")));

    home.git(&["remote", "set-url", "origin", "/somewhere/else.git"]);
    let (code, v) = d.ask("POST", &format!("/site/{id}/pr"), json!({"confirm": true}));
    assert_eq!((code, &v["error"]), (409, &json!("GitHub 저장소가 아니라 PR 을 만들 수 없어요.")));
}

#[test]
fn a_failed_check_is_my_turn_until_the_fix_is_sent() {
    let d = open(json!({}));
    let home = Home::new(&[("README.md", README)]);
    let hub = Hub::new(&d, &home);
    let id = finished(&d, &home);
    let t = crate::threads::open(&d.app.store, None, "한 줄 더하기");
    crate::threads::attach(&d.app.store, "job", id, t);
    let pr = format!("/site/{id}/pr");
    assert_eq!(d.ask("POST", &pr, json!({"confirm": true})).0, 200);
    let need = || d.ask("GET", &format!("/threads/{t}?steps=3&cards=3"), Value::Null).1["need"].clone();
    let count = || d.ask("GET", "/inbox", Value::Null).1["count"].clone();
    d.ask("GET", &pr, Value::Null);
    assert_eq!((need(), count()), (Value::Null, json!(0)), "검사를 통과했으면 할 것이 없다");

    fs::write(hub.at.join("view.json"), VIEW.replace("SUCCESS", "FAILURE").replace("\"number\"", "\"headRefOid\": \"a1\", \"number\"")).unwrap();
    d.ask("GET", &pr, Value::Null);
    let card = need();
    let ids: Vec<&str> = card["acts"].as_array().unwrap().iter().map(|a| st(&a["id"])).collect();
    assert_eq!((&card["text"], ids, count()), (&json!("검사가 실패했어요 · PR #12"), vec!["fix", "rerun"], json!(1)), "{card}");
    assert_eq!(crate::testing::without_english([st(&card["text"]), st(&card["note"]), st(&card["acts"][0]["label"]), st(&card["acts"][1]["label"])]), [""; 0]);
    // 닫으면 같은 실패로는 다시 뜨지 않는다
    let close = &card["close"];
    assert_eq!(d.ask("POST", st(&close["path"]), close["body"].clone()).0, 200);
    d.ask("GET", &pr, Value::Null);
    assert_eq!((need(), count()), (Value::Null, json!(0)));
    let l = line(&d, id);
    assert_eq!(
        (&l["state"], &l["text"], &l["acts"][0]["id"]),
        (&json!("held"), &json!("PR의 검사가 실패했어요"), &json!("fix")),
        "닫아도 결과 카드에는 남는다: {l}"
    );
    assert_eq!(d.ask("POST", st(&close["undo"]["path"]), close["undo"]["body"].clone()).0, 200);

    let sent = hub.branches(&home);
    d.fakes.add("claude", |req, _, _| {
        assert!(req.prompt.contains("expected 14 prices, got 13") && req.prompt.contains("바깥에서 온 자료다"), "{}", req.prompt);
        edit(&req.cwd, "README.md", "한 줄 더\n", "고친 줄\n");
        done("요약: 고쳤어요")
    });
    let (code, v) = d.ask("POST", st(&card["acts"][0]["call"]["path"]), json!({}));
    assert_eq!((code, &v["say"]), (200, &json!("실패한 검사를 고치고 있어요")), "{v}");
    let (code, _) = d.ask("POST", st(&card["acts"][0]["call"]["path"]), json!({}));
    assert_eq!(code, 409, "두 번 눌러도 한 번만 시킨다");
    d.app.store.wait_for(20.0, || (need()["acts"][0]["id"] == "push" && running(&d.app).is_empty()).then_some(())).unwrap();
    assert_eq!(hub.branches(&home), sent, "누르기 앞에는 올리지 않는다");
    let push = need()["acts"][0]["call"].clone();
    assert_eq!(d.ask("POST", st(&push["path"]), push["body"].clone()).0, 200);
    assert_ne!(hub.branches(&home), sent);
    assert_eq!((need(), count()), (Value::Null, json!(0)), "올렸으면 새 검사를 기다린다");
}

/// 지난 plop 에서 옮겨 온 일은 바뀐 것을 세어 둔 적이 없다.
#[test]
fn changes_of_older_work_are_counted_when_plop_starts() {
    let d = open(json!({}));
    let home = Home::new(&[("README.md", README)]);
    let id = finished(&d, &home);
    let (kept, file) = (format!("x:{id}"), crate::conf::data().join(format!("changes/{id}.json")));
    let counted = || truthy(&d.app.store.get(&kept)["files"]).then_some(());
    d.app.store.del(&kept);
    let _ = fs::remove_file(&file);
    crate::result::changes::start(&d.app);
    d.app.store.wait_for(10.0, counted).expect("지난 일의 바뀐 것을 세지 않는다");
    assert_eq!((d.app.store.get(&kept), file.is_file()), (json!({"files": 1, "add": 1, "del": 0}), true));
}
