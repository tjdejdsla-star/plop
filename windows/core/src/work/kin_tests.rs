//! 함께 도는 두 스레드가 말하지 않아도 서로 맞추는지 가짜 AI 로 끝까지 돌려 본다.
use super::fake::done;
use super::site_tests::{edit, job_in, Home, README};
use super::tests::{open, Desk};
use crate::{kin, threads};
use parking_lot::Mutex;
use serde_json::json;
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

type Heard = Arc<Mutex<HashMap<String, Vec<String>>>>;

/// 스레드를 따로 열어 일을 맡긴다.
fn hand(d: &Desk, title: &str, home: &Home) -> i64 {
    let id = job_in(d, title, &home.0);
    threads::attach(&d.app.store, "job", id, threads::open(&d.app.store, None, title));
    id
}

/// 차례가 올 때까지 기다린다.
fn turn(at: &AtomicUsize, n: usize) {
    for _ in 0..1000 {
        if at.load(Ordering::SeqCst) >= n {
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("{n} 번째 차례가 오지 않았다");
}

#[test]
fn two_threads_on_the_same_file_hear_of_each_other_and_a_third_does_not() {
    let d = open(json!({"parallel": 4, "verify": {"who": "off"}}));
    let (home, apart) = (Home::new(&[("README.md", README)]), Home::new(&[("README.md", README)]));
    let (app, step, heard) = (Arc::downgrade(&d.app), Arc::new(AtomicUsize::new(0)), Heard::default());
    let (ears, steps) = (heard.clone(), step.clone());
    d.fakes.add("claude", move |req, _, _| {
        let app = app.upgrade().unwrap();
        let title = app.store.job(req.job.unwrap()).unwrap().s("title").to_string();
        let hear = || ears.lock().entry(title.clone()).or_default().push(kin::news(&app, req.job.unwrap()).unwrap_or_default());
        ears.lock().entry(title.clone()).or_default().push(req.prompt.clone());
        steps.fetch_add(1, Ordering::SeqCst);
        turn(&steps, 3); // 셋이 모두 시작한 뒤에 고친다
        match title.as_str() {
            "가나다 쓰기" => {
                edit(&req.cwd, "README.md", "첫 줄", "가나다");
                steps.fetch_add(1, Ordering::SeqCst);
                turn(&steps, 5);
                hear();
                steps.fetch_add(1, Ordering::SeqCst);
            }
            "끝인사 적기" => {
                turn(&steps, 4);
                edit(&req.cwd, "README.md", "끝\n", "안녕\n");
                hear();
                hear();
                steps.fetch_add(1, Ordering::SeqCst);
            }
            _ => {
                edit(&req.cwd, "README.md", "첫 줄", "딴 글");
                turn(&steps, 6);
                hear();
            }
        }
        done("요약: 고쳤어요\n파일: 없음")
    });
    let ids = [hand(&d, "가나다 쓰기", &home), hand(&d, "끝인사 적기", &home), hand(&d, "급식 안내", &apart)];
    d.start();
    ids.iter().for_each(|id| {
        d.until(*id, "done");
    });
    let heard = heard.lock().clone();
    let (a, b, c) = (&heard["가나다 쓰기"], &heard["끝인사 적기"], &heard["급식 안내"]);
    assert!(a[1].contains("끝인사 적기") && a[1].contains("함께 고치는 파일: README.md"), "{a:?}");
    assert!(b[1].contains("가나다 쓰기") && b[1].contains("자리(읽기만)"), "{b:?}");
    assert_eq!(b[2], "", "같은 소식을 두 번 전하지 않는다");
    assert!(c.iter().all(|t| !t.contains("가나다 쓰기") && !t.contains("끝인사 적기")), "{c:?}");
    assert!(a.iter().chain(b).all(|t| !t.contains("급식 안내")));
    let now = home.read("README.md");
    assert!(now.contains("가나다") && now.contains("안녕"), "{now}");
}

#[test]
fn the_later_of_two_clashing_threads_builds_on_the_one_that_landed() {
    let d = open(json!({"parallel": 4, "verify": {"who": "off"}}));
    let home = Home::new(&[("README.md", README)]);
    let (app, step, heard) = (Arc::downgrade(&d.app), Arc::new(AtomicUsize::new(0)), Heard::default());
    let (ears, steps, kept) = (heard.clone(), step.clone(), home.0.clone());
    d.fakes.add("claude", move |req, _, _| {
        let app = app.upgrade().unwrap();
        let title = app.store.job(req.job.unwrap()).unwrap().s("title").to_string();
        let n = steps.fetch_add(1, Ordering::SeqCst);
        match title.as_str() {
            "먼저 하는 일" => {
                edit(&req.cwd, "README.md", "첫 줄", "먼저 쓴 줄");
                turn(&steps, 2);
            }
            _ if n < 2 => {
                edit(&req.cwd, "README.md", "첫 줄", "나중 쓴 줄");
                let merged = || std::fs::read_to_string(kept.join("README.md")).unwrap().contains("먼저 쓴 줄").then_some(());
                app.store.wait_for(20.0, merged).unwrap();
                app.store.wait_for(20.0, || kin::news(&app, req.job.unwrap()).filter(|t| t.contains("원본에 먼저 들어갔다"))).unwrap();
            }
            _ => {
                ears.lock().entry(title).or_default().push(req.prompt.clone());
                let git = |args: &[&str]| crate::site::git::git(&req.cwd).run(args);
                git(&["merge", "main"]);
                std::fs::write(req.cwd.join("README.md"), README.replace("첫 줄", "먼저 쓴 줄\n나중 쓴 줄")).unwrap();
                git(&["add", "-A"]);
                git(&["commit", "-qm", "둘 다 살리기"]);
            }
        }
        done("요약: 고쳤어요\n바뀐 것: 첫 줄 → 새 줄\n파일: 없음")
    });
    let ids = [hand(&d, "먼저 하는 일", &home), hand(&d, "나중 하는 일", &home)];
    d.start();
    ids.iter().for_each(|id| {
        d.until(*id, "done");
    });
    let now = home.read("README.md");
    assert!(now.contains("먼저 쓴 줄\n나중 쓴 줄"), "{now}");
    let again = &heard.lock()["나중 하는 일"][0];
    assert!(again.contains("함께 맞출 다른 스레드") && again.contains("바꾼 것: 첫 줄 → 새 줄"), "{again}");
}

/// 줄이 많은 글. 줄마다 달라서 어느 줄을 고쳤는지 안다.
fn long() -> String {
    (1..=200).map(|i| format!("줄{i}.\n")).collect()
}

/// 글.md 를 고쳐 끝낸 일을 past 만큼 둔 뒤, 두 스레드가 함께 돌며 저마다 한 줄을 고치고 들은 소식.
/// wide 면 첫째는 다른 파일도 그만큼 고친다. early 면 첫째가 원본에 들어간 뒤에 둘째가 듣는다.
fn hear_after(past: usize, wide: usize, lines: [usize; 2], early: bool) -> [String; 2] {
    let d = open(json!({"parallel": 4, "verify": {"who": "off"}}));
    let home = Home::new(&[("글.md", &long())]);
    let (app, step, heard) = (Arc::downgrade(&d.app), Arc::new(AtomicUsize::new(0)), Heard::default());
    let (ears, steps, kept) = (heard.clone(), step.clone(), home.0.clone());
    d.fakes.add("claude", move |req, _, _| {
        let app = app.upgrade().unwrap();
        let title = app.store.job(req.job.unwrap()).unwrap().s("title").to_string();
        let fix = |n: usize| edit(&req.cwd, "글.md", &format!("줄{n}."), &format!("{title} {n}"));
        let Some(me) = ["갑", "을"].iter().position(|t| *t == title) else {
            fix(title.trim_start_matches("지난 일").parse::<usize>().unwrap() * 2 + 150);
            return done("요약: 고쳤어요\n파일: 없음");
        };
        steps.fetch_add(1, Ordering::SeqCst);
        turn(&steps, 2); // 둘 다 시작한 뒤에 고친다
        fix(lines[me]);
        (0..wide * (1 - me)).for_each(|i| std::fs::write(req.cwd.join(format!("{i}.txt")), "새 글").unwrap());
        steps.fetch_add(1, Ordering::SeqCst);
        turn(&steps, 4);
        if early && me == 1 {
            let landed = || std::fs::read_to_string(kept.join("글.md")).unwrap().contains("갑").then_some(());
            app.store.wait_for(20.0, landed).unwrap();
        }
        let wait = if early && me == 1 { 20.0 } else { 0.0 }; // 원본에 들어간 뒤 그 기록이 적히기까지
        let news = app.store.wait_for(wait, || kin::news(&app, req.job.unwrap()));
        ears.lock().entry(title.clone()).or_default().push(news.unwrap_or_default());
        steps.fetch_add(1, Ordering::SeqCst);
        if !early {
            turn(&steps, 6);
        }
        done("요약: 고쳤어요\n파일: 없음")
    });
    d.start();
    // 실제 스레드 요청처럼 등록을 마치면 일꾼을 깨운다. 5초 주기 점검에 맡기면 두 일이 서로를 기다리다 시간이 모자란다.
    for i in 0..past {
        let id = hand(&d, &format!("지난 일{i}"), &home);
        super::kick(&d.app);
        d.until(id, "done");
    }
    let ids = ["갑", "을"].map(|t| hand(&d, t, &home));
    super::kick(&d.app);
    // 파일을 만들고 소식을 조회하는 단계와, 원본에 반영하는 단계의 대기를 분리한다.
    // 먼저 반영하는 경우 둘째는 첫째가 끝나야 조회할 수 있다.
    turn(&step, if early { 5 } else { 6 });
    ids.iter().for_each(|id| {
        d.until(*id, "done");
    });
    let heard = heard.lock();
    ["갑", "을"].map(|t| heard[t][0].clone())
}

#[test]
fn past_jobs_on_the_same_file_do_not_hide_two_running_threads() {
    let [a, b] = hear_after(3, 0, [3, 120], false);
    assert!(a.contains("「을」") && b.contains("「갑」"), "{a} / {b}");
}

#[test]
fn a_file_everyone_edits_is_told_only_when_the_lines_are_close() {
    let [a, b] = hear_after(6, 0, [20, 25], false);
    assert!(a.contains("「을」") && b.contains("「갑」"), "{a} / {b}");
    assert_eq!(hear_after(6, 0, [20, 120], false), ["", ""]);
}

#[test]
fn a_sweeping_thread_is_told_when_the_lines_are_close() {
    let [a, b] = hear_after(0, 200, [20, 25], false);
    assert!(a.contains("「을」") && b.contains("「갑」"), "{a} / {b}");
    assert_eq!(hear_after(0, 200, [20, 120], false), ["", ""]);
}

#[test]
fn close_lines_that_landed_first_are_told_too() {
    for (past, wide) in [(6, 0), (0, 200)] {
        let [_, b] = hear_after(past, wide, [20, 25], true);
        assert!(b.contains("「갑」") && b.contains("원본에 먼저 들어갔다"), "{past} {wide}: {b}");
    }
}

#[test]
fn identical_edits_to_same_named_documents_in_different_folders_run_together() {
    let d = open(json!({"parallel": 4, "verify": {"who": "off"}}));
    let s = &d.app.store;
    let homes = [Home::new(&[("안내.md", README)]), Home::new(&[("안내.md", README)])];
    let [a, b] = homes.each_ref().map(|home| {
        let id = job_in(&d, "안내.md 첫 줄 수정하기", &home.0);
        threads::attach(s, "job", id, threads::open(s, Some("안내문"), "안내문"));
        id
    });
    assert!(super::missions::after_done(&d.app, &s.job(b).unwrap()), "대상이 다른 문서를 기다렸다");
    let started = Arc::new(AtomicUsize::new(0));
    d.fakes.add("claude", move |req, _, _| {
        assert!(!req.prompt.contains("끝나기를 기다렸다") && !req.prompt.contains("비슷한 부탁을 받았다"));
        started.fetch_add(1, Ordering::SeqCst);
        turn(&started, 2);
        edit(&req.cwd, "안내.md", "첫 줄", if req.job == Some(a) { "봄" } else { "가을" });
        done("요약: 첫 줄을 고쳤어요\n파일: 없음")
    });
    d.start();
    let (one, two) = (d.until(a, "done"), d.until(b, "done"));
    assert!(one.f("started") < two.f("finished") && two.f("started") < one.f("finished"));
    assert_eq!(homes[0].read("안내.md"), README.replace("첫 줄", "봄"));
    assert_eq!(homes[1].read("안내.md"), README.replace("첫 줄", "가을"));
}

#[test]
fn two_identical_jobs_without_overlap_hints_start_in_turn() {
    let d = open(json!({"parallel": 4, "verify": {"who": "off"}}));
    let home = Home::new(&[("README.md", README)]);
    let s = &d.app.store;
    let [a, b] = ["첫 부탁", "다른 스레드의 같은 부탁"].map(|thread| {
        let id = job_in(&d, "첫 줄을 한 번만 바꾸기", &home.0);
        threads::attach(s, "job", id, threads::open(s, Some("안내문"), thread));
        id
    });
    let received = Arc::new(Mutex::new(None));
    let seen = received.clone();
    d.fakes.add("claude", move |req, _, _| {
        if req.job == Some(a) {
            edit(&req.cwd, "README.md", "첫 줄", "고친 첫 줄");
        } else {
            let content = std::fs::read_to_string(req.cwd.join("README.md")).unwrap();
            *seen.lock() = Some((req.prompt.clone(), content));
        }
        done("요약: 첫 줄을 고쳤어요\n파일: 없음")
    });
    d.start();
    let (first, second) = (d.until(a, "done"), d.until(b, "done"));
    assert!(second.f("started") >= first.f("finished"));
    let (prompt, content) = received.lock().take().unwrap();
    assert!(prompt.contains("끝나기를 기다렸다") && prompt.contains("남은 것만 한다"));
    assert_eq!(content, home.read("README.md"));
    assert!(content.contains("고친 첫 줄"));
}

#[test]
fn work_on_the_same_place_goes_in_turn_and_the_rest_runs_together() {
    let d = open(json!({"parallel": 4, "verify": {"who": "off"}}));
    let home = Home::new(&[("README.md", README)]);
    let s = &d.app.store;
    let heard = Heard::default();
    let (ears, step) = (heard.clone(), Arc::new(AtomicUsize::new(0)));
    let app = Arc::downgrade(&d.app);
    d.fakes.add("claude", move |req, _, _| {
        let title = app.upgrade().unwrap().store.job(req.job.unwrap()).unwrap().s("title").to_string();
        let seen = std::fs::read_to_string(req.cwd.join("README.md")).unwrap();
        ears.lock().entry(title.clone()).or_default().extend([req.prompt.clone(), seen]);
        match title.as_str() {
            "첫 줄 바꾸기" => {
                step.fetch_add(1, Ordering::SeqCst);
                turn(&step, 2); // 관계없는 일이 함께 돌아야 지나간다
                edit(&req.cwd, "README.md", "첫 줄", "먼저 쓴 줄");
            }
            "첫 줄 꾸미기" => edit(&req.cwd, "README.md", "먼저 쓴 줄", "먼저 쓴 줄!"),
            _ => drop(step.fetch_add(1, Ordering::SeqCst)),
        }
        done("요약: 고쳤어요\n파일: 없음")
    });
    let [a, b, c] = ["첫 줄 바꾸기", "첫 줄 꾸미기", "급식 안내"].map(|t| hand(&d, t, &home));
    kin::turns::keep(s, b, &json!([a]), &[a]);
    d.start();
    let [one, two, three] = [a, b, c].map(|id| d.until(id, "done"));
    assert!(two.f("started") >= one.f("finished"), "같은 곳을 고치는 일은 앞 일이 끝난 뒤에 시작한다");
    assert!(three.f("started") < one.f("finished"), "관계없는 일은 기다리지 않는다");
    let heard = heard.lock().clone();
    let (told, seen) = (&heard["첫 줄 꾸미기"][0], &heard["첫 줄 꾸미기"][1]);
    assert!(told.contains(&format!("일 #{a} 첫 줄 바꾸기 (끝남)")) && told.contains("끝나기를 기다렸다"), "{told}");
    let notes = two.json("notes");
    assert!(notes.as_array().unwrap().iter().any(|line| line["t"] == "「첫 줄 바꾸기」 스레드와 맞출 내용을 받았어요"), "{notes}");
    assert!(seen.contains("먼저 쓴 줄"), "앞 일이 고친 것 위에서 시작한다: {seen}");
    assert!(home.read("README.md").contains("먼저 쓴 줄!"));
}

#[test]
fn a_held_change_only_pauses_the_final_check() {
    use crate::site::rec::{save, Rec, Site, State};
    let d = open(json!({"parallel": 4, "verify": {"who": "off"}}));
    let s = &d.app.store;
    let home = Home::new(&[("README.md", README)]);
    let [peer, lead] = ["제목", "맺음말"].map(|t| hand(&d, t, &home));
    let plan = json!({"overlaps":[peer], "parallel":{"mine":"맺음말", "theirs":"제목", "check":"문구 대조"}});
    kin::joint::plan(s, lead, &plan, &[peer]);
    super::missions::split(&d.app, lead, &kin::joint::parts(s, lead).unwrap(), false);
    let kids = s.children(lead);
    s.update_job_quiet(peer, json!({"status":"done"}));
    let record = |state| Rec { job: peer, sites: vec![Site { state, ..Default::default() }], ..Default::default() };
    save(&d.app, &record(State::Held));
    assert!(kin::joint::wait(&d.app, &kids[0]).is_none());
    assert!(kin::joint::wait(&d.app, &kids[1]).unwrap().contains("반영되면"));
    save(&d.app, &record(State::Merged));
    assert!(kin::joint::wait(&d.app, &kids[1]).is_none());
}

#[test]
fn related_threads_work_at_once_then_one_checks_the_combined_tree() {
    let d = open(json!({"parallel": 4, "verify": {"who": "off"}}));
    let s = &d.app.store;
    let home = Home::new(&[("README.md", README)]);
    let [peer, lead] = ["제목 고치기", "맺음말과 제목 맞추기"].map(|t| hand(&d, t, &home));
    let plan = json!({"overlaps":[peer], "parallel":{"mine":"맺음말 쓰기", "theirs":"제목 바꾸기", "check":"제목과 맺음말 대조"}});
    kin::joint::plan(s, lead, &plan, &[peer]);
    super::missions::split(&d.app, lead, &kin::joint::parts(s, lead).unwrap(), false);
    let kids = s.children(lead);
    let (part, check) = (kids[0].i("id"), kids[1].i("id"));
    let (steps, app) = (Arc::new(AtomicUsize::new(0)), Arc::downgrade(&d.app));
    let received = Heard::default();
    let calls = received.clone();
    d.fakes.add("claude", move |req, _, _| {
        let app = app.upgrade().unwrap();
        let id = req.job.unwrap();
        calls.lock().entry(id.to_string()).or_default().push(req.prompt.clone());
        if id == check {
            let text = std::fs::read_to_string(req.cwd.join("README.md")).unwrap();
            assert!(text.contains("새 제목") && text.contains("새 맺음말"), "{text}");
            assert_eq!(app.store.job(peer).unwrap().s("status"), "done");
            edit(&req.cwd, "README.md", "셋째 줄", "두 곳 확인");
            return done("요약: 두 곳을 맞췄어요\n근거: 제목과 맺음말을 대조했어요\n파일: 없음");
        }
        steps.fetch_add(1, Ordering::SeqCst);
        turn(&steps, 2);
        if id == peer {
            app.store.wait_for(6.0, || app.store.job(part).filter(|j| j.s("status") == "done")).unwrap();
            assert_eq!(app.store.job(check).unwrap().s("status"), "queued");
            edit(&req.cwd, "README.md", "첫 줄", "새 제목");
            done("요약: 제목 교체 완료\n파일: 없음")
        } else {
            assert_eq!(id, part);
            edit(&req.cwd, "README.md", "끝\n", "새 맺음말\n");
            done("요약: 맺음말 작성 완료\n파일: 없음")
        }
    });
    d.start();
    let result = d.until(lead, "done");
    assert!(result.s("summary").contains("두 곳을 맞췄어요"));
    let got = received.lock();
    assert!(got[&peer.to_string()][0].contains("맺음말 쓰기"));
    assert!(got[&part.to_string()][0].contains("제목 바꾸기"));
    assert!(got[&part.to_string()][0].contains(&format!("일 #{peer} 제목 고치기 (")));
    assert!(result.json("notes").to_string().contains("「제목 고치기」 스레드와 맞출 내용을 받았어요"));
    let final_calls = &got[&check.to_string()];
    assert_eq!(final_calls.len(), 1);
    for word in ["제목 교체 완료", "맺음말 작성 완료", "제목과 맺음말 대조"] {
        assert!(final_calls[0].contains(word), "{word} 누락");
    }
    assert!(["새 제목", "새 맺음말", "두 곳 확인"].iter().all(|v| home.read("README.md").contains(v)));
}
