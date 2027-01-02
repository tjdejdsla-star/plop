//! 설치 요청은 실제 기기에 보내지 않고 허락을 쓰는 단계까지 확인한다.
use super::{json, Verdict, Work};

fn settle(b: &Work) -> Vec<crate::store::Row> {
    let s = b.plop.store();
    s.update_job(b.job, json!({"status":"done"}));
    crate::lastask::settle(&b.plop.app, b.job);
    s.q("SELECT * FROM asks WHERE status='pending' AND job_id=?", [b.job])
}

fn approve(b: &Work) {
    let pending = settle(b);
    assert_eq!(pending.len(), 1);
    let a = &pending[0];
    assert_eq!(a.json("more")["last"].as_array().unwrap().len(), 1);
    crate::lastask::answer_card(&b.plop.app, a, &json!({"allow":true,"seen":true,"skip":[]})).unwrap();
}

const LEVELS: [&str; 4] = ["basic", "manual", "auto", "super"];
const PHONE: &str = "cd /Users/me/app && xcrun devicectl device install app --device phone Sample.app";
const SAME: [&str; 8] = [
    "cd /Users/me/app && xcrun devicectl device install app --device phone Sample.app 2>&1 | tail -20",
    "cd  /Users/me/app   && xcrun  devicectl device install app  --device phone  'Sample.app'",
    "cd /Users/me/app && /usr/bin/xcrun devicectl device install app --device phone /Users/me/app/Sample.app",
    "cd /Users/me && xcrun devicectl device install app --device phone ./app/Sample.app | tail -n 5",
    "/usr/bin/xcrun devicectl device install app --device phone /Users/me/app/Sample.app",
    "cd /Users/me/app && xcrun devicectl device install app Sample.app --device phone | /usr/bin/head -n3",
    "cd /Users/me/app && xcrun devicectl device install app --device=phone Sample.app --quiet",
    "cd /Users/me/app && xcrun devicectl device install app --device phone Sample.app >/dev/null 2>&1",
];

#[test]
fn the_same_install_with_other_spelling_neither_runs_nor_asks_again() {
    crate::temp::data("same-install");
    let b = Work::new();
    assert!(matches!(b.run(PHONE, "super"), Verdict::Deny(_)));
    approve(&b);
    assert_eq!(b.run(PHONE, "basic"), Verdict::Allow);
    let mut repeated = vec![];
    for cmd in SAME {
        for level in ["basic", "auto", "super"] {
            if !matches!(b.run(cmd, level), Verdict::Deny(_)) {
                repeated.push((cmd, level));
            }
        }
    }
    assert!(repeated.is_empty(), "{repeated:?}");
    b.no_cards();
    assert!(settle(&b).is_empty());
}

#[test]
fn different_bundles_devices_or_extra_operations_still_ask() {
    crate::temp::data("separate-installed");
    let b = Work::new();
    assert!(matches!(b.run(PHONE, "super"), Verdict::Deny(_)));
    approve(&b);
    assert_eq!(b.run(PHONE, "basic"), Verdict::Allow);
    for cmd in [
        PHONE.replace("Sample.app", "Other.app"),
        PHONE.replace("/me/app", "/me/other"),
        PHONE.replace("phone", "tablet"),
        format!("{PHONE} && open /Applications/Sample.app"),
        format!("{PHONE} && echo changed"),
        format!("{PHONE} | tail -20 otherfile"),
        format!("{PHONE} > output"),
        format!("{PHONE} | tail -20 && echo changed"),
    ] {
        let verdict = b.run(&cmd, "basic");
        assert!(matches!(verdict, Verdict::Ask(_)), "{cmd} {verdict:?}");
    }
    assert!(matches!(Work::new().run(PHONE, "basic"), Verdict::Ask(_)));
}

#[test]
fn additional_installers_keep_their_paths_and_device() {
    crate::temp::data("other-installers");
    for (cmd, same, other) in [
        ("bash /tools/newapp.sh install . | tail -5", "/bin/bash /tools/newapp.sh install /Users/me/app", "bash /tools/newapp.sh install /Users/me/other"),
        ("cfgutil -e 123 install-app Sample.ipa", "cfgutil -e 123 install-app /Users/me/app/Sample.ipa | tail", "cfgutil -e 124 install-app Sample.ipa"),
        ("ios-deploy --id 123 --bundle Sample.app", "ios-deploy -b ./Sample.app -i 123", "ios-deploy -b Sample.app -i 124"),
    ] {
        for level in LEVELS {
            let b = Work::new();
            let run = |step: &str, mode| b.run(&format!("cd /Users/me/app && {step}"), mode);
            assert!(matches!(run(cmd, "super"), Verdict::Deny(_)), "{cmd}");
            approve(&b);
            assert_eq!(run(cmd, level), Verdict::Allow, "{cmd} {level}");
            assert!(matches!(run(same, level), Verdict::Deny(_)), "{same} {level}");
            b.no_cards();
            assert!(settle(&b).is_empty(), "{cmd} {level}");
            assert!(matches!(run(other, "basic"), Verdict::Ask(_)), "{other}");
        }
    }
}

#[test]
fn one_install_in_different_words_is_only_one_pending_or_reported_action() {
    crate::temp::data("report-install");
    let b = Work::new();
    let report = |cmd: &str| {
        let text = format!("올리기: 아이폰에 앱 설치 | 실행 확인\n올리기 명령: {cmd}");
        let j = b.plop.store().job(b.job).unwrap();
        let fin = crate::store::Finish { text: Some(text), ..Default::default() };
        (crate::ship::PIECE.finished)(&b.plop.app, &j, &fin);
    };
    assert!(matches!(b.run(PHONE, "super"), Verdict::Deny(_)));
    assert!(matches!(b.run(SAME[0], "super"), Verdict::Deny(_)));
    report(SAME[2]);
    approve(&b);
    assert!(matches!(b.run(SAME[2], "basic"), Verdict::Deny(why) if why.contains("표기") && why.contains("그대로")));
    assert_eq!(b.run(PHONE, "basic"), Verdict::Allow);
    report(SAME[1]);
    assert!(settle(&b).is_empty());
    report(SAME[0]);
    assert!(settle(&b).is_empty());
    report(SAME[4]);
    report(&format!("{}\n올리기 명령: {}", SAME[0], SAME[1]));
    b.no_cards();
    assert!(settle(&b).is_empty());
}

#[test]
fn an_unused_install_grant_ends_with_its_turn_and_can_be_requested_again() {
    crate::temp::data("unused-install");
    let b = Work::new();
    assert!(matches!(b.run(PHONE, "super"), Verdict::Deny(_)));
    approve(&b);
    assert!(settle(&b).is_empty());
    assert!(matches!(b.run(PHONE, "super"), Verdict::Deny(_)));
    approve(&b);
    assert_eq!(b.run(PHONE, "basic"), Verdict::Allow);
    assert!(settle(&b).is_empty());
    assert!(matches!(b.run(PHONE, "super"), Verdict::Deny(_)));
    assert!(settle(&b).is_empty());
}

#[test]
fn quoted_mac_install_runs_once_without_a_second_card() {
    let work = crate::result::files::tests::room();
    let mut failed = vec![];
    for (target, source, script) in [
        ("'/Users/me/app'", "/Users/me/copy", "./맥앱-설치.command"),
        ("/Users/me/app", r#""/Users/me/copy""#, "./맥앱-설치.command"),
        ("/Users/me/app", "/Users/me/copy", r#""./맥앱-설치.command""#),
        ("'/Users/me/My App'", r#""/Users/me/My Copy""#, "'./설치 도구/맥앱-설치.command'"),
    ] {
        let b = Work::new();
        let cmd = format!("cd {target} && git pull --ff-only {source} main && PLOP_OWNER=1 bash {script} --now < /dev/null");
        let input = json!({"cwd":work.join("job"),"command":cmd,"description":"설치"});
        let run = || b.request("Bash", &input, "super");
        let job = b.plop.store().job(b.job).unwrap();
        let report = |line: &str| crate::lastask::ship(&b.plop.app, &job, &format!("올리기 명령: {line}"), "Mac 앱 설치", "열리는지 확인");
        report(&cmd);
        approve(&b);
        let first = run();
        let second = run();
        report(&cmd);
        let cards = settle(&b).len();
        if first != Verdict::Allow || !matches!(second, Verdict::Deny(_)) || cards != 0 {
            failed.push((cmd, first, second, cards));
        }
    }
    assert!(failed.is_empty(), "{failed:?}");
}

#[test]
fn approved_install_allows_background_execution_once() {
    crate::temp::data("background-install");
    for cmd in ["cd /Users/me/app && git pull --ff-only /Users/me/copy main && ./맥앱-설치.command", PHONE] {
        let b = Work::new();
        assert!(matches!(b.run(cmd, "super"), Verdict::Deny(_)));
        approve(&b);
        let input = json!({"command":cmd,"description":"설치 확인","timeout":90000,"run_in_background":true});
        assert_eq!(b.request("Bash", &input, "super"), Verdict::Allow);
        assert!(matches!(b.run(cmd, "super"), Verdict::Deny(_)));
        assert!(settle(&b).is_empty());
    }
}

#[test]
fn approved_install_explains_a_mismatch_and_keeps_the_unused_grant() {
    crate::temp::data("retry-install");
    for cmd in [
        "cd /Users/me/app && git pull --ff-only /Users/me/copy main && ./맥앱-설치.command",
        "cd /Users/me/app && ditto Sample.app /Applications/Sample.app",
        PHONE,
        "cd /Users/me/app && xcrun devicectl device install app --device phone Sample.app && echo done",
    ] {
        let b = Work::new();
        assert!(matches!(b.run(cmd, "super"), Verdict::Deny(_)));
        approve(&b);
        for mode in ["basic", "super"] {
            let changed = json!({"command":cmd,"dangerouslyDisableSandbox":true});
            let Verdict::Deny(why) = b.request("Bash", &changed, mode) else { panic!("{cmd} {mode}") };
            assert!(why.contains("격리") && why.contains("그대로") && !why.contains("앞선 실행"), "{why}");
        }
        b.no_cards();
        assert_eq!(b.run(cmd, "super"), Verdict::Allow);
        assert!(matches!(b.run(cmd, "super"), Verdict::Deny(why) if why.contains("앞선 실행")));
        assert!(settle(&b).is_empty());
    }
}

#[test]
fn direct_mac_install_and_report_share_one_exact_approval() {
    let work = crate::result::files::tests::room();
    let b = Work::new();
    let cmd = r#"cd '/Users/me/My App' && git pull --ff-only "/Users/me/My Copy" main && bash './설치 도구/맥앱-설치.command'"#;
    let same = r#"cd /Users/me/My\ App && git pull --ff-only '/Users/me/My Copy' main && bash "./설치 도구/맥앱-설치.command""#;
    let run = |line: &str, level| b.request("Bash", &json!({"cwd":work.join("job"),"command":line}), level);
    let report = || {
        let s = b.plop.store();
        let text = format!("올리기: Mac 앱 설치 | 열리는지 확인\n올리기 명령: {same}");
        s.update_job(b.job, json!({"status":"done","result_text":text}));
        (crate::ship::PIECE.finished)(&b.plop.app, &s.job(b.job).unwrap(), &Default::default());
    };
    assert!(matches!(run(cmd, "super"), Verdict::Deny(_)));
    report();
    approve(&b);
    assert!(matches!(run(same, "super"), Verdict::Deny(why) if why.contains("표기") && why.contains("그대로")));
    assert_eq!(run(cmd, "super"), Verdict::Allow);
    for level in ["basic", "auto", "super"] {
        for line in [cmd, same] {
            assert!(matches!(run(line, level), Verdict::Deny(_)), "{line} {level}");
        }
    }
    report();
    assert!(settle(&b).is_empty());
    b.no_cards();
}

#[test]
fn a_local_mac_update_uses_one_card_for_the_report_and_the_run() {
    let work = crate::result::files::tests::room();
    for script in ["bash ./맥앱-설치.command", "./맥앱-설치.command", "'./설치 도구/맥앱-설치.command'"] {
        let cmd = format!("cd /Users/me/app && git pull --ff-only /Users/me/copy main && PLOP_OWNER=1 {script} --now < /dev/null");
        let text = format!("올리기: Mac 앱 설치 | 열리는지 확인\n올리기 명령: {cmd}");
        let input = json!({"cwd":work.join("job"),"command":cmd,"description":"설치"});
        for level in LEVELS {
            let b = Work::new();
            let s = b.plop.store();
            let report = || {
                s.update_job(b.job, json!({"status":"done","result_text":text}));
                (crate::ship::PIECE.finished)(&b.plop.app, &s.job(b.job).unwrap(), &Default::default());
            };
            report();
            approve(&b);
            let run = |mode| b.request("Bash", &input, mode);
            assert!(matches!(run("read"), Verdict::Deny(_)));
            assert_eq!(run(level), Verdict::Allow, "{script} {level}");
            assert!(matches!(run(level), Verdict::Deny(_)), "{script} {level}");
            b.no_cards();
            for turn in 1..=3 {
                report();
                assert!(settle(&b).is_empty(), "{script} {level} 보고 {turn}");
            }
            assert!(matches!(run(level), Verdict::Deny(_)), "{script} {level}");
            assert!(settle(&b).is_empty());
            b.no_cards();
        }
    }
}

#[test]
fn mac_install_uses_the_final_approval_once_even_for_system_paths() {
    let work = crate::result::files::tests::room();
    let cwd = work.to_string_lossy().into_owned();
    let mut repeated = vec![];
    for put in ["ditto", "cp -R", "mv", "rsync -a", "install"] {
        let b = Work::new();
        let s = b.plop.store();
        let thread = crate::threads::place(s, b.job, &json!({}));
        let cmd = format!("cd /Users/me/app && {put} Sample.app /Applications/Sample.app");
        let text = format!("올리기: Mac 에 앱 설치 | 실행 확인\n올리기 명령: {cmd}");
        s.update_job(b.job, json!({"status":"done","result_text":text}));
        (crate::ship::PIECE.finished)(&b.plop.app, &s.job(b.job).unwrap(), &Default::default());
        crate::lastask::settle(&b.plop.app, b.job);
        let need = || b.plop.call("GET", &format!("/threads/{thread}?steps=3&cards=3"), json!(null)).unwrap()["need"].clone();
        let pending = s.q("SELECT * FROM asks WHERE status='pending' AND job_id=?", [b.job]);
        assert_eq!(pending.len(), 1, "{put}");
        let a = &pending[0];
        assert_eq!(need()["ref"], format!("ask:{}", a.i("id")));
        crate::lastask::answer_card(&b.plop.app, a, &json!({"allow":true,"seen":true,"skip":[]})).unwrap();
        // 보고서에 적은 설치와 같은 작업 폴더에서 권한 판정까지만 한다.
        let check = |command: &str, level: &str| {
            #[cfg(target_os = "macos")]
            let g = super::super::mac::mac();
            #[cfg(not(target_os = "macos"))]
            let g = super::super::unix();
            let call = super::Call { job: Some(b.job), tool: "Bash", input: &json!({"command":command}), id: "" };
            super::decide_on(&b.plop.app, &call, Some(&cwd), json!({"perm_level":level}).into(), g)
        };
        assert!(matches!(check(&cmd, "read").verdict, Verdict::Deny(_)), "{put}");
        let first = check(&cmd, "basic");
        if first.verdict != Verdict::Allow {
            repeated.push((put, s.ask(first.id).unwrap().s("cat").to_owned(), first.verdict));
            continue;
        }
        assert_eq!(s.ask(first.id).unwrap().s("note"), "마지막 확인에서 이번만 허락", "{put}");
        for level in ["basic", "auto", "super"] {
            assert!(matches!(check(&cmd, level).verdict, Verdict::Deny(_)), "{put} {level}");
            let other_text = format!("cd /Users/me && {put} /Users/me/app/Sample.app /Applications/Sample.app | tail -10");
            assert!(matches!(check(&other_text, level).verdict, Verdict::Deny(_)), "{put} {level}");
        }
        b.no_cards();
        assert_ne!(need()["kind"], "ask");
        assert!(matches!(check(&cmd.replace("/Applications/Sample", "/Applications/Other"), "basic").verdict, Verdict::Ask(_)));
    }
    assert!(repeated.is_empty(), "{repeated:?}");
}

#[test]
fn one_install_approval_does_not_reopen_or_run_twice() {
    crate::temp::data("install");
    let b = Work::new();
    let s = b.plop.store();
    let thread = crate::threads::place(s, b.job, &json!({}));
    let need = || b.plop.call("GET", &format!("/threads/{thread}?steps=3&cards=3"), json!(null)).unwrap()["need"].clone();
    let cmd = "cd /Users/me/app && xcrun devicectl device install app --device phone Sample.app";
    for _ in 0..2 {
        assert!(matches!(b.run(cmd, "super"), Verdict::Deny(_)));
    }
    let report = crate::store::Finish { text: Some("올리기: 아이폰에 앱 설치 | 기기에서 확인".into()), ..Default::default() };
    let repeat = || (crate::ship::PIECE.finished)(&b.plop.app, &s.job(b.job).unwrap(), &report);
    repeat();
    let finish = || {
        s.update_job(b.job, json!({"status":"done"}));
        crate::lastask::settle(&b.plop.app, b.job);
        s.q("SELECT * FROM asks WHERE status='pending' AND job_id=?", [b.job])
    };
    let pending = finish();
    assert_eq!(pending.len(), 1);
    let a = &pending[0];
    assert_eq!(a.json("more")["last"].as_array().unwrap().len(), 1);
    assert_eq!(a.s("title"), "아이폰에 앱을 설치할까요?");
    assert_eq!(need()["ref"], format!("ask:{}", a.i("id")));
    crate::lastask::answer_card(&b.plop.app, a, &json!({"allow":true,"seen":true,"skip":[]})).unwrap();
    assert_eq!(b.run(cmd, "basic"), Verdict::Allow);
    for level in ["super", "basic"] {
        assert!(matches!(b.run(cmd, level), Verdict::Deny(_)));
    }
    for _ in 0..3 {
        repeat();
        assert!(finish().is_empty());
    }
    assert_ne!(need()["kind"], "ask");
    assert!(matches!(b.run(&cmd.replace("phone", "other"), "super"), Verdict::Deny(_)));
    assert_eq!(finish().len(), 1);
}

#[test]
fn chained_install_uses_only_the_exact_grant_and_never_asks_twice() {
    crate::temp::data("chained-install");
    for step in [
        "xcrun devicectl device install app --device phone Sample.app 2>&1 | tail -20",
        "ditto Sample.app /Applications/Sample.app && open /Applications/Sample.app",
        "bash /tools/newapp.sh install . | tail -5",
    ] {
        let b = Work::new();
        let s = b.plop.store();
        let cmd = format!("cd /Users/me/app && {step}");
        let finish = || {
            s.update_job(b.job, json!({"status":"done"}));
            crate::lastask::settle(&b.plop.app, b.job);
            s.q("SELECT * FROM asks WHERE status='pending' AND job_id=?", [b.job])
        };
        for _ in 0..2 {
            assert!(matches!(b.run(&cmd, "super"), Verdict::Deny(_)), "{step}");
        }
        let pending = finish();
        assert_eq!(pending.len(), 1, "{step}");
        let a = &pending[0];
        assert_eq!(a.json("more")["last"].as_array().unwrap().len(), 1);
        crate::lastask::answer_card(&b.plop.app, a, &json!({"allow":true,"seen":true,"skip":[]})).unwrap();
        assert_eq!(b.run(&cmd, "super"), Verdict::Allow, "{step}");
        for level in ["super", "basic", "auto"] {
            assert!(matches!(b.run(&cmd, level), Verdict::Deny(_)), "{step} {level}");
        }
        b.no_cards();
        assert!(finish().is_empty(), "{step}");
        assert!(matches!(b.run(&cmd, "super"), Verdict::Deny(_)), "{step}");
        assert!(finish().is_empty(), "{step}");
        assert_ne!(b.run(&format!("{cmd} && echo changed"), "basic"), Verdict::Allow);
    }
}

#[test]
fn one_install_approval_starts_with_the_exact_report_command() {
    let work = crate::result::files::tests::room();
    let b = Work::new();
    let s = b.plop.store();
    let image = work.join("작업실/drafts/확인.png");
    image::RgbImage::new(120, 250).save(&image).unwrap();
    let cmd = "cd /Users/me/app && xcrun devicectl device install app --device phone Sample.app";
    let text = format!("요약: 화면을 고쳤어요.\n올리기: 아이폰에 설치 | 실행 확인\n올리기 명령: {cmd}");
    assert!(crate::lastask::install_command(&text));
    assert!(!crate::lastask::install_command(&format!("{text} && echo extra")));
    assert!(!crate::lastask::install_command(&format!("{text}\n올리기 명령: {cmd}")));
    assert!(crate::lastask::install_command("올리기 명령: cd /Users/me/app && ditto Sample.app /Applications/Sample.app"));
    assert!(crate::lastask::install_command("올리기 명령: cd /Users/me/app && bash /tools/newapp.sh install ."));
    assert!(!crate::lastask::install_command("올리기 명령: cd /Users/me/app && bash /tools/newapp.sh testflight ."));
    assert!(!crate::lastask::install_command("올리기 명령: cd /Users/me/app && echo /tools/newapp.sh install ."));
    s.update_job(b.job, json!({"status":"done","result_text":text,"report":{"show_files":[{"path":image}]}}));
    let job = s.job(b.job).unwrap();
    for _ in 0..2 {
        (crate::ship::PIECE.finished)(&b.plop.app, &job, &Default::default());
    }
    crate::lastask::settle(&b.plop.app, b.job);
    let pending = s.q("SELECT * FROM asks WHERE status='pending' AND job_id=?", [b.job]);
    assert_eq!(pending.len(), 1);
    let a = &pending[0];
    let need = crate::turn::card::of(s, a);
    assert_eq!(need["show"][0]["kind"], "image");
    assert_eq!(need["items"].as_array().unwrap().len(), 1);
    crate::lastask::answer_card(&b.plop.app, a, &json!({"allow":true,"seen":true,"skip":[]})).unwrap();
    let cwd = work.to_string_lossy().into_owned();
    let take = |cmd: &str| crate::lastask::take(s, &job, if cfg!(windows) { "PowerShell" } else { "Bash" }, &json!({"command":cmd}), &cwd);
    assert!(!take(&cmd.replace("phone", "other")));
    assert!(take(cmd));
    assert!(!take(cmd));
}
