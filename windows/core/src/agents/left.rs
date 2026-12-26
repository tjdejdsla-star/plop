//! 일이 결과 끝에 적어 plop 에 청하는 줄(server/aiflow.py, server/jobctl.py 의 로그인, prompts/work.md 의 [plop 에 청하기]).
//!   로그인: 주소 | 무엇에      → 로그인 화면을 열어 주고, 마치면 이어 하게 하는 카드
//!   예약: 언제 | 무엇         → 만들지 묻는 카드
//!   맡기기: 무엇             → 하위 일
//!   묻기: #일 번호 | 물음      → 같은 스레드의 그 일이 한 것을 바탕으로 답하는 일
//! 하위 일과 물음은 모두 끝나면 결과를 모아 맡긴 일에 돌려준다.
//!
//! 도구(tools.rs)를 붙일 수 없는 AI 도 쓰는 길이라, 권한과 횟수는 도구와 같은 곳에서 막는다.
use super::over;
use super::tools::Turn;
use crate::choice::{self, Question};
use crate::permissions::levels;
use crate::prelude::*;
use crate::result::lines;
use crate::store::Finish;
use crate::talk::tell;
use crate::{os, schedule, threads, work};

/// 한 일이 끝에 적은 것 가운데 받아 주는 수. 넘는 것은 기록에만 남긴다
const MOST: usize = 3;
/// 돌려줄 때 하위 일 하나의 결과에서 옮기는 글자 수
const BACK: usize = 2500;

/// 답을 기다리는 일의 기록 {"kids": [{job, q}], "waits": [{to, q}]}.
fn key(job: i64) -> String {
    format!("left:{job}")
}

pub fn finished(app: &A, j: &Row, f: &Finish) {
    let Some(text) = f.text.as_deref().filter(|_| j.s("kind") != "review") else { return };
    if let Some(line) = lines::last(text, "로그인") {
        login(&app.store, j.i("id"), &line);
    }
    for line in lines::all(text, "예약").iter().take(MOST) {
        book(&app.store, j.i("id"), line);
    }
    let kids = lines::all(text, "맡기기").into_iter().map(|q| (None, q));
    let asks = lines::all(text, "묻기").into_iter().filter_map(|l| {
        let [to, q] = lines::columns::<2>(&l);
        Some((Some(to.trim_start_matches('#').trim().parse().ok()?), q))
    });
    let all: Vec<(Option<i64>, String)> = kids.chain(asks).filter(|(_, q)| q.chars().count() >= 4).collect();
    if !all.is_empty() {
        hand_out(app, j, all);
    }
}

// ---------------------------------------------------------------- 로그인
fn login(s: &Store, job: i64, line: &str) {
    let [url, what] = lines::columns::<2>(line);
    if !web(&url) {
        return;
    }
    let q = if what.is_empty() {
        "로그인이 필요해요. 지금 열까요?".to_string()
    } else {
        format!("{}에 로그인이 필요해요. 지금 열까요?", head(&what, 40))
    };
    let options = json!([
        {"label": "로그인 열기", "does": format!("{} {}", pc!("이 PC 의 브라우저로 열어요:"), host(&url))},
        {"label": "나중에", "does": "카드를 내리고 일은 여기서 멈춰 둬요."},
    ]);
    ask(s, job, &q, &options, "login", json!({"open": url}));
}

/// 브라우저로만 열리는 주소인가.
fn web(url: &str) -> bool {
    let rest = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://"));
    url.len() <= 500 && rest.is_some_and(|r| !r.is_empty()) && !url.contains(|c: char| c.is_whitespace() || c.is_control() || "\"'<>`".contains(c))
}

/// 이름만 보고 엉뚱한 곳에 로그인하지 않게 카드에 보일 사이트 주소. 앞에 붙은 "아이디@"는 속이는 데 쓰여 뗀다.
fn host(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    let site = rest.split(['/', '?', '#', '\\']).next().unwrap_or(rest);
    site.rsplit('@').next().unwrap_or(site)
}

// ---------------------------------------------------------------- 예약
fn book(s: &Store, job: i64, line: &str) {
    let [when, what] = lines::columns::<2>(line);
    if what.is_empty() || !schedule::reads_when(&when) {
        s.note_quiet(job, &format!("예약을 청했지만 언제 무엇을 할지 알아듣지 못했어요: {}", head(line, 60)));
        return;
    }
    let options = json!([
        {"label": "예약 만들기", "does": format!("{when}, 이 스레드에서 이어서 해요.")},
        {"label": "만들지 않기", "does": "카드를 내려요."},
    ]);
    ask(s, job, &format!("'{}' 예약을 만들까요?", head(&what, 50)), &options, "sched", json!({"when": when, "text": what}));
}

fn ask(s: &Store, job: i64, q: &str, options: &Value, via: &'static str, then: Value) {
    let (q, none) = (json!(q), Value::Null);
    let card = Question { q: &q, options, rec: &none, why: &none, hold: false, via, race: None, then: Some(then) };
    if let Err(why) = choice::create(s, job, &card) {
        note!("일 #{job} 의 카드를 내지 못했어요: {why}");
    }
}

/// 위의 카드에서 첫째 단추를 눌렀다 → 답에 더할 칸.
pub fn picked(app: &A, card: &Row) -> Result<Value, Bad> {
    let (s, job) = (&app.store, card.i("job_id"));
    let then = card.json("more")["then"].clone();
    if let Some(url) = then["open"].as_str().filter(|u| web(u)) {
        os::open(url).map_err(|_| Bad::new(500, "로그인 화면을 열지 못했어요."))?;
        let options = json!([
            {"label": "이어 하기", "does": "로그인을 마쳤으면 멈춘 데서 이어서 해요."},
            {"label": "그만두기", "does": "이 일은 여기서 끝내요."},
        ]);
        ask(s, job, "로그인을 마쳤나요?", &options, "login", json!({"go": true}));
        return Ok(json!({"opened": true}));
    }
    if then["go"] == true {
        work::say(app, job, "필요하다고 한 로그인을 마쳤어. 멈춘 데서 이어서 끝까지 해 줘.").map_err(|why| Bad::new(409, why))?;
        return Ok(json!({"continued": true}));
    }
    let capped = levels::facts(s, s.job(job).as_ref()).capped;
    schedule::by_card(app, st(&then["text"]), st(&then["when"]), threads::of(s, "job", job), capped)
}

// ---------------------------------------------------------------- 맡기기와 묻기
fn hand_out(app: &A, j: &Row, all: Vec<(Option<i64>, String)>) {
    let (s, id) = (&app.store, j.i("id"));
    let (mut kids, mut waits, mut left) = (vec![], vec![], vec![]);
    for (n, (to, q)) in all.into_iter().enumerate() {
        let near = |t: i64| t != id && s.job(t).is_some() && threads::of(s, "job", t).is_some_and(|x| threads::of(s, "job", id) == Some(x));
        match to {
            _ if n >= MOST => left.push(q),
            Some(t) if !near(t) => left.push(q),
            Some(t) => waits.push(json!({"to": t, "q": q})),
            None => match kid(app, j, &format!("{q}\n\n끝나면 맡긴 일이 이어받도록 결과를 짧고 분명하게 적어 줘."), &q) {
                Ok(k) => kids.push(k),
                Err(why) => left.push(format!("{q} ({why})")),
            },
        }
    }
    if !left.is_empty() {
        s.note_quiet(id, &format!("더 나눠 맡기지 않았어요: {}", left.iter().map(|q| head(q, 60)).collect::<Vec<_>>().join(" / ")));
    }
    if !kids.is_empty() || !waits.is_empty() {
        s.set(&key(id), json!({"kids": kids, "waits": waits}));
    }
}

fn kid(app: &A, j: &Row, text: &str, q: &str) -> Result<Value, String> {
    let none = Value::Null;
    let made = Turn { app, job: j, d: &none }.hand_down(&one_line(&head(text, 4000))).map_err(|b| b.msg)?;
    let Some(job) = made.first() else { return Err("일로 나뉘지 않음".into()) };
    tell(app, j.i("id"), &format!("'{}'에서 하위 일을 맡겼어요: {}", head(j.s("title"), 40), head(q, 80)), Value::Null);
    Ok(json!({"job": job, "q": q}))
}

/// 물음은 그 일이 끝난 뒤에 보내고, 맡긴 것이 모두 끝나면 결과를 돌려준다. 실패하거나 취소한 것도 돌아가게 때마다 본다.
pub fn tick(app: &A) {
    let open = app.store.q("SELECT substr(k,6) AS id FROM kv WHERE k>='left:' AND k<'left;'", []);
    open.iter().filter_map(|r| r.s("id").parse().ok()).for_each(|id| look(app, id));
}

fn look(app: &A, id: i64) {
    let s = &app.store;
    let mut rec = s.get(&key(id));
    let Some(j) = s.job(id) else { return s.del(&key(id)) };
    let ready = |w: &Value| s.job(int(&w["to"])).is_none_or(|t| over(&t));
    let (now, later): (Vec<Value>, Vec<Value>) = rec["waits"].as_array().cloned().unwrap_or_default().into_iter().partition(ready);
    let mut kids = rec["kids"].as_array().cloned().unwrap_or_default();
    if !now.is_empty() {
        kids.extend(now.iter().filter_map(|w| kid(app, &j, &question(s, int(&w["to"]), st(&w["q"])), st(&w["q"])).ok()));
        (rec["kids"], rec["waits"]) = (json!(kids), json!(later));
        s.set(&key(id), rec);
        return;
    }
    let ended = |k: &Value| s.job(int(&k["job"])).is_none_or(|k| over(&k));
    if !later.is_empty() || !kids.iter().all(ended) {
        return;
    }
    s.del(&key(id));
    let back = format!(
        "[맡긴 하위 일과 물음의 결과]\n{}\n\n위 결과를 받아 원래 일을 이어서 마무리해 줘.",
        kids.iter().map(|k| told(s, k)).collect::<Vec<_>>().join("\n")
    );
    if !kids.is_empty() && j.s("status") != "canceled" && work::say(app, id, &back).is_err() {
        tell(app, id, &back, Value::Null); // 이어 할 수 없으면 스레드에라도 남긴다
    }
}

fn question(s: &Store, to: i64, q: &str) -> String {
    let t = s.job(to).unwrap_or_default();
    format!(
        "같은 스레드의 다른 일이 물었어. 아무것도 고치지 말고, 일 #{to} '{}'의 결과를 바탕으로 답만 해 줘.\n물음: {q}\n\n[그 일의 결과]\n{}",
        t.s("title"),
        head(result(&t), 3000)
    )
}

fn result(j: &Row) -> &str {
    ["result_text", "summary", "error"].into_iter().map(|k| j.s(k)).find(|t| !t.is_empty()).unwrap_or("")
}

fn told(s: &Store, kid: &Value) -> String {
    let j = s.job(int(&kid["job"])).unwrap_or_default();
    let how = match j.s("status") {
        "done" => "",
        "canceled" => " (취소됨)",
        _ => " (끝내지 못함)",
    };
    format!("- {}{how}\n{}", head(st(&kid["q"]), 80), head(result(&j), BACK))
}
