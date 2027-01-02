//! 각자 자리(git)에서 하는 완주: 판마다 되돌리고, 끝나면 한 번에 합친다.
use super::super::super::site_tests::{job_in, Home};
use super::super::snap;
use super::*;
use crate::app::A;
use std::path::Path;

const APP: &str = "처음\n줄\n줄\n줄\n줄\n줄\n줄\n줄\n줄\n";

/// 파일의 첫 줄.
fn first(dir: &Path) -> String {
    std::fs::read_to_string(dir.join("app.txt")).unwrap_or_default().lines().next().unwrap_or("").into()
}

/// 첫 줄을 바꾼다.
fn put(t: &mut Turn<'_>, line: &str) {
    let at = t.said.cwd.join("app.txt");
    std::fs::write(&at, APP.replacen("처음", line, 1)).unwrap();
    t.uses("Edit", json!({"file_path": at}));
}

fn job(s: &Stage, home: &Home, checks: &[&str]) -> i64 {
    let id = job_in(&s.d, "앱 고치기", &home.0);
    s.d.app.store.update_job(id, json!({"effort": "finish"}));
    trial::plan(&s.d.app.store, id, &json!({"checks": checks}));
    id
}

#[test]
fn each_version_is_kept_and_only_the_last_is_put_in() {
    let seen: Arc<Mutex<Vec<(String, bool)>>> = Arc::default();
    let place: Arc<Mutex<PathBuf>> = Arc::default();
    let (note, at, at2) = (seen.clone(), place.clone(), place.clone());
    let make = move |t: &mut Turn<'_>| {
        if t.said.closing() {
            return done(&format!("다 됐어요.{END}"));
        }
        *at.lock() = t.said.cwd.clone();
        let line = format!("{}판", t.said.n);
        put(t, &line);
        if t.said.n == 2 {
            std::fs::write(t.said.cwd.join("새것.txt"), "고치다 만든 것").unwrap();
        }
        done(&format!("{line}이에요."))
    };
    let look = move |t: &mut Turn<'_>| {
        let dir = at2.lock().clone();
        assert!(t.said.prompt.contains(&dir.display().to_string()), "{}", t.said.prompt);
        note.lock().push((first(&dir), dir.join("새것.txt").exists()));
        match first(&dir).as_str() {
            "1판" => t.judge(Eye { bad: &[(3, "안 돼요")], ..Eye::default() }),
            "2판" => t.judge(Eye { bad: &[(2, "안 돼요"), (3, "안 돼요")], ..Eye::default() }),
            _ => t.judge(Eye::default()),
        }
    };
    let s = Stage::new(Cast { make: Box::new(make), look: Box::new(look), ..Cast::default() });
    let home = Home::new(&[("app.txt", APP)]);
    let id = job(&s, &home, &["담은 물건이 보인다", "다시 열어도 남아 있다"]);
    s.d.start();
    let j = s.end(id);
    assert_eq!((j.s("status"), first(&home.0).as_str()), ("done", "3판"), "{}", j.s("result_text"));
    let seen = seen.lock();
    assert!(
        seen.contains(&("2판".into(), true)) && seen.contains(&("3판".into(), false)) && !home.0.join("새것.txt").exists(),
        "나빠진 판에서 만든 파일은 남지 않는다: {seen:?}"
    );
    assert_eq!(
        home.git(&["log", "--format=%h"]).lines().count(),
        3,
        "이 일의 커밋 하나와 합친 것 하나만 남는다: {}",
        home.git(&["log", "--format=%s", "--graph"])
    );
}

#[test]
fn what_clashes_when_put_in_is_untangled_and_looked_at_again() {
    let home: Arc<Mutex<Option<Home>>> = Arc::default();
    let theirs = home.clone();
    let make = move |t: &mut Turn<'_>| {
        if t.said.closing() {
            if t.said.n == 2 {
                let home = theirs.lock();
                let home = home.as_ref().unwrap();
                home.write("app.txt", &APP.replacen("처음", "다른 일이 바꿈", 1));
                home.git(&["commit", "-qam", "다른 일"]);
            }
            return done(&format!("다 됐어요.{END}"));
        }
        if t.said.n == 1 {
            put(t, "합계도 보임");
            return done("만들었어요.");
        }
        let (site, at) = (Home(t.said.cwd.clone()), t.said.cwd.join("app.txt"));
        site.git(&["merge", "-q", "-X", "ours", "main"]);
        site.write("app.txt", &(site.read("app.txt") + "둘 다 살림\n"));
        site.git(&["commit", "-qam", "풀었어요"]);
        t.uses("Edit", json!({"file_path": at}));
        done("겹친 곳을 풀었어요.")
    };
    let s = Stage::new(Cast { make: Box::new(make), ..Cast::default() });
    *home.lock() = Some(Home::new(&[("app.txt", APP)]));
    let id = job(&s, home.lock().as_ref().unwrap(), &["담은 물건이 보인다"]);
    s.d.start();
    let j = s.end(id);
    let text = home.lock().as_ref().unwrap().read("app.txt");
    let did = s.did(id);
    assert!(j.s("status") == "done" && text.contains("합계도 보임") && text.contains("둘 다 살림"), "{did:?} {text} {}", j.s("result_text"));
    assert_eq!(did[did.len() - 3..], ["merge", "look", "finish"]);
}

/// 그사이 다른 일이 원본에서 한 줄을 바꾸고 파일을 하나 만들었다.
fn others(home: &Home) {
    home.write("list.txt", "다른 일이 바꾼 줄\n");
    home.write("new.txt", "다른 일이 만든 것\n");
    home.git(&["add", "-A"]);
    home.git(&["commit", "-qm", "다른 일"]);
}

/// 2판을 만들며 원본을 받았는데 나빠져 1판으로 되돌리고, 3판에서 끝난다. take 는 원본을 받는 모양.
fn taken_then_put_back(take: fn(&Home)) -> (Stage, Home, Row) {
    let home: Arc<Mutex<Option<Home>>> = Arc::default();
    let place: Arc<Mutex<PathBuf>> = Arc::default();
    let (theirs, at, at2) = (home.clone(), place.clone(), place);
    let make = move |t: &mut Turn<'_>| {
        if t.said.closing() {
            return done(&format!("다 됐어요.{END}"));
        }
        *at.lock() = t.said.cwd.clone();
        let (site, line) = (Home(t.said.cwd.clone()), format!("{}판", t.said.n));
        if t.said.n == 3 {
            assert!(first(&site.0) == "1판" && site.read("list.txt") == "옛 줄\n", "1판 때의 모습에서 이어 고친다");
        }
        put(t, &line);
        if t.said.n == 2 {
            others(theirs.lock().as_ref().unwrap());
            take(&site);
        }
        done(&format!("{line}이에요."))
    };
    let look = move |t: &mut Turn<'_>| match first(&at2.lock()).as_str() {
        "1판" => t.judge(Eye { bad: &[(3, "안 돼요")], ..Eye::default() }),
        "2판" => t.judge(Eye { bad: &[(2, "안 돼요"), (3, "안 돼요")], ..Eye::default() }),
        _ => t.judge(Eye::default()),
    };
    let s = Stage::new(Cast { make: Box::new(make), look: Box::new(look), ..Cast::default() });
    *home.lock() = Some(Home::new(&[("app.txt", APP), ("list.txt", "옛 줄\n")]));
    let id = job(&s, home.lock().as_ref().unwrap(), &["담은 물건이 보인다", "다시 열어도 남아 있다"]);
    s.d.start();
    let j = s.end(id);
    let home = home.lock().take().unwrap();
    (s, home, j)
}

/// 이 일의 마지막 판과 다른 일이 한 것이 원본에 모두 있고, 되살리라고 따로 시킨 적이 없다.
fn all_in((s, home, j): (Stage, Home, Row)) {
    let did = s.did(j.i("id"));
    assert_eq!((j.s("status"), first(&home.0).as_str(), home.read("list.txt").as_str()), ("done", "3판", "다른 일이 바꾼 줄\n"), "{did:?} {}", j.v("notes"));
    assert!(home.0.join("new.txt").exists() && !did.contains(&"merge".to_string()), "{did:?} {}", j.v("notes"));
}

#[test]
fn going_back_to_a_version_from_before_the_newest_keeps_what_others_did() {
    all_in(taken_then_put_back(|site| {
        site.git(&["commit", "-qam", "2판"]);
        site.git(&["merge", "-q", "main"]);
    }));
}

#[test]
fn a_join_left_half_done_is_dropped_when_going_back() {
    all_in(taken_then_put_back(|site| {
        site.git(&["commit", "-qam", "2판"]);
        site.git(&["merge", "-q", "--no-commit", "--no-ff", "main"]);
    }));
}

#[test]
fn a_branch_left_behind_when_going_back_is_taken_up_again() {
    all_in(taken_then_put_back(|site| {
        site.git(&["commit", "-qam", "2판"]);
        site.git(&["checkout", "-q", "--detach"]);
        site.git(&["merge", "-q", "main"]);
    }));
}

#[test]
fn taking_the_newest_while_writing_the_last_answer_does_not_undo_it() {
    let home: Arc<Mutex<Option<Home>>> = Arc::default();
    let theirs = home.clone();
    let make = move |t: &mut Turn<'_>| {
        if !t.said.closing() {
            put(t, "1판");
            return done("만들었어요.");
        }
        others(theirs.lock().as_ref().unwrap());
        let site = Home(t.said.cwd.clone());
        site.git(&["commit", "-qam", "1판"]);
        site.git(&["merge", "-q", "main"]);
        done(&format!("다 됐어요.{END}"))
    };
    let s = Stage::new(Cast { make: Box::new(make), ..Cast::default() });
    *home.lock() = Some(Home::new(&[("app.txt", APP), ("list.txt", "옛 줄\n")]));
    let id = job(&s, home.lock().as_ref().unwrap(), &["담은 물건이 보인다"]);
    s.d.start();
    let (j, home) = (s.end(id), home.lock().take().unwrap());
    assert_eq!((j.s("status"), first(&home.0).as_str(), home.read("list.txt").as_str()), ("done", "1판", "다른 일이 바꾼 줄\n"), "{}", j.v("notes"));
    assert!(home.0.join("new.txt").exists() && !s.did(id).contains(&"merge".to_string()), "{:?}", s.did(id));
}

#[test]
fn a_version_kept_before_its_commit_was_noted_goes_back_onto_the_first_one() {
    let (app, home): (Arc<Mutex<Option<A>>>, Arc<Mutex<Option<Home>>>) = Default::default();
    let (of, theirs) = (app.clone(), home.clone());
    let make = move |t: &mut Turn<'_>| {
        if t.said.closing() {
            return done(&format!("다 됐어요.{END}"));
        }
        let (app, home) = (of.lock().clone().unwrap(), theirs.lock());
        let (site, home) = (Home(t.said.cwd.clone()), home.as_ref().unwrap());
        let id = app.store.n("SELECT MAX(id) FROM jobs", []);
        let start = site.git(&["rev-parse", "HEAD"]);
        put(t, "1판");
        let mut old = snap::take(&app, id, "");
        old.sites.values_mut().for_each(|p| p.at.clear());
        site.git(&["commit", "-qam", "1판"]);
        others(home);
        site.git(&["merge", "-q", "main"]);
        // 원본에 넣고 다시 연 자리면 어느 커밋 위의 모습인지 알 수 없어 그대로 둔다
        crate::site::amend(&app, id, &home.0, |s| s.rounds.push(Default::default()));
        assert_eq!(snap::put_back(&app, id, &old, &snap::take(&app, id, ""), None).len(), 1);
        assert_eq!(site.read("list.txt"), "다른 일이 바꾼 줄\n");
        crate::site::amend(&app, id, &home.0, |s| s.rounds.clear());
        assert!(snap::put_back(&app, id, &old, &snap::take(&app, id, ""), None).is_empty());
        assert_eq!((first(&site.0).as_str(), site.read("list.txt").as_str(), site.git(&["rev-parse", "HEAD"])), ("1판", "옛 줄\n", start));
        done("만들었어요.")
    };
    let s = Stage::new(Cast { make: Box::new(make), ..Cast::default() });
    *app.lock() = Some(s.d.app.clone());
    *home.lock() = Some(Home::new(&[("app.txt", APP), ("list.txt", "옛 줄\n")]));
    let id = job(&s, home.lock().as_ref().unwrap(), &["담은 물건이 보인다"]);
    s.d.start();
    let (j, home) = (s.end(id), home.lock().take().unwrap());
    assert_eq!((j.s("status"), first(&home.0).as_str(), home.read("list.txt").as_str()), ("done", "1판", "다른 일이 바꾼 줄\n"), "{}", j.v("notes"));
    app.lock().take();
}

#[test]
fn finish_holds_a_human_criterion_even_after_all_machine_checks_pass() {
    for level in ["basic", "auto", "super"] {
        for human in [false, true] {
            let make = |t: &mut Turn<'_>| {
                if t.said.closing() {
                    return done(&format!("다 됐어요.{END}"));
                }
                put(t, "완료");
                done("만들었어요.")
            };
            let look = move |t: &mut Turn<'_>| if human { t.judge(Eye { unsure: &[2], ..Eye::default() }) } else { t.judge(Eye::default()) };
            let s = Stage::with(json!({"perm_level":level}), Cast { make: Box::new(make), look: Box::new(look), ..Cast::default() });
            let home = Home::new(&[("app.txt", APP)]);
            let id = job(&s, &home, &["실제 폰의 촉감이 좋다"]);
            let head = home.git(&["rev-parse", "HEAD"]);
            s.d.start();
            let j = s.end(id);
            let merged = !human && level != "super";
            let d = &s.d.app.store.get(&format!("verify:{id}"))["decision"];
            assert_eq!(d["state"], if human { "human" } else { "pass" }, "{level} {human} {d}");
            assert_eq!(s.state(id), if human { "left" } else { "done" });
            assert_eq!(home.git(&["rev-parse", "HEAD"]) != head, merged, "{level} {human}: {}", j.s("summary"));
            assert_eq!(first(&home.0) == "완료", merged);
            if human {
                assert!(!j.s("summary").contains("검토 통과"));
                let call = s.card(id)["acts"][0]["call"]["body"].clone();
                let status = s.post(id, "finish", call);
                assert_eq!(status.0, 200, "{level} {:?}", status.1);
                assert_eq!(s.state(id), "done");
                crate::site::settle_held(&s.d.app);
                assert_eq!(home.git(&["rev-parse", "HEAD"]), head, "직접 확인은 원본에 반영하라는 뜻이 아니다");
                assert_eq!(s.d.app.store.get(&format!("verify:{id}"))["decision"]["state"], "pass");
                assert!(d["checks"].as_array().unwrap().iter().any(|c| c["state"] == "human" && c["what"] == "실제 폰의 촉감이 좋다"));
            }
        }
    }
}
