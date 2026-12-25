//! 각자 자리(git)에서 하는 완주: 판마다 되돌리고, 끝나면 한 번에 합친다.
use super::super::super::site_tests::{job_in, Home};
use super::*;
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
