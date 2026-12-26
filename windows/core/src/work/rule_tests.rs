//! 프로젝트에 정해 둔 것과 맡길 때 고른 자리가 도는 일에 그대로 걸리는지 본다(project, site/mode.rs).
use super::fake::done;
use super::site_tests::{edit, job_in, site, Home, README};
use super::tests::{open, Desk};
use super::*;
use serde_json::Value;

fn rules(d: &Desk, v: Value) {
    let (code, out) = d.ask("POST", "/project/앱/rules", v);
    assert_eq!(code, 200, "{out}");
}

#[test]
fn a_projects_rules_reach_its_jobs() {
    let d = open(json!({}));
    let home = Home::new(&[("README.md", README), (".gitignore", "deps/\n")]);
    home.write("deps/lib.js", "1");
    rules(
        &d,
        json!({"branch_prefix": "ai/", "commit": "docs: {title} (#{n})", "setup": ["npm ci"], "shared": ["deps"], "env": {"PORT": "3000"}, "pr": "never"}),
    );
    let kept = home.0.clone();
    d.fakes.add("claude", move |req, _, _| {
        assert!(req.system.contains("가지 ai/1,") && req.system.contains("준비 명령: `npm ci`") && req.system.contains("이어 둔 폴더: deps"), "{}", req.system);
        assert!(req.env.contains(&("PORT".into(), "3000".into())), "{:?}", req.env);
        assert!(req.cwd.join("deps/lib.js").is_file() && req.cwd != kept);
        edit(&req.cwd, "README.md", "끝\n", "한 줄 더\n끝\n");
        done("요약: 했어요")
    });
    let id = job_in(&d, "안내 고치기", &home.0);
    d.app.store.update_job_quiet(id, json!({"topic": "앱"}));
    d.start();
    d.until(id, "done");
    assert_eq!(home.git(&["log", "-1", "--format=%s", "HEAD^2"]), format!("docs: 안내 고치기 (#{id})"));
    assert_eq!((home.git(&["status", "--porcelain"]), home.read("deps/lib.js")), (String::new(), "1".into()), "이어 둔 폴더는 그대로다");
}

#[test]
fn a_projects_own_ai_goes_first_unless_one_was_named() {
    let bin = concat!(env!("CARGO_MANIFEST_DIR"), "/../../server/tests/fake_claude.py");
    let d = open(json!({"engines": {"claude": {"bin": bin}}}));
    for name in ["gemini", "codex", "claude"] {
        d.fakes.add(name, |_, _, _| done("요약: 했어요"));
    }
    let who = |patch: Value| {
        let id = d.add("표지 고치기");
        d.app.store.update_job_quiet(id, json!({"topic": "앱"}));
        d.app.store.update_job_quiet(id, patch);
        let j = d.app.store.job(id).unwrap();
        choose::choose(&d.app, &j, &[]).unwrap().pick.engine
    };
    assert_eq!(who(json!({})), "gemini", "정해 둔 것이 없으면 첫 AI");
    rules(&d, json!({"engine": "codex"}));
    assert_eq!(who(json!({})), "codex");
    assert_eq!(who(json!({"want": "claude"})), "claude", "이 일에 고른 AI 가 먼저다");
    assert_eq!(who(json!({"kind": "review"})), "gemini", "검토는 묶지 않는다");
    assert_eq!(who(json!({"topic": "다른 것"})), "gemini");
    let parent = d.add("큰일");
    d.app.store.update_job_quiet(parent, json!({"topic": "앱"}));
    assert_eq!(who(json!({"topic": null, "parent": parent})), "codex", "나눈 미션도 큰일의 프로젝트를 따른다");
    let (code, out) = d.ask("POST", "/project/앱/rules", json!({"engine": "없는것"}));
    assert_eq!((code, out["error"].as_str().unwrap().contains("연결해 둔 AI")), (400, true), "{out}");
    rules(&d, json!({"engine": null}));
    assert_eq!(who(json!({})), "gemini");
}

#[test]
fn a_job_told_to_work_directly_stays_in_the_folder() {
    let d = open(json!({}));
    let home = Home::new(&[("README.md", README)]);
    let at = home.0.clone();
    d.fakes.add("claude", move |req, _, _| {
        assert_eq!(req.cwd, at);
        assert!(!req.system.contains("[각자 자리]"));
        edit(&req.cwd, "README.md", "끝\n", "한 줄 더\n끝\n");
        done("요약: 했어요")
    });
    let id = job_in(&d, "바로 고치기", &home.0);
    crate::site::mode::choose(&d.app.store, id, "direct");
    d.start();
    d.until(id, "done");
    assert_eq!(home.git(&["status", "--porcelain"]), " M README.md");
}

#[test]
fn another_job_goes_on_with_a_branch_left_behind() {
    let d = open(json!({}));
    let home = Home::new(&[("README.md", README)]);
    home.write("README.md", &README.replace("끝\n", "내가 고치던 끝\n")); // 합치지 못하고 자리에 남게
    d.fakes.add("claude", |req, _, _| {
        if req.prompt.contains("첫째 일") {
            edit(&req.cwd, "README.md", "첫 줄", "첫 줄 고침");
        } else {
            edit(&req.cwd, "README.md", "첫 줄 고침", "첫 줄 고침 또");
        }
        done("요약: 했어요")
    });
    let a = job_in(&d, "첫째 일", &home.0);
    d.start();
    d.until(a, "done");
    let options = d.ask("GET", "/site/options", Value::Null).1;
    let reuse = &options["options"][2];
    assert_eq!((&reuse["id"], &reuse["branch"], &reuse["state"]), (&json!(format!("reuse:{a}")), &json!(format!("plop-{a}")), &json!("held")));

    let (code, _) = d.ask("POST", &format!("/site/{a}/branch"), json!({"name": "a..b"}));
    assert_eq!(code, 400);
    assert_eq!(d.ask("POST", &format!("/site/{a}/branch"), json!({"name": "고침"})), (200, json!({"ok": true, "branch": "고침", "sites": ["app"]})));

    d.app.store.set("paused", true);
    let b = job_in(&d, "둘째 일", &home.0);
    crate::site::mode::choose(&d.app.store, b, &format!("reuse:{a}"));
    d.app.store.set("paused", false);
    kick(&d.app);
    d.until(b, "done");
    assert!(home.git(&["show", "고침:README.md"]).contains("첫 줄 고침 또"));
    assert_eq!((&site(&d, a)["sites"][0]["state"], &site(&d, b)["sites"][0]["branch"]), (&json!("reused"), &json!("고침")));
    assert_eq!(d.ask("POST", &format!("/site/{a}/branch"), json!({"name": "x"})).0, 404, "넘겨준 가지는 그 일의 것이 아니다");
}
