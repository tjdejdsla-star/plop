use super::*;
use crate::store::NewJob;
use crate::testing::{without_english, Plop};

fn job(s: &Store, title: &str, raw: &str, topic: &str) -> Row {
    let id = s.add_job(NewJob { title: title.into(), raw: raw.into(), cat: "작업실".into(), status: "running".into(), ..Default::default() });
    let t = threads::open(s, threads::project(s, topic, true).as_deref(), title);
    threads::attach(s, "job", id, t);
    s.job(id).unwrap()
}

#[test]
fn a_similar_request_in_the_same_project_is_told_at_the_start() {
    let p = Plop::new();
    let s = &p.app.store;
    let a = job(s, "작업창 진행 표기 다듬기", "작업창 진행 표기를 짧게 해 줘", "여행 앱");
    let b = job(s, "작업창 표기 글자 줄이기", "작업창 진행 표기가 너무 길어", "여행 앱");
    job(s, "급식 안내문 만들기", "급식 안내문 만들어 줘", "여행 앱");
    job(s, "작업창 진행 표기 다듬기", "작업창 진행 표기를 짧게", "다른 앱");
    let said = note(&p.app, &b);
    assert!(said.contains(&format!("일 #{} 작업창 진행 표기 다듬기", a.i("id"))) && said.contains("비슷한 부탁"), "{said}");
    assert_eq!(said.matches("스레드의 일 #").count(), 1, "관계없는 일은 알리지 않는다: {said}");
    let notes = s.job(b.i("id")).unwrap().json("notes");
    assert_eq!(st(&notes[0]["t"]), "「작업창 진행 표기 다듬기」 스레드와 맞출 내용을 받았어요");
}

#[test]
fn what_was_handed_to_one_person_alone_is_never_told() {
    let p = Plop::new();
    let s = &p.app.store;
    let a = job(s, "작업창 진행 표기 다듬기", "", "여행 앱");
    let b = job(s, "작업창 진행 표기 줄이기", "", "여행 앱");
    assert!(!note(&p.app, &b).is_empty());
    let e = s.add_entry("작업창 진행 표기", "room", None);
    s.update_job(a.i("id"), json!({"entry_id": e}));
    assert_eq!(note(&p.app, &b), "");
}

#[test]
fn common_words_do_not_make_two_requests_alike() {
    let p = Plop::new();
    let s = &p.app.store;
    let a = job(s, "plop 화면 고치기", "", "plop");
    let b = job(s, "plop 화면 기능 고치기", "", "plop");
    let c = job(s, "plop 알림 소리 바꾸기", "", "plop");
    let d = job(s, "plop 달력 색 바꾸기", "", "plop");
    assert!(!alike(&a, &b) && !alike(&c, &d));
}

#[test]
fn files_everyone_edits_and_sweeping_changes_weigh_little() {
    let files = |n: usize| (0..n).map(|i| PathBuf::from(format!("{i}.rs"))).collect::<Paths>();
    let spread = |by: usize| files(12).into_iter().map(|f| (f, by)).collect::<HashMap<_, _>>();
    assert!(weight(&files(1), &spread(4), 5) >= WEIGHT, "지난 일 몇이 고친 파일");
    assert!(weight(&files(2), &spread(CROWD), 5) < WEIGHT, "누구나 고치는 파일");
    assert!(weight(&files(1), &spread(1), 400) < WEIGHT, "넓게 고친 일과 한 곳만 겹침");
    assert!(weight(&files(12), &spread(2), 400) >= WEIGHT, "넓어도 많이 겹침");
}

#[test]
fn every_file_a_long_job_edited_in_place_is_remembered() {
    let p = Plop::new();
    let s = &p.app.store;
    let j = job(s, "긴 일", "", "앱");
    let call =
        |tool: &str, n: usize| s.x("INSERT INTO tool_calls(job_id,tool,file_path,started) VALUES(?,?,?,?)", (j.i("id"), tool, format!("/앱/{n}.txt"), now()));
    for n in 0..20 {
        call("Edit", n);
    }
    for n in 0..300 {
        call("Read", n);
    }
    assert_eq!(files::of(s, &j).live.len(), 20);
}

#[test]
fn a_running_job_is_looked_at_however_many_ended_after_it() {
    let p = Plop::new();
    let s = &p.app.store;
    let old = job(s, "먼저 시작한 일", "", "앱");
    for _ in 0..LOOK + 5 {
        let j = job(s, "끝난 일", "", "앱");
        s.update_job(j.i("id"), json!({"status": "done", "finished": now()}));
    }
    let me = job(s, "새 일", "", "앱");
    assert!(near(s, me.i("id"), &[]).iter().any(|j| j.i("id") == old.i("id")));
}

#[test]
fn what_the_screen_shows_has_english() {
    assert_eq!(
        without_english(["「여행」 스레드와 맞출 내용을 받았어요", "「여행」 등 스레드 3개와 맞출 내용을 받았어요"].map(|s| s.replace("여행", "Trip"))),
        [""; 0]
    );
    let new = [
        "같은 프로젝트의 다른 스레드 3개가 하는 일을 받았어요",
        "「Trip」 일과 같은 곳을 고쳐서, 그 일이 끝나면 이어서 해요",
        "같은 곳을 고치는 「Trip」 일이 끝나면 시작",
    ];
    assert_eq!(without_english(new), [""; 0]);
}

#[test]
fn what_runs_in_the_same_project_is_told_in_short() {
    let p = Plop::new();
    let s = &p.app.store;
    let a = job(s, "달력 색 바꾸기", "", "여행 앱");
    let over = job(s, "지도 고치기", "", "여행 앱");
    s.update_job(over.i("id"), json!({"status": "done", "finished": now()}));
    job(s, "급식 안내문 만들기", "", "다른 앱");
    s.x("INSERT INTO tool_calls(job_id,tool,file_path,started) VALUES(?,?,?,?)", (a.i("id"), "Edit", "/앱/달력.txt", now()));
    let b = job(s, "알림 소리 넣기", "", "여행 앱");
    let said = note(&p.app, &b);
    assert!(said.contains(&format!("#{} 달력 색 바꾸기 (하는 중", a.i("id"))) && said.contains("달력.txt"), "{said}");
    assert!(!said.contains("급식") && !said.contains("지도") && !said.contains("함께 맞출"), "{said}");
    let notes = s.job(b.i("id")).unwrap().json("notes");
    assert_eq!(st(&notes[0]["t"]), "같은 프로젝트의 다른 스레드 1개가 하는 일을 받았어요");
    let alone = job(s, "혼자 하는 일", "", "혼자");
    assert_eq!(note(&p.app, &alone), "");
}

#[test]
fn identical_requests_wait_even_without_a_planner_hint() {
    let p = Plop::new();
    let s = &p.app.store;
    let same = || job(s, "달력 색 바꾸기", "달력 색을 파랗게 바꿔 줘", "여행 앱").i("id");
    let (a, b) = (same(), same());
    s.update_job_quiet(b, json!({"status":"queued"}));
    let ready = |id| work::missions::after_done(&p.app, &s.job(id).unwrap());
    assert!(!ready(b), "계획에 겹침 표시가 없어도 앞일이 실행 중이면 기다린다");
    assert!(turns::wait(s, b).is_some());
    assert_eq!(turns::of(s, b), [a]);
    assert_eq!(s.job(b).unwrap().json("notes").as_array().unwrap().len(), 1);
    s.update_job_quiet(a, json!({"status":"done", "finished":now(), "summary":"파란색으로 바꿨어요"}));
    assert!(ready(b));
    let got = note(&p.app, &s.job(b).unwrap());
    assert!(got.contains("파란색으로 바꿨어요") && got.contains("끝나기를 기다렸다"), "{got}");
}

#[test]
fn a_jobs_own_folder_takes_precedence_and_old_waits_are_rechecked() {
    let p = Plop::new();
    let s = &p.app.store;
    let entry = s.add_entry("안내문 고치기", "hub", None);
    let spring = conf::work_dir().join("봄/원고");
    let autumn = conf::work_dir().join("가을/원고");
    s.set(&format!("folder:entry:{entry}"), json!({"path":spring}));
    let add = || {
        let id = job(s, "안내문 고치기", "안내.md의 첫 줄을 고쳐 줘", "학교").i("id");
        s.update_job_quiet(id, json!({"entry_id":entry,"status":"queued"}));
        id
    };
    let (a, b) = (add(), add());
    assert!(turns::wait(s, b).is_some());
    s.set(&format!("folder:job:{b}"), json!({"path":autumn,"auto":"path"}));
    assert!(turns::wait(s, b).is_none() && turns::of(s, b).is_empty());
    let plan = json!({"overlaps":[a],"parallel":{"theirs":"첫 줄","mine":"날짜","check":"기간 대조"}});
    joint::plan(s, b, &plan, &[a]);
    assert!(joint::parts(s, b).is_none() && turns::of(s, b).is_empty());
    let child = s.add_job(NewJob { parent: Some(b), kind: Some("mission".into()), entry: Some(entry), ..Default::default() });
    assert_eq!(work::home_of(&p.app, &s.job(child).unwrap()), autumn);
    let c = add();
    assert!(turns::wait(s, c).is_some());
    assert_eq!(turns::of(s, c), [a], "더 최근의 다른 폴더를 건너뛰고 실제로 같은 원본을 찾는다");
    s.update_job_quiet(b, json!({"after":a.to_string()}));
    let ready = || work::missions::after_done(&p.app, &s.job(b).unwrap());
    assert!(!ready(), "앞 결과를 쓰는 후속 일은 다른 폴더라도 기다린다");
    s.update_job_quiet(a, json!({"status":"done"}));
    assert!(ready());
}

#[test]
fn a_shared_title_does_not_break_explicit_cooperation_between_folders() {
    let p = Plop::new();
    let s = &p.app.store;
    let [first, lead] = ["표지 만들기", "본문과 표지 맞추기"].map(|raw| {
        let id = job(s, "안내문", raw, "학교").i("id");
        s.set(&format!("folder:job:{id}"), json!({"path":conf::work_dir().join(raw)}));
        id
    });
    let plan = json!({"overlaps":[first],"parallel":{"theirs":"표지","mine":"본문","check":"제목 대조"}});
    joint::plan(s, lead, &plan, &[first]);
    work::missions::split(&p.app, lead, &joint::parts(s, lead).unwrap(), false);
    let kids = s.children(lead);
    assert!(joint::wait(&p.app, &kids[0]).is_none());
    assert!(joint::wait(&p.app, &kids[1]).is_some());
}

#[test]
fn continued_jobs_compare_the_document_before_the_folder() {
    let p = Plop::new();
    let s = &p.app.store;
    let add = |path: &str| {
        let id = job(s, "안내문 고치기", "안내.md 첫 줄", "학교").i("id");
        s.update_job_quiet(id, json!({"path":path}));
        id
    };
    let a = add("학급1/안내.md");
    let b = add("학급2/안내.md");
    assert!(turns::wait(s, b).is_none());
    let c = add(conf::work_dir().join("학급1/안내.md").to_str().unwrap());
    s.set(&format!("folder:job:{c}"), json!({"path":conf::work_dir().join("다른 폴더")}));
    assert!(turns::wait(s, c).is_some());
    assert_eq!(turns::of(s, c), [a]);
}

#[test]
fn relative_edits_use_the_jobs_folder_and_shared_absolute_edits_still_match() {
    let p = Plop::new();
    let s = &p.app.store;
    let edit = |id, path: &str| {
        s.x("INSERT INTO tool_calls(job_id,tool,file_path,started) VALUES(?,'Edit',?,?)", (id, path, now()));
    };
    let [a, b] = ["봄", "가을"].map(|dir| {
        let j = job(s, "행사 안내문 날짜 바꾸기", "안내.md 날짜 수정", "학교");
        s.set(&format!("folder:job:{}", j.i("id")), json!({"path":conf::work_dir().join(dir)}));
        edit(j.i("id"), "안내.md");
        j
    });
    assert!(files::of(s, &a).live.is_disjoint(&files::of(s, &b).live));
    let said = note(&p.app, &b);
    assert!(said.contains("같은 프로젝트에서") && !said.contains("함께 맞출 다른 스레드"), "{said}");
    for j in [&a, &b] {
        edit(j.i("id"), conf::work_dir().join("공통.md").to_str().unwrap());
    }
    let said = note(&p.app, &b);
    assert!(said.contains("함께 고치는 파일: 공통.md") && !said.contains("함께 고치는 파일: 안내.md"), "{said}");
}

#[test]
fn an_unmarked_duplicate_holds_its_missions_and_keeps_other_dependencies() {
    let p = Plop::new();
    let s = &p.app.store;
    let add = |title| job(s, title, "달력에서 글자 키우기", "달력 앱").i("id");
    let (a, other, b) = (add("날짜"), add("요일"), add("날짜"));
    s.update_job_quiet(a, json!({"status":"planning"}));
    s.update_job_quiet(b, json!({"status":"queued", "kind":"project"}));
    let child = s.add_job(NewJob { parent: Some(b), kind: Some("mission".into()), status: "queued".into(), ..Default::default() });
    let ready = |id| work::missions::after_done(&p.app, &s.job(id).unwrap());
    turns::keep(s, b, &json!([other]), &[other]);
    assert!(!ready(b) && !ready(child));
    s.update_job_quiet(other, json!({"status":"done"}));
    assert!(!ready(child));
    assert_eq!(turns::of(s, b), [other, a]);
    s.update_job_quiet(a, json!({"status":"queued"}));
    assert!(ready(a) && !ready(b) && !ready(child));
    s.update_job_quiet(a, json!({"status":"canceled"}));
    assert!(ready(b) && ready(child));
}

#[test]
fn a_matching_title_alone_or_a_private_request_does_not_hold_another_thread() {
    let p = Plop::new();
    let s = &p.app.store;
    let add = |title, raw, topic| job(s, title, raw, topic).i("id");
    let a = add("첫 줄", "파랗게", "쪽지");
    for id in [add("첫 줄", "빨갛게", "쪽지"), add("다른 줄", "파랗게", "쪽지"), add("첫 줄", "파랗게", "달력")] {
        assert!(turns::wait(s, id).is_none());
    }
    let t = threads::of(s, "job", a).unwrap();
    s.x("UPDATE threads SET state='hidden' WHERE id=?", [t]);
    let private = add("첫 줄", "파랗게", "쪽지");
    s.update_job_quiet(private, json!({"entry_id":s.add_entry("첫 줄", "room", None)}));
    let b = add("첫 줄", "파랗게", "쪽지");
    assert!(turns::wait(s, b).is_none());
    assert!(turns::of(s, b).is_empty());
}

#[test]
fn every_overlap_is_waited_for_and_handed_over_once() {
    let p = Plop::new();
    let s = &p.app.store;
    let ids: Vec<_> = (1..=6).map(|i| job(s, &format!("달력 {i}"), "", "앱").i("id")).collect();
    let next = job(s, "글자 정돈", "", "앱");
    let id = next.i("id");
    let mut said = ids.clone();
    said.push(ids[0]);
    turns::keep(s, id, &json!(said), &ids);
    assert_eq!(turns::of(s, id), ids);
    for (n, prior) in ids.iter().enumerate() {
        assert!(turns::wait(s, id).is_some());
        s.update_job_quiet(*prior, json!({"status":"done", "finished":now() - 4.0 * 86400.0, "summary":format!("완료 내용 {n}")}));
    }
    assert!(turns::wait(s, id).is_none());
    let got = note(&p.app, &next);
    for n in 0..ids.len() {
        assert_eq!(got.matches(&format!("완료 내용 {n}")).count(), 1, "{got}");
    }
}

#[test]
fn only_earlier_work_that_still_runs_is_waited_for() {
    let p = Plop::new();
    let s = &p.app.store;
    let [a, b, c] = ["달력 색 바꾸기", "달력 글자 키우기", "달력 줄 맞추기"].map(|t| job(s, t, "", "여행 앱").i("id"));
    turns::keep(s, b, &json!([c, b, a, 999]), &[a, b, c, 999]);
    assert_eq!(turns::of(s, b), [a], "나중 일과 저 자신, 없는 일은 기다리지 않는다");
    assert_eq!(turns::wait(s, b).as_deref(), Some("같은 곳을 고치는 「달력 색 바꾸기」 일이 끝나면 시작"));
    for over in ["failed", "canceled", "done"] {
        s.update_job(a, json!({"status": over, "finished": now()}));
        assert_eq!(turns::wait(s, b), None, "{over}");
    }
    turns::keep(s, c, &json!(a), &[a]);
    turns::keep(s, c, &json!(b), &[a]);
    turns::keep(s, c, &Value::Null, &[a]);
    assert_eq!(turns::of(s, c), [0i64; 0]);
    let said = note(&p.app, &s.job(b).unwrap());
    assert!(said.contains(&format!("일 #{a} 달력 색 바꾸기 (끝남)")) && said.contains("끝나기를 기다렸다"), "기다린 일의 결과를 받는다: {said}");
}

#[test]
fn a_parallel_part_gets_every_assigned_threads_progress_before_editing() {
    let p = Plop::new();
    let s = &p.app.store;
    let ids: Vec<_> = (0..MOST + 2).map(|i| job(s, &format!("원고 {i}"), "", "책").i("id")).collect();
    let lead = job(s, "목차", "", "책").i("id");
    let plan = json!({"overlaps":ids,"parallel":{"theirs":"원고 작성","mine":"목차 작성","check":"쪽수 대조"}});
    joint::plan(s, lead, &plan, &ids);
    work::missions::split(&p.app, lead, &joint::parts(s, lead).unwrap(), false);
    let first = &s.children(lead)[0];
    for id in &ids {
        s.note_quiet(*id, &format!("그림 {id} 배치 중"));
    }
    for _ in 0..LOOK {
        job(s, "관련 없는 일", "", "다른 프로젝트");
    }
    let got = note(&p.app, first);
    for id in &ids {
        assert_eq!(got.matches(&format!("그림 {id} 배치 중")).count(), 1, "{got}");
    }
    assert!(!got.contains("기다렸다") && !got.contains("관련 없는 일"));
    assert!(s.job(lead).unwrap().v("notes").to_string().contains("맞출 내용을 받았어요"));
    s.x("UPDATE threads SET state='hidden' WHERE id=?", [threads::of(s, "job", ids[0]).unwrap()]);
    assert!(!note(&p.app, first).contains(&format!("그림 {} 배치 중", ids[0])));
}

#[test]
fn combined_checks_reach_the_reviewer_even_when_the_initial_list_is_full() {
    let p = Plop::new();
    let s = &p.app.store;
    let [a, lead] = ["표지", "목차"].map(|t| job(s, t, t, "책").i("id"));
    let plan = json!({"overlaps":[a],"parallel":{"theirs":"표지","mine":"목차 작성","check":"쪽수 대조"},
        "checks":["제목 표시","차례 순서","글자 크기","여백 확인"]});
    joint::plan(s, lead, &plan, &[a]);
    work::trial::plan(s, lead, &plan);
    work::missions::split(&p.app, lead, &joint::parts(s, lead).unwrap(), true);
    let parent = s.job(lead).unwrap();
    joint::seated(s, &parent);
    let kids = s.children(lead);
    let checks = work::trial::wanted(s, &parent);
    assert_eq!(&checks[..4], ["제목 표시", "차례 순서", "글자 크기", "여백 확인"]);
    assert_eq!(checks.len(), 5);
    assert!(checks[4].contains("쪽수 대조"));
    assert_eq!(work::trial::wanted(s, &kids[0]).len(), 1);
    assert_eq!(work::trial::wanted(s, &kids[1]), checks);
    assert_eq!(work::trial::wanted(s, &kids[2]), checks);
    let four: String = checks[..4].iter().map(|c| format!("확인: 통과 | {c} | 인쇄 결과 확인\n")).collect();
    assert_eq!(work::trial::judged(s, &parent, &format!("{four}판정: 통과")).ok, None);
    let all = format!("{four}확인: 통과 | {} | 목차와 본문 쪽수가 일치해요\n판정: 통과", checks[4]);
    assert_eq!(work::trial::judged(s, &parent, &all).ok, Some(true));
}

#[test]
fn a_parallel_part_is_named_in_words_that_end() {
    let p = Plop::new();
    let s = &p.app.store;
    let long = "오른쪽 자세히·미리보기 창의 내용 순서와 구성, 상태와 결과를 나눠 보이는 모양";
    for (n, (given, mine, want)) in
        [("창 구성 고치기", long, "창 구성 고치기"), ("", "목차 작성", "목차 작성"), ("", long, "맡은 부분 먼저 하기"), (long, long, "맡은 부분 먼저 하기")]
            .into_iter()
            .enumerate()
    {
        let [a, lead] = ["표지", "목차"].map(|t| job(s, &format!("{t} {n}"), t, "책").i("id"));
        let plan = json!({"overlaps":[a],"parallel":{"theirs":"표지","name":given,"mine":mine,"check":"쪽수 대조"}});
        joint::plan(s, lead, &plan, &[a]);
        let list = joint::parts(s, lead).unwrap();
        assert_eq!(list[0].title, want);
        assert!(list[0].body.contains(mine), "줄인 이름과 달리 지시에는 범위가 다 있다");
    }
}

#[test]
fn canceling_the_combined_check_never_publishes_the_first_part_as_the_result() {
    let p = Plop::new();
    let s = &p.app.store;
    let [a, lead] = ["표지", "목차"].map(|t| job(s, t, t, "책").i("id"));
    let plan = json!({"overlaps":[a],"parallel":{"theirs":"표지","mine":"목차 작성","check":"쪽수 대조"}});
    joint::plan(s, lead, &plan, &[a]);
    work::missions::split(&p.app, lead, &joint::parts(s, lead).unwrap(), true);
    let kids = s.children(lead);
    s.update_job_quiet(kids[0].i("id"), json!({"status":"done","summary":"목차 작성 완료"}));
    assert!(work::cancel(&p.app, kids[1].i("id")));
    let after = s.job(lead).unwrap();
    assert_eq!(after.s("status"), "canceled");
    assert!(after.s("summary").is_empty());
    assert!(!work::missions::brings_home(&p.app, &kids[0]));
    assert!(!work::missions::after_done(&p.app, &kids[2]));
    assert_eq!(s.job(kids[2].i("id")).unwrap().s("status"), "canceled");
    assert_eq!(s.job(kids[0].i("id")).unwrap().s("summary"), "목차 작성 완료");
    assert_eq!(s.job(a).unwrap().s("status"), "running");
    assert!(work::missions::retry(&p.app, lead));
    assert_eq!(s.job(kids[0].i("id")).unwrap().s("status"), "done");
    for k in &kids[1..] {
        assert_eq!(s.job(k.i("id")).unwrap().s("status"), "queued");
    }
}

#[test]
fn a_joint_check_takes_every_result_once_and_rejects_a_failed_or_hidden_peer() {
    let p = Plop::new();
    let s = &p.app.store;
    let [a, b, lead] = ["표지", "본문", "목차"].map(|t| job(s, t, t, "책").i("id"));
    let plan = json!({"overlaps":[a, b, a], "parallel":{"theirs":"표지와 본문", "mine":"목차 작성", "check":"쪽수 대조"}});
    joint::plan(s, lead, &plan, &[a, b]);
    assert!(news(&p.app, a).unwrap().contains("목차 작성"));
    assert!(news(&p.app, a).is_none());
    work::missions::split(&p.app, lead, &joint::parts(s, lead).unwrap(), false);
    let kids = s.children(lead);
    let check = &kids[1];
    s.update_job_quiet(kids[0].i("id"), json!({"status":"done"}));
    s.update_job_quiet(a, json!({"status":"done","summary":"표지 완성"}));
    assert!(joint::wait(&p.app, check).unwrap().contains("본문"));
    s.update_job_quiet(b, json!({"status":"failed"}));
    assert!(joint::wait(&p.app, check).is_none());
    assert!(joint::prepare(&p.app, check).is_err());
    s.update_job_quiet(b, json!({"status":"done","summary":"본문 완성","path":"책/본문.txt"}));
    assert!(joint::prepare(&p.app, check).is_ok());
    let received = joint::results(&p.app, check);
    assert_eq!(received.matches("표지 완성").count(), 1);
    assert!(received.contains("본문 완성") && received.contains("책/본문.txt"));
    s.update_job_quiet(kids[0].i("id"), json!({"status":"canceled"}));
    assert!(joint::prepare(&p.app, check).is_err());
    s.update_job_quiet(kids[0].i("id"), json!({"status":"done"}));
    s.x("UPDATE threads SET state='hidden' WHERE id=?", [threads::of(s, "job", b).unwrap()]);
    assert!(joint::prepare(&p.app, check).is_err());
    assert!(!joint::results(&p.app, check).contains("본문 완성"));
}

#[test]
fn a_joint_project_does_not_take_a_queued_peers_seat() {
    let p = Plop::new();
    let s = &p.app.store;
    let [first, lead] = ["표지", "목차"].map(|t| job(s, t, t, "책").i("id"));
    let plan = json!({"overlaps":[first], "parallel":{"theirs":"표지", "mine":"목차", "check":"쪽수 대조"}});
    s.update_job_quiet(first, json!({"status":"queued"}));
    joint::plan(s, lead, &plan, &[first]);
    work::missions::split(&p.app, lead, &joint::parts(s, lead).unwrap(), false);
    s.x("UPDATE thread_items SET thread=? WHERE kind='job' AND ref=?", (threads::of(s, "job", first).unwrap(), lead));
    s.update_job_quiet(lead, json!({"status":"planning"}));
    let parent = s.job(lead).unwrap();
    joint::seated(s, &parent);
    assert!(!work::missions::after_done(&p.app, &parent));
    assert!(work::missions::after_done(&p.app, &s.job(first).unwrap()));
    s.update_job_quiet(first, json!({"status":"done"}));
    assert!(work::missions::after_done(&p.app, &parent));
}

#[test]
fn duplicate_or_incomplete_scopes_do_not_start_a_parallel_edit() {
    let p = Plop::new();
    let s = &p.app.store;
    let first = job(s, "안내문", "첫 줄", "학교").i("id");
    for (title, mine, check) in [("안내문", "날짜", "기간 확인"), ("다른 글", "첫 줄", "기간 확인"), ("날짜", "끝 줄", "")] {
        let next = job(s, title, "첫 줄", "학교").i("id");
        let plan = json!({"overlaps":[first], "parallel":{"theirs":"첫 줄", "mine":mine, "check":check}});
        joint::plan(s, next, &plan, &[first]);
        assert!(joint::parts(s, next).is_none());
        assert_eq!(turns::of(s, next), [first]);
    }
}
