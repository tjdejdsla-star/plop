//! 일이 결과 끝에 적어 plop 에 청하는 줄(server/aiflow.py, server/jobctl.py 의 로그인, prompts/work.md 의 [plop 에 청하기]).
//!   로그인: 주소 | 무엇에      → 로그인 화면을 열어 주고, 마치면 이어 하게 하는 카드
//!   예약: 언제 | 무엇         → 만들지 묻는 카드
//!   맡기기: 무엇 | 까닭              → 하위 일
//!   묻기: #일 번호 | 물음 | 까닭      → 같은 스레드의 그 일이 한 것을 바탕으로 답하는 일
//! 하위 일과 물음은 모두 끝나면 결과를 모아 맡긴 일에 돌려준다.
//!
//! 도구(tools.rs)를 붙일 수 없는 AI 도 쓰는 길이라, 권한과 횟수는 도구와 같은 곳에서 막는다.
use super::over;
use super::tools::Turn;
use crate::choice::{self, Question};
use crate::permissions::levels;
use crate::prelude::*;
use crate::result::lines;
use crate::site::rec::owner;
use crate::store::Finish;
use crate::talk::tell;
use crate::{lastask, os, schedule, threads, work};

/// 한 일이 끝에 적은 것 가운데 받아 주는 수. 넘는 것은 기록에만 남긴다
const MOST: usize = 3;
/// 돌려줄 때 하위 일 하나의 결과에서 옮기는 글자 수
const LONG: usize = 2500;
/// 결과를 돌려주는 말의 첫머리. 사람이 이어 한 말과 가른다
pub(crate) const BACK: &str = "[맡긴 하위 일과 물음의 결과]";

/// 맡기기나 묻기 한 줄.
struct Hand {
    /// 물을 일. 맡기기면 없다
    to: Option<i64>,
    q: String,
    why: String,
}

/// 답을 기다리는 일의 기록 {"kids": [{job, q}], "waits": [{to, q, why}]}.
fn key(job: i64) -> String {
    format!("left:{job}")
}

pub fn finished(app: &A, j: &Row, f: &Finish) {
    let Some(text) = f.text.as_deref().filter(|_| j.s("kind") != "review") else { return };
    // Super 는 따로 묻지 않는다. 로그인은 '내가 할 일'과 마지막 카드에, 예약은 마지막 카드에 담긴다(lastask)
    let once = lastask::on(&app.store, j);
    if let Some(line) = lines::last(text, "로그인").filter(|_| !once) {
        login(&app.store, j.i("id"), &line);
    }
    for line in lines::all(text, "예약").iter().take(MOST) {
        book(&app.store, j, line, once);
    }
    let kids = lines::all(text, "맡기기").into_iter().map(|l| {
        let [q, why] = lines::columns::<2>(&l);
        Hand { to: None, q, why }
    });
    let asks = lines::all(text, "묻기").into_iter().filter_map(|l| {
        let [to, q, why] = lines::columns::<3>(&l);
        Some(Hand { to: Some(to.trim_start_matches('#').trim().parse().ok()?), q, why })
    });
    let all: Vec<Hand> = kids.chain(asks).filter(|h| h.q.chars().count() >= 4).collect();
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
pub(crate) fn web(url: &str) -> bool {
    let rest = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://"));
    url.len() <= 500 && rest.is_some_and(|r| !r.is_empty()) && !url.contains(|c: char| c.is_whitespace() || c.is_control() || "\"'<>`".contains(c))
}

/// 이름만 보고 엉뚱한 곳에 로그인하지 않게 카드에 보일 사이트 주소. 앞에 붙은 "아이디@"는 속이는 데 쓰여 뗀다.
pub(crate) fn host(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    let site = rest.split(['/', '?', '#', '\\']).next().unwrap_or(rest);
    site.rsplit('@').next().unwrap_or(site)
}

// ---------------------------------------------------------------- 예약
fn book(s: &Store, j: &Row, line: &str, once: bool) {
    let job = j.i("id");
    let [when, what] = lines::columns::<2>(line);
    if what.is_empty() || !schedule::reads_when(&when) {
        s.note_quiet(job, &format!("예약을 청했지만 언제 무엇을 할지 알아듣지 못했어요: {}", head(line, 60)));
        return;
    }
    if once {
        return lastask::book(s, j, &when, &what);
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
fn hand_out(app: &A, j: &Row, all: Vec<Hand>) {
    let (s, id) = (&app.store, j.i("id"));
    let (mut kids, mut waits, mut left) = (vec![], vec![], vec![]);
    for (n, Hand { to, q, why }) in all.into_iter().enumerate() {
        let near = |t: i64| t != id && s.job(t).is_some() && threads::of(s, "job", t).is_some_and(|x| threads::of(s, "job", id) == Some(x));
        match to {
            _ if n >= MOST => left.push(q),
            Some(t) if !near(t) => left.push(q),
            Some(t) => waits.push(json!({"to": t, "q": q, "why": why})),
            None => match kid(app, j, &format!("{q}\n\n{}", threads::handed::SHORT), &q, &json!({"why": why})) {
                Ok(k) => kids.push(k),
                Err(wrong) => left.push(format!("{q} ({wrong})")),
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

fn kid(app: &A, j: &Row, text: &str, q: &str, why: &Value) -> Result<Value, String> {
    let made = Turn { app, job: j, d: why }.hand_down(&one_line(&head(text, 4000))).map_err(|b| b.msg)?;
    let Some(job) = made.first() else { return Err("일로 나뉘지 않음".into()) };
    let place = |id: i64| threads::of(&app.store, "job", id);
    // 같은 스레드에는 맡긴 말의 말풍선이 이미 있다
    if place(*job) != place(j.i("id")) {
        tell(app, j.i("id"), &format!("다른 스레드에 나눠 맡겼어요: {}", head(q, 80)), Value::Null);
    }
    Ok(json!({"job": job, "q": q}))
}

/// 물음은 그 일이 끝난 뒤에 보내고, 맡긴 것이 모두 끝나면 결과를 돌려준다. 실패하거나 취소한 것도 돌아가게 때마다 본다.
pub fn tick(app: &A) {
    let open = app.store.q("SELECT substr(k,6) AS id FROM kv WHERE k>='left:' AND k<'left;'", []);
    open.iter().filter_map(|r| r.s("id").parse().ok()).for_each(|id| look(app, id));
}

/// 이 일(나눈 일이면 큰 일)이 맡긴 것의 결과를 아직 기다리나.
pub(crate) fn waits(s: &Store, root: i64) -> bool {
    let open = s.q("SELECT substr(k,6) AS id FROM kv WHERE k>='left:' AND k<'left;'", []);
    open.iter().filter_map(|r| s.job(r.s("id").parse().ok()?)).any(|j| owner(&j) == root)
}

fn look(app: &A, id: i64) {
    let s = &app.store;
    let mut rec = s.get(&key(id));
    let Some(j) = s.job(id) else { return s.del(&key(id)) };
    let ready = |w: &Value| s.job(int(&w["to"])).is_none_or(|t| over(&t));
    let (now, later): (Vec<Value>, Vec<Value>) = rec["waits"].as_array().cloned().unwrap_or_default().into_iter().partition(ready);
    let mut kids = rec["kids"].as_array().cloned().unwrap_or_default();
    if !now.is_empty() {
        kids.extend(now.iter().filter_map(|w| kid(app, &j, &question(s, int(&w["to"]), st(&w["q"])), st(&w["q"]), w).ok()));
        (rec["kids"], rec["waits"]) = (json!(kids), json!(later));
        s.set(&key(id), rec);
        return;
    }
    let ended = |k: &Value| s.job(int(&k["job"])).is_none_or(|k| over(&k));
    if !later.is_empty() || !kids.iter().all(ended) {
        return;
    }
    s.del(&key(id));
    let got = format!("{BACK}\n{}", kids.iter().map(|k| told(s, k)).collect::<Vec<_>>().join("\n"));
    let back = format!("{got}\n\n위 결과를 받아 원래 일을 이어서 마무리해 줘.");
    if !kids.is_empty() && j.s("status") != "canceled" {
        // 사람이 한 말이 아니라서 단계의 이름을 따로 준다. 도는 중이면 끝난 뒤에 잇는다
        if work::carry_on(app, &j, &back, "맡긴 일의 결과를 받아 마무리하기") || work::say(app, id, &back).is_ok() {
            return;
        }
        tell(app, id, &got, Value::Null); // 이어 할 수 없으면 스레드에라도 남긴다
    }
    lastask::settle(app, owner(&j)); // 이어 할 것이 없으니 미뤄 둔 마지막 확인을 낸다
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
    format!("- {}{how}\n{}", head(st(&kid["q"]), 80), head(result(&j), LONG))
}
