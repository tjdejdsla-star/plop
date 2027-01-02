//! 고르는 카드. 일하던 AI 가 갈림길에서 물음 한 줄과 보기 2~4개를 내면 확인 카드(asks, 종류 "고르기") 한 장이 된다.
//! 선택 사항은 추천대로 진행하고 필수 질문은 답을 받은 뒤 이어 간다.
mod carry;
pub mod pics;
mod required;
mod routes;

use crate::lastask;
use crate::prelude::*;
use crate::store::NewAsk;
use crate::threads::text::rx;
use regex::Regex;
use std::sync::LazyLock;

pub use carry::{carry_on, is_active, keep, lead, open_in, question, said_in_thread};
pub use required::{asked, direct, exact, reading, required, settle, visible, waiting_for_reply};
pub use routes::answer_card;

pub const PIECE: Piece = Piece { name: "choice", routes: routes::add, finished: carry::finished, every: 60, tick: carry::tick, ..Piece::NONE };

pub const KIND: &str = "고르기";
/// 멈춘 일의 카드를 내리며 남기는 말
pub const STOPPED: &str = "일을 멈춰서 내렸어요";
const LEFT: &str = "답이 없어 추천대로 두었어요";
const UNPICKED: &str = "고르지 않아 모두 그대로 두었어요";
const DROPPED: &str = "답이 없어 내렸어요";
/// 이만큼 답이 없으면 내려간다(추천대로 둔 채).
const TTL: f64 = 3.0 * 86400.0;
const MAX_OPTIONS: usize = 4;
/// 대화 AI 가 말을 읽고 받은 답(by)
pub const TALK: &str = "talk";

// 부탁한 일을 미루거나 그만두는 보기
rx!(PUT_OFF, r"^(?:나중에|다음에|미루|보류|그만|취소|중단|안\s*(?:할|하))");

// 하지 않는 쪽의 이름
rx!(
    NOT_DO,
    r"(?i)(?:지 (?:않기|않을래요|말기)|하지 (?:않아요|마세요)|안 (?:하기|함|해요|할래요)|나중에.*|다음에(?: .*)?|그만두기|거절(?:하기)?|^취소(?:하기)?|건너뛰기|넘어가기|괜찮아요|아니요?|그대로 두기)$|(?:no|not now|later|skip|cancel|decline|never mind)\b|(?:don.t|do not|leave|keep) "
);
/// 단추 하나에 드는 폭(라틴 글자가 1)
const BUTTON_WIDE: usize = 28;

pub fn is_choice(a: &Row) -> bool {
    a.s("kind") == KIND && a.json("more")["options"].is_array()
}

/// AI 가 낸 물음.
pub struct Question<'a> {
    pub q: &'a Value,
    pub options: &'a Value,
    pub rec: &'a Value,
    pub why: &'a Value,
    /// 되돌릴 수 없어 답을 받은 뒤에만 할 단계가 있다
    pub hold: bool,
    /// 어느 길로 왔는지: mcp(도구), line(결과 글의 한 줄), race(여러 AI 로 견주기), login·sched(agents/left.rs)
    pub via: &'static str,
    /// 견주는 묶음. 추천이 없고, 고르면 일에 잇지 않고 그 안을 원본에 넣는다
    pub race: Option<&'a str>,
    /// 첫째 보기를 고르면 일에 잇는 대신 plop 이 할 것(agents/left.rs). 추천이 없다
    pub then: Option<Value>,
}

impl<'a> Question<'a> {
    pub fn of(d: &'a Value, via: &'static str) -> Question<'a> {
        Question { q: &d["q"], options: &d["options"], rec: &d["rec"], why: &d["why"], hold: truthy(&d["hold"]), via, race: None, then: None }
    }
}

/// 마크다운 기호를 떼고 한 줄로, n 글자까지.
fn plain(v: &Value, n: usize) -> String {
    static MARK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)\*\*|`|^#+\s*|^>\s*").unwrap());
    let raw = match v {
        Value::String(s) => s.clone(),
        Value::Number(x) => x.to_string(),
        _ => String::new(),
    };
    let line = one_line(&MARK.replace_all(raw.trim(), ""));
    line.chars().take(n).collect::<String>().trim_end().to_string()
}

/// 다듬은 물음: (물음, 보기, 추천 번호, 까닭).
type Clean = (String, Vec<Value>, usize, String);

fn clean(d: &Question<'_>) -> Result<Clean, String> {
    let mut q = plain(d.q, 80);
    if q.is_empty() {
        return Err("q(질문 한 줄)가 비었어요.".into());
    }
    let mut options: Vec<Value> = vec![];
    for o in d.options.as_array().into_iter().flatten() {
        let label = plain(if o.is_string() { o } else { &o["label"] }, 40);
        if label.is_empty() || options.iter().any(|x| x["label"] == label.as_str()) {
            continue;
        }
        let does = plain(if truthy(&o["does"]) { &o["does"] } else { &o["description"] }, 120);
        let mut one = json!({"label": label, "does": does});
        if d.race.is_some() {
            one["job"] = o["job"].clone();
        }
        if let Some(place) = pics::keep(&o["pic"]) {
            one["pic"] = json!(place);
        }
        options.push(one);
    }
    if options.len() < 2 {
        return Err("보기(options)는 서로 다른 것으로 2개 이상이어야 해요.".into());
    }
    options.truncate(MAX_OPTIONS);
    let rec = usize::try_from(int(d.rec)).ok().filter(|r| *r < options.len()).unwrap_or(0);
    let goes = |i: &usize| !PUT_OFF.is_match(st(&options[*i]["label"]));
    let rec = if goes(&rec) { rec } else { (0..options.len()).find(goes).unwrap_or(rec) }; // 일을 나아가게 하는 보기를 추천한다
    if !q.ends_with(['?', '？']) {
        q = format!("{}?", q.trim_end_matches('.'));
    }
    Ok((q, options, rec, plain(d.why, 120)))
}

/// 암호나 인증 번호 등은 도구 허락으로 대신할 수 없다. 사용자에게 직접 끝냈는지 묻고 답을 일에 잇는다.
pub fn personal(s: &Store, j: &Row, what: &str) -> String {
    let d = json!({
        "q": format!("{} · 직접 마치셨나요?", head(what, 100)),
        "options": [{"label": "직접 했어요", "does": "현재 화면을 확인하고 이어 가요."},
                    {"label": "건너뛰기", "does": "이 단계는 실행하지 않아요."}],
        "why": "비밀번호와 인증 번호는 앱이나 사이트에서 직접 입력해 주세요.", "hold": true
    });
    if j.s("status") == "running" && j.s("kind") != "review" && create(s, j.i("id"), &Question::of(&d, "personal")).is_ok() {
        "사용자에게 직접 마쳤는지 물었다. 대신 실행하거나 비밀을 요청하지 않는다. 답이 오면 화면을 확인한 뒤 이어 간다.".into()
    } else {
        "직접 해야 하는 작업이다. 대신 실행하지 않는다.".into()
    }
}

/// 카드 한 장을 낸다. 같은 일에 같은 물음이 떠 있으면 그 번호를 준다.
pub fn create(s: &Store, job: i64, d: &Question<'_>) -> Result<i64, String> {
    let (q, options, rec, why) = clean(d)?;
    let faced = d.race.is_some() || d.then.is_some(); // 사람만 정할 수 있는 것
    if let Some(j) = s.job(job).filter(|j| !faced && lastask::on(s, j)) {
        return Ok(settled(s, &j, d, (&q, &options, rec)));
    }
    let _one = s.lock();
    let up = s.q("SELECT id, more FROM asks WHERE kind=? AND status='pending' AND job_id=?", (KIND, job));
    if let Some(a) = up.iter().find(|a| a.json("more")["say"] == q.as_str()) {
        return Ok(a.i("id"));
    }
    let label = |i: usize| st(&options[i]["label"]).to_string();
    let what: Vec<String> = options
        .iter()
        .enumerate()
        .map(|(i, o)| format!("{}. {}{}", i + 1, st(&o["label"]), if truthy(&o["does"]) { format!(" · {}", st(&o["does"])) } else { String::new() }))
        .collect();
    // 허용·거절 두 단추만 있는 화면에서도 뜻이 맞게 한다
    let mut more = json!({"say": q, "options": options, "rec": rec, "hold": d.hold, "via": d.via,
        "yes_label": label(rec).chars().take(12).collect::<String>(), "no_label": "고르지 않기"});
    if let Some(group) = d.race {
        (more["rec"], more["race"]) = (Value::Null, json!(group));
    }
    if let Some(then) = &d.then {
        (more["rec"], more["then"]) = (Value::Null, then.clone());
    }
    let id = s.add_ask(NewAsk {
        kind: KIND.into(),
        title: q.clone(),
        what: what.join("\n"),
        from: s.job(job).map_or("plop".into(), |j| j.s("title").to_string()),
        job: Some(job),
        blocking: false,
        timeout: (faced || !d.hold).then_some(TTL),
        why: (!why.is_empty()).then_some(why),
        more,
        ..NewAsk::default()
    });
    if d.race.is_none() && d.then.is_none() {
        s.note_quiet(job, &format!("고르기 '{q}' 를 내 차례로 냈어요(추천: {}).", label(rec)));
    }
    Ok(id)
}

/// Super 로 맡긴 일은 묻지 않고 추천대로 정한다. 되돌릴 수 없는 단계는 마지막 카드로 미룬다. 어느 쪽이든 카드 없이 한 줄만 남긴다.
fn settled(s: &Store, j: &Row, d: &Question<'_>, (q, options, rec): (&str, &[Value], usize)) -> i64 {
    let (id, pick, does) = (j.i("id"), st(&options[rec]["label"]), st(&options[rec]["does"]));
    s.note_quiet(id, &lastask::choose(s, j, q, pick, does, d.hold));
    let more = json!({"say": q, "options": options, "rec": rec, "hold": d.hold, "via": d.via, "auto": true});
    let note = if d.hold { lastask::NOTE } else { "추천대로 정했어요" };
    s.ins(
        "INSERT INTO asks(job_id,kind,title,what,frm,mac,blocking,status,note,created,decided,more) VALUES(?,?,?,?,?,0,0,'expired',?,?,?,?)",
        rusqlite::params![id, KIND, q, pick, j.s("title"), note, now(), now(), more.to_string()],
    )
}

/// 묻지 않고 정한 물음에 AI 가 받는 답.
fn auto(m: &Value) -> Value {
    let mut out = json!({"rec": m["rec"], "q": m["say"], "options": m["options"]});
    if truthy(&m["hold"]) {
        (out["status"], out["say"]) = (json!("held"), json!("이 단계는 하지 말고 나머지를 끝까지 한다. 일이 끝난 뒤 사용자에게 여쭌다."));
    } else {
        (out["status"], out["say"]) = (json!("answered"), json!("묻지 않고 추천대로 정했다. 이대로 끝까지 한다."));
        (out["pick"], out["label"]) = (m["rec"].clone(), m["options"][int(&m["rec"]) as usize]["label"].clone());
    }
    out
}

/// 카드의 지금 모습. AI 가 보는 것이면 `seen` 으로 "받아 갔다" 고 적는다.
pub fn state(s: &Store, id: i64, seen: bool) -> Value {
    let Some(a) = s.ask(id).filter(is_choice) else { return json!({"status": "none"}) };
    let m = a.json("more");
    if m["auto"] == true {
        return auto(&m);
    }
    let status = if ["pending", "answered", "expired"].contains(&a.s("status")) { a.s("status") } else { "expired" };
    let mut out = json!({"status": status, "rec": m["rec"], "q": m["say"], "options": m["options"]});
    if status == "answered" {
        if let Some(i) = m["picked"].as_u64() {
            out["pick"] = json!(i);
            out["label"] = m["options"][i as usize]["label"].clone();
        }
        if truthy(&m["words"]) {
            out["words"] = m["words"].clone();
        }
        if seen && !truthy(&m["acked"]) {
            set_more(s, id, json!({"acked": now()}));
        }
    }
    out
}

fn set_more(s: &Store, id: i64, part: Value) {
    let _one = s.lock();
    let Some(mut m) = s.ask(id).map(|a| a.json("more")) else { return };
    for (k, v) in part.as_object().into_iter().flatten() {
        m[k] = v.clone();
    }
    s.x("UPDATE asks SET more=? WHERE id=?", (m.to_string(), id));
}

/// 사람의 답: 보기 번호 또는 보기 밖의 말.
pub enum Reply<'a> {
    Pick(usize),
    Words(&'a str),
}

/// 답을 적는다. 이미 닫힌 카드면 false.
pub fn answer(s: &Store, id: i64, reply: &Reply<'_>, by: &str) -> bool {
    answer_with(s, id, reply, by, "")
}

/// said: 대화로 답했을 때 그 말 전체. 답과 함께 한 말을 일이 알게 한다.
fn answer_with(s: &Store, id: i64, reply: &Reply<'_>, by: &str, said: &str) -> bool {
    let label;
    let job;
    {
        let _one = s.lock();
        let Some(a) = s.ask(id).filter(|a| is_choice(a) && a.s("status") == "pending") else { return false };
        job = a.oi("job_id");
        let mut m = a.json("more");
        m["by"] = json!(by);
        match reply {
            Reply::Pick(i) => {
                label = st(&m["options"][*i]["label"]).to_string();
                m["picked"] = json!(i);
            }
            Reply::Words(w) => {
                label = plain(&json!(w), 500);
                if !visible(&label) {
                    return false;
                }
                m["words"] = json!(label);
            }
        }
        if visible(said) {
            m["said"] = json!(plain(&json!(said), 1000));
        }
        if by == "thread" {
            m["carried"] = json!(now()); // 줄에서 이어 시킨 말에는 이미 물음과 답이 들어 있다
        } else if let Some(j) = job.filter(|_| required(&m)).and_then(|j| s.job(j)).filter(|j| matches!(j.s("status"), "running" | "queued")) {
            // 일꾼이 다시 자리를 잡기 전에 물음과 답을 함께 저장한다.
            let words = carry::followup_text(&m);
            let prior = j.s("followup");
            let follow = if prior.is_empty() { words } else { format!("{prior}\n\n{words}") };
            s.update_job_quiet(j.i("id"), json!({"followup": follow}));
            m["carried"] = json!(now());
        }
        let note: String = label.chars().take(200).collect();
        s.x("UPDATE asks SET status='answered', note=?, decided=?, more=? WHERE id=?", (note, now(), m.to_string(), id));
        if let Some(j) = job {
            s.note_quiet(j, &format!("고름 '{}': {label}", st(&m["say"])));
        }
    }
    cleared(s, id);
    true
}

/// 답 없이 내린다.
pub fn drop_card(s: &Store, id: i64, why: &str) -> bool {
    {
        let _one = s.lock();
        let Some(a) = s.ask(id).filter(|a| is_choice(a) && a.s("status") == "pending") else { return false };
        s.x("UPDATE asks SET status='expired', note=?, decided=? WHERE id=?", (why, now(), id));
        if let Some(j) = a.oi("job_id") {
            s.note_quiet(j, &format!("고르기 '{}': {why}.", st(&a.json("more")["say"])));
        }
    }
    cleared(s, id);
    true
}

fn cleared(s: &Store, id: i64) {
    s.changed();
    s.notify("clear", "", "", json!({"nids": [format!("ask-{id}")]}));
}

/// 할지 말지만 묻는 보기 둘이면 (하는 것, 하지 않는 것)의 번호. 번호를 골라 정하는 대신 단추 둘로 바로 답한다.
/// 하지 않기를 추천했거나 열어 볼 것이 있거나 이름이 단추에 다 들지 않으면 고르기 그대로.
fn yes_no(m: &Value) -> Option<(usize, usize)> {
    let options = m["options"].as_array().filter(|o| o.len() == 2)?;
    let names: Vec<&str> = options.iter().map(|o| st(&o["label"]).trim()).collect();
    // 라틴 글자 이름은 첫머리의 낱말로만 안다("Notes app" 은 하는 쪽이다)
    let not = |t: &str| NOT_DO.find(t).is_some_and(|m| m.start() == 0 || !t.is_ascii());
    let no = match (not(names[0]), not(names[1])) {
        (true, false) => 0,
        (false, true) => 1,
        _ => return None,
    };
    let wide = |t: &str| t.chars().map(|c| if c.is_ascii() { 1 } else { 2 }).sum::<usize>() > BUTTON_WIDE;
    let plain = no as i64 != int(&m["rec"]) && options.iter().all(|o| !truthy(&o["pic"]) && o["job"].is_null()) && !names.into_iter().any(wide);
    plain.then_some((1 - no, no))
}

/// 스레드의 내 차례 카드(need) 모양.
pub fn need_of(a: &Row) -> Value {
    let m = a.json("more");
    let rec = m["rec"].as_i64();
    let acts: Vec<Value> = m["options"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
        .map(|(i, o)| {
            let mut act = json!({"id": format!("o{i}"), "label": o["label"]});
            if truthy(&o["does"]) {
                act["sub"] = o["does"].clone();
            }
            if Some(i as i64) == rec {
                act["rec"] = json!(true);
            }
            if !o["job"].is_null() {
                act["job"] = o["job"].clone(); // 고르기 앞에 그 결과를 열어 본다
            }
            if let Some(pic) = pics::of(a.i("id"), i, o) {
                act["pic"] = pic;
            }
            act["call"] = json!({"path": format!("/ask/{}", a.i("id")), "body": {"pick": i}});
            act
        })
        .collect();
    let text = if truthy(&m["say"]) { m["say"].clone() } else { json!(a.s("title")) };
    if let Some((go, no)) = yes_no(&m) {
        let note = [a.s("why"), st(&acts[go]["sub"])].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" ");
        let button = |i: usize| json!({"id": acts[i]["id"], "label": acts[i]["label"], "call": acts[i]["call"]});
        return json!({"kind": "ask", "text": text, "note": if note.is_empty() { Value::Null } else { json!(note) }, "acts": [button(go), button(no)],
            "ref": format!("ask:{}", a.i("id")), "step": KIND, "job": a.v("job_id")});
    }
    let look = pics::look(&acts);
    let mut need = json!({"kind": "ask", "form": "choose", "text": text, "note": a.v("why"), "acts": acts,
        "ref": format!("ask:{}", a.i("id")), "step": KIND, "job": a.v("job_id")});
    if let Some(look) = look {
        need["look"] = json!(look);
    }
    need
}

/// 답한 물음에서 사람이 고른 이름이나 적은 말.
pub fn picked(a: &Row) -> String {
    let m = a.json("more");
    let label = m["picked"].as_u64().and_then(|i| m["options"][i as usize]["label"].as_str()).map(String::from);
    label.unwrap_or_else(|| plain(&m["words"], 200))
}

/// 물음의 보기를 번호 붙은 줄로. 대화 AI 가 "2번"이 무엇인지 안다.
pub fn rows(a: &Row) -> Vec<String> {
    let m = a.json("more");
    let line = |(i, o): (usize, &Value)| {
        let does = if truthy(&o["does"]) { format!(" - {}", st(&o["does"])) } else { String::new() };
        format!("{}. {}{does}{}", i + 1, st(&o["label"]), if m["rec"].as_u64() == Some(i as u64) { " (추천)" } else { "" })
    };
    m["options"].as_array().into_iter().flatten().enumerate().map(line).collect()
}

/// 이 일들에 떠 있는 고르는 카드(오래된 것부터).
pub fn pending_for(s: &Store, jobs: &[i64]) -> Vec<Row> {
    let mut rows: Vec<Row> = jobs
        .iter()
        .flat_map(|j| s.q("SELECT * FROM asks WHERE kind=? AND status='pending' AND job_id=? AND (expires IS NULL OR expires>?)", (KIND, j, now())))
        .collect();
    rows.sort_by_key(|r| r.i("id"));
    rows
}

/// 스레드에 남는 "물음 · 고른 것" 줄. 사람이 고른 것만 내 말(pick)로 보이고, 답이 없어 내려간 것은 추천대로 뒀다고 적는다.
/// 스레드에 글로 답한 것은 그 글이 이미 보이고, 멈춘 일의 카드는 아무것도 고르지 않은 것이라 뺀다.
pub fn lines(s: &Store, jobs: &[i64]) -> Vec<Value> {
    let closed = |j| {
        s.q(
            "SELECT a.*, COALESCE(NULLIF(j.parent,0),a.job_id) AS top_job FROM asks a LEFT JOIN jobs j ON j.id=a.job_id
         WHERE a.kind=? AND a.job_id=? AND a.status IN ('answered','expired')",
            (KIND, j),
        )
    };
    let line = |a: Row| {
        let m = a.json("more");
        let label = m["picked"].as_u64().map(|i| st(&m["options"][i as usize]["label"]).to_string());
        // 대화로 한 답은 내 말이 이미 위에 있어, 무엇으로 정했는지만 한 줄로 남긴다
        let told = (m["by"] == TALK).then(|| plain(&m["words"], 40)).filter(|w| !w.is_empty());
        let chose = json!(label.clone().or(told));
        let (got, pick) = match label {
            Some(l) => (l.clone(), format!("{l} 선택")),
            None if a.s("status") == "answered" => (plain(&m["words"], 40), plain(&m["words"], 40)),
            None => (if !no_advice(&m) { "추천대로 둠" } else { "고르지 않음" }.into(), String::new()),
        };
        let q = plain(&m["say"], 28);
        let at = a.of("decided").unwrap_or_else(|| a.f("created"));
        let mut item =
            json!({"kind": "answer", "t": format!("{q} · {got}"), "q": q, "pick": pick, "chose": chose, "at": at, "ref": format!("ask:{}", a.i("id"))});
        // 필수 답을 받고 이어 간 차례는 답을 기다리며 나눈 대화와 답 뒤에 놓는다.
        if required(&m) && a.s("status") == "answered" {
            item["amends"] = json!(a.i("top_job"));
        }
        item
    };
    let shown = |a: &Row| is_choice(a) && a.json("more")["auto"] != true && a.json("more")["by"] != "thread" && a.s("note") != STOPPED;
    jobs.iter().flat_map(closed).filter(shown).map(line).collect()
}

/// 추천이 없는 카드인가: 답이 없을 때 추천대로 두었다고 하지 않는다.
fn no_advice(m: &Value) -> bool {
    m["via"] == "personal" || !m["race"].is_null() || !m["then"].is_null()
}

/// 답 없이 내리는 카드에 남기는 말.
fn unpicked(m: &Value) -> &'static str {
    if m["hold"] == true {
        return DROPPED;
    }
    match (m["race"].is_null(), m["then"].is_null()) {
        (false, _) => UNPICKED,
        (_, false) => DROPPED,
        _ => LEFT,
    }
}

/// 화면의 확인 카드에 더 보일 칸: 단추 이름, 시작 전 카드의 네 줄, 곁에 붙는 한마디.
pub fn card_extra(more: &Value) -> Vec<(String, Value)> {
    let short = |v: &Value, n: usize| st(v).trim().chars().take(n).collect::<String>();
    let mut out = vec![];
    if let Some(l) = more["fix_label"].as_str().filter(|s| !s.is_empty()) {
        out.push(("fix_label".to_string(), json!(short(&json!(l), 12))));
    }
    let rows: Vec<Value> = more["brief"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|r| truthy(&r["v"]))
        .take(5)
        .map(|r| json!({"k": short(&r["k"], 12), "v": short(&r["v"], 110)}))
        .collect();
    if !rows.is_empty() {
        out.push(("brief".into(), json!(rows)));
    }
    if truthy(&more["side"]["text"]) {
        out.push(("side".into(), json!({"near": truthy(&more["side"]["near"]), "text": short(&more["side"]["text"], 80)})));
    }
    for k in ["yes_label", "no_label"] {
        if let Some(l) = more[k].as_str().filter(|s| !s.trim().is_empty()) {
            out.push((k.into(), json!(short(&json!(l), 12))));
        }
    }
    out
}

#[cfg(test)]
mod tests;
