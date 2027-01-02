//! 단계 목록(jobs.plan)을 AI 의 말에 맞춰 움직인다(server/worker.py 의 _markers·_fu_plan·_mark_step_failed).
//! AI 는 단계를 시작할 때 `[단계 N]`, 마지막 점검을 시작할 때 `[검토]` 라고 한 줄 적는다.
//! 이어서 시킨 일은 앞 단계 아래에 새 차례(followup=N)로 붙고, N 은 그 차례 안의 번호다.
use super::aloud;
use crate::app::A;
use crate::engines::Fail;
use crate::lastask;
use crate::route::Pick;
use crate::store::{plan_of, Row};
use crate::util::*;
use regex::Regex;
use serde_json::{json, Value};
use std::cmp::Ordering;
use std::sync::LazyLock;

static MARK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[(?:단계\s*(\d+)|검토)\]").unwrap());
static STEP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[단계\s*(\d+)\]").unwrap());
static NEW_PLAN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[이어\s*계획\]\s*([^\n]+)").unwrap());
/// 결과 글의 줄머리. 진행 안내로 읽지 않는다
pub const NOT_NEWS: [&str; 17] = [
    "```",
    "#",
    "[",
    "-",
    "*",
    "요약:",
    "핵심:",
    "바뀐 것:",
    "근거:",
    "파일:",
    "못 한 것:",
    "내가 할 일:",
    "할 일 적기:",
    "일정 적기:",
    "시안:",
    "다시 켜기:",
    "판정:",
];

const DEFAULT: [&str; 3] = ["무엇을 원하는지 정리", "결과 만들기", "확인하고 저장"];

/// 계획이 비어 있을 때 쓰는 단계.
pub fn default_plan() -> Vec<Value> {
    DEFAULT.iter().map(|t| json!({"t": t, "s": "w"})).collect()
}

/// 이 일에 맞춰 짠 것이 아닌 단계 이름인가.
pub fn is_default(name: &str) -> bool {
    DEFAULT.contains(&name)
}

/// 지금 차례가 시작하는 자리. 이어서 시킨 적이 없으면 0.
pub fn base(plan: &[Value]) -> usize {
    let last = plan.iter().map(|p| int(&p["followup"])).max().unwrap_or(0);
    if last <= 0 {
        return 0;
    }
    plan.iter().position(|p| int(&p["followup"]) == last).unwrap_or(0)
}

/// 이어서 시킨 말 한 줄뿐인 차례인가. 그러면 AI 가 이번 차례의 단계를 먼저 짠다.
pub fn needs_plan(active: &[Value]) -> bool {
    active.len() == 1 && int(&active[0]["followup"]) > 0
}

/// 실행을 시작할 때의 단계 목록: 앞 차례는 끝난 것으로, 지금 차례에는 맡은 AI 를 적고 할 단계를 켠다.
pub fn open(app: &A, j: &Row, resume: bool, pick: &Pick) -> Vec<Value> {
    let mut plan: Vec<Value> = plan_of(j).into_iter().filter(|p| p.is_object()).collect();
    if plan.is_empty() {
        plan = default_plan();
    }
    if j.b("followup") && plan.iter().all(|p| p["s"] == "d") {
        plan = app.store.append_followup_plan(j, j.s("followup"), None, &[]).as_array().cloned().unwrap_or(plan);
    }
    let at = base(&plan);
    for p in &mut plan[..at] {
        p["s"] = json!("d");
    }
    let who = json!(pick);
    for p in &mut plan[at..] {
        if !resume {
            p["s"] = json!("w");
        }
        stamp(p, &who);
    }
    if !plan[at..].iter().any(|p| p["s"] == "c") {
        let next = plan[at..].iter().position(|p| p["s"] != "d").unwrap_or(0);
        set(&mut plan[at + next], "c", now());
    }
    plan
}

/// 단계에 맡은 AI·모델·노력을 적는다.
pub fn stamp(step: &mut Value, pick: &Value) {
    let Some(p) = step.as_object_mut() else { return };
    if truthy(&pick["label"]) {
        p.insert("who".into(), pick["label"].clone());
    }
    for k in ["engine", "model", "model_label", "effort", "effort_label"] {
        if truthy(&pick[k]) {
            p.insert(k.into(), pick[k].clone());
        } else {
            p.shift_remove(k);
        }
    }
}

fn set(p: &mut Value, s: &str, at: f64) {
    let was = st(&p["s"]) == s;
    p["s"] = json!(s);
    match s {
        "d" if !truthy(&p["finished"]) => {
            p["finished"] = json!(at);
            took(p, at);
        }
        "c" => {
            if !was || !truthy(&p["started"]) {
                p["started"] = json!(at);
            }
            if let Some(m) = p.as_object_mut() {
                m.shift_remove("failed_at");
                m.shift_remove("fail_reason");
            }
        }
        _ => {}
    }
}

fn took(p: &mut Value, at: f64) {
    if p["started"].is_number() {
        p["dur_ms"] = json!(((at - num(&p["started"])).max(0.0) * 1000.0) as i64);
    }
}

/// 그 자리의 단계를 지금 하는 것으로: 앞은 끝난 것으로, 뒤는 할 것으로.
pub fn stand(plan: &mut [Value], at: usize) {
    let t = now();
    for (i, p) in plan.iter_mut().enumerate() {
        match i.cmp(&at) {
            Ordering::Less if p["s"] != "d" => {
                p["finished"] = json!(null);
                set(p, "d", t);
            }
            Ordering::Less => {}
            Ordering::Equal => {
                if let Some(m) = p.as_object_mut().filter(|m| m["s"] != "c") {
                    m.shift_remove("finished");
                    m.shift_remove("dur_ms");
                }
                set(p, "c", t);
            }
            Ordering::Greater => p["s"] = json!("w"),
        }
    }
}

/// AI 의 말 한 덩어리를 읽어 단계를 옮기고, 표시 뒤에 적은 짧은 안내를 기록에 남긴다.
/// 단계와 함께 한 말까지 기록에 남겼으면 true.
pub fn heard(app: &A, jid: i64, text: &str) -> bool {
    let (ended, told) = moved(app, jid, text).unwrap_or_default();
    if let Some((j, done)) = ended {
        lastask::save_point(app, &j, &done);
    }
    told
}

/// 옮긴 단계를 적는다. 그사이 끝낸 단계가 있으면 그 일과 단계의 이름, 그리고 함께 한 말을 남겼는지.
fn moved(app: &A, jid: i64, text: &str) -> Option<(Option<(Row, String)>, bool)> {
    let marks: Vec<_> = MARK.captures_iter(text).collect();
    let news = NEW_PLAN.captures(text).map(|c| titles(&c[1])).filter(|t| t.len() >= 2);
    if marks.is_empty() && news.is_none() {
        return None;
    }
    let _g = app.store.lock(); // 읽고-고치고-쓰기를 한 번에
    let j = app.store.job(jid).filter(|j| j.s("status") == "running")?;
    let mut plan: Vec<Value> = plan_of(&j).into_iter().filter(|p| p.is_object()).collect();
    let at = base(&plan);
    if plan[at..].iter().any(|p| truthy(&p["fin"])) {
        return None; // 완주의 확인과 고치기는 plop 이 줄을 옮긴다
    }
    let done = |plan: &[Value]| plan.iter().filter(|p| p["s"] == "d").count();
    let was = done(&plan);
    if let Some(t) = news.filter(|_| needs_plan(&plan[at..])) {
        let rows = rewrite(&plan[at], &t);
        plan.truncate(at);
        plan.extend(rows);
    }
    let mut step = j.i("step");
    for m in &marks {
        match m.get(1).and_then(|n| n.as_str().parse::<usize>().ok()) {
            Some(n) => go(&mut plan[at..], n),
            None => {
                step = 3;
                check(&mut plan[at..]);
            }
        }
    }
    let ended = plan.iter().rfind(|p| p["s"] == "d").filter(|_| done(&plan) > was).map(|p| st(&p["t"]).to_string());
    app.store.update_job(jid, json!({"plan": plan, "step": step}));
    let line = marks.last().and_then(|m| news_line(text, m, &plan[at..]));
    let last = j.v("notes").as_array().and_then(|n| n.last()).map(|n| st(&n["t"]).trim().to_string());
    if let Some(line) = line.as_ref().filter(|l| last.as_ref() != Some(l)) {
        app.store.note_said(jid, line);
    }
    Some((ended.map(|t| (j, t)), line.is_some()))
}

/// n 번째 단계(1부터)를 시작한다.
fn go(active: &mut [Value], n: usize) {
    if n == 0 || n > active.len() {
        return;
    }
    // 같은 차례에서 늦게 들어온 표시로 끝낸 단계를 다시 열지 않는다.
    if active[n - 1]["s"] == "d" || active[n..].iter().any(|p| p["s"] == "c") {
        return;
    }
    let t = now();
    for (i, p) in active.iter_mut().enumerate() {
        set(
            p,
            if i + 1 < n {
                "d"
            } else if i + 1 == n {
                "c"
            } else {
                "w"
            },
            t,
        );
    }
}

/// 마지막 점검: 마지막 단계만 남기고 모두 끝낸다.
fn check(active: &mut [Value]) {
    let t = now();
    let last = active.len().saturating_sub(1);
    for (i, p) in active.iter_mut().enumerate() {
        if i < last {
            set(p, "d", t);
        } else if p["s"] != "d" {
            set(p, "c", t);
        }
    }
}

fn titles(line: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for t in crate::voice::polish(line, false).split(['|', '｜']) {
        let t = crate::store::step_title(t.trim_matches([' ', '`', '*', '-', '·', '.', '\t']));
        if !t.is_empty() && !out.contains(&t) {
            out.push(t);
        }
    }
    out.truncate(5);
    out
}

/// 이어서 시킨 말 한 줄을 AI 가 짠 단계로 바꾼다.
fn rewrite(seed: &Value, titles: &[String]) -> Vec<Value> {
    let mut seed = seed.clone();
    if let Some(m) = seed.as_object_mut() {
        for k in ["job_id", "editable", "dim", "started", "finished", "dur_ms", "failed_at", "fail_reason"] {
            m.shift_remove(k);
        }
    }
    let row = |(i, t): (usize, &String)| {
        let mut p = seed.clone();
        p["t"] = json!(t);
        p["s"] = json!("w");
        if i == 0 {
            set(&mut p, "c", now());
        }
        p
    };
    titles.iter().enumerate().map(row).collect()
}

/// 마지막 표시 뒤에 적은 진행 안내. 표시 뒤가 비었으면 앞에 한 말.
fn news_line(text: &str, mark: &regex::Captures<'_>, active: &[Value]) -> Option<String> {
    let m = mark.get(0)?;
    let start = text[..m.start()].rfind('\n').map_or(0, |i| i + 1);
    let alone = text[start..m.start()].trim().is_empty() && text[m.end()..].chars().next().is_none_or(char::is_whitespace);
    let said = if alone || mark.get(1).is_none() { text[m.end()..].to_string() } else { in_sentence(&text[start..], active) };
    let before = || said.trim().is_empty().then(|| aloud::news(&aloud::unsigned(&text[..start]))).flatten();
    aloud::news(&said).or_else(before)
}

/// 표시를 문장 속 낱말로 쓴 줄("[단계 1]은 이미 …")은 표시 자리에 단계 이름을 넣어 살린다.
fn in_sentence(text: &str, active: &[Value]) -> String {
    let line = text.lines().next().unwrap_or("");
    let (mut out, mut rest) = (String::new(), line.to_string());
    while let Some(c) = STEP.captures(&rest) {
        let (Some(all), n) = (c.get(0), c[1].parse::<usize>().unwrap_or(0)) else { break };
        let name = n.checked_sub(1).and_then(|i| active.get(i)).map(|p| st(&p["t"]).to_string()).unwrap_or(format!("{n}단계"));
        out.push_str(&rest[..all.start()]);
        out.push_str(&name);
        rest = josa(&name, &rest[all.end()..]);
    }
    out + &rest
}

/// 낱말 뒤에 붙은 첫 조사를 받침에 맞춘다.
fn josa(word: &str, rest: &str) -> String {
    let mut cs = rest.chars();
    let (first, second) = (cs.next(), cs.next());
    for (a, b) in [('은', '는'), ('이', '가'), ('을', '를'), ('과', '와')] {
        // "이다", "이며" 같은 말은 조사가 아니다
        if (first == Some(a) || first == Some(b)) && !second.is_some_and(|c| "다며고라".contains(c)) {
            let right = if jong(word) { a } else { b };
            return format!("{right}{}", &rest[a.len_utf8()..]);
        }
    }
    rest.to_string()
}

/// 하던 단계에 멈춘 때와 까닭을 남긴다.
pub fn failed(app: &A, jid: i64, fail: Fail, billing: bool) {
    let _g = app.store.lock();
    let Some(j) = app.store.job(jid) else { return };
    let mut plan = plan_of(&j);
    let Some(p) = plan.iter_mut().find(|p| p["s"] == "c") else { return };
    let t = now();
    p["failed_at"] = json!(t);
    p["fail_reason"] = json!(if billing { "billing" } else { fail.name() });
    took(p, t);
    app.store.update_job_quiet(jid, json!({"plan": plan}));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plan() -> Vec<Value> {
        ["읽기", "정리하기", "저장"].iter().map(|t| json!({"t": t, "s": "w"})).collect()
    }

    fn marks(p: &[Value]) -> String {
        p.iter().map(|p| st(&p["s"])).collect()
    }

    #[test]
    fn a_step_mark_finishes_what_came_before() {
        let mut p = plan();
        go(&mut p, 2);
        assert_eq!(marks(&p), "dcw");
        assert!(p[0]["finished"].is_number() && p[1]["started"].is_number());
        go(&mut p, 9);
        assert_eq!(marks(&p), "dcw", "없는 번호는 지나친다");
        check(&mut p);
        assert_eq!(marks(&p), "ddc");
    }

    #[test]
    fn phone_progress_survives_followup_and_late_signals() {
        let d = crate::work::tests::open(json!({}));
        let id = d.add("보고서");
        let s = &d.app.store;
        let thread = crate::threads::open(s, None, "보고서");
        crate::threads::attach(s, "job", id, thread);
        let mut rows = plan();
        for p in &mut rows {
            p["s"] = json!("d");
        }
        rows.push(json!({"t":"이어서", "s":"c", "followup":1}));
        s.update_job(id, json!({"status":"running", "step":2, "plan":rows, "followup":"다시 확인"}));
        heard(&d.app, id, "[이어 계획] 확인 | 수정 | 저장");
        for (signal, want) in [(1, "cww"), (2, "dcw"), (1, "dcw"), (3, "ddc"), (2, "ddc")] {
            heard(&d.app, id, &format!("[단계 {signal}]"));
            let home = || {
                let (code, state) = d.ask("GET", "/state", Value::Null);
                assert_eq!(code, 200);
                let job = state["jobs"].as_array().unwrap().iter().find(|j| j["id"] == id).unwrap();
                let all = job["plan"].as_array().unwrap();
                assert_eq!(marks(&all[..3]), "ddd");
                crate::store::progress_steps(all).cloned().collect::<Vec<_>>()
            };
            let before = home();
            assert_eq!(marks(&before), want);
            let (code, view) = d.ask("GET", &format!("/threads/{thread}"), Value::Null);
            assert_eq!(code, 200);
            let item = view["items"].as_array().unwrap().iter().find(|i| i["kind"] == "job" && i["id"] == id).unwrap();
            let detail = item["plan"].as_array().unwrap();
            assert_eq!(marks(detail), want);
            assert!(before.iter().map(|p| &p["t"]).eq(detail.iter().map(|p| &p["t"])));
            assert_eq!(home(), before);
        }
    }

    #[test]
    fn late_marks_do_not_reopen_finished_steps() {
        let mut p = plan();
        go(&mut p, 2);
        let second = p.clone();
        go(&mut p, 1);
        assert_eq!(p, second);
        check(&mut p);
        go(&mut p, 2);
        assert_eq!(marks(&p), "ddc");
        p.push(json!({"t":"이어서", "s":"w", "followup":1}));
        let at = base(&p);
        go(&mut p[at..], 1);
        assert_eq!(marks(&p[at..]), "c");
    }

    #[test]
    fn only_the_newest_turn_moves() {
        let mut p = plan();
        p.push(json!({"t": "표 넣기", "s": "w", "followup": 1}));
        p.push(json!({"t": "색 바꾸기", "s": "w", "followup": 2}));
        assert_eq!(base(&p), 4);
        assert!(needs_plan(&p[4..]));
        let rows = rewrite(&p[4], &titles("색 고르기 | 색 바꾸기 | 색 고르기 | 확인"));
        assert_eq!(rows.iter().map(|r| st(&r["t"]).to_string()).collect::<Vec<_>>(), ["색 고르기", "색 바꾸기", "확인"]);
        assert_eq!((marks(&rows).as_str(), int(&rows[2]["followup"])), ("cww", 2));
    }

    #[test]
    fn short_news_after_a_mark_is_kept() {
        let p = plan();
        let line = |t: &str| MARK.captures_iter(t).last().and_then(|m| news_line(t, &m, &p));
        assert_eq!(line("[단계 1]\n자료를 읽고 있어요.").as_deref(), Some("자료를 읽고 있어요."));
        assert_eq!(line("[단계 1]은 이미 끝났고 다음으로 가요.").as_deref(), Some("읽기는 이미 끝났고 다음으로 가요."));
        assert_eq!(line("[단계 1]\n짧음"), None);
        assert_eq!(line("[검토]\n요약: 다 했어요 정말로"), None, "결과 글은 안내가 아니다");
        assert_eq!(line("표 둘을 하나로 합쳤어요.\n\n[단계 2]").as_deref(), Some("표 둘을 하나로 합쳤어요."), "표시를 뒤에 적기도 한다");
    }
}
