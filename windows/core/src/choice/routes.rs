//! 카드를 내고(gate), 보고(gate, 화면), 답하는(화면) 주소.
use super::*;
use crate::agents::left;
use crate::talk::race;
use carry::{carry_on, is_active};

pub fn add(r: &mut Router) {
    r.post("/internal/choice", make);
    r.get("/internal/choice/{n}", look);
    r.get("/choices", list);
    r.get("/ask/{n}/pic/{n}", pics::file_of);
    r.get("/ask/{n}/pic/{n}/thumb", pics::thumb);
}

fn make(app: &A, rq: &Rq) -> Res {
    let d = rq.json()?;
    let Some(job) = d["job_id"].as_i64().filter(|j| app.store.job(*j).is_some()) else { return bad(400, "job_id 가 필요해요.") };
    let id = create(&app.store, job, &Question::of(&d, "mcp")).map_err(|m| Bad::new(400, m))?;
    if crate::choice::waiting_for_reply(&app.store, job) {
        crate::work::hold::for_reply(app, job);
    }
    let mut out = state(&app.store, id, false);
    out["id"] = json!(id);
    Ok(out.into())
}

fn look(app: &A, rq: &Rq) -> Res {
    Ok(state(&app.store, rq.n(0), true).into())
}

fn list(app: &A, rq: &Rq) -> Res {
    let only = if rq.q_on("all") { "" } else { "AND status='pending'" };
    let rows = app.store.q(&format!("SELECT * FROM asks WHERE kind=? {only} ORDER BY id DESC LIMIT 50"), [KIND]);
    let items: Vec<Value> = rows
        .iter()
        .map(|a| {
            let mut v = state(&app.store, a.i("id"), false);
            v["id"] = json!(a.i("id"));
            v["job"] = a.v("job_id").clone();
            v["need"] = if a.s("status") == "pending" { need_of(a) } else { Value::Null };
            v
        })
        .collect();
    Ok(json!({"items": items}).into())
}

/// 카드에 적은 글이 보기 그대로가 아니면 그 스레드에 한 말로 받아 대화 AI 가 읽는다. 답으로 읽힐 때까지 카드는 남는다.
fn read(app: &A, a: &Row, words: &str) -> Res {
    let Some(thread) = required::thread_of(&app.store, a.i("job_id")) else { return bad(409, "이미 답했거나 없는 질문이에요.") };
    let out = crate::talk::answer(app, thread, a.i("id"), words)?;
    Ok(json!({"ok": true, "reading": true, "say": "답을 읽고 있어요. 정해진 답이면 바로 이어서 할게요.", "thread": thread, "talk": out["talk"]}).into())
}

/// POST /ask/N 의 고르는 카드 쪽: {pick} 보기 번호, {text} 보기 밖의 말, {allow} 옛 두 단추(추천, 고르지 않기).
pub fn answer_card(app: &A, a: &Row, d: &Value) -> Res {
    let s = &app.store;
    let id = a.i("id");
    if a.of("expires").is_some_and(|e| now() >= e) {
        drop_card(s, id, unpicked(&a.json("more")));
        return bad(409, "이미 끝난 질문이에요.");
    }
    let picks = !matches!(d["pick"], Value::Null) && !d["pick"].is_i64();
    if a.s("status") != "pending" && !picks && d["allow"].as_bool() != Some(false) {
        return bad(409, "이미 답했거나 없는 질문이에요.");
    }
    let m = a.json("more");
    let count = m["options"].as_array().map_or(0, Vec::len);
    let words = d["text"].as_str().map(str::trim).filter(|t| !t.is_empty());
    let invalid = words.map_or(d.get("text").is_some() && d["allow"] != false, |w| !visible(w));
    if d["pick"].is_null() && invalid {
        return bad(400, "답을 적거나 보기를 골라 주세요.");
    }
    if let Some(group) = m["race"].as_str() {
        return raced(app, id, group, &m, d);
    }
    if m["via"] == "personal" && d["allow"] == true && d["pick"].is_null() && words.is_none() {
        return bad(400, "카드를 열어 직접 골라 주세요.");
    }
    let pick = match (&d["pick"], words, d["allow"].as_bool()) {
        (Value::Null, None, Some(false)) => {
            if required(&m) && is_active(s, a.i("job_id")) {
                return bad(400, "답을 적거나 보기를 골라 주세요.");
            }
            if !drop_card(s, id, if m["then"].is_null() && m["hold"] != true { "고르지 않아 추천대로 두었어요" } else { "하지 않기로 했어요" })
            {
                return bad(409, "이미 답한 질문이에요.");
            }
            return Ok(json!({"ok": true, "picked": null}).into());
        }
        (Value::Null, None, Some(true)) => Some(int(&m["rec"])),
        (Value::Null, None, None) => return bad(400, "답을 적거나 보기를 골라 주세요."),
        (Value::Null, Some(w), _) if required(&m) => match exact(&m, w) {
            Some(i) => Some(i as i64),
            None if required::by_words(&m) => return read(app, a, w),
            None => return bad(400, "보기에서 골라 주세요."),
        },
        (Value::Null, Some(_), _) => None,
        (p, ..) => match p.as_i64() {
            Some(i) => Some(i),
            None => return bad(400, "pick 은 보기 번호(0부터)여야 해요."),
        },
    };
    let reply = match pick {
        Some(i) if i < 0 || i as usize >= count => return bad(400, format!("pick 은 0부터 {} 사이 번호여야 해요.", count.saturating_sub(1))),
        Some(i) => Reply::Pick(i as usize),
        None => Reply::Words(words.unwrap_or_default()),
    };
    if !answer(s, id, &reply, "card") {
        return bad(409, "이미 답했거나 없는 질문이에요.");
    }
    if pick == Some(0) && !m["then"].is_null() {
        let mut out = left::picked(app, a)?;
        (out["ok"], out["picked"], out["label"]) = (json!(true), json!(0), m["options"][0]["label"].clone());
        return Ok(out.into());
    }
    let continued = carry_on(app, id);
    crate::work::kick(app);
    let label = pick.map(|i| m["options"][i as usize]["label"].clone());
    let running = a.oi("job_id").is_some_and(|j| is_active(s, j));
    Ok(json!({"ok": true, "picked": pick, "label": label, "continued": continued, "running": running}).into())
}

/// 여러 AI 가 한 것 가운데 고른 답: 그 안을 원본에 넣는다. 고르지 않으면 모두 제자리에 둔다.
fn raced(app: &A, id: i64, group: &str, m: &Value, d: &Value) -> Res {
    let s = &app.store;
    let Some(option) = d["pick"].as_u64().and_then(|i| m["options"].get(i as usize)) else {
        if d["allow"] != false {
            return bad(400, "비교한 결과 중 하나를 골라 주세요.");
        }
        drop_card(s, id, UNPICKED);
        race::leave_all(s, group);
        return Ok(json!({"ok": true, "picked": null}).into());
    };
    let job = int(&option["job"]);
    crate::site::still(app, job)?;
    if !answer(s, id, &Reply::Pick(int(&d["pick"]) as usize), "card") {
        return bad(409, "이미 답했거나 없는 질문이에요.");
    }
    let mut out = race::pick(app, group, job)?;
    (out["pick"], out["label"]) = (d["pick"].clone(), option["label"].clone());
    Ok(out.into())
}
