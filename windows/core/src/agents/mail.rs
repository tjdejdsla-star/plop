//! 에이전트의 우편함: 이 PC 의 봇과 자동 스크립트가 사람에게 알리고, 묻고, 시킨 말을 받는다(server/docs/에이전트-붙이기.md).
//! 사람이 보고 답하는 쪽은 messages.rs 다.
use crate::addons;
use crate::http::Peer;
use crate::prelude::*;
use crate::store::NewMsg;

const KINDS: [&str; 4] = ["info", "report", "alert", "ask"];
const MOST: usize = 16_000;
/// 한 번에 답을 기다려 주는 시간(초)
const WAIT: i64 = 60;
/// 쓰는 중 표시가 남아 있는 시간(초)
const TYPING: f64 = 8.0;
/// plop 이 스스로 붙이는 알림 이름의 머리. 에이전트가 plop 의 알림을 바꿔치지 못하게 막는다
const OURS: [&str; 5] = ["msg-", "ask-", "done-", "mine-", "brief-"];

/// 부른 에이전트의 이름. 주소와 화면에 쓰이므로 짧은 영문만 받는다.
fn who<'a>(rq: &Rq, v: &'a Value) -> Result<&'a str, Bad> {
    let fits = |a: &&str| (1..=40).contains(&a.len()) && a.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    let Some(agent) = v.as_str().filter(fits) else { return bad(400, "agent 이름은 영문·숫자·-_ 로 40자까지예요.") };
    match rq.from {
        Peer::Local(_) => Ok(agent),
        Peer::Phone(_) => bad(401, pc!("에이전트는 이 PC 안에서만 붙을 수 있어요.")),
    }
}

/// 화면에 보일 이름. 보내지 않았으면 설정 파일의 agents 에 적은 것.
fn label(d: &Value, agent: &str) -> Option<String> {
    let c = conf::get();
    let given = [st(&d["label"]), st(&c["agents"][agent]["label"])].map(one_line);
    given.into_iter().find(|l| !l.is_empty()).map(|l| head(&l, 40))
}

/// 보낸 쪽이 붙인 알림 이름. 같은 이름의 새 알림이 앞의 것을 바꾼다.
fn nid(d: &Value) -> Option<String> {
    let fits = |n: &&str| {
        (1..=80).contains(&n.len()) && n.bytes().all(|b| b.is_ascii_alphanumeric() || b"._:-".contains(&b)) && !OURS.iter().any(|p| n.starts_with(p))
    };
    d["nid"].as_str().filter(fits).map(String::from)
}

fn send(app: &A, rq: &Rq) -> Res {
    let d = rq.json()?;
    let agent = who(rq, &d["agent"])?;
    let text = st(&d["text"]).trim();
    if text.is_empty() {
        return bad(400, "보낼 글(text)이 비어 있어요.");
    }
    let kind = KINDS.into_iter().find(|k| d["kind"] == *k).unwrap_or("info");
    let word = |v: &Value| head(&v.as_str().map_or_else(|| v.to_string(), String::from), 60);
    let options: Vec<String> = d["options"].as_array().into_iter().flatten().take(8).map(word).collect();
    let id = app.store.msg_send(NewMsg {
        agent: agent.into(),
        text: head(text, MOST),
        kind: kind.into(),
        wait: truthy(&d["wait"]) || !options.is_empty(),
        options: if options.is_empty() { Value::Null } else { json!(options) },
        ttl: d["ttl"].as_f64().filter(|t| *t > 0.0),
        label: label(&d, agent),
        reply_to: d["reply_to"].as_i64(),
        card: addons::clean_card(&d["card"]),
        quiet: truthy(&d["quiet"]) && ["info", "report"].contains(&kind),
        nid: nid(&d),
        ..NewMsg::default()
    });
    Ok(json!({"id": id}).into())
}

/// 기다림이 끝났다: 그 이름으로 보낸 알림을 거둔다.
fn settle(app: &A, rq: &Rq) -> Res {
    let d = rq.json()?;
    let agent = who(rq, &d["agent"])?;
    match nid(&d) {
        Some(nid) => Ok(json!({"settled": app.store.msg_settle(agent, &nid)}).into()),
        None => bad(400, "nid 가 필요해요."),
    }
}

fn reply(app: &A, rq: &Rq) -> Res {
    let id = rq.n(0);
    let Some(m) = app.store.one("SELECT agent FROM msgs WHERE id=? AND dir='in'", [id]) else { return bad(404, "그 말을 찾지 못했어요.") };
    who(rq, m.v("agent"))?;
    Ok(app.store.msg_answer(id, rq.q_int("wait", 0, 0, WAIT) as f64).into())
}

fn inbox(app: &A, rq: &Rq) -> Res {
    let asked = json!(rq.q("agent").unwrap_or(""));
    let agent = who(rq, &asked)?;
    let after = rq.q_int("after", 0, 0, i64::MAX);
    let msgs = app.store.msg_inbox(agent, after, rq.q_int("wait", 0, 0, WAIT) as f64);
    let next = msgs.last().map_or(json!(after), |m| m["id"].clone());
    Ok(json!({"msgs": msgs, "next": next}).into())
}

fn typing(app: &A, rq: &Rq) -> Res {
    let d = rq.json()?;
    let agent = who(rq, &d["agent"])?;
    let until = if d["on"] == json!(false) { 0.0 } else { now() + TYPING };
    app.store.agent_touch(agent, None);
    app.store.x("UPDATE agents SET typing=? WHERE id=?", (until, agent));
    app.store.changed();
    ok()
}

/// 화면에 빠른 단추로 보일 명령.
fn commands(app: &A, rq: &Rq) -> Res {
    let d = rq.json()?;
    let agent = who(rq, &d["agent"])?;
    let one = |c: &Value| {
        let cmd = head(&one_line(st(&c["cmd"])), 40);
        (!cmd.is_empty()).then(|| json!({"cmd": cmd, "desc": head(&one_line(st(&c["desc"])), 80)}))
    };
    let all: Vec<Value> = d["commands"].as_array().into_iter().flatten().filter_map(one).take(40).collect();
    app.store.agent_touch(agent, label(&d, agent).as_deref());
    app.store.x("UPDATE agents SET commands=? WHERE id=?", (json!(all).to_string(), agent));
    app.store.changed();
    ok()
}

/// 오늘 자료. 같은 날 다시 보내면 그 에이전트의 몫만 바뀐다.
fn day(app: &A, rq: &Rq) -> Res {
    let d = rq.json()?;
    let agent = who(rq, &d["agent"])?;
    let day = Some(st(&d["day"])).filter(|t| addons::is_day(t)).map_or_else(today, String::from);
    let data = addons::clean_today(&d);
    app.store.today_put(agent, &day, &data, label(&d, agent).as_deref());
    let mut kept: Vec<&String> = data.as_object().into_iter().flat_map(Map::keys).collect();
    kept.sort();
    Ok(json!({"ok": true, "day": day, "kept": kept}).into())
}

/// 모인 하루 자료를 돌려준다. ?day= 가 없으면 오늘.
fn whole_day(app: &A, rq: &Rq) -> Res {
    Ok(app.store.today_get(rq.q("day").filter(|d| addons::is_day(d))).into())
}

/// 옛 plop 에서 끝냈다고 표시한 마감. 새로 표시하는 자리는 없지만, 물어 가는 에이전트가 고장으로 알지 않게 답한다.
fn due_done(app: &A, rq: &Rq) -> Res {
    let asked = json!(rq.q("agent"));
    let agent = who(rq, &asked)?;
    let all = app.store.get("due_done");
    let items: Vec<&Value> = all.as_object().into_iter().flat_map(Map::values).filter(|d| d["agent"] == agent).collect();
    Ok(json!({"items": items}).into())
}

pub fn routes(r: &mut Router) {
    r.post("/agent/send", send);
    r.post("/agent/settle", settle);
    r.get("/agent/reply/{n}", reply);
    r.get("/agent/inbox", inbox);
    r.post("/agent/typing", typing);
    r.post("/agent/commands", commands);
    r.post("/agent/today", day);
    r.get("/agent/due/done", due_done);
    r.get("/today", whole_day);
}
