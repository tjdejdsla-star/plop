//! 아이폰 일꾼(server/phone.py): 폰에서만 할 수 있는 것(폰의 일정·미리 알림·연락처·사진, 문자·메일 쓰기, 단축어)을 일이 부탁한다.
//!
//! 일 AI 가 마지막 답에 "아이폰: 동작 | {값} | 한 문장" 을 적으면 그 스레드의 내 차례 카드가 된다. 폰은 사람이 누를 때만 하고
//! 한 것을 `/phone/result` 로 알린다. 읽은 것은 그 일에 이어 시켜 마저 끝내게 한다. 대신 눌러 주는 길은 없다.
use crate::permissions::plain;
use crate::prelude::*;
use crate::result::lines;
use crate::schedule::when;
use crate::store::Finish;
use crate::turn;
use std::collections::HashMap;

/// 답을 기다리는 부탁과 끝난 부탁. 목록을 그릴 때마다 읽는 것은 앞의 것뿐이라 따로 둔다
const OPEN: &str = "phone_open";
const DONE: &str = "phone_done";
const KEEP: usize = 200;
const PER_JOB: usize = 5;
const ARGS_MAX: usize = 4000;
const DATA_MAX: usize = 12000;
const PHOTOS: i64 = 20;
const PHOTOS_MAX: i64 = 50;

/// 폰이 할 수 있는 것 하나.
struct Op {
    name: &'static str,
    /// 단추에 적는 이름
    label: &'static str,
    /// 누르면 어떻게 되는지
    line: &'static str,
    /// 폰의 것을 읽어 오나. 읽은 것은 일이 이어서 쓴다
    reads: bool,
    /// 없으면 할 수 없는 값
    needs: &'static [&'static str],
}

const READ: &str = "읽은 것은 이 일을 마저 하는 데만 써요.";
const COMPOSE: &str = "쓰는 창이 열려요. 보내기는 직접 눌러 주세요.";

const fn op(name: &'static str, label: &'static str, line: &'static str, reads: bool, needs: &'static [&'static str]) -> Op {
    Op { name, label, line, reads, needs }
}

const OPS: [Op; 12] = [
    op("calendar.read", "일정 보기", READ, true, &["from", "to"]),
    op("calendar.add", "캘린더에 넣기", "", false, &["title", "start"]),
    op("contacts.find", "연락처 찾기", READ, true, &["query"]),
    op("mail.compose", "메일 쓰기", COMPOSE, false, &["to", "subject", "body"]),
    op("message.compose", "문자 쓰기", COMPOSE, false, &["to", "body"]),
    op("photos.album", "앨범에 모으기", "", false, &["name", "ids"]),
    op("photos.delete", "사진 지우기", "지운 사진은 사진 앱의 최근 삭제된 항목에 30일 동안 있어요.", false, &["ids"]),
    op("photos.find", "사진 찾기", READ, true, &[]),
    op("reminders.add", "미리 알림에 넣기", "", false, &["title"]),
    op("reminders.done", "끝냄으로 표시", "", false, &["id"]),
    op("reminders.read", "미리 알림 보기", READ, true, &[]),
    op("shortcut.run", "단축어 실행", "", false, &["name"]),
];

fn find(name: &str) -> Option<&'static Op> {
    OPS.iter().find(|o| o.name == name)
}

fn of(ask: &Value) -> &'static Op {
    find(st(&ask["op"])).unwrap_or(&OPS[0])
}

// ---------------------------------------------------------------- 부탁 읽기와 적기
/// "동작 | {값} | 한 문장". 모르는 동작이나 모자란 값이면 None.
fn read(line: &str) -> Option<(&'static Op, Value, String)> {
    let (name, rest) = line.split_once('|').unwrap_or((line, ""));
    let op = find(&name.trim().trim_matches('`').to_lowercase())?;
    let (mut args, mut said) = (json!({}), rest);
    if let Some(at) = rest.find('{') {
        let mut it = serde_json::Deserializer::from_str(&rest[at..]).into_iter::<Value>();
        args = it.next()?.ok()?;
        said = &rest[at + it.byte_offset()..];
    }
    if !op.needs.iter().all(|k| truthy(&args[*k])) || args.to_string().chars().count() > ARGS_MAX {
        return None;
    }
    for k in ["to", "ids"] {
        if args[k].is_string() && op.name != "calendar.read" {
            args[k] = json!([args[k]]);
        }
    }
    if op.name == "photos.find" {
        let n = Some(int(&args["limit"])).filter(|n| *n > 0).unwrap_or(PHOTOS);
        args["limit"] = json!(n.min(PHOTOS_MAX));
    }
    let said = crate::threads::text::plain(said.trim_matches(['|', ' ', '`']), Some(90));
    Some((op, args, if said.is_empty() { op.label.into() } else { said }))
}

fn list(s: &Store, key: &str) -> Vec<Value> {
    s.get(key).as_array().cloned().unwrap_or_default()
}

/// 부탁은 스레드에 보이는 일의 것으로 적는다. 나뉜 미션이 부탁했으면 이어서 할 것도 나누기 앞의 일이다.
fn root(j: &Row) -> i64 {
    j.oi("parent").filter(|p| *p > 0).unwrap_or(j.i("id"))
}

/// 결과 글의 부탁을 적는다. 이어 시킨 답이 앞의 줄을 되풀이하면 다시 올리지 않는다.
fn add(s: &Store, j: &Row, text: &str) -> usize {
    let found: Vec<_> = lines::all(text, "(?i:아이폰|iPhone)(?:에서 할 일)?").iter().filter_map(|l| read(l)).take(PER_JOB).collect();
    if found.is_empty() {
        return 0;
    }
    let (_g, job) = (s.lock(), root(j));
    let (mut open, done) = (list(s, OPEN), list(s, DONE));
    let mut next = open.iter().chain(&done).map(|a| int(&a["id"])).max().unwrap_or(0) + 1;
    let was = open.len();
    for (op, args, text) in found {
        if !open.iter().chain(&done).any(|a| a["job"] == job && a["op"] == op.name && a["args"] == args) {
            open.push(json!({"id": next, "job": job, "op": op.name, "args": args, "text": text, "label": op.label, "status": "pending", "at": now()}));
            next += 1;
        }
    }
    let new = open.len() - was;
    if new > 0 {
        s.set(OPEN, json!(open));
    }
    new
}

fn get(s: &Store, id: i64) -> Option<Value> {
    [OPEN, DONE].iter().flat_map(|k| list(s, k)).find(|a| a["id"] == id)
}

/// 부탁의 칸을 바꾸고 열린 것과 끝난 것 가운데 맞는 자리에 둔다. was 가 아닌 때면 바꾸지 않고 None.
fn turn_to(s: &Store, id: i64, was: &[&str], with: Value) -> Option<Value> {
    let _g = s.lock();
    let (mut open, mut done) = (list(s, OPEN), list(s, DONE));
    let from = if open.iter().any(|a| a["id"] == id) { &mut open } else { &mut done };
    let mut a = from.remove(from.iter().position(|a| a["id"] == id && was.contains(&st(&a["status"])))?);
    for (k, v) in with.as_object().into_iter().flatten() {
        a[k] = v.clone();
    }
    if a["status"] == "pending" { &mut open } else { &mut done }.push(a.clone());
    let extra = done.len().saturating_sub(KEEP);
    s.set(OPEN, json!(open));
    s.set(DONE, json!(done.split_off(extra)));
    Some(a)
}

// ---------------------------------------------------------------- 카드
/// 일마다 답을 기다리는 부탁(먼저 온 것부터).
pub fn waiting(s: &Store) -> HashMap<i64, Vec<Value>> {
    let mut out: HashMap<i64, Vec<Value>> = HashMap::new();
    for a in list(s, OPEN) {
        out.entry(int(&a["job"])).or_default().push(a);
    }
    out
}

/// 보내거나 적을 값을 이름과 함께. AI 가 쓴 한 문장만 보고 누르지 않게 카드에 적는다.
fn values(a: &Value) -> Vec<(&'static str, Vec<String>)> {
    const NAMES: [(&str, &str); 13] = [
        ("to", "받는 사람"),
        ("cc", "참조"),
        ("subject", "제목"),
        ("title", "제목"),
        ("start", "시작"),
        ("end", "끝"),
        ("due", "언제까지"),
        ("location", "장소"),
        ("query", "검색어"),
        ("name", "이름"),
        ("input", "입력할 내용"),
        ("notes", "메모"),
        ("body", "내용"),
    ];
    let args = &a["args"];
    let one = |k: &str, v: &Value| match v.as_str() {
        Some(t) if ["start", "end", "due"].contains(&k) => moment(t, truthy(&args["all_day"])),
        Some(t) => t.to_string(),
        None => v.to_string(),
    };
    let mut out = vec![];
    if of(a).reads && (truthy(&args["from"]) || truthy(&args["to"])) {
        let day = |k: &str| moment(st(&args[k]), true);
        out.push(("기간", vec![format!("{} ~ {}", day("from"), day("to")).trim().to_string()]));
    } else {
        let all = |k: &str| args[k].as_array().map_or_else(|| vec![one(k, &args[k])], |all| all.iter().map(|v| one(k, v)).collect());
        out.extend(NAMES.iter().filter(|(k, _)| truthy(&args[*k])).map(|(k, name)| (*name, all(k))));
    }
    if let Some(n) = args["ids"].as_array().map(Vec::len).filter(|n| *n > 0) {
        out.push(("대상", vec![format!("사진 {n}장")]));
    }
    out
}

/// 적힌 때를 읽는 말로. 읽지 못하면 적힌 그대로 둔다.
fn moment(t: &str, day: bool) -> String {
    match when::at(t) {
        Some(at) if day || t.len() <= 10 => when::say::date(at, now()),
        Some(at) => when::say::time(at, now()),
        None => t.into(),
    }
}

/// 같은 값을 화면 조각으로(plain/parts). 여럿이면 하나씩 이름표가 되고, 글은 줄이지 않는다.
fn pieces(values: &[(&str, Vec<String>)], last: &str) -> Vec<Value> {
    let piece = |(name, all): &(&str, Vec<String>)| {
        let role = plain::role(name).unwrap_or("item");
        let mut out = json!({"as": role, "label": name, "text": all.join(", ")});
        match role {
            "who" => out["tags"] = json!(all),
            "text" => out["whole"] = json!(true),
            _ => {}
        }
        out
    };
    values.iter().map(piece).chain((!last.is_empty()).then(|| plain::prose(last))).collect()
}

/// 내 차례 카드 한 장.
pub fn need(a: &Value) -> Value {
    let (id, op) = (int(&a["id"]), of(a));
    let skip = format!("/phone/{id}/skip");
    let mut out = json!({
        "kind": "phone", "text": a["text"], "sub": a["text"], "note": null,
        "acts": [
            {"id": "run", "label": op.label, "phone": {"op": op.name, "args": a["args"], "back": {"path": "/phone/result"}}},
            {"id": "skip", "label": "하지 않기", "call": {"path": skip, "body": {}, "undo": {"path": skip, "body": {"undo": true}}}},
        ],
        "ref": format!("phone:{id}"), "step": op.label,
    });
    if !op.line.is_empty() {
        (out["line"], out["note"]) = (json!(op.line), json!(op.line));
    }
    let values = values(a);
    if !values.is_empty() {
        // 조각을 그리지 못하는 앱은 같은 값을 줄글로 펼쳐 본다
        let rows: Vec<String> = values.iter().map(|(name, all)| format!("{}: {}", crate::i18n::t(name), all.join(", "))).collect();
        (out["detail"], out["detail_label"]) = (json!(rows.join("\n")), json!("내용"));
        out["parts"] = json!(pieces(&values, op.line));
    }
    out
}

// ---------------------------------------------------------------- 폰이 알려 온 것
/// 한 일을 한 문장으로.
fn did(a: &Value, data: &Value) -> String {
    match (st(&a["op"]), st(&data["result"])) {
        ("message.compose" | "mail.compose", "sent") => "아이폰에서 보냈어요".into(),
        ("message.compose" | "mail.compose", "saved") => "아이폰에 초안으로 남겼어요".into(),
        ("message.compose" | "mail.compose", "cancelled") => "아이폰에서 보내지 않고 닫았어요".into(),
        ("message.compose" | "mail.compose", _) => "아이폰에서 쓰는 창을 열었어요".into(),
        ("photos.delete", _) if data["deleted"].is_number() => format!("아이폰에서 사진 {}장을 지웠어요", int(&data["deleted"])),
        ("photos.album", _) if data["added"].is_number() => format!("아이폰 앨범에 사진 {}장을 모았어요", int(&data["added"])),
        _ => format!("아이폰에서 했어요: {}", of(a).label),
    }
}

/// 읽은 것을 일에 넘길 글.
fn handed(a: &Value, data: &Value) -> String {
    let body = data.to_string();
    let body = if body.chars().count() > DATA_MAX { format!("{} …(잘림)", head(&body, DATA_MAX)) } else { body };
    format!(
        "아이폰에서 받은 것으로 이어서 하기. '{}' 결과를 받았어요({}). 이 결과로 하던 일을 이어서 끝내 줘. 결과에 없는 것은 지어내지 않는다.\n[아이폰 결과 {}]\n{body}",
        of(a).label,
        st(&a["text"]),
        st(&a["op"])
    )
}

const BUSY: [&str; 3] = ["running", "planning", "queued"];

/// 받아 둔 것을 그 일에 이어 시킨다. 일이 도는 중이면 두었다가 끝난 뒤에(finished) 잇는다. 이었으면 true.
fn carry(app: &A, job: i64) -> bool {
    let s = &app.store;
    let Some(j) = s.job(job).filter(|j| !BUSY.contains(&j.s("status"))) else { return false };
    let got: Vec<Value> = list(s, DONE).into_iter().filter(|a| a["job"] == job && truthy(&a["words"])).collect();
    if got.is_empty() {
        return false;
    }
    let text = got.iter().map(|a| st(&a["words"])).collect::<Vec<_>>().join("\n\n");
    let hit = crate::work::carry_on(app, &j, &text, "아이폰에서 받은 것으로 이어서 하기");
    for a in got.iter().filter(|_| hit) {
        turn_to(s, int(&a["id"]), &["done"], json!({"words": null}));
    }
    hit
}

fn must(s: &Store, id: Option<i64>) -> Result<Value, Bad> {
    id.and_then(|id| get(s, id)).ok_or_else(|| Bad::new(404, "그런 아이폰 부탁이 없어요."))
}

fn result(app: &A, rq: &Rq) -> Res {
    let (s, d) = (&app.store, rq.json()?);
    let a = must(s, st(&d["ref"]).strip_prefix("phone:").and_then(|n| n.parse().ok()))?;
    let (id, job, op) = (int(&a["id"]), int(&a["job"]), of(&a));
    let (good, data) = (d["ok"] == true, &d["data"]);
    let why = crate::threads::text::plain(st(&d["error"]), Some(160));
    let words = (good && op.reads).then(|| handed(&a, data));
    let with = json!({"status": if good { "done" } else { "failed" }, "done_at": now(), "error": if why.is_empty() { Value::Null } else { json!(why) }, "words": words});
    if turn_to(s, id, &["pending"], with).is_none() {
        return Ok(json!({"ok": true, "already": a["status"]}).into());
    }
    let text = st(&a["text"]);
    let continued = words.is_some() && carry(app, job);
    let say = match (good, op.reads) {
        (true, true) => format!("아이폰에서 읽은 것을 받았어요: {}", op.label),
        (true, false) => format!("{} · {text}", did(&a, data)),
        (false, _) if why.is_empty() => format!("아이폰에서 하지 못했어요: {}", op.label),
        (false, _) => format!("아이폰에서 하지 못했어요: {why}"),
    };
    s.note_quiet(job, &say);
    if !continued {
        turn::looked(s, Some(job));
    }
    s.changed();
    Ok(json!({"ok": true, "continued": continued}).into())
}

/// 하지 않기, 그리고 그것을 되돌려 다시 내 차례에 두기.
fn skip(app: &A, rq: &Rq) -> Res {
    let (s, undo) = (&app.store, rq.json()?["undo"] == true);
    let a = must(s, Some(rq.n(0)))?;
    let (was, with, say): (&[&str], _, _) = if undo {
        (&["skipped", "failed"], json!({"status": "pending", "done_at": null, "error": null}), "다시 내 차례에 뒀어요")
    } else {
        (&["pending"], json!({"status": "skipped", "done_at": now()}), "내 차례에서 뺐어요")
    };
    if turn_to(s, rq.n(0), was, with).is_none() {
        return Ok(json!({"ok": true, "already": a["status"]}).into());
    }
    if !undo {
        s.note_quiet(int(&a["job"]), &format!("아이폰에서 하지 않기로 했어요: {}", of(&a).label));
        turn::looked(s, Some(int(&a["job"])));
    }
    s.changed();
    Ok(json!({"ok": true, "say": say}).into())
}

fn all(app: &A, rq: &Rq) -> Res {
    let mut items = if rq.q("all").is_some_and(|v| ["1", "true"].contains(&v)) { list(&app.store, DONE) } else { vec![] };
    items.extend(list(&app.store, OPEN));
    let from = items.len().saturating_sub(50);
    let one = |mut a: Value| {
        a["need"] = need(&a);
        a.as_object_mut().map(|m| m.shift_remove("words"));
        a
    };
    let items: Vec<Value> = items.into_iter().skip(from).map(one).collect();
    Ok(json!({"items": items, "ops": OPS.iter().map(|o| o.name).collect::<Vec<_>>()}).into())
}

fn finished(app: &A, j: &Row, f: &Finish) {
    if !["review", "quick"].contains(&j.s("kind")) && f.text.as_deref().is_some_and(|t| add(&app.store, j, t) > 0) {
        app.store.changed();
    }
    let job = root(j);
    if !list(&app.store, DONE).iter().any(|a| a["job"] == job && truthy(&a["words"])) {
        return;
    }
    // 끝맺기가 다 적힌 뒤에 잇는다
    let app = app.clone();
    App::thread("폰의 답 잇기", move || {
        app.store.wait_for(120.0, || app.store.job(job).is_none_or(|j| !BUSY.contains(&j.s("status"))).then_some(()));
        carry(&app, job);
    });
}

pub const PIECE: Piece = Piece {
    name: "phone",
    routes: |r| {
        r.get("/phone", all);
        r.post("/phone/result", result);
        r.post("/phone/{n}/skip", skip);
    },
    finished,
    ..Piece::NONE
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{korean_in, without_english, Plop};
    use crate::threads::{attach, open};

    /// 끝난 일 하나를 스레드에 두고 그 결과 글을 읽힌다 → (스레드, 일)
    fn done(p: &Plop, text: &str) -> (i64, i64) {
        let s = p.store();
        let t = open(s, None, "여행 준비");
        let id = s.ins(
            "INSERT INTO jobs(title,raw,status,created,started,finished,summary,plan,notes) VALUES('일정 정리','일정 정리',?,?,?,?,'정리했어요.','[]','[]')",
            ("done", now() - 9.0, now() - 8.0, now()),
        );
        attach(s, "job", id, t);
        s.x("INSERT INTO done(job_id,title,cat,at,summary,fresh) VALUES(?,'일정 정리','작업실',?,'정리했어요.',1)", (id, now()));
        finished(&p.app, &s.job(id).unwrap(), &Finish { text: Some(text.into()), ..Finish::default() });
        (t, id)
    }

    fn card(p: &Plop, thread: i64) -> Value {
        p.call("GET", &format!("/threads/{thread}"), Value::Null).unwrap()["need"].clone()
    }

    const READ_DAYS: &str =
        "요약: 일정을 볼게요\n**아이폰:** calendar.read | {\"from\": \"2026-10-15\", \"to\": \"2026-10-18\"} | 15일부터 18일까지 일정을 볼게요";

    #[test]
    fn what_the_phone_must_do_becomes_my_turn() {
        let p = Plop::new();
        let (t, _) = done(&p, READ_DAYS);
        let n = card(&p, t);
        assert_eq!((&n["kind"], &n["text"], &n["ref"]), (&json!("phone"), &json!("15일부터 18일까지 일정을 볼게요"), &json!("phone:1")));
        let want = json!({"op": "calendar.read", "args": {"from": "2026-10-15", "to": "2026-10-18"}, "back": {"path": "/phone/result"}});
        assert_eq!((&n["acts"][0]["phone"], &n["acts"][0]["label"]), (&want, &json!("일정 보기")));
        assert_eq!(n["close"]["path"], "/phone/1/skip");
        assert!(
            st(&n["detail"]).starts_with("기간: 2026년 10월 15일 목요일 ~ ") || st(&n["detail"]).starts_with("기간: 10월 15일 목요일 ~ "),
            "{}",
            n["detail"]
        );
        assert_eq!((&n["parts"][0]["label"], &n["parts"][1]), (&json!("기간"), &json!({"as": "note", "text": READ})));
    }

    #[test]
    fn what_was_read_goes_back_to_the_job() {
        let p = Plop::new();
        let (t, id) = done(&p, READ_DAYS);
        let said = json!({"ref": "phone:1", "thread": t, "op": "calendar.read", "ok": true, "data": {"events": [{"title": "치과", "start": "2026-10-16T10:00:00+09:00"}]}});
        assert_eq!(p.call("POST", "/phone/result", said.clone()).unwrap(), json!({"ok": true, "continued": true}));
        let j = p.store().job(id).unwrap();
        assert!(j.s("status") == "queued" && j.s("followup").contains("치과") && j.s("followup").contains("[아이폰 결과 calendar.read]"));
        assert_eq!(p.call("POST", "/phone/result", said).unwrap(), json!({"ok": true, "already": "done"}));
        assert!(!p.call("GET", &format!("/threads/{t}"), Value::Null).unwrap().to_string().contains("[아이폰 결과"), "받은 자료를 화면에 쏟지 않는다");
    }

    #[test]
    fn what_was_read_waits_while_the_job_is_running() {
        let p = Plop::new();
        let (_, id) = done(&p, READ_DAYS);
        p.store().x("UPDATE jobs SET status='running' WHERE id=?", [id]);
        let said = json!({"ref": "phone:1", "op": "calendar.read", "ok": true, "data": {"events": []}});
        assert_eq!(p.call("POST", "/phone/result", said).unwrap()["continued"], false);
        p.store().x("UPDATE jobs SET status='done' WHERE id=?", [id]);
        finished(&p.app, &p.store().job(id).unwrap(), &Finish::default());
        assert!(p.store().wait_for(5.0, || p.store().job(id).filter(|j| j.s("followup").contains("events"))).is_some());
    }

    #[test]
    fn what_was_done_on_the_phone_is_written_down_and_leaves_my_turn() {
        let p = Plop::new();
        let (t, id) = done(&p, r#"아이폰: message.compose | {"to": "010-0000-0000", "body": "7시에 봐요"} | 약속 시간을 문자로 알릴게요"#);
        let n = card(&p, t);
        assert_eq!((&n["acts"][0]["phone"]["args"]["to"], &n["line"]), (&json!(["010-0000-0000"]), &json!(COMPOSE)));
        assert_eq!(n["detail"], "받는 사람: 010-0000-0000\n내용: 7시에 봐요");
        let want = json!([
            {"as": "who", "label": "받는 사람", "text": "010-0000-0000", "tags": ["010-0000-0000"]},
            {"as": "text", "label": "내용", "text": "7시에 봐요", "whole": true},
            {"as": "note", "text": COMPOSE},
        ]);
        assert_eq!(n["parts"], want);
        let said = json!({"ref": "phone:1", "op": "message.compose", "ok": true, "data": {"result": "sent"}});
        assert_eq!(p.call("POST", "/phone/result", said).unwrap()["continued"], false);
        let j = p.store().job(id).unwrap();
        assert!(j.s("status") == "done" && j.v("notes").to_string().contains("아이폰에서 보냈어요 · 약속 시간을 문자로 알릴게요"));
        assert_eq!(card(&p, t), Value::Null);
    }

    #[test]
    fn a_skipped_one_can_be_brought_back() {
        let p = Plop::new();
        let (t, _) = done(&p, "아이폰: photos.find | {\"kind\": \"screenshot\", \"limit\": 900} | 화면 사진을 찾을게요");
        assert_eq!(card(&p, t)["acts"][0]["phone"]["args"]["limit"], 50);
        assert_eq!(p.call("POST", "/phone/1/skip", json!({})).unwrap()["say"], "내 차례에서 뺐어요");
        assert_eq!(card(&p, t), Value::Null);
        p.call("POST", "/phone/1/skip", json!({"undo": true})).unwrap();
        assert_eq!(card(&p, t)["ref"], "phone:1");
        assert_eq!(p.call("POST", "/phone/9/skip", json!({})), Err(404));
    }

    #[test]
    fn a_job_that_repeats_itself_asks_once() {
        let p = Plop::new();
        let (_, id) = done(&p, READ_DAYS);
        let j = p.store().job(id).unwrap();
        assert_eq!(add(p.store(), &j, READ_DAYS), 0);
        p.call("POST", "/phone/1/skip", json!({})).unwrap();
        assert_eq!(add(p.store(), &j, READ_DAYS), 0, "하지 않기로 한 것도 다시 묻지 않는다");
        assert_eq!(p.call("GET", "/phone", Value::Null).unwrap()["items"], json!([]));
        assert_eq!(p.call("GET", "/phone?all=1", Value::Null).unwrap()["items"][0]["status"], "skipped");
    }

    #[test]
    fn what_cannot_be_done_is_not_asked() {
        for line in ["safari.read | {} | 기록", "contacts.find | {} | 연락처", "photos.delete | {\"ids\": [} | 사진", "calendar.add"] {
            assert!(read(line).is_none(), "{line}");
        }
        assert_eq!(read("`reminders.read`").map(|r| (r.0.name, r.2)), Some(("reminders.read", "미리 알림 보기".into())));
    }

    #[test]
    fn what_people_see_has_english() {
        let said = korean_in(include_str!("phone.rs").split("#[cfg(test)]").next().unwrap()).into_iter();
        // AI 에게 주는 글과 기록에 쓰는 이름은 옮기지 않는다
        let said = said.filter(|t| !t.contains("지어내지") && !["(?i:", "폰의 답 잇기", "{} …"].iter().any(|x| t.contains(x)));
        assert_eq!(without_english(said), [""; 0]);
    }
}
