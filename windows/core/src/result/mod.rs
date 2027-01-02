//! 일이 낸 글을 사람이 읽을 결과로: 요약, 결과 파일, 보고 한 장, 다음에 누를 단추(server/readable.py, outgate.py, nextact.py).
//!   lines   끝맺는 줄(요약:, 파일: …) 읽기        plain   마크다운 기호와 파일 위치 걷기
//!   words   보고에 쓰면 안 되는 말 가려내기        gate    보고 거르기와 다듬기
//!   blocks  글을 덩이로                          next    다음에 누를 단추
//!   files   결과 파일 찾기와 내주기              page    글을 한 장짜리 페이지로
//!   thumbs  작은 미리 보기                       shots   고친 앱의 전후 화면
//!   show    결과에서 보일 것 고르기              done    끝난 일을 화면에 보일 모양으로
//!   checks  내가 확인할 것                        changes 일이 git 폴더에서 바꾼 파일
//!   browse  일하는 폴더 둘러보기                  used    결과마다 쓴 시간과 양
//!   pics    그림의 짧은 이름과 비율
//!   passed  스레드끼리 묻고 답한 말              lead    안내 줄의 윗말과 스레드 이름표
//!   shelf   그 폴더에 넣고 치우고 묶어 받기        serve   결과를 보여 주는 주소
//!   hwp     한글 문서 미리 보기
//!   rewrite 가벼운 AI 로 보고를 고쳐 쓰고 다음 걸음 채우기
pub mod blocks;
mod browse;
pub mod changes;
pub mod checks;
pub mod done;
pub mod dress;
mod duplicates;
pub mod files;
pub mod gate;
pub(crate) mod history;
pub mod hwp;
pub(crate) mod interaction;
pub(crate) mod lead;
pub mod light;
pub mod lines;
pub mod next;
pub mod page;
pub(crate) mod passed;
pub mod pics;
pub mod plain;
pub(crate) mod preview;
mod rewrite;
mod serve;
mod shelf;
pub mod shots;
pub mod show;
pub mod story;
pub mod thumbs;
pub mod used;
pub mod viewable;
pub mod whole;
pub mod words;

pub use browse::resolve as folder_at;
pub use changes::{finished as recount, of as diff};

use crate::app::A;
use crate::http::{bad, Res, Router, Rq};
use crate::pieces::Piece;
use crate::store::{Finish, Row};
use crate::util::*;
use serde_json::{json, Value};
use words::Level;

/// AI 가 낸 마지막 글에서 뽑은 것.
#[derive(Clone, Debug, Default)]
pub struct Digest {
    pub fin: Finish,
    /// jobs.report 에 적을 보고(head, changes, evidence, missed …)
    pub report: Value,
    /// 내가 확인할 것의 이름. 볼 것과 갈 곳은 일이 끝난 뒤 checks 가 채운다
    pub mine: Vec<String>,
    /// 다음에 누를 단추
    pub next: Vec<Value>,
    /// 결과 파일이라고 적었지만 찾지 못한 자리(과정 기록에 남길 말)
    pub lost: Option<String>,
    /// 사용자가 적어 달라고 한 일정(무엇, 덧붙임, 때)
    pub plans: Vec<[String; 3]>,
    /// 고르기 물음 {q, options[{label, does}], rec, why, hold}
    pub choices: Vec<Value>,
}

/// 마지막 글을 읽는다. AI 를 부르지 않는다.
pub fn digest(job: &Row, text: &str) -> Digest {
    let plans = lines::all(text, r"(?:일정|할\s*일)\s*적기").iter().take(10).map(|s| lines::columns::<3>(s)).filter(|c| !c[0].is_empty()).collect();
    let choices = lines::all(text, "고르기").iter().take(2).filter_map(|s| choice(&parse(s))).collect();
    if job.s("kind") == "quick" {
        return Digest { fin: quick(text), plans, choices, ..Default::default() };
    }
    let level = Level::now();
    let r = gate::gate(job.s("title"), text, &summary_of(text), level);
    let wrote = lines::raw(text, "파일").pop().map(|s| files::unwrap(&s)).filter(|s| !s.is_empty() && s != "없음");
    let found = wrote.as_deref().and_then(files::find).map(|p| files::relative(&p));
    let lost = wrote.filter(|_| found.is_none());
    // 이어 하면서 파일 줄을 빠뜨려도 앞서 만든 결과 파일을 잃지 않는다
    let kept = || job.os("path").filter(|p| (job.b("parent") || job.b("session_id")) && files::find(p).is_some()).map(String::from);
    let path = found.or_else(kept);
    let report = report_of(job, &r, text, level);
    let kind = path.as_deref().and_then(files::seen).map(|f| f.kind);
    let next = next::Done { id: job.i("id"), title: job.s("title"), summary: &r.head, file: kind, report: &report, text, ..Default::default() }.buttons();
    Digest {
        fin: Finish { summary: Some(head(&r.head, 300)), path, text: Some(tail(text, 20000)) },
        report,
        mine: checks::read(text).0.into_iter().map(|c| c.name).collect(),
        next,
        lost,
        plans,
        choices,
    }
}

/// jobs.report 에 적을 보고. 볼 것도 갈 곳도 없는 확인 부탁은 카드가 되지 못하니 '더 알아둘 것'에 적는다.
fn report_of(job: &Row, r: &gate::Report, text: &str, level: Level) -> Value {
    let mut v = r.value(level);
    next::filter_retry(job, &mut v);
    let told = checks::read(text).1;
    if !told.is_empty() {
        v["more"] = r.more.iter().cloned().chain(told).collect();
    }
    v
}

/// 요약 줄. 없으면 사람에게 한 말의 마지막 줄.
fn summary_of(text: &str) -> String {
    if let Some(s) = lines::last(text, "요약") {
        return s;
    }
    let said = lines::last_words(text);
    let line = |s: &str| s.lines().map(str::trim).rfind(|l| l.chars().any(char::is_alphanumeric) && !l.starts_with(['[', '|', '`'])).map(String::from);
    line(&said).or_else(|| line(text)).unwrap_or_else(|| "끝났어요.".into())
}

/// 사람에게 보일 말. 끝맺는 줄만 남긴 답이면 그 요약.
pub fn spoken(text: &str) -> String {
    let said = lines::last_words(text);
    if said.is_empty() {
        lines::last(text, "요약").unwrap_or_default()
    } else {
        said
    }
}

/// 가벼운 부탁은 파일도 보고도 없이 답만 남긴다.
fn quick(text: &str) -> Finish {
    let said = spoken(text);
    let answer = if said.is_empty() { "했어요.".into() } else { said };
    Finish { summary: Some(head(&one_line(&answer), 300)), path: None, text: Some(tail(&answer, 20000)) }
}

fn tail(s: &str, n: usize) -> String {
    s.chars().skip(s.chars().count().saturating_sub(n)).collect()
}

/// 고르기 줄을 다듬는다. 서로 다른 보기가 둘이 안 되면 물음이 아니다.
pub fn choice(v: &Value) -> Option<Value> {
    let plain = |v: &Value, n: usize| head(&one_line(&plain::inline(st(v), true)), n).trim_end().to_string();
    let q = plain(&v["q"], 80);
    let mut options: Vec<Value> = vec![];
    for o in v["options"].as_array()? {
        let label = plain(if o.is_string() { o } else { &o["label"] }, 40);
        let does = plain(if o["does"].is_string() { &o["does"] } else { &o["description"] }, 120);
        if !label.is_empty() && options.len() < 4 && !options.iter().any(|x| x["label"] == label) {
            options.push(json!({"label": label, "does": does}));
        }
    }
    if q.is_empty() || options.len() < 2 {
        return None;
    }
    let q = if q.ends_with(['?', '？']) { q } else { format!("{}?", q.trim_end_matches('.')) };
    let rec = Some(int(&v["rec"])).filter(|r| (0..options.len() as i64).contains(r)).unwrap_or(0);
    let why = plain(&v["why"], 120);
    Some(json!({"q": q, "options": options, "rec": rec, "why": if why.is_empty() { Value::Null } else { json!(why) }, "hold": truthy(&v["hold"])}))
}

/// 일하는 AI 의 지시문에 넣을 보고 쓰는 법.
pub fn report_rule() -> String {
    format!("끝맺는 요약·핵심·바뀐 것·근거·못 한 것은 아래 기준에 맞춘다.\n{}\n{}", words::RULE, gate::JUDGE_RULE)
}

pub const PIECE: Piece = Piece {
    name: "result",
    also: &[("files", 1), ("readable", 1), ("outgate", 1), ("nextact", 1), ("cardinfo", 1)],
    routes,
    state: done::state,
    finishing: rewrite::finishing,
    finished,
    start: changes::start,
    ..Piece::NONE
};

fn routes(r: &mut Router) {
    serve::routes(r);
    browse::routes(r);
    shelf::routes(r);
    r.post("/internal/done", told);
}

/// 이 컴퓨터에서 저절로 도는 다른 프로그램(정기 점검 등)이 끝낸 일을 알린다: {title, cat?, path?, summary?}
fn told(app: &A, rq: &Rq) -> Res {
    let d = rq.json()?;
    let word = |k: &str, most: usize| d[k].as_str().map(|v| head(v.trim(), most)).filter(|v| !v.is_empty());
    let Some(title) = word("title", 80) else { return bad(400, "title 이 필요해요.") };
    let f = Finish { summary: word("summary", 600), path: word("path", 1000), text: None };
    app.store.add_done(&title, &word("cat", 20).unwrap_or_default(), &f);
    Ok(json!({"ok": true}).into())
}

fn finished(app: &A, j: &Row, f: &Finish) {
    crate::route::learn::forget(app);
    // 말없이 빼면 AI 가 부탁한 것을 plop 이 잃어버린 것처럼 보인다
    for t in j.json("report")["dropped"].as_array().into_iter().flatten() {
        app.store.note_quiet(j.i("id"), &format!("AI 가 할 수 있는 일이라 직접 하실 것에서 뺐어요: {}", st(&t["title"])));
    }
    checks::finished(app, j, f);
    rewrite::finished(app, j, f);
    changes::finished(app, j);
    let shown = j.json("report")["show_files"].as_array().into_iter().flatten().filter_map(|f| f["path"].as_str().map(String::from)).collect::<Vec<_>>();
    f.path.iter().chain(&shown).filter_map(|p| files::seen(p)).for_each(|f| light::ahead(&f));
}

#[cfg(test)]
mod tests;
