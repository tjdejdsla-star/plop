//! 각자 자리에서 도는 일을 가짜 AI 로 끝까지 돌려 본다: 자리 내기, 합치기, 되돌리기, 사용자가 고치던 것 지키기.
use super::fake::done;
use super::tests::{open, Desk};
use super::*;
use crate::conf;
use crate::os::proc;
use crate::store::NewJob;
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

pub(super) const README: &str = "# 내 앱\n\n첫 줄\n둘째 줄\n셋째 줄\n넷째 줄\n다섯째 줄\n\n끝\n";

/// 사용자의 저장소 하나.
pub(super) struct Home(pub PathBuf);

impl Home {
    /// 작업 폴더 밖에 커밋 하나가 든 저장소를 만든다.
    pub fn new(files: &[(&str, &str)]) -> Home {
        let at = crate::temp::folder("shop").join("app");
        fs::create_dir_all(&at).unwrap();
        // Mac 의 임시 폴더는 이어진 이름이고 Git 은 진짜 이름을 말한다. 윈도우에서는 진짜 이름의 앞에 글자가 더 붙어 그대로 둔다
        let home = Home(if cfg!(unix) { fs::canonicalize(&at).unwrap() } else { at });
        home.git(&["init", "-q", "-b", "main"]);
        home.git(&["config", "user.name", "kim"]);
        home.git(&["config", "user.email", "kim@example.com"]);
        home.git(&["config", "core.autocrlf", "false"]); // 윈도우용 Git 은 꺼내며 줄 끝을 바꾼다. 여기서는 글을 그대로 비교한다
        for (name, text) in files {
            home.write(name, text);
        }
        home.git(&["add", "-A"]);
        home.git(&["commit", "-q", "-m", "처음"]);
        home
    }

    pub fn git(&self, args: &[&str]) -> String {
        let o = proc::output(Command::new("git").arg("-C").arg(&self.0).args(args), None, Duration::from_secs(20)).unwrap();
        assert!(o.ok(), "git {args:?}: {}", o.err);
        o.out.trim_end().to_string()
    }

    pub fn write(&self, name: &str, text: &str) {
        let p = self.0.join(name);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, text).unwrap();
    }

    pub fn read(&self, name: &str) -> String {
        fs::read_to_string(self.0.join(name)).unwrap()
    }
}

/// 이 폴더에서 하는 일 하나.
pub(super) fn job_in(d: &Desk, title: &str, folder: &Path) -> i64 {
    let s = &d.app.store;
    // 일꾼이 켜져 있으면 넣자마자 시작한다. 폴더를 먼저 적고, 할 것까지 한 번에 넣는다
    let id = s.n("SELECT IFNULL(MAX(id),0)+1 FROM jobs", []);
    s.set(&format!("folder:job:{id}"), json!({"path": folder}));
    let plan = json!([{"t": "읽기", "s": "w"}, {"t": "쓰기", "s": "w"}]);
    let job =
        NewJob {
            raw: title.into(), title: title.into(), cat: "작업실".into(), status: "queued".into(), need: Some("code".into()), plan, ..Default::default()
        };
    assert_eq!(s.add_job(job), id);
    id
}

/// 파일의 글 한 군데를 바꾼다.
pub(super) fn edit(dir: &Path, name: &str, from: &str, to: &str) {
    let text = fs::read_to_string(dir.join(name)).unwrap();
    assert!(text.contains(from), "{name} 에 {from} 이 없다: {text}");
    fs::write(dir.join(name), text.replace(from, to)).unwrap();
}

pub(super) fn site(d: &Desk, id: i64) -> Value {
    d.ask("GET", &format!("/site/{id}"), Value::Null).1
}

fn card(d: &Desk, id: i64) -> Option<Row> {
    d.app.store.one("SELECT * FROM asks WHERE job_id=? AND kind='합치기' AND status='pending'", [id])
}

/// 카드의 답이 닿게 알림 자리만 잇는다. 조각을 모두 켜면 인터넷에 닿는 것도 있다.
fn listen(d: &Desk) {
    let app = Arc::downgrade(&d.app);
    let hear = move |kind: &str, title: &str, text: &str, extra: &Value| {
        if let Some(a) = app.upgrade() {
            (crate::site::PIECE.notify)(&a, kind, title, text, extra);
        }
    };
    d.app.store.notify_fns.write().push(Arc::new(hear));
}

#[test]
fn a_job_works_in_its_own_place_and_comes_back_when_undone() {
    let d = open(json!({}));
    let home = Home::new(&[("README.md", README)]);
    let kept = home.0.clone();
    d.fakes.add("claude", move |req, _, _| {
        assert!(req.cwd.starts_with(conf::work_dir()) && !req.cwd.starts_with(&kept), "{:?}", req.cwd);
        assert!(req.system.contains("[각자 자리]") && req.system.contains("plop-1"), "{}", req.system);
        edit(&req.cwd, "README.md", "끝\n", "한 줄 더\n끝\n");
        assert_eq!(fs::read_to_string(kept.join("README.md")).unwrap(), README);
        done("고쳤어요.\n요약: README 에 한 줄을 더했어요.\n파일: 없음")
    });
    let id = job_in(&d, "README 에 한 줄 더하기", &home.0);
    d.start();
    let j = d.until(id, "done");
    assert_eq!(j.s("summary"), "README 에 한 줄을 더했어요. · 원본에 합침(되돌리기 가능)");
    assert!(home.read("README.md").contains("한 줄 더\n끝"));
    assert_eq!(home.git(&["log", "-1", "--format=%s"]), format!("plop #{id} 합치기: README 에 한 줄 더하기"));
    assert_eq!(home.git(&["status", "--porcelain"]), "");
    let s = site(&d, id);
    assert_eq!((&s["can_undo"], &s["sites"][0]["state"], &s["sites"][0]["dir"]), (&json!(true), &json!("merged"), &Value::Null));
    let v = d.app.store.wait_for(5.0, || Some(d.ask("GET", &format!("/jobs/{id}/diff"), Value::Null).1).filter(|v| truthy(&v["files"]))).unwrap();
    assert_eq!((&v["files"][0]["path"], &v["files"][0]["add"], &v["files"][0]["del"]), (&json!("README.md"), &json!(1), &json!(0)), "{v}");
    assert!(st(&v["sites"][0]["patch"]).contains("+한 줄 더"));

    let (code, out) = d.ask("POST", &format!("/site/{id}/undo"), json!({}));
    assert_eq!((code, &out["ok"], &out["status"]["can_undo"]), (200, &json!(true), &json!(false)));
    assert_eq!(home.read("README.md"), README);
}

#[test]
fn going_back_in_a_thread_takes_out_what_its_jobs_put_in() {
    let d = open(json!({}));
    let home = Home::new(&[("README.md", README)]);
    d.fakes.add("claude", |req, _, _| {
        edit(&req.cwd, "README.md", "끝\n", "한 줄 더\n끝\n");
        done("고쳤어요.\n요약: 한 줄을 더했어요.\n파일: 없음")
    });
    let s = &d.app.store;
    let t = crate::threads::open(s, None, "README 고치기");
    let id = job_in(&d, "README 에 한 줄 더하기", &home.0);
    crate::threads::attach(s, "job", id, t);
    d.start();
    d.until(id, "done");
    assert!(home.read("README.md").contains("한 줄 더"));
    let (code, v) = d.ask("POST", &format!("/threads/{t}/rewind"), json!({"ask": id}));
    assert_eq!((code, &v["ok"], &v["undone"].as_array().map(Vec::len)), (200, &json!(true), &Some(1)), "{v}");
    assert!(st(&v["say"]).ends_with("원본에 합친 내용 1곳을 되돌렸어요."), "{v}");
    assert_eq!(home.read("README.md"), README);
}

#[test]
fn what_the_user_was_editing_is_never_lost() {
    let d = open(json!({}));
    let home = Home::new(&[("README.md", README)]);
    let mine = README.replace("첫 줄", "내가 고치던 줄");
    home.write("README.md", &mine);
    home.write("새 메모.txt", "아직 저장소에 없는 글");
    d.fakes.add("claude", |req, _, _| {
        assert!(req.system.contains("README.md"), "고치는 중인 파일을 알려 준다");
        edit(&req.cwd, "README.md", "끝\n", "한 줄 더\n끝\n");
        done("요약: 했어요")
    });
    let id = job_in(&d, "한 줄 더하기", &home.0);
    listen(&d);
    d.start();
    let j = d.until(id, "done");
    assert!(j.s("summary").ends_with("원본에 합치지 않고 보관함"), "{}", j.s("summary"));
    assert_eq!(home.read("README.md"), mine, "묻기 앞에는 손대지 않는다");
    let a = card(&d, id).expect("묻는 카드");
    assert!(a.s("why").contains("저장하지 않은"), "{}", a.s("why"));

    // 허용하면 고치던 것을 남겨 둔 채 그 위에 합친다
    assert_eq!(d.ask("POST", &format!("/ask/{}", a.i("id")), json!({"allow": true})).0, 200);
    d.app.store.wait_for(10.0, || (site(&d, id)["sites"][0]["state"] == "merged").then_some(())).expect("합쳐진다");
    assert_eq!(home.read("README.md"), mine.replace("끝\n", "한 줄 더\n끝\n"));
    assert_eq!(home.git(&["show", "HEAD:README.md"]), README.replace("끝\n", "한 줄 더\n끝\n").trim_end());
    assert_eq!(home.read("새 메모.txt"), "아직 저장소에 없는 글");
}

#[test]
fn the_same_line_edited_by_the_user_stays_theirs() {
    let d = open(json!({}));
    let home = Home::new(&[("README.md", README)]);
    let mine = README.replace("첫 줄", "내가 고치던 줄");
    home.write("README.md", &mine);
    d.fakes.add("claude", |req, _, _| {
        edit(&req.cwd, "README.md", "첫 줄", "AI 가 고친 줄");
        done("요약: 했어요")
    });
    let id = job_in(&d, "첫 줄 고치기", &home.0);
    d.start();
    d.until(id, "done");
    let (_, out) = d.ask("POST", &format!("/site/{id}/merge"), json!({}));
    assert_eq!((&out["ok"], &out["status"]["held"]), (&json!(false), &json!(true)));
    assert_eq!(home.read("README.md"), mine);
    assert_eq!(home.git(&["stash", "list"]), "", "사용자의 stash 목록을 어지르지 않는다");
    assert!(card(&d, id).is_some_and(|a| a.s("why").contains("같은 줄")));
    // 자리에는 AI 가 고친 것이 그대로 있고, 버려도 사용자의 것은 그대로다
    assert!(st(&d.ask("GET", &format!("/jobs/{id}/diff"), Value::Null).1["sites"][0]["patch"]).contains("+AI 가 고친 줄"));
    assert_eq!(d.ask("POST", &format!("/site/{id}/drop"), json!({})).1["ok"], true);
    assert_eq!(home.read("README.md"), mine);
    assert!(card(&d, id).is_none());
    // 셈을 남기지 않던 옛 plop 의 일도, 남은 가지에서 무엇을 고쳤는지 보인다
    let _ = fs::remove_file(conf::data().join(format!("changes/{id}.json")));
    assert!(st(&d.ask("GET", &format!("/jobs/{id}/diff"), Value::Null).1["sites"][0]["patch"]).contains("+AI 가 고친 줄"));
}

#[test]
fn two_jobs_on_one_folder_run_side_by_side() {
    let d = open(json!({"parallel": 2}));
    let home = Home::new(&[("README.md", README), ("a.txt", "a\n")]);
    let met = Arc::new(std::sync::Barrier::new(2));
    let one = met.clone();
    d.fakes.add("claude", move |req, _, _| {
        one.wait(); // 둘이 함께 돌지 않으면 여기서 멈춘다
        let (from, to) = if req.prompt.contains("[맡은 일] 첫 줄 고치기") { ("첫 줄", "1") } else { ("다섯째 줄", "5") };
        edit(&req.cwd, "README.md", from, to);
        done("요약: 했어요")
    });
    let ids = [job_in(&d, "첫 줄 고치기", &home.0), job_in(&d, "다섯째 줄 고치기", &home.0)];
    d.start();
    ids.iter().for_each(|id| {
        d.until(*id, "done");
    });
    assert_eq!(home.read("README.md"), README.replace("첫 줄", "1").replace("다섯째 줄", "5"));
}

#[test]
fn an_overlap_with_a_newer_commit_goes_back_to_be_settled() {
    let d = open(json!({}));
    let home = Home::new(&[("README.md", README)]);
    let (kept, first) = (home.0.clone(), AtomicBool::new(true));
    d.fakes.add("claude", move |req, _, _| {
        let git = |dir: &Path, args: &[&str]| proc::output(Command::new("git").arg("-C").arg(dir).args(args), None, Duration::from_secs(20)).unwrap();
        if first.swap(false, Ordering::SeqCst) {
            edit(&req.cwd, "README.md", "첫 줄", "AI 가 고친 줄");
            // 그사이 사용자가 같은 줄을 고쳐 커밋했다
            edit(&kept, "README.md", "첫 줄", "사용자가 고친 줄");
            assert!(git(&kept, &["commit", "-qam", "사용자"]).ok());
            return done("요약: 고쳤어요");
        }
        assert!(req.prompt.contains("겹친 파일: README.md") && req.prompt.contains("git merge main"), "{}", req.prompt);
        assert!(!git(&req.cwd, &["merge", "main"]).ok());
        fs::write(req.cwd.join("README.md"), README.replace("첫 줄", "사용자가 고친 줄, AI 가 고친 줄")).unwrap();
        assert!(git(&req.cwd, &["add", "-A"]).ok());
        done("요약: 겹침을 풀었어요")
    });
    let id = job_in(&d, "첫 줄 고치기", &home.0);
    d.start();
    let j = d.until(id, "done");
    assert!(j.s("summary").starts_with("겹침을 풀었어요"), "{}", j.s("summary"));
    assert!(home.read("README.md").contains("사용자가 고친 줄, AI 가 고친 줄"));
    assert_eq!(d.fakes.calls().len(), 2);
}

#[test]
fn an_unfinished_merge_of_the_user_is_left_alone() {
    let d = open(json!({}));
    let home = Home::new(&[("README.md", README), ("b.txt", "b\n")]);
    home.git(&["checkout", "-q", "-b", "other"]);
    home.write("README.md", &README.replace("첫 줄", "다른 가지"));
    home.git(&["commit", "-qam", "다른 가지"]);
    home.git(&["checkout", "-q", "main"]);
    home.write("README.md", &README.replace("첫 줄", "본가지"));
    home.git(&["commit", "-qam", "본가지"]);
    d.fakes.add("claude", |req, _, _| {
        fs::write(req.cwd.join("b.txt"), "AI\n").unwrap();
        done("요약: 했어요")
    });
    let id = job_in(&d, "b 고치기", &home.0);
    // 겹침을 손으로 풀던 중이다
    let merging = proc::output(Command::new("git").arg("-C").arg(&home.0).args(["merge", "other"]), None, Duration::from_secs(20)).unwrap();
    assert!(!merging.ok());
    let half = README.replace("첫 줄", "손으로 풀던 줄");
    home.write("README.md", &half);
    d.start();
    d.until(id, "done");
    assert_eq!(site(&d, id)["held"], true);
    assert_eq!(home.read("README.md"), half);
    assert!(home.0.join(".git/MERGE_HEAD").exists(), "하던 합치기가 그대로 있다");
}

#[test]
fn a_folder_that_cannot_have_a_place_is_used_as_it_is() {
    let d = open(json!({}));
    let plain = conf::data().join("projects/plain");
    let empty = conf::data().join("projects/empty");
    [&plain, &empty].iter().for_each(|p| fs::create_dir_all(p).unwrap());
    let o = proc::output(Command::new("git").arg("-C").arg(&empty).args(["init", "-q"]), None, Duration::from_secs(20)).unwrap();
    assert!(o.ok());
    d.fakes.add("claude", |req, _, _| {
        fs::write(req.cwd.join("made.txt"), "x").unwrap();
        done("요약: 했어요")
    });
    let ids = [job_in(&d, "글 만들기", &plain), job_in(&d, "첫 파일 만들기", &empty)];
    d.start();
    ids.iter().for_each(|id| {
        assert_eq!(d.until(*id, "done").s("summary"), "했어요");
    });
    assert!(plain.join("made.txt").exists() && empty.join("made.txt").exists());
    assert!(d.notes(ids[1]).contains("아직 커밋이 없어"));
}

#[test]
fn a_project_in_a_subfolder_stands_in_the_same_subfolder() {
    let d = open(json!({}));
    let home = Home::new(&[("web/index.html", "<p>안녕</p>\n"), ("server/main.py", "print(1)\n"), (".gitignore", ".env\nnode_modules/\nout/\n")]);
    home.write("web/.env", "PORT=3000\n");
    home.write("web/node_modules/a/index.js", "1");
    d.fakes.add("claude", |req, _, _| {
        assert!(req.cwd.ends_with("app/web"), "{:?}", req.cwd);
        assert_eq!(fs::read_to_string(req.cwd.join(".env")).unwrap(), "PORT=3000\n");
        assert!(!req.cwd.join("node_modules").exists());
        edit(&req.cwd, "index.html", "안녕", "반가워요");
        fs::create_dir_all(req.cwd.join("out")).unwrap();
        fs::write(req.cwd.join("out/보고.md"), "# 보고").unwrap();
        done(&format!("요약: 바꿨어요\n파일: {}", req.cwd.join("out/보고.md").display()))
    });
    let id = job_in(&d, "인사 바꾸기", &home.0.join("web"));
    d.start();
    let j = d.until(id, "done");
    assert_eq!(home.read("web/index.html"), "<p>반가워요</p>\n");
    // git 이 무시하는 자리에 만든 결과는 자리를 치워도 남는다
    assert_eq!(fs::read_to_string(conf::work_dir().join(j.s("path"))).unwrap(), "# 보고");
}

#[test]
fn a_moved_branch_is_asked_about_and_can_wait() {
    let d = open(json!({}));
    let home = Home::new(&[("README.md", README)]);
    let kept = home.0.clone();
    d.fakes.add("claude", move |req, _, _| {
        edit(&req.cwd, "README.md", "첫 줄", "1");
        let o = proc::output(Command::new("git").arg("-C").arg(&kept).args(["checkout", "-q", "-b", "feature"]), None, Duration::from_secs(20)).unwrap();
        assert!(o.ok());
        done("요약: 했어요")
    });
    let id = job_in(&d, "첫 줄 고치기", &home.0);
    d.start();
    d.until(id, "done");
    let a = card(&d, id).unwrap();
    assert!(a.s("why").contains("다른 브랜치(feature)"));
    // 나중에를 눌러도 고친 것은 자리에 있고, 원래 가지로 돌아온 뒤 합칠 수 있다
    d.ask("POST", &format!("/ask/{}", a.i("id")), json!({"allow": false}));
    assert_eq!(home.read("README.md"), README);
    home.git(&["checkout", "-q", "main"]);
    assert_eq!(d.ask("POST", &format!("/site/{id}/merge"), json!({})).1["ok"], true);
    assert_eq!(home.read("README.md"), README.replace("첫 줄", "1"));
}

#[test]
fn windows_line_endings_do_not_look_like_changes() {
    let d = open(json!({}));
    let home = Home::new(&[("a.txt", "하나\r\n둘\r\n"), ("b.txt", "셋\r\n넷\r\n")]);
    // 줄 끝을 그대로 담아 둔 저장소에서 나중에 자동 변환을 켰다
    home.git(&["config", "core.autocrlf", "true"]);
    d.fakes.add("claude", |req, _, _| {
        edit(&req.cwd, "a.txt", "둘", "둘째");
        done("요약: 했어요")
    });
    let id = job_in(&d, "a 고치기", &home.0);
    d.start();
    d.until(id, "done");
    assert_eq!(home.read("a.txt"), "하나\r\n둘째\r\n");
    assert_eq!(home.git(&["diff", "--name-only", "HEAD~1", "HEAD"]), "a.txt");
}

#[test]
fn missions_share_one_place_and_are_merged_together() {
    let d = open(json!({}));
    let home = Home::new(&[("README.md", README)]);
    let kept = home.0.clone();
    d.fakes.add("claude", move |req, _, _| {
        assert_eq!(fs::read_to_string(kept.join("README.md")).unwrap(), README, "모두 끝나기 앞에는 원본이 그대로다");
        if req.prompt.contains("← 네가 맡은 미션\n  2.") {
            edit(&req.cwd, "README.md", "첫 줄", "1");
        } else {
            assert!(fs::read_to_string(req.cwd.join("README.md")).unwrap().contains("\n1\n"), "앞 미션이 고친 것이 보인다");
            edit(&req.cwd, "README.md", "둘째 줄", "2");
        }
        done("요약: 했어요")
    });
    let id = job_in(&d, "두 줄 고치기", &home.0);
    let list = missions::read(&json!([{"title": "첫 줄"}, {"title": "둘째 줄", "after": [1]}]));
    missions::split(&d.app, id, &list, false);
    d.start();
    let j = d.until(id, "done");
    assert!(j.s("summary").contains("원본에 합침"), "{}", j.s("summary"));
    assert_eq!(home.read("README.md"), README.replace("첫 줄", "1").replace("둘째 줄", "2"));
    assert_eq!(home.git(&["rev-list", "--count", "--first-parent", "HEAD"]), "2", "한 번에 합쳐 한 번에 되돌린다");
    assert_eq!(d.ask("POST", &format!("/site/{id}/undo"), json!({})).1["ok"], true);
    assert_eq!(home.read("README.md"), README);
}

#[test]
fn undoing_stops_when_a_later_change_is_on_the_same_line() {
    let d = open(json!({}));
    let home = Home::new(&[("README.md", README)]);
    d.fakes.add("claude", |req, _, _| {
        edit(&req.cwd, "README.md", "첫 줄", "1");
        done("요약: 했어요")
    });
    let id = job_in(&d, "첫 줄 고치기", &home.0);
    d.start();
    d.until(id, "done");
    let later = home.read("README.md").replace("\n1\n", "\n뒤에 또 고친 줄\n");
    home.write("README.md", &later);
    let undo = || d.ask("POST", &format!("/site/{id}/undo"), json!({})).1;
    assert_eq!(undo()["ok"], false, "저장하지 않은 것을 덮지 않는다");
    assert_eq!(home.read("README.md"), later);
    home.git(&["commit", "-qam", "뒤에 고침"]);
    let out = undo();
    assert!(st(&out["failed"][0]).contains("같은 곳을 또 바꿔서"), "{out}");
    assert_eq!((home.read("README.md"), home.git(&["status", "--porcelain"])), (later, String::new()));
}

#[test]
fn one_file_goes_back_alone_unless_it_changed_again() {
    let d = open(json!({}));
    let home = Home::new(&[("README.md", README), ("b.txt", "하나\n")]);
    d.fakes.add("claude", |req, _, _| {
        edit(&req.cwd, "README.md", "끝\n", "한 줄 더\n끝\n");
        fs::write(req.cwd.join("new.txt"), "새 파일\n").unwrap();
        edit(&req.cwd, "b.txt", "하나", "둘");
        done("요약: 했어요")
    });
    let id = job_in(&d, "여러 파일 고치기", &home.0);
    d.start();
    d.until(id, "done");
    let back = |path: &str| {
        d.app
            .store
            .wait_for(5.0, || {
                Some(d.ask("POST", &format!("/site/{id}/revert-file"), json!({"path": path, "confirm": true})))
                    .filter(|r| st(&r.1["error"]) != "아직 하는 중이에요. 끝난 뒤에 다시 눌러 주세요.")
            })
            .unwrap()
    };
    assert_eq!(back("README.md").0, 200);
    assert_eq!((home.read("README.md").as_str(), home.read("b.txt").as_str()), (README, "둘\n"));
    assert_eq!(back("new.txt").0, 200);
    assert!(!home.0.join("new.txt").exists());
    home.write("b.txt", "셋\n");
    assert_eq!(back("b.txt").0, 409, "고치던 것은 건드리지 않는다");
    home.git(&["commit", "-q", "-am", "더 고침"]);
    assert_eq!(back("b.txt").0, 409, "뒤에 또 바뀐 것은 그대로 둔다");
    assert_eq!((back("../밖.txt").0, back("없는.txt").0), (404, 404));
    assert_eq!(home.read("b.txt"), "셋\n");
}
