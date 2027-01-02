//! 다른 일이 원본에서 바꾼 것이 옛 내용으로 돌아간 채 끝난 일: 합치기 앞에서 막고, 되살리게 하고, 그래도 남으면 사람에게 묻는다(site/stale).
use super::fake::done;
use super::site_tests::{edit, job_in, Home, README};
use super::tests::{open, Desk};
use crate::os::proc;
use crate::{site as place, threads};
use parking_lot::Mutex;
use serde_json::{json, Value};
use std::fs;
use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use std::time::Duration;

fn git(dir: &Path, args: &[&str]) {
    let o = proc::output(Command::new("git").arg("-C").arg(dir).args(args), None, Duration::from_secs(20)).unwrap();
    assert!(o.ok(), "git {args:?}: {}", o.err);
}

/// 그사이 다른 일이 원본에서 한 것: 한 줄을 바꾸고, 파일을 만들고, 파일을 지웠다.
fn others(home: &Path) {
    edit(home, "list.txt", "옛 줄", "다른 일이 바꾼 줄");
    fs::write(home.join("new.txt"), "다른 일이 만든 것\n").unwrap();
    fs::remove_file(home.join("gone.txt")).unwrap();
    git(home, &["add", "-A"]);
    git(home, &["commit", "-qm", "다른 일"]);
}

/// 원본을 받아 놓고 파일만 받기 앞의 것으로 되돌린다.
fn slip(dir: &Path) {
    git(dir, &["commit", "-qam", "고침"]);
    git(dir, &["merge", "-q", "main"]);
    git(dir, &["read-tree", "-u", "--reset", "HEAD^1"]);
}

/// 다른 일이 한 것을 되살린다.
fn revive(dir: &Path) {
    git(dir, &["checkout", "main", "--", "list.txt", "new.txt"]);
    fs::remove_file(dir.join("gone.txt")).unwrap();
}

/// 원본을 받고 그 위에서 더 고친다.
fn further(dir: &Path) {
    git(dir, &["commit", "-qam", "고침"]);
    git(dir, &["merge", "-q", "main"]);
    edit(dir, "list.txt", "다른 일이 바꾼 줄", "다른 일이 바꾼 줄에 덧붙인 줄");
    fs::write(dir.join("new.txt"), "다른 일이 만든 것을 고친 것\n").unwrap();
}

struct Shop {
    d: Desk,
    home: Home,
    id: i64,
    t: i64,
    /// AI 에게 간 말
    asked: Arc<Mutex<Vec<String>>>,
}

/// 차례마다 turns 를 하나씩 하는 일 하나를 끝까지. 더 시키면 아무것도 하지 않는다.
fn shop(cfg: Value, turns: &'static [fn(&Path)]) -> Shop {
    let d = open(cfg);
    let home = Home::new(&[("README.md", README), ("list.txt", "옛 줄\n그대로\n"), ("gone.txt", "지울 것\n")]);
    let (kept, asked) = (home.0.clone(), Arc::new(Mutex::new(vec![])));
    let heard = asked.clone();
    d.fakes.add("claude", move |req, _, _| {
        let n = heard.lock().len();
        heard.lock().push(req.prompt.clone());
        if n == 0 {
            edit(&req.cwd, "README.md", "첫 줄", "이 일이 고친 줄");
            others(&kept);
        }
        if let Some(act) = turns.get(n) {
            act(&req.cwd);
        }
        done("요약: 고쳤어요")
    });
    let id = job_in(&d, "첫 줄 고치기", &home.0);
    let t = threads::open(&d.app.store, None, "첫 줄 고치기");
    threads::attach(&d.app.store, "job", id, t);
    d.start();
    let s = Shop { d, home, id, t, asked };
    s.idle();
    s
}

impl Shop {
    fn idle(&self) {
        let calm =
            || crate::work::running(&self.d.app).is_empty() && self.d.app.store.job(self.id).is_some_and(|j| j.s("status") == "done" && !j.b("followup"));
        self.d.app.store.wait_for(20.0, || calm().then_some(())).unwrap_or_else(|| panic!("{}", self.d.notes(self.id)));
    }

    /// 다른 일이 한 것이 원본에 모두 살아 있나.
    fn whole(&self) -> bool {
        self.home.read("list.txt").contains("다른 일이 바꾼 줄") && self.home.0.join("new.txt").exists() && !self.home.0.join("gone.txt").exists()
    }

    fn mine(&self) -> bool {
        self.home.read("README.md").contains("이 일이 고친 줄")
    }

    fn need(&self) -> Value {
        self.d.ask("GET", &format!("/threads/{}", self.t), Value::Null).1["need"].clone()
    }

    fn labels(&self) -> Vec<String> {
        self.need()["acts"].as_array().into_iter().flatten().map(|a| a["label"].as_str().unwrap_or("").to_string()).collect()
    }

    fn cards(&self) -> i64 {
        self.d.app.store.n("SELECT COUNT(*) FROM asks WHERE job_id=? AND status='pending'", [self.id])
    }
}

#[test]
fn work_that_would_undo_others_is_sent_back_and_then_goes_in_whole() {
    let s = shop(json!({}), &[slip, revive]);
    let asked = s.asked.lock();
    assert!(asked.len() == 2 && s.whole() && s.mine() && s.cards() == 0, "{}", s.d.notes(s.id));
    assert!(asked[1].contains("파일 3개가") && asked[1].contains("(돌아간 파일: gone.txt, list.txt, new.txt)"), "{}", asked[1]);
}

#[test]
fn what_stays_undone_waits_for_a_person_who_can_still_put_it_in() {
    let s = shop(json!({}), &[slip]);
    assert!(s.asked.lock().len() == 2 && s.whole() && !s.mine(), "{}", s.d.notes(s.id));
    assert!(s.cards() == 1 && s.need()["detail"].as_str().unwrap().contains("예전 내용으로 돌아간 파일: gone.txt, list.txt, new.txt"), "{}", s.need());
    assert_eq!(s.labels(), ["마저 고치기", "버리기", "그래도 합치기"]);
    assert_eq!(s.need()["note"], "다른 작업이 바꾼 gone.txt 등 3개 파일이 예전 내용으로 돌아가 있어요.");
    place::settle_held(&s.d.app);
    assert!(s.whole() && !s.mine(), "저절로 들어가지 않는다");
    let (code, v) = s.d.ask("POST", &format!("/site/{}/merge", s.id), json!({}));
    assert_eq!((code, s.mine(), s.whole(), s.cards()), (200, true, false, 0), "보고도 넣으라고 했으면 넣는다: {v}");
}

#[test]
fn finishing_by_hand_brings_it_back_and_goes_in() {
    let s = shop(json!({}), &[slip, |_| {}, revive]);
    let call = s.need()["acts"][0]["call"].clone();
    assert_eq!(s.d.ask("POST", call["path"].as_str().unwrap(), call["body"].clone()).0, 200);
    s.d.app.store.wait_for(15.0, || s.mine().then_some(())).unwrap_or_else(|| panic!("{}", s.d.notes(s.id)));
    s.idle();
    assert!(s.asked.lock()[2].contains("바뀌기 앞의 옛 내용이다") && s.whole() && s.need() == Value::Null, "{}", s.need());
}

#[test]
fn taking_the_newest_and_changing_it_further_is_not_held_up() {
    let s = shop(json!({}), &[further]);
    assert_eq!((s.asked.lock().len(), s.mine(), s.cards()), (1, true, 0), "{}", s.d.notes(s.id));
    assert!(s.home.read("list.txt").contains("덧붙인 줄") && !s.home.0.join("gone.txt").exists());
}

#[test]
fn work_that_never_took_the_newest_goes_in_as_before() {
    let s = shop(json!({}), &[]);
    assert!(s.asked.lock().len() == 1 && s.mine() && s.whole(), "{}", s.d.notes(s.id));
}

#[test]
fn the_last_card_comes_only_after_it_is_brought_back() {
    let cfg = json!({"perm_level": "super", "work_dir": crate::temp::folder("shelf")});
    let s = shop(cfg, &[slip, revive]);
    let a = s.d.app.store.wait_for(10.0, || s.d.app.store.one("SELECT * FROM asks WHERE job_id=? AND status='pending'", [s.id]));
    let a = a.unwrap_or_else(|| panic!("{}", s.d.notes(s.id)));
    assert_eq!((a.s("kind"), s.asked.lock().len(), s.mine()), ("마지막 확인", 2, false));
    assert_eq!(s.d.ask("POST", &format!("/ask/{}", a.i("id")), json!({"allow": true, "seen": true, "skip": []})).0, 200);
    s.d.app.store.wait_for(15.0, || s.mine().then_some(())).unwrap_or_else(|| panic!("{}", s.d.notes(s.id)));
    assert!(s.whole());
}
