//! 설치를 기다리는 사이에 일을 맡긴 자리가 새로 생겨도 실제 설치 대상만 비교한다.
use super::*;

#[test]
fn local_mac_install_accepts_only_literal_paths_and_the_exact_script() {
    let parse = |cmd: &str| {
        let input = json!({"command":cmd});
        crate::permissions::local_mac_install("Bash", &input).map(|x| (x.dirs, x.script))
    };
    let cmd = r#"cd "/My App" && git pull --ff-only /My\ Copy main && env PLOP_OWNER=1 /bin/bash './도구 모음'/맥앱-설치.command</dev/null"#;
    assert_eq!(parse(cmd), Some((["/My App".into(), "/My Copy".into()], "./도구 모음/맥앱-설치.command".into())));
    for other in [
        cmd.replace("/My App", "$HOME/app"),
        cmd.replace("/My App", "/repo/$(pwd)"),
        cmd.replace("/My App", "relative"),
        cmd.replace(r"/My\ Copy", "/My Copy"),
        cmd.replace("/My App\"", "/My App"),
        cmd.replace("&&", "'&&'"),
        cmd.replace("맥앱-", "다른-맥앱-"),
        cmd.replace("/dev/null", "/data"),
        format!("{cmd} && echo more"),
    ] {
        assert!(parse(&other).is_none(), "{other}");
    }
}

#[test]
fn local_install_keeps_one_grant_when_the_job_checkout_reopens() {
    let (app, source) = (shop(), shop());
    let s = crate::store::memory_store();
    let id = s.add_job(crate::store::NewJob { title: "앱 설치".into(), ..Default::default() });
    let job = s.job(id).unwrap();
    let cwd = temp::folder("install-job").join("work");
    let cwd = crate::permissions::real(&cwd.to_string_lossy());
    let script = "설치 도구/맥앱-설치.command";
    let cmd = format!("cd '{}' && git pull --ff-only '{}' main && PLOP_OWNER=1 bash './{script}'</dev/null", app.dir.display(), source.dir.display());
    let input = json!({"command":cmd, "cwd":cwd, "description":"설치"});
    let grant = || {
        Rec::default().save(&s, id);
        let fp = Act::new("Bash", &input, &cwd).mark();
        let x = Item { fp, input: input.clone(), cwd: cwd.clone(), ..app.bash(1, &cmd, "설치") };
        defer::grant(&s, id, &[x]);
        assert_eq!(leaves(&s, id).len(), 1);
    };
    let take = |i: &Value| defer::take(&s, &job, "Bash", i, &cwd);
    app.write(script, "echo install");
    source.git(&["commit", "-qm", "하나", "--allow-empty"]);
    grant();
    std::fs::create_dir_all(&cwd).unwrap();
    let work = Shop { dir: cwd.clone().into() };
    work.git(&["init", "-q", "-b", "main"]);
    work.git(&["commit", "-qm", "다른 일", "--allow-empty"]);
    assert!(!take(&json!({"command":format!("{cmd} && open Other.app"), "cwd":cwd})));
    assert!(take(&input), "다시 만든 시작 폴더에는 설치할 앱이 없다");
    assert!(!take(&input));
    grant();
    source.git(&["commit", "-qm", "다른 판", "--allow-empty"]);
    assert!(!take(&input));
    grant();
    app.git(&["commit", "-qm", "다른 원본", "--allow-empty"]);
    assert!(!take(&input));
    grant();
    app.write(script, "echo changed");
    assert!(!take(&input));
}

#[test]
fn approved_install_checks_only_the_original_and_the_requested_revision() {
    let (app, source) = (shop(), shop());
    for repo in [&app, &source] {
        repo.git(&["commit", "-qm", "기준", "--allow-empty"]);
    }
    let s = crate::store::memory_store();
    let id = s.add_job(crate::store::NewJob { title: "설치".into(), ..Default::default() });
    let job = s.job(id).unwrap();
    let cmd = app.here(&format!("git pull --ff-only '{}' main && ./맥앱-설치.command", source.dir.display()));
    let mut item = app.bash(1, &cmd, "설치");
    let act = Act::new("Bash", &item.input, &item.cwd);
    item.fp = act.mark();
    let before = act.heads(&[]);
    defer::grant(&s, id, std::slice::from_ref(&item));
    // 이전 판은 설치할 두 버전과 별개로 모든 가지와 태그도 저장했다.
    let mut previous = s.get(&ok_key(id));
    previous[&item.fp]["heads"] = act.git_heads(vec![app.dir.clone(), source.dir.clone()], &[]);
    let earlier = |title: &str| {
        let another = s.add_job(crate::store::NewJob { title: title.into(), ..Default::default() });
        s.set(&ok_key(another), previous.clone());
        take(&s, &s.job(another).unwrap(), "Bash", &item.input, &item.cwd)
    };
    for repo in [&app, &source] {
        repo.git(&["branch", "other"]);
        repo.git(&["tag", "unrelated"]);
    }
    source.git(&["switch", "-q", "other"]);
    source.git(&["commit", "-qm", "다른 일", "--allow-empty"]);
    let run = || take(&s, &job, "Bash", &item.input, &item.cwd);
    assert!(run(), "설치와 무관한 가지나 태그는 허용을 무효화하지 않는다");
    assert!(!run());
    assert!(earlier("이전 판의 승인도 유지"));
    assert_eq!(before, act.heads(&[]));
    source.git(&["branch", "-f", "main", "HEAD"]);
    assert_ne!(before, act.heads(&[]), "가져올 가지가 바뀌었다");
    assert!(!earlier("다른 버전은 새로 승인"));
    let next = act.heads(&[]);
    app.git(&["commit", "-qm", "원본 변경", "--allow-empty"]);
    assert_ne!(next, act.heads(&[]), "설치를 시작할 원본이 바뀌었다");
}

#[test]
fn a_direct_install_cannot_reuse_a_grant_for_an_older_build() {
    temp::data("direct-install");
    let p = crate::testing::Plop::new();
    let s = p.store();
    let id = s.add_job(crate::store::NewJob { title: "앱 설치".into(), status: "done".into(), ..Default::default() });
    let j = s.job(id).unwrap();
    let source = shop();
    let mut item = source.at(1, "ditto Sample.app /Applications/Sample.app");
    item.fp = Act::new("Bash", &item.input, &item.cwd).mark();
    let run = || take(s, &j, "Bash", &item.input, &item.cwd);
    let sent = || defer::install_sent(s, &j, "Bash", &item.input, &item.cwd);
    source.git(&["commit", "-qm", "첫 판", "--allow-empty"]);
    defer::grant(s, id, std::slice::from_ref(&item));
    source.git(&["commit", "-qm", "허락 뒤 바뀜", "--allow-empty"]);
    assert!(!run());
    settle(&p.app, id);
    assert!(!sent());
    defer::grant(s, id, std::slice::from_ref(&item));
    assert!(run());
    // 예전 차례에서 보류한 요청이 돌아와도 같은 설치를 다시 묻지 않는다.
    Rec { items: vec![item.clone()], ..Default::default() }.save(s, id);
    settle(&p.app, id);
    assert!(settle::pending(s, id).is_none());
    assert!(sent());
    assert!(!has(s, id));
    source.git(&["commit", "-qm", "새 판", "--allow-empty"]);
    assert!(!sent());
    forget(&p.app, &j, "그만두기");
    assert!(s.get(&crate::lastask::install::used_key(id)).is_null());
}

#[test]
fn repeated_mac_reports_ask_again_only_for_a_new_revision() {
    let work = crate::result::files::tests::room();
    let p = crate::testing::Plop::new();
    let s = p.store();
    let id = s.add_job(crate::store::NewJob { title: "맥 앱 설치".into(), status: "done".into(), ..Default::default() });
    let source = shop();
    source.git(&["commit", "-qm", "기준", "--allow-empty"]);
    let app = Shop { dir: work.join("app") };
    source.git(&["worktree", "add", "-qb", "installed", app.dir.to_str().unwrap()]);
    source.git(&["commit", "-qm", "설치할 판", "--allow-empty"]);
    let cmd = app.here(&format!("git pull --ff-only '{}' main && ./맥앱-설치.command", source.dir.display()));
    let input = json!({"command":cmd});
    let report = || {
        let text = format!("올리기: Mac 앱 설치 | 실행 확인\n올리기 명령: {cmd}");
        s.update_job(id, json!({"status":"done","result_text":text}));
        (crate::ship::PIECE.finished)(&p.app, &s.job(id).unwrap(), &Default::default());
        settle(&p.app, id);
        s.q("SELECT * FROM asks WHERE status='pending' AND job_id=?", [id])
    };
    let run = || take(s, &s.job(id).unwrap(), "Bash", &input, &work.to_string_lossy());
    let approve = || {
        let cards = report();
        assert_eq!(cards.len(), 1);
        answer_card(&p.app, &cards[0], &json!({"allow":true,"seen":true,"skip":[]})).unwrap();
        assert!(run());
        assert!(!run());
    };
    approve();
    assert!(report().is_empty());
    // 설치 과정에서 원본이 따라잡거나 관계없는 가지가 생겨도 새 설치가 아니다.
    app.git(&["merge", "-q", "--ff-only", "main"]);
    source.git(&["branch", "other"]);
    assert!(report().is_empty());
    source.git(&["commit", "-qm", "새 판", "--allow-empty"]);
    assert!(!run());
    approve();
    assert!(report().is_empty());
    assert!(report().is_empty());
    app.git(&["commit", "-qm", "원본이 따로 바뀜", "--allow-empty"]);
    assert_eq!(report().len(), 1);
}

#[test]
fn pending_mac_approval_with_both_repo_snapshots_still_runs_only_once() {
    let (app, source) = (shop(), shop());
    for repo in [&app, &source] {
        repo.git(&["commit", "-qm", "기준", "--allow-empty"]);
    }
    let s = crate::store::memory_store();
    let cmd = app.here(&format!("git pull --ff-only '{}' main && ./맥앱-설치.command", source.dir.display()));
    let x = app.bash(1, &cmd, "설치");
    let act = Act::new("Bash", &x.input, &x.cwd);
    // 두 저장소를 모두 적었지만 별도 설치 키는 없었던 판에서 받은 승인이다.
    let heads = act.git_heads(vec![app.dir.clone(), source.dir.clone()], &[]);
    let saved = json!({(act.mark()):{"x":x,"until":now()+600.0,"heads":heads}});
    let check = |expected| {
        let id = s.add_job(crate::store::NewJob { title: "설치".into(), ..Default::default() });
        s.set(&ok_key(id), saved.clone());
        let job = s.job(id).unwrap();
        let run = || take(&s, &job, "Bash", &x.input, "/other");
        assert_eq!(run(), expected);
        assert!(!run());
        assert_eq!(defer::install_sent(&s, &job, "Bash", &x.input, "/other"), expected);
    };
    check(true);
    source.git(&["commit", "-qm", "가져올 판 변경", "--allow-empty"]);
    check(false);
}

#[test]
fn an_old_pending_install_needs_the_exact_files_and_a_pinned_revision() {
    let (app, source) = (shop(), shop());
    let s = crate::store::memory_store();
    let id = s.add_job(crate::store::NewJob { title: "설치".into(), ..Default::default() });
    let job = s.job(id).unwrap();
    source.git(&["commit", "-qm", "한 판", "--allow-empty"]);
    let rev = crate::site::git::git(&source.dir).word(&["rev-parse", "HEAD"]).unwrap();
    for (name, expected) in [("main", false), (rev.as_str(), true)] {
        let cmd = app.here(&format!("git pull --ff-only {} {name} && ./맥앱-설치.command", source.dir.display()));
        let input = json!({"command":cmd, "cwd":"/work"});
        let act = Act::new("Bash", &input, "/work");
        let fp = act.fingerprint(false);
        let heads = act.git_heads(vec![app.dir.clone()], &[]);
        let x = Item { fp: fp.clone(), input: input.clone(), ..app.bash(1, &cmd, "설치") };
        s.set(&ok_key(id), json!({(fp):{"x":x,"until":now()+600.0,"heads":heads}}));
        let take = || defer::take(&s, &job, "Bash", &input, "/work");
        assert_eq!(take(), expected);
        assert!(!take());
        assert_eq!(defer::install_sent(&s, &job, "Bash", &input, "/work"), expected);
    }
}
