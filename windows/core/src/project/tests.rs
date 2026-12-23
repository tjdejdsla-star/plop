use super::*;
use crate::http::{self, Peer};
use crate::prelude::*;
use crate::site::git::git;
use crate::store::NewJob;
use crate::testing::{without_english, Plop};
use crate::{temp, threads};
use std::path::{Path, PathBuf};

/// 작업 폴더를 새로 둔 plop. 자료 폴더가 하나뿐이라 이 묶음끼리만 함께 돈다.
fn room() -> (Plop, PathBuf) {
    temp::data("project");
    let work = temp::folder("project-work");
    let work = std::fs::canonicalize(&work).unwrap();
    conf::save(json!({"work_dir": work})).unwrap();
    (Plop::new(), work)
}

fn repo(at: &Path, files: &[(&str, &str)]) -> PathBuf {
    for (name, text) in files {
        write_file(&at.join(name), text.as_bytes()).unwrap();
    }
    let g = git(at);
    assert!(g.ok(&["init", "-q"]) && g.ok(&["add", "-A"]));
    assert!(g.ok(&["-c", "user.name=a", "-c", "user.email=a@b", "commit", "-q", "--allow-empty", "-m", "처음"]));
    at.into()
}

fn mk(at: PathBuf) -> PathBuf {
    std::fs::create_dir_all(&at).unwrap();
    at
}

#[test]
fn folders_are_bound_and_let_go() {
    let (p, work) = room();
    let (a, b) = (repo(&mk(work.join("가게")), &[]), mk(work.join("가게 서버")));
    let got = p.call("POST", "/project/%EA%B0%80%EA%B2%8C/folders", json!({"add": a})).unwrap();
    assert_eq!((&got["dir"], &got["all"][0]["git"]), (&json!(a), &json!(true)));
    p.call("POST", "/projects/가게/folders", json!({"path": b})).unwrap();
    let got = p.call("GET", "/project/가게/folders", Value::Null).unwrap();
    assert_eq!(got["dirs"], json!([b]));
    assert_eq!(rules::must(p.store(), "가게").ok(), Some(a.clone()));
    // 첫 폴더를 떼면 다음 것이 첫 폴더가 된다
    let got = p.call("POST", "/project/가게/folders", json!({"remove": a})).unwrap();
    assert_eq!((&got["dir"], &got["dirs"]), (&json!(b), &json!([])));
    let got = p.call("POST", "/projects/가게/folders", json!({"path": b, "on": false})).unwrap();
    assert_eq!(got["all"], json!([]));
    assert_eq!(p.call("POST", "/project/가게/folders", json!({})), Err(400));
    let why = p.call_with("POST", "/project/가게/folders", json!({"add": work.join("없는 곳")}), &[]).unwrap_err();
    assert!(why.0 == 400 && why.1.contains("없는 폴더예요"));
    assert!(p.call("POST", "/project/가게/folders", json!({"add": conf::home()})).is_err());
}

#[test]
fn a_folder_of_repositories_is_bound_at_once() {
    let (p, work) = room();
    let all = mk(work.join("모음"));
    for name in ["하나", "둘/안쪽"] {
        repo(&mk(all.join(name)), &[]);
    }
    mk(all.join("node_modules/x/.git"));
    let got = p.call("POST", "/project/모음/folders", json!({"scan": all})).unwrap();
    assert_eq!((got["found"].as_array().unwrap().len(), got["all"].as_array().unwrap().len()), (2, 0));
    let got = p.call("POST", "/project/모음/folders", json!({"scan": all, "add": true})).unwrap();
    assert_eq!(got["all"].as_array().unwrap().len(), 2);
}

#[test]
fn a_repository_is_received_and_bound() {
    let (p, work) = room();
    let from = repo(&mk(temp::folder("project-from").join("앱.git")), &[("a.txt", "1")]);
    let (dest, say) = folders::fetch(&from.to_string_lossy(), &work).unwrap();
    assert_eq!((dest.join("a.txt").is_file(), say), (true, "받아서 묶었어요."));
    assert_eq!(folders::fetch(&from.to_string_lossy(), &work).unwrap().1, "이미 받아 둔 폴더라 그대로 묶었어요.");
    assert!(folders::fetch("https://git.example/a/..", &work).is_err());
    let why = p.call_with("POST", "/project/앱/folders", json!({"clone": "--upload-pack=x"}), &[]).unwrap_err();
    assert!(why.1.contains("Git 주소 모양이 아니에요"));
}

#[test]
fn rules_are_checked_and_the_repository_has_its_say() {
    let (p, work) = room();
    let top =
        repo(&mk(work.join("앱")), &[("plop.json", r#"{"setup":"make","share":["vendor","../밖"],"branch_prefix":"ai/","env":{"A":"1"},"color":"red"}"#)]);
    let put = |v: Value| p.call_with("POST", "/project/앱/rules", v, &[]);
    let got = put(json!({"dir": top, "setup": ["npm ci"], "pr": "never", "commit": "feat: {title} (#{n})", "color": "#FFAA00"})).unwrap();
    assert_eq!((&got["plop"]["color"], &got["rules"]["pr"], &got["rules"]["setup"]), (&json!("#ffaa00"), &json!("never"), &json!(["make"])));
    assert_eq!((&got["rules"]["branch_prefix"], &got["repo"]["env"]), (&json!("ai/"), &Value::Null), "저장소는 환경 값과 색을 정하지 못한다");
    assert!(st(&got["repo_error"]).contains("상대 경로만"));
    for (bad, why) in [
        (json!({"shared": ["../x"]}), "shared 에는"),
        (json!({"pr": "yes"}), "pr 은"),
        (json!({"env": {"API_KEY": "x"}}), "키 보관소"),
        (json!({"dir": "/없는/폴더"}), "dir 폴더가 없어요"),
        (json!({"branch_prefix": "a..b"}), "branch_prefix"),
        (json!({"icon": top.join("plop.json")}), "icon 은"),
        (json!({"color": "url(x)"}), "color 는"),
        (json!({"env": "x"}), "env 는"),
        (json!({"tools": 3}), "tools 는"),
    ] {
        let got = put(bad).unwrap_err();
        assert!(got.0 == 400 && got.1.contains(why), "{} {why}", got.1);
    }
    let got = put(json!({"setup": null})).unwrap();
    assert_eq!(got["plop"]["setup"], Value::Null);
}

#[test]
fn a_broken_file_is_not_overwritten() {
    let (p, _) = room();
    let at = conf::data().join("project_rules.json");
    std::fs::write(&at, "{\"가게\": {").unwrap();
    assert_eq!(p.call("POST", "/project/새것/rules", json!({"color": "blue"})), Err(500));
    assert_eq!(std::fs::read_to_string(&at).unwrap(), "{\"가게\": {");
    std::fs::remove_file(&at).unwrap();
}

#[test]
fn rules_follow_a_renamed_project() {
    let (p, _) = room();
    p.call("POST", "/project/제주/rules", json!({"color": "blue", "commit": "a: {title}"})).unwrap();
    p.call("POST", "/project/여행/rules", json!({"color": "red"})).unwrap();
    p.call("POST", "/projects/rename", json!({"from": "제주", "to": "여행"})).unwrap();
    assert_eq!((rules::own("여행"), rules::own("제주")), (json!({"color": "red", "commit": "a: {title}"}), json!({})));
}

#[test]
fn a_draft_of_the_setup_comes_from_the_files_there() {
    let dir = temp::folder("project-guess");
    for f in ["package.json", "yarn.lock", "node_modules/x", "Cargo.toml", ".nvmrc"] {
        write_file(&dir.join(f), b"").unwrap();
    }
    let got = guess::guess(&dir);
    assert_eq!((&got["setup"], &got["shared"]), (&json!(["yarn install --frozen-lockfile", "cargo fetch"]), &json!(["node_modules"])));
    assert_eq!(got["term"], "nvm use");
    let dir = temp::folder("project-guess");
    write_file(&dir.join("Makefile"), b"all: x\ndeps:\n\tcc\n").unwrap();
    assert_eq!(guess::guess(&dir)["setup"], json!(["make deps"]));
    let (p, _) = room();
    assert_eq!(p.call("GET", "/project/모르는 것/rules/guess", Value::Null), Err(404));
}

#[test]
fn only_plain_values_leave_the_env_file() {
    let (p, work) = room();
    let dir = mk(work.join("앱"));
    write_file(&dir.join(".env"), b"# note\nexport PORT=3000\nNAME=\"my app\"\nAPI_KEY=abc\n1BAD=x\n").unwrap();
    let ask = |at: &Path| p.call_with("POST", "/project/앱/env/import", json!({"path": at}), &[]);
    assert!(ask(&dir.join(".env")).unwrap_err().1.contains("묶은 폴더 안의"));
    p.call("POST", "/project/앱/folders", json!({"add": dir})).unwrap();
    let got = ask(&dir.join(".env")).unwrap();
    assert_eq!((&got["added"], &got["secret"]), (&json!(["PORT", "NAME"]), &json!(["API_KEY"])));
    assert_eq!(rules::own("앱")["env"], json!({"PORT": "3000", "NAME": "my app"}));
    assert!(!std::fs::read_to_string(conf::data().join("project_rules.json")).unwrap().contains("abc"));
}

#[test]
fn what_a_person_reads_has_english() {
    let said = [
        "기억 3줄 · 맡아 둔 자동화 2개 · 폴더 1곳",
        "이 프로젝트 일에 늘 붙이는 것 2개",
        "값 2개를 이 프로젝트 일에 넣어 둘게요. 비밀로 보이는 1개(API_KEY)는 읽지 않았어요. 키 보관소에 넣고 프로젝트에 이어 주세요.",
        "프로젝트 규칙을 적지 못했어요: x",
        "policy 는 ask, run, skip 가운데 하나예요.",
        "env 는 이름과 값을 짝지은 묶음이어야 해요.",
        "tools 는 목록이어야 해요.",
        "그 폴더는 Super 단계에서만 묶을 수 있어요: /x",
        "가지 이름을 바꾸지 못했어요: x",
    ];
    assert_eq!(without_english(said), [""; 0]);
}

fn job(p: &Plop, topic: &str, folder: Option<&Path>) -> Row {
    let s = p.store();
    let id = s.add_job(NewJob { title: "고치기".into(), raw: "고쳐 줘".into(), status: "queued".into(), ..Default::default() });
    s.update_job(id, json!({"topic": topic}));
    if let Some(d) = folder {
        s.set(&format!("folder:job:{id}"), json!({"path": d}));
    }
    s.job(id).unwrap()
}

#[test]
fn a_job_is_told_what_its_project_keeps() {
    let (p, work) = room();
    let (dir, other) = (mk(work.join("앱")), mk(work.join("남의 것")));
    p.call("POST", "/project/앱/rules", json!({"dir": dir, "env": {"PORT": "3000"}, "keys": ["지도"]})).unwrap();
    let own = job(&p, "앱", Some(&dir));
    assert_eq!(env::of_job(&p.app, &own), [("PORT".to_string(), "3000".to_string())]);
    let said = note::job_note(&p.app, &own);
    assert!(said.contains("이어 둔 키] 지도") && said.contains("환경 변수] PORT") && !said.contains("프로젝트의 폴더]"), "{said}");
    assert!(note::job_note(&p.app, &job(&p, "앱", None)).contains(&format!("[이 프로젝트의 폴더] {}", dir.display())));
    let away = job(&p, "앱", Some(&other));
    assert!(env::of_job(&p.app, &away).is_empty() && note::job_note(&p.app, &away).is_empty(), "다른 폴더의 일에는 건네지 않는다");
}

#[test]
fn a_commit_line_follows_the_form() {
    let line = |form: &str| note::commit_line(form, 7, "표 고치기");
    assert_eq!(line("feat: {title} (#{n})").as_deref(), Some("feat: 표 고치기 (#7)"));
    assert_eq!(line("fix(web): 로 시작한다").as_deref(), Some("fix(web): 표 고치기"));
    assert_eq!(line("짧고 분명하게"), None);
}

#[test]
fn tools_and_links_are_picked_for_a_project() {
    let (p, work) = room();
    let got = p.call("GET", "/project/앱/tools", Value::Null).unwrap();
    assert_eq!(got["say"], "일에 맞게 저절로 붙여요");
    assert_eq!(p.call("POST", "/project/앱/tools", json!({"tools": ["표"], "tools_off": ["표"]})), Err(400));
    p.call("POST", "/project/앱/tools", json!({"tools": ["표"], "mcp": ["지도"]})).unwrap();
    let all = || Map::from_iter(["지도", "메일"].map(|k| (k.to_string(), json!({}))));
    let j = job(&p, "앱", Some(&mk(work.join("앱"))));
    assert_eq!(servers(&p.app, j.i("id"), all()).keys().collect::<Vec<_>>(), ["지도"]);
    p.call("POST", "/project/앱/tools", json!({"mcp": null})).unwrap();
    assert_eq!(servers(&p.app, j.i("id"), all()).len(), 2);
    assert_eq!(rules::own("앱")["tools"], json!(["표"]));
}

#[test]
fn a_project_is_seen_on_one_page() {
    let (p, work) = room();
    let dir = mk(work.join("앱"));
    write_file(&dir.join("logo.svg"), b"<svg/>").unwrap();
    assert_eq!(p.call("GET", "/project/앱/bot", Value::Null).unwrap()["say"], "아직 맡겨 둔 것이 없어요");
    p.call("POST", "/project/앱/rules", json!({"dir": dir, "color": "teal"})).unwrap();
    threads::open(p.store(), Some("앱"), "첫 줄");
    let got = p.call("GET", "/project/앱/bot", Value::Null).unwrap();
    assert_eq!((&got["say"], &got["threads"]), (&json!("폴더 1곳"), &json!(1)));
    let look = p.call("GET", "/projects/look", Value::Null).unwrap();
    assert_eq!(look["items"]["앱"], json!({"dir": dir, "dirs": [], "icon": true, "color": "teal"}));
    let rq = Rq::new("GET", "/project/앱/icon", Default::default(), Default::default(), Peer::Phone("t".into()));
    assert!(matches!(http::handle(&p.app, rq), Reply::File(f) if f.ctype == "image/svg+xml" && f.path.ends_with("logo.svg")));
}
