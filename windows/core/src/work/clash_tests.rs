//! 다른 작업과 겹쳐 합치지 못한 일을 사람이 푸는 길과, 저장소의 기록에서 일을 찾는 길(site/clash, site/story).
use super::fake::done;
use super::site_tests::{edit, job_in, site, Home, README};
use super::tests::{open, Desk};
use crate::engines::Req;
use crate::os::proc;
use crate::testing::without_english;
use crate::{site as place, threads};
use serde_json::{json, Value};
use std::fs;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

fn git(dir: &std::path::Path, args: &[&str]) -> bool {
    proc::output(Command::new("git").arg("-C").arg(dir).args(args), None, Duration::from_secs(20)).unwrap().ok()
}

/// 처음 시도와 두 차례 자동 해결이 실제로 시작되고, 사람의 결정을 기다리며 끝났는지 확인한다.
pub(super) fn await_unresolved_clash(d: &Desk, id: i64, rounds: std::sync::mpsc::Receiver<usize>) {
    d.start();
    // 처음 작업과 자동 해결 두 번은 각각 Git 병합을 거친다. 한 번의 대기 시간으로 세 번을 재지 않는다.
    for expected in 0..=2 {
        assert_eq!(rounds.recv_timeout(Duration::from_secs(10)), Ok(expected), "충돌 해결 {expected}차 시작");
    }
    d.until(id, "done");
    assert_eq!(d.fakes.calls().len(), 3, "두 번 해결하지 못하면 사용자에게 맡긴다");
    d.app.store.wait_for(5.0, || crate::work::running(&d.app).is_empty().then_some(())).unwrap();
}

/// 고치는 사이 사용자가 같은 곳을 바꿔 커밋했고, AI 는 두 번 다시 해도 겹침을 풀지 못했다. then 은 그 뒤에 또 시키면 할 일.
fn stuck(d: &Desk, home: &Home, then: fn(&Req)) -> i64 {
    let (kept, runs) = (home.0.clone(), Arc::new(AtomicUsize::new(0)));
    let (started, rounds) = std::sync::mpsc::channel();
    d.fakes.add("claude", move |req, _, _| {
        let round = runs.fetch_add(1, Ordering::SeqCst);
        if round <= 2 {
            started.send(round).unwrap();
        }
        match round {
            0 => {
                edit(&req.cwd, "README.md", "첫 줄", "AI 가 고친 줄");
                edit(&req.cwd, "README.md", "끝\n", "끝\n더한 줄\n");
                edit(&req.cwd, "old.txt", "옛 글", "고친 옛 글");
                edit(&kept, "README.md", "첫 줄", "사용자가 고친 줄");
                fs::remove_file(kept.join("old.txt")).unwrap();
                assert!(git(&kept, &["commit", "-qam", "사용자"]));
            }
            1 | 2 => {}
            _ => then(req),
        }
        done("요약: 고쳤어요")
    });
    let id = job_in(d, "첫 줄 고치기", &home.0);
    await_unresolved_clash(d, id, rounds);
    id
}

fn home() -> Home {
    Home::new(&[("README.md", README), ("old.txt", "옛 글\n")])
}

fn labels(d: &Desk, id: i64) -> Vec<String> {
    place::buttons(&d.app, id).iter().map(|b| b["label"].as_str().unwrap_or("").to_string()).collect()
}

#[test]
fn the_overlap_can_be_settled_with_what_the_job_made() {
    let d = open(json!({}));
    let home = home();
    let id = stuck(&d, &home, |_| {});
    assert_eq!(site(&d, id)["conflicts"], json!(["README.md", "old.txt"]));
    assert_eq!(labels(&d, id), ["다시 해결하기", "이 작업 내용으로 합치기", "원본 내용으로 합치기", "버리기"]);
    let ask = |choice: &str| d.ask("POST", &format!("/site/{id}/resolve"), json!({"choice": choice}));
    assert_eq!(ask("both").0, 400);
    let (code, v) = ask("theirs");
    assert_eq!((code, &v["ok"], &v["choice"]), (200, &json!(true), &json!("theirs")), "{v}");
    let now = home.read("README.md");
    assert!(now.contains("AI 가 고친 줄") && !now.contains("사용자가 고친 줄") && now.contains("더한 줄"), "{now}");
    assert_eq!(home.read("old.txt"), "고친 옛 글\n", "사용자가 지운 파일도 이 일 것으로 살아난다");
    assert_eq!(labels(&d, id), ["되돌리기"]);
    assert_eq!(ask("theirs").0, 409, "풀 것이 더 없다");
    assert_eq!(d.ask("POST", &format!("/site/{id}/undo"), json!({})).1["ok"], true);
    assert!(home.read("README.md").contains("사용자가 고친 줄") && !home.0.join("old.txt").exists());
}

#[test]
fn the_overlap_can_be_settled_with_what_was_there() {
    let d = open(json!({}));
    let home = home();
    let id = stuck(&d, &home, |_| {});
    let (code, v) = d.ask("POST", &format!("/site/{id}/resolve"), json!({"choice": "mine"}));
    assert_eq!((code, &v["ok"]), (200, &json!(true)), "{v}");
    let now = home.read("README.md");
    assert!(now.contains("사용자가 고친 줄") && now.contains("더한 줄") && !home.0.join("old.txt").exists(), "겹치지 않은 것은 합쳐진다: {now}");
}

#[test]
fn nothing_is_left_behind_when_all_of_it_was_the_overlap() {
    let d = open(json!({}));
    let home = home();
    let (kept, first) = (home.0.clone(), AtomicUsize::new(0));
    let (started, rounds) = std::sync::mpsc::channel();
    d.fakes.add("claude", move |req, _, _| {
        let round = first.fetch_add(1, Ordering::SeqCst);
        started.send(round).unwrap();
        if round == 0 {
            edit(&req.cwd, "README.md", "첫 줄", "AI 가 고친 줄");
            edit(&kept, "README.md", "첫 줄", "사용자가 고친 줄");
            assert!(git(&kept, &["commit", "-qam", "사용자"]));
        }
        done("요약: 고쳤어요")
    });
    let id = job_in(&d, "첫 줄 고치기", &home.0);
    await_unresolved_clash(&d, id, rounds);
    let before = home.git(&["rev-parse", "HEAD"]);
    let (code, v) = d.ask("POST", &format!("/site/{id}/resolve"), json!({"choice": "mine"}));
    assert_eq!((code, &v["ok"], &v["say"]), (200, &json!(true), &json!("충돌한 곳을 원본 내용으로 두니 더 합칠 것이 없어요.")), "{v}");
    assert_eq!((home.git(&["rev-parse", "HEAD"]), labels(&d, id).is_empty()), (before, true), "빈 합치기도 되돌리기 단추도 남지 않는다");
}

#[test]
fn the_job_can_be_told_to_settle_it_again() {
    let d = open(json!({}));
    let home = home();
    let id = stuck(&d, &home, |req| {
        assert!(req.prompt.contains("겹친 파일: README.md, old.txt"), "{}", req.prompt);
        assert!(!git(&req.cwd, &["merge", "main"]));
        fs::write(req.cwd.join("README.md"), README.replace("첫 줄", "둘 다 살린 줄")).unwrap();
        fs::remove_file(req.cwd.join("old.txt")).unwrap();
        assert!(git(&req.cwd, &["add", "-A"]));
    });
    let (code, v) = d.ask("POST", &format!("/site/{id}/resolve"), json!({"choice": "redo"}));
    assert_eq!((code, v), (200, json!({"ok": true, "choice": "redo", "job": id})));
    d.app.store.wait_for(10.0, || home.read("README.md").contains("둘 다 살린 줄").then_some(())).expect("풀고 나면 저절로 합친다");
    d.until(id, "done");
}

#[test]
fn the_story_of_a_folder_names_the_jobs() {
    let d = open(json!({}));
    let home = home();
    d.fakes.add("claude", |req, _, _| {
        edit(&req.cwd, "README.md", "첫 줄", "AI 가 고친 줄");
        done("요약: 고쳤어요")
    });
    let id = job_in(&d, "첫 줄 고치기", &home.0);
    // 커밋 첫 줄을 프로젝트의 틀로 적어도 합친 커밋에서 일을 찾는다
    fs::write(home.0.join("plop.json"), r#"{"commit": "fix: 로 시작"}"#).unwrap();
    assert!(git(&home.0, &["add", "-A"]) && git(&home.0, &["commit", "-qm", "규칙"]));
    let t = threads::open(&d.app.store, None, "첫 줄");
    threads::attach(&d.app.store, "job", id, t);
    d.start();
    d.until(id, "done");
    let at = home.0.to_string_lossy().into_owned();
    let get = |path: &str| d.ask("GET", path, Value::Null);
    let (_, v) = get(&format!("/site/log?repo={}&n=5", crate::util::url_part(&at)));
    assert_eq!((&v["branch"], &v["items"][0]["job"], &v["items"][0]["thread"]), (&json!("main"), &json!(id), &json!(t)), "{v}");
    assert_eq!(v["items"].as_array().unwrap().last().unwrap()["title"], "처음");
    assert_eq!((get("/site/log").0, get("/site/log?repo=없는것").0), (400, 404));
    let blame = |line: u32| get(&format!("/site/blame?path=README.md&line={line}&repo={}", crate::util::url_part(&at)));
    let (_, v) = blame(3);
    assert_eq!((&v["job"], &v["title"], v["commit"].as_str().map(str::len)), (&json!(id), &json!("첫 줄 고치기"), Some(12)), "{v}");
    assert_eq!((blame(4), blame(0).0), ((200, Value::Null), 400), "사람이 쓴 줄에는 일이 없다");
    // 프로젝트에 묶은 폴더는 이름으로도 찾는다
    crate::project::rules::save(&d.app, "내 앱", &json!({"dir": at})).unwrap();
    assert_eq!(get("/site/log?repo=내 앱&n=1").1["branch"], "main");
    assert_eq!(get("/site/blame?repo=내 앱&path=README.md&line=3").1["job"], json!(id));
}

#[test]
fn what_people_see_has_english() {
    let mut said: Vec<String> =
        ["label", "ask"].iter().flat_map(|k| place::clash_buttons(1).iter().map(|b| b[*k].as_str().unwrap().to_string()).collect::<Vec<_>>()).collect();
    let more = [
        "'Fix' 충돌을 다시 해결할까요?",
        "최신 원본을 가져와 충돌을 다시 해결하고 합쳐요. 결과 화면에서는 어느 쪽 내용을 쓸지 고를 수도 있어요.",
        "충돌한 곳은 원본 내용을 썼어요.",
        "충돌한 곳을 원본 내용으로 두니 더 합칠 것이 없어요.",
        "충돌한 곳은 이 작업의 내용을 썼어요.",
        "해결할 충돌이 없어요.",
        "작업 폴더를 정리해서 고를 수 없어요. '다시 해결하기'를 눌러 주세요.",
        "충돌을 해결하지 못했어요: fatal",
        "그 저장소를 찾지 못했어요.",
        "git 저장소가 아니에요.",
    ];
    said.extend(more.map(String::from));
    let landed = include_str!("../site/landed.rs");
    let (table, old) = landed.split_once("const OLD").unwrap(); // OLD 는 예전 기록의 글을 알아보는 조각이다
    let sources =
        [table, old.split_once("pub fn code").unwrap().1, include_str!("../site/both.rs"), include_str!("../site/later.rs"), include_str!("../site/routes.rs")];
    let orders = |s: &String| s.starts_with('[') || s.contains("그래도 합치기: ") || s == "3 는 3."; // AI 에게 주는 말과 기록에만 남는 말
    said.extend(sources.iter().flat_map(|s| crate::testing::korean_in(s)).filter(|s| !orders(s)));
    let said: Vec<&str> = said.iter().map(String::as_str).collect();
    assert_eq!(without_english(said), [""; 0]);
}
