//! POST /capture: 화면과 단축어가 보낸 한 줄을 읽어 가르는 곳(sort)에 넘기고, 고른 것(자리, 권한)을 단다(server/server.py _capture).
use super::{attach, once, preset, spots, Line};
use crate::http::Peer;
use crate::prelude::*;
use crate::work::Chosen;
use crate::{agents, guard, memo, peers, rules, site, threads, workfolders};
use regex::Regex;
use std::sync::LazyLock;

const MOST: usize = 100_000;
const ONLY_FILES: &str = "첨부한 것을 보고 알아서 처리해 줘.";
/// 보낼 때 고르는 권한 단계와 화면에 보일 이름.
const PERMS: [(&str, &str); 5] = [("read", "Read only"), ("basic", "Basic"), ("manual", "Manual"), ("auto", "Auto"), ("super", "Super")];

pub(super) fn capture(app: &A, rq: &Rq) -> Res {
    send(app, rq, rq.body()?)
}

/// 화면이 보낸 것과 같은 길로 맡긴다. 저장해 둔 말을 눌러 맡길 때도 쓴다.
pub fn send(app: &A, rq: &Rq, body: Map<String, Value>) -> Res {
    let src = match (&rq.from, body.get("from").map(st).unwrap_or("")) {
        (Peer::Phone(_), _) => "phone",
        (_, "shortcut") => "shortcut",
        _ => "hub",
    };
    let ours = guard::sent_by_job(app, rq);
    let job = agents::keys::narrow(app, rq, "capture")? || ours;
    if ours && for_someone(&body) {
        return bad(403, "맡긴 일은 새 부탁만 보낼 수 있어요. 다른 스레드에 물을 것은 plop 도구(plop_ask_thread)로 해 주세요.");
    }
    let origin = if job { "job".to_string() } else { source(rq) };
    with_receipt(app, body, &origin, |d| receive(app, d, src, job)).map(Reply::Json)
}

/// Windows 한 줄 창은 웹 화면을 열지 않는다. 선택한 컴퓨터로만 보내며,
/// 접수 후 응답이 유실되면 같은 글을 다시 보내는 대신 접수증만 확인한다.
pub fn send_remote_line(app: &A, name: String, text: String) -> Result<(), Bad> {
    let body = Map::from_iter([("mac".into(), Value::String(name)), ("text".into(), Value::String(text)), ("from".into(), json!("windows"))]);
    with_receipt(app, body, "here", |d| {
        peers::hand(app, &Value::Object(d.clone()))?.ok_or_else(|| Bad::new(409, "연결한 컴퓨터가 바뀌었어요. 다시 골라 주세요."))
    })
    .map(|_| ())
}

fn with_receipt(
    app: &A,
    mut body: Map<String, Value>,
    origin: &str,
    receive_once: impl FnOnce(&Map<String, Value>) -> Result<Value, Bad>,
) -> Result<Value, Bad> {
    let pending = peers::delivery::number_legacy(&app.store, &mut body, origin)?;
    let result = once::scoped(&app.store, &body, origin, || {
        // 프리셋·첨부가 바뀌거나 기기 부하가 달라져도 처음 선택한 곳만 조회한다.
        if let Some(out) = peers::delivery::resume(app, &body, origin)? {
            return Ok(out);
        }
        receive_once(&body)
    });
    if let Some((key, id)) = pending {
        peers::delivery::release_legacy(&app.store, &key, &id, result.is_ok());
    }
    result
}

fn source(rq: &Rq) -> String {
    match &rq.from {
        Peer::Phone(id) => sha256_hex(id.as_bytes()),
        Peer::Local(_) => "here".into(),
    }
}

/// 연결한 상대가 자기 요청의 접수 결과만 다시 읽는다. 본문, 기기 주소, 키는 주고받지 않는다.
pub(super) fn receipt(app: &A, rq: &Rq) -> Res {
    if !matches!(&rq.from, Peer::Phone(_)) || guard::sent_by_job(app, rq) || agents::keys::narrow(app, rq, "capture")? {
        return bad(403, "연결한 기기에서 보낸 요청만 확인할 수 있어요.");
    }
    let d = Value::Object(rq.body()?);
    Ok(Reply::Json(peers::delivery::receipt(&app.store, &source(rq), &d)?))
}

/// job: 맡긴 일이나 좁은 키를 가진 바깥 프로그램이 보냈다. 스스로 권한을 넓히는 길이 되지 않게 단계와 폴더는 고르지 못하고, 줄과 프로젝트의 넓은 단계도
/// 물려받지 않는다(capped). 넓은 단계로 도는 다른 일에 이어 시키지도 못한다.
fn receive(app: &A, d: &Map<String, Value>, src: &str, job: bool) -> Result<Value, Bad> {
    let mut d = Value::Object(d.clone());
    let preset = preset::fill(&app.store, &mut d)?;
    if job {
        narrow(&mut d)?;
    }
    let d = &d;
    let mut text = words(d)?;
    if let Some(out) = peers::hand(app, d)? {
        return Ok(out);
    }
    if d["memo"].is_object() {
        let why = st(&d["memo"]["why"]).trim();
        if text.is_empty() || truthy(&d["files"]) || !memo::asks(why) {
            return memo::shared(app, &text, d);
        }
        text = format!("{text}\n{}", head(why, 300)); // 까닭 대신 질문을 적었으면 답한다. 링크는 답하면서 메모로 남는다
    }
    if text.is_empty() {
        text = ONLY_FILES.into();
    }
    let perm = perm(&d["perm"])?;
    let site = site::mode::check(&d["site"])?;
    let chosen = Chosen::sent(app, d)?;
    let folder = if job { Value::Null } else { workfolders::prepare(app, d)? };
    let to = if job { d["to"].as_str().filter(|t| !t.is_empty()).map(String::from) } else { agent(&app.store, d, &mut text) };
    let (att, files) = attach::save(&d["files"])?;
    let spots::Kept { att: spotted, marks } = spots::save(&d["marks"])?;
    let att = spots::join(spotted, att);
    if let Some(to) = to {
        return match app.store.msg_reply(&to, &format!("{text}{att}"), None, Value::Null) {
            Some(id) => Ok(json!({"parts": [], "msg": {"id": id, "agent": to}})),
            None => bad(404, "그런 에이전트는 없어요."),
        };
    }
    let said = text.clone();
    let mut here = here(&app.store, d, &mut text, perm);
    let placed = !here["thread"].is_null();
    let refs = Some(threads::menu::refs_text(&app.store, &d["refs"])).filter(|r| !r.is_empty());
    let shape = Some(agents::shape::clean(&d["schema"])?).filter(Value::is_object);
    put(
        &mut here,
        [
            ("capped", json!(job.then_some(true))),
            ("new", json!((d["new"] == true && !placed).then_some(true))),
            ("race", json!(d["race"].as_array())),
            ("folder", folder),
            ("site", json!(site)),
            ("effort", json!(chosen.effort())),
            ("shape", json!(shape)),
            ("refs", json!(refs)),
        ],
    );
    let mode = if ["ask", "task"].contains(&st(&d["mode"])) { st(&d["mode"]) } else { "auto" };
    let line = Line { text, src: src.into(), mode: mode.into(), want: chosen.want(), att, marks, handed: Value::Null, here: here.clone() };
    let mut out = super::take(app, line)?;
    let perm = perm.map(|(level, label)| json!({"level": level, "label": label}));
    let shaped = here["shape"].is_object().then(|| out["parts"].as_array().into_iter().flatten().map(|p| p["id"].clone()).collect::<Vec<_>>());
    put(
        &mut out,
        [
            ("files", json!((files > 0).then_some(files))),
            ("site", json!(site)),
            ("preset", json!(preset)),
            ("schema_jobs", json!(shaped)),
            ("perm", json!(perm)),
        ],
    );
    if let Some(ask) = threads::menu::often(&app.store, &said) {
        out["suggest_snippet"] = ask;
    }
    sent_from(&app.store, &here, &out, &said);
    app.store.changed();
    Ok(out)
}

/// 스레드나 일, 사람을 골라 한 말인가. 맡긴 일이 그러면 제가 낸 물음의 답이나 올려도 된다는 말이 된다.
fn for_someone(d: &Map<String, Value>) -> bool {
    ["mac", "thread", "about", "room", "to"].iter().any(|k| d.get(*k).is_some_and(truthy))
}

/// 맡긴 일이 보낸 말에서 스스로 권한을 넓히는 것을 뺀다.
fn narrow(d: &mut Value) -> Result<(), Bad> {
    if !d["folder"].is_null() {
        return bad(403, "폴더는 plop 화면에서 직접 선택해 주세요.");
    }
    if d["race"].is_array() {
        return bad(403, "여러 AI 비교는 plop 화면에서 골라 주세요.");
    }
    for k in ["perm", "about", "site", "mac"] {
        d[k] = Value::Null;
    }
    Ok(())
}

/// 정해진 것만 단다.
fn put<const N: usize>(to: &mut Value, parts: [(&str, Value); N]) {
    for (k, v) in parts.into_iter().filter(|(_, v)| !v.is_null()) {
        to[k] = v;
    }
}

/// 보낸 글. 파일만 보냈으면 비어 있다.
fn words(d: &Value) -> Result<String, Bad> {
    let text = st(&d["text"]).trim();
    if text.is_empty() && d["files"].as_array().is_none_or(Vec::is_empty) {
        return bad(400, "보낼 글(text)이 비어 있어요.");
    }
    if text.chars().count() > MOST {
        return bad(413, "글이 너무 길어요. 파일로 첨부해 주세요.");
    }
    Ok(text.into())
}

/// 이 말에만 쓸 권한. 고르지 않았으면 None.
fn perm(v: &Value) -> Result<Option<(&'static str, &'static str)>, Bad> {
    match st(v) {
        "" | "base" if v.is_null() || v.is_string() => Ok(None),
        p => PERMS.iter().find(|(k, _)| p.eq_ignore_ascii_case(k)).copied().map(Some).ok_or(Bad::new(400, "권한 방식을 다시 골라 주세요.")),
    }
}

/// 에이전트에게 하는 말: {"to": "이름"} 또는 글 맨 앞의 "@이름 ".
fn agent(s: &Store, d: &Value, text: &mut String) -> Option<String> {
    static AT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)^@(\S{1,40})\s+(.+)$").unwrap());
    if let Some(to) = d["to"].as_str().filter(|t| !t.is_empty()) {
        return Some(to.into());
    }
    let c = AT.captures(text)?;
    let hit = s.agent_list().into_iter().find(|a| a["id"] == c[1] || a["label"] == c[1])?;
    let rest = c[2].trim().to_string();
    *text = rest;
    Some(st(&hit["id"]).into())
}

/// 어디서 보냈나: 스레드, 놓고 이야기하는 결과, 프로젝트.
fn here(s: &Store, d: &Value, text: &mut String, perm: Option<(&str, &str)>) -> Value {
    let num = |v: &Value| v.as_i64().or_else(|| v.as_str()?.trim().parse().ok());
    let mut here = json!({});
    let about = num(&d["about"]);
    if let Some(j) = about {
        here["job"] = json!(j);
    }
    let inline = about.filter(|_| truthy(&d["inline"])).and_then(|j| threads::of(s, "job", j));
    let given = num(&d["thread"]).filter(|t| s.one("SELECT id FROM threads WHERE id=?", [t]).is_some());
    if let Some(t) = given.or(inline) {
        here["thread"] = json!(t);
    }
    // 스레드에 쓴 말에는 화면이 그 스레드의 마지막 결과를 스스로 붙인다. 결과에 표시를 남겨 보낸 것은 사람이 짚은 것이다
    if given.is_some() && about.is_some() && d["marks"].is_null() {
        here["latest"] = json!(true);
    }
    let room = one_line(st(&d["room"]));
    if !room.is_empty() {
        here["room"] = json!(head(&room, 40));
        if here["thread"].is_null() && rules::strip_tag(text).1.is_empty() {
            text.push_str(&format!("\n(프로젝트: {})", head(&room, 40)));
        }
    }
    let tag = rules::tag_name(rules::strip_tag(text).1);
    if !tag.is_empty() {
        here["project"] = json!(tag);
    }
    if let Some((level, _)) = perm {
        here["perm"] = json!(level);
    }
    here
}

/// 스레드나 프로젝트 안에서 보낸 말을 적어 둔다(첫 화면의 대화 목록과 가른다).
fn sent_from(s: &Store, here: &Value, out: &Value, said: &str) {
    let via = match (here["thread"].is_null(), here["room"].is_null()) {
        (false, _) => "line",
        (true, false) => "room",
        _ => return,
    };
    let jobs: Vec<&Value> = out["parts"].as_array().into_iter().flatten().map(|p| &p["id"]).collect();
    let talk: Vec<&Value> = Some(&out["talk"]["id"]).filter(|v| !v.is_null()).into_iter().collect();
    let answer = via == "line" && !here["room"].is_null(); // 대화방에서 스레드에 답장한 말. 대화방에도 보인다
    if jobs.is_empty() && talk.is_empty() && !answer {
        return;
    }
    let mut row = json!({"via": via, "jobs": jobs, "talk": talk, "at": now()});
    if !here["room"].is_null() {
        row["p"] = here["room"].clone();
    }
    if answer {
        row["thread"] = here["thread"].clone();
        if talk.is_empty() {
            row["text"] = json!(head(said, 4000));
        }
    }
    let _one = s.lock();
    let mut all = s.get("room_sent").as_array().cloned().unwrap_or_default();
    all.push(row);
    let from = all.len().saturating_sub(600);
    s.set("room_sent", json!(all[from..]));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn work_plop_handed_out_only_asks_for_something_new() {
        let said = |v: Value| for_someone(v.as_object().unwrap());
        for d in [json!({"thread": 3}), json!({"about": 3}), json!({"to": "book"}), json!({"room": "앱"}), json!({"mac": "auto"})] {
            assert!(said(d.clone()), "{d}");
        }
        assert!(!said(json!({"text": "표 하나 만들어 줘", "thread": null, "to": "", "mode": "task"})));
    }
}
