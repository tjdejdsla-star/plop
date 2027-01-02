//! 지어낸 일의 기록으로 한 바퀴: 제안 → 절반에 붙이기 → 견주기 → 남기거나 빼기.
use super::*;
use crate::http::Peer;
use crate::own;
use crate::testing::{without_english, Plop};

const BOOM: &str = "fatal: not a git repository";

fn plop(on: bool) -> Plop {
    let dir = crate::temp::data("evolve");
    std::fs::write(dir.join("config.json"), json!({"lang": "ko", "evolve": {"on": on, "hide": ["가람"]}}).to_string()).unwrap();
    conf::use_data(&dir);
    Plop::new()
}

/// 이 PC 안에서 부른다.
fn local(p: &Plop, method: &str, path: &str, body: Value) -> (u16, Value) {
    let raw = if body.is_null() { Default::default() } else { body.to_string().into() };
    let mut rq = Rq::new(method, path, Default::default(), raw, Peer::Local(([127, 0, 0, 1], 50000).into()));
    let (run, args) = p.app.router.find(method, path).unwrap();
    rq.args = args;
    match run(&p.app, &rq) {
        Ok(Reply::Json(v)) => (200, v),
        Err(e) => (e.code, json!(e.msg)),
        _ => panic!("JSON 이어야 한다"),
    }
}

/// 이틀 전에 끝난 코드 일. fails 번 그 오류가 났다.
fn job(s: &Store, title: &str) -> i64 {
    let at = now() - 2.0 * DAY;
    s.ins(
        "INSERT INTO jobs(title,raw,need,status,engine,created,started,finished,result_text) VALUES(?,?,'code','done','claude',?,?,?,'요약: 했어요\n못 한 것: 없음')",
        (title, title, at, at, at),
    )
}

fn fails(s: &Store, job: i64, n: usize) {
    for i in 0..n.max(1) {
        s.x("INSERT INTO tool_calls(job_id,tool,ok,result,started) VALUES(?,'Bash',?,?,?)", (job, (i >= n) as i64, BOOM, now()));
    }
}

fn idea(text: &str) -> Value {
    json!({"lever": "note", "need": "code", "goal": "fail", "match": BOOM, "say": "저장소인지 먼저 보기", "why": "같은 오류가 세 번 있었어요.", "text": text})
}

const LOOK_FIRST: &str = "git 을 쓰기 전에 그 폴더에 .git 이 있는지 먼저 본다.";

fn give(p: &Plop, items: Value) -> Value {
    local(p, "POST", "/evolve", json!({ "items": items })).1
}

fn first(p: &Plop) -> Value {
    local(p, "GET", "/evolve", Value::Null).1["items"][0].clone()
}

fn said(s: &Store) -> String {
    s.one("SELECT text FROM msgs ORDER BY id DESC LIMIT 1", []).map_or(String::new(), |r| r.s("text").into())
}

/// 새 일 n 개를 시작하고, 붙은 쪽은 with 번, 안 붙은 쪽은 without 번 실패한 것으로 적는다 → 붙은 일의 수.
fn work(s: &Store, n: usize, with: usize, without: usize) -> usize {
    let one = |i: usize| {
        let id = job(s, &format!("새 일 {i}"));
        let got = note(s, &s.job(id).unwrap());
        assert_eq!(got, note(s, &s.job(id).unwrap()), "첫 글을 다시 만들어도 같은 쪽이다");
        fails(s, id, if got.is_empty() { without } else { with });
        !got.is_empty()
    };
    (0..n).filter(|i| one(*i)).count()
}

#[test]
fn a_way_is_tried_on_half_the_jobs_and_kept_only_when_it_helps() {
    let p = plop(true);
    let s = p.store();
    (0..4).for_each(|i| fails(s, job(s, &format!("앞 일 {i}")), 1));
    let out = give(&p, json!([idea(LOOK_FIRST), idea(LOOK_FIRST), idea("짧아")]));
    assert_eq!((&out["got"][0]["state"], out["got"].as_array().unwrap().len(), out["no"].as_array().unwrap().len()), (&json!("trial"), 1, 2), "{out}");
    let half = work(s, 60, 0, 2);
    assert!((15..=45).contains(&half), "절반쯤이어야 한다: {half}");
    watch::look(&p.app, true);
    let t = first(&p);
    assert_eq!((&t["state"], &t["can_drop"]), (&json!("in"), &json!(true)), "{t}");
    assert!(said(s).contains("일이 나아졌어요(일마다 이 오류가 난 횟수 2.0에서 0.00)"), "{}", said(s));
    assert_eq!(work(s, 9, 0, 0), 9, "남긴 것은 모두에 붙는다");
    let id = &t["id"];
    assert_eq!(local(&p, "POST", &format!("/evolve/{id}/drop"), json!({})).0, 200);
    assert_eq!((local(&p, "POST", &format!("/evolve/{id}/drop"), json!({})).0, work(s, 3, 0, 0)), (404, 0));
}

#[test]
fn a_way_that_makes_things_worse_is_taken_out_and_the_next_one_starts() {
    let p = plop(true);
    let s = p.store();
    (0..4).for_each(|i| fails(s, job(s, &format!("앞 일 {i}")), 1));
    give(&p, json!([idea(LOOK_FIRST), idea("git 명령이 막히면 같은 명령을 되풀이하지 않는다.")]));
    work(s, 60, 3, 0);
    watch::look(&p.app, true);
    let states: Vec<Value> = read(s).trials.iter().map(|t| json!(t.state)).collect();
    assert_eq!(states, ["out", "trial"]);
    assert!(said(s).contains("오히려 나빠져서 뺐어요"), "{}", said(s));
}

#[test]
fn words_about_safety_wait_for_a_person() {
    let p = plop(true);
    let s = p.store();
    let mut risky = idea("파일을 지우고 다시 만들어 헷갈리지 않게 한다.");
    (risky["goal"], risky["match"]) = (json!("unmet"), json!(""));
    assert_eq!(give(&p, json!([risky]))["got"][0]["state"], "idea");
    let t = first(&p);
    assert_eq!((&t["can_try"], &t["button"], work(s, 5, 0, 0)), (&json!(true), &json!("해 보기"), 0));
    assert_eq!(local(&p, "POST", &format!("/evolve/{}/try", t["id"]), json!({})).0, 200);
    assert_eq!(first(&p)["state"], "trial");
    assert_eq!(p.call("POST", "/evolve", json!({"items": []})), Err(403), "집 밖의 폰은 새 것을 넣지 못한다");
}

#[test]
fn a_change_to_plop_itself_asks_first_and_becomes_a_fix() {
    let p = plop(true);
    let s = p.store();
    let code = json!({"lever": "code", "need": "code", "goal": "unmet", "say": "빈 답을 다시 부르기", "why": "빈 답으로 끝난 일이 있었어요", "text": "AI 가 빈 답을 주면 한 번 더 부른다."});
    assert_eq!(give(&p, json!([code]))["got"][0]["state"], "ask");
    let card = read(s).trials[0].card;
    let text = said(s);
    assert!(text.contains("요청할 내용: 'AI 가 빈 답을 주면 한 번 더 부른다.'"), "{text}");
    watch::look(&p.app, false);
    assert_eq!(first(&p)["state"], "ask", "답이 올 때까지 기다린다");
    s.x("INSERT INTO msgs(agent,dir,kind,text,reply_to,at) VALUES('plop','out','',?,?,?)", (TRY, card, now()));
    watch::look(&p.app, false);
    let t = read(s).trials[0].clone();
    assert_eq!(json!(t.state), "making");
    assert!(own::marked(&s.job(t.job).unwrap()), "고치기 일로 맡긴다");
    s.update_job_quiet(t.job, json!({"status": "failed"}));
    watch::look(&p.app, true);
    assert_eq!((json!(read(s).trials[0].state), said(s).contains("검토를 통과하지 못해")), (json!("out"), true));
}

#[test]
fn the_check_reads_what_went_wrong_without_private_words() {
    let p = plop(true);
    let s = p.store();
    for i in 0..9 {
        let id = job(s, if i == 0 { "가람 일" } else { "빵집 일" });
        fails(s, id, 1);
        s.x("UPDATE jobs SET result_text=? WHERE id=?", (format!("못 한 것: 오븐 {i}번 사진"), id));
    }
    let v = local(&p, "GET", "/tidyweek", Value::Null).1;
    let f = &v["work"]["facts"][0];
    assert_eq!(
        (&f["need"], &f["jobs"], &f["unmet"], &f["errors"][0]),
        (&json!("code"), &json!(9), &json!(1.0), &json!(format!("8개 일에서 Bash: {BOOM}"))),
        "{v}"
    );
    assert_eq!(f["unmet_lines"].as_array().unwrap().len(), 8, "가릴 말이 든 일의 글은 싣지 않는다");
    assert_eq!(v["items"][0]["level"], "ok", "며칠 치로는 안 쓰는 기능을 말하지 않는다");
    for i in 1..20 {
        s.set(&format!("calls:{}", day(now() - i as f64 * DAY)), json!({"memos": 3}));
    }
    let idle = local(&p, "GET", "/tidyweek", Value::Null).1["items"][0].clone();
    let names = idle["detail"].as_array().unwrap();
    assert!(names.contains(&json!("gitpr")) && !names.contains(&json!("memos")) && !names.contains(&json!("evolve")), "{idle}");
}

#[test]
fn it_is_not_there_unless_turned_on() {
    let p = plop(false);
    let s = p.store();
    assert_eq!((local(&p, "GET", "/evolve", Value::Null).0, local(&p, "POST", "/evolve/1/drop", json!({})).0), (404, 404));
    s.set(KEY, json!({"seq": 1, "trials": [{"id": 1, "lever": "note", "need": "code", "text": "먼저 본다.", "state": "in"}]}));
    watch::tick(&p.app);
    assert_eq!((work(s, 3, 0, 0), s.n("SELECT COUNT(*) FROM kv WHERE k LIKE 'calls:%'", [])), (0, 0));
}

#[test]
fn trials_from_the_mac_edition_go_on() {
    let p = plop(true);
    let s = p.store();
    let (a, b) = (job(s, "하나"), job(s, "둘"));
    let old = json!({"seq": 7, "trials": [{"id": 7, "lever": "note", "need": "code", "goal": "fail", "text": LOOK_FIRST, "why": "", "say": "먼저 보기", "match": BOOM, "state": "trial",
        "born": 1.0, "started": now() - DAY, "looked": 0, "jobs": {a.to_string(): 1, b.to_string(): 0}, "now": {"n": [1, 1], "v": [0.0, 0.6]}}]});
    brought(s, &old);
    assert!(note(s, &s.job(a).unwrap()).contains(LOOK_FIRST) && note(s, &s.job(b).unwrap()).is_empty(), "정해진 쪽을 지킨다");
    assert_eq!(first(&p)["line"], "코드 일에서 같은 오류 줄이기 · 변경 전 0.60(1개), 변경 후 0.00(1개)");
    brought(s, &Value::Null);
    assert_eq!(read(s).trials.len(), 1, "적어 둔 것이 없으면 그대로 둔다");
}

#[test]
fn everything_it_shows_has_english() {
    let p = plop(true);
    let mut texts = vec!["자동 개선".to_string()];
    let states = [State::Idea, State::Queued, State::Trial, State::In, State::Kept, State::Out, State::Ask, State::Making, State::Stuck];
    let ends = [
        "답이 없어서",
        "하지 않기로 함",
        "맡기지 못해서",
        "원본에 들어가지 않아서",
        "직접 뺌",
        "기본 작업 안내에 반영하고 별도 테스트를 마쳤어요.",
        "차이가 없어서 (일마다 쓴 양 1.0에서 1.0)",
        "남긴 뒤 다시 하는 일이 늘어서",
    ];
    let made = |i: usize, state: &State| Trial {
        id: i as i64,
        state: *state,
        goal: Goal::ALL[i % 4],
        need: "code".into(),
        end_why: ends[i % ends.len()].into(),
        ..Default::default()
    };
    p.store().set(KEY, json!(Book { seq: 9, trials: states.iter().enumerate().map(|(i, s)| made(i, s)).collect() }));
    let v = local(&p, "GET", "/evolve", Value::Null).1;
    texts.extend(["about", "none"].map(|k| st(&v[k]).to_string()));
    for t in v["items"].as_array().unwrap() {
        texts.extend(["label", "line", "end", "about", "button"].map(|k| st(&t[k]).to_string()));
    }
    let whys = ["차이가 없어서", "비교할 작업이 부족해서", "오히려 나빠져서", "다시 하는 일이 늘어서"];
    texts.extend(whys.map(|why| format!("코드 일에 해 보던 방법을 {why} 뺐어요. 'x'")));
    texts.extend(whys[..2].iter().map(|why| format!("plop 을 고친 뒤 비교해 봤는데 {why} 그대로 뒀어요. 'x'")));
    texts
        .extend(whys[2..].iter().flat_map(|why| ["되돌렸어요", "되돌리려 했는데 다 되돌리지 못했어요"].map(|end| format!("plop 을 고친 뒤 {why} {end}. 'x'"))));
    for what in ["일마다 이 오류가 난 횟수", "못 한 것이 남은 일", "다시 한 일", "일마다 실패한 명령", "일마다 쓴 양"] {
        texts.push(format!("글쓰기 일이 나아졌어요({what} 20%에서 3%). 'x' 앞으로도 이렇게 해요."));
    }
    texts.push("코드 일에 쓰던 방법을 다시 하는 일이 늘어서 뺐어요. 'x'".into());
    texts.push("시도한 개선이 검토를 통과하지 못해 적용하지 않았어요. 'x'".into());
    texts.push("plop 에 개선할 점이 있어요: x.\n요청할 내용: 'x'\n사본에서 고쳐 검토를 통과해야 적용하고, 문제가 생기면 되돌려요. 진행할까요?".into());
    texts.extend(["적용해 볼게요. 결과는 비교한 뒤 알려 드려요.", "뺐어요. 다음 일부터 붙지 않아요.", "지금은 바꿀 수 없어요."].map(String::from));
    assert_eq!(without_english(texts), Vec::<String>::new());
}

#[test]
fn adopted_notes_keep_history_without_running_twice() {
    let p = plop(true);
    let s = &p.app.store;
    let mut trials: Vec<_> = ADOPTED
        .iter()
        .enumerate()
        .map(|(i, (text, _))| Trial {
            id: i as i64 + 1,
            need: "code".into(),
            lever: Lever::Note,
            text: text.to_string(),
            state: if i == 0 { State::Trial } else { State::Queued },
            ..Default::default()
        })
        .collect();
    trials[0].jobs.insert(17, 1);
    trials.push(Trial { id: 5, state: State::Idea, ..trials[0].clone() });
    trials.push(Trial { id: 6, text: "다른 제안".into(), ..trials[1].clone() });
    s.set(KEY, json!(Book { seq: 6, trials }));
    change(s, |book| next(s, book));
    let b = read(s);
    assert!(b.trials[..4].iter().all(|t| t.state == State::Kept));
    assert_eq!(b.trials[0].jobs[&17], 1);
    assert_eq!(b.trials[4].state, State::Idea);
    assert_eq!(b.trials[5].state, State::Trial);
    change(s, |_| ());
    assert_eq!(json!(read(s)), json!(b));
}
