//! 받아 둔 말(server/held.py). 답할 AI 가 모두 쉬거나 하나도 없을 때 온 말을 잃지 않고 두었다가, 풀리면 한 번 정리해 차례로 다시 묻는다.
//! 말 하나가 표 held 의 한 줄이다: wait(기다림) → sent(묻는 중) → done. canceled(사람이 뺌), skipped(때가 지남), merged(같은 링크), failed(세 번 못 함).
mod order;
use super::{once, reply, route_line, say, Line, Turn, ATT_MARK};
use crate::engines;
use crate::http::Peer;
use crate::prelude::*;
use crate::threads;
use order::Group;
use parking_lot::Mutex;
use std::collections::{HashMap, HashSet};

/// AI 가 돌아온 뒤 밀린 말이 더 들어오기를 기다리는 초. AI 를 막 연결한 사람은 화면을 보고 있으니 짧게.
const GATHER: f64 = 90.0;
const GATHER_NEW: f64 = 3.0;
/// 마지막 말이 들어온 뒤 이만큼은 조용해야 정리한다.
const QUIET: f64 = 10.0;
/// 답이 이보다 오래 걸리면 기다리지 않고 다음 말로 넘어간다.
const LONG: f64 = 20.0 * 60.0;
const TRIES: i64 = 3;
/// 다시 켜질 때 저장소가 끊긴 답에 적는 글(store::recover)의 앞머리
const CUT: &str = "서버가 다시 켜져서 답이 끊겼어요";
const BELOW: &str = "(기다렸다가 대화 아래쪽에 이어서 답했어요)";

const TABLE: &str = "CREATE TABLE IF NOT EXISTS held(id INTEGER PRIMARY KEY AUTOINCREMENT, at REAL, wrote REAL, src TEXT, text TEXT, me INTEGER, reply INTEGER,
  why TEXT, forced INTEGER DEFAULT 0, seat TEXT, grp INTEGER, state TEXT DEFAULT 'wait', tier INTEGER, pin INTEGER DEFAULT 0,
  batch INTEGER, sent INTEGER, tries INTEGER DEFAULT 0, note TEXT, updated REAL);
CREATE INDEX IF NOT EXISTS held_state ON held(state, id);";

#[derive(Default)]
struct Held {
    /// 답할 AI 가 돌아온 때
    since: Mutex<Option<f64>>,
}

/// 왜 받아 두나.
pub(super) enum Why {
    Limit {
        ai: String,
        until: Option<f64>,
    },
    NoAi,
    /// 로그인이 풀렸다: 어떻게 하면 되는지 한 줄
    Login(String),
    Join,
    Offline,
    Restart,
}

impl Why {
    fn key(&self) -> &'static str {
        match self {
            Why::Limit { .. } => "limit",
            Why::NoAi | Why::Login(_) => "none",
            Why::Join => "join",
            Why::Offline => "offline",
            Why::Restart => "restart",
        }
    }

    /// 답 자리에 남길 한 줄. n 은 기다리는 말의 수.
    fn line(&self, n: i64) -> String {
        match self {
            Why::Limit { ai, until } => {
                let when = until.map(|at| format!(" ({}쯤 풀려요)", clock(at))).unwrap_or_default();
                format!("받아 뒀어요. 지금은 {ai} 사용 한도에 닿아 있어요{when}. 풀리면 기다리던 말 {n}개를 모아 정리한 뒤 차례로 할게요.")
            }
            Why::NoAi => format!("받아 뒀어요. 지금은 쓸 수 있는 AI 가 없어요. 설정 > AI 에서 연결하면 기다리던 말 {n}개를 차례로 할게요."),
            Why::Login(how) => format!("받아 뒀어요. {how} 로그인하면 기다리던 말 {n}개를 차례로 할게요."),
            Why::Join => format!("앞에 보낸 말과 한 묶음으로 받아 뒀어요. AI 를 쓸 수 있게 되면 함께 할게요. (기다리는 말 {n}개)"),
            Why::Offline => "plop 이 꺼져 있던 동안 받은 말이라 받아 뒀어요. 모아서 정리한 뒤 차례로 할게요.".into(),
            Why::Restart => "plop 이 다시 켜지느라 끊긴 말이라 받아 뒀어요. 모아서 정리한 뒤 차례로 다시 할게요.".into(),
        }
    }
}

/// 오늘이면 시각만, 아니면 날짜까지.
fn clock(at: f64) -> String {
    fmt(if day(at) == today() { "%H:%M" } else { "%m월 %d일 %H:%M" }, at)
}

fn waiting(s: &Store) -> Vec<Row> {
    s.q("SELECT * FROM held WHERE state='wait' ORDER BY wrote, id", [])
}

fn count(s: &Store) -> i64 {
    s.n("SELECT COUNT(*) FROM held WHERE state='wait'", [])
}

// ---------------------------------------------------------------- 받기
/// 말 하나를 넣는다 → 번호. 앞 말을 가리키거나 잇는 말이면 같은 묶음이 된다.
fn add(s: &Store, t: &Turn, why: &Why, wrote: f64) -> i64 {
    let grp = order::group_for(&waiting(s), &t.text, wrote);
    let seat = json!({"want": t.want, "here": t.here}).to_string();
    let id = s.ins(
        "INSERT INTO held(at,wrote,src,text,me,reply,why,forced,seat,grp,updated) VALUES(?,?,?,?,?,?,?,?,?,?,?)",
        (now(), wrote, &t.src, &t.text, t.me, t.reply, why.key(), t.forced, seat, grp, now()),
    );
    s.x("UPDATE held SET grp=id WHERE id=? AND grp IS NULL", [id]);
    id
}

/// 받아 둔 말을 다시 묻는 자리인가.
pub(super) fn asking(s: &Store, reply: i64) -> bool {
    s.talk_extra(reply)["held_send"].is_i64()
}

/// 지금 답하지 못한 말을 받아 두고 답 자리에 그렇게 적는다. 받아 둔 말을 다시 묻던 것이면 제자리로 되돌린다.
pub(super) fn hold(app: &A, t: &Turn, why: &Why) {
    let s = &app.store;
    if asking(s, t.reply) {
        s.x("UPDATE held SET batch=NULL WHERE state='wait'", []); // 남은 것도 함께 다시 차례를 매긴다
        return back(s, t.reply, 0);
    }
    let id = add(s, t, why, now());
    route_line::put(app, t.reply, &why.line(count(s)), true, false, Some(json!({"held": id})));
}

/// 기다리는 말을 가리키거나 잇는 말("이 영상 요약해 줘", "그거 말고")이면 AI 가 비어 있어도 같은 묶음으로 둔다 → POST /capture 의 답.
pub(super) fn join(app: &A, line: &Line, want: Option<String>) -> Option<Value> {
    let s = &app.store;
    order::group_for(&waiting(s), &line.text, now())?;
    let t = Turn { forced: line.mode == "ask", want, ..open(s, line) };
    let id = add(s, &t, &Why::Join, now());
    s.set_talk(t.reply, &Why::Join.line(count(s)), true, false, Some(json!({"held": id})));
    Some(json!({"parts": [], "talk": {"id": t.me, "reply_id": t.reply}, "held": id}))
}

/// 내 말과 답할 자리를 대화에 적는다.
fn open(s: &Store, line: &Line) -> Turn {
    let text = format!("{}{}", line.text.trim(), line.att);
    let me = s.add_talk("me", &text, true, json!({}));
    let reply = s.add_talk("hub", "", false, json!({"reply_to": me}));
    if let Some(t) = line.here["thread"].as_i64() {
        threads::attach(s, "talk", me, t);
        threads::attach(s, "talk", reply, t);
    }
    Turn { me, reply, text, src: line.src.clone(), here: line.here.clone(), ..Default::default() }
}

/// plop 이 꺼져 있던 동안 쓴 말을 받아 둔다. wrote 는 쓴 때.
fn offline(app: &A, text: &str, src: &str, wrote: f64) {
    let s = &app.store;
    let t = open(s, &Line { text: text.into(), src: src.into(), ..Default::default() });
    let wrote = if wrote > 0.0 { wrote.min(now()) } else { now() };
    let id = add(s, &t, &Why::Offline, wrote);
    s.set_talk(t.reply, &Why::Offline.line(count(s)), true, false, Some(json!({"held": id})));
}

/// 켜질 때: 묻던 묶음은 다시 기다리게 하고, 다시 켜지느라 끊긴 답도 받아 둔다.
fn restore(s: &Store) {
    settle(s);
    for r in s.q("SELECT DISTINCT sent FROM held WHERE state='sent'", []) {
        back(s, r.i("sent"), 0);
    }
    let sql = "SELECT id, extra FROM talk WHERE role='hub' AND failed=1 AND text LIKE ? AND at>? ORDER BY id";
    for r in s.q(sql, (format!("{CUT}%"), now() - 86400.0)) {
        let ex = r.json("extra");
        if !ex["held"].is_null() {
            continue;
        }
        let Some(me) = s.one("SELECT id,text,extra,at FROM talk WHERE id=? AND role='me'", [int(&ex["reply_to"])]) else { continue };
        let files = Some(st(&me.json("extra")["_att_raw"]).to_string()).filter(|f| !f.is_empty()).map(|f| format!("{ATT_MARK}{f}"));
        let here = threads::of(s, "talk", r.i("id")).map(|t| json!({"thread": t})).unwrap_or_default();
        let text = format!("{}{}", me.s("text"), files.unwrap_or_default());
        let t = Turn { me: me.i("id"), reply: r.i("id"), text, src: "hub".into(), here, ..Default::default() };
        let id = add(s, &t, &Why::Restart, me.f("at"));
        s.set_talk(t.reply, &Why::Restart.line(0), true, false, Some(json!({"held": id})));
    }
}

// ---------------------------------------------------------------- 풀리면 차례로
fn tick(app: &A) {
    let s = &app.store;
    settle(s);
    if s.n("SELECT COUNT(*) FROM held WHERE state='sent'", []) > 0 {
        return; // 하나씩 묻는다
    }
    let (planned, new): (Vec<Row>, Vec<Row>) = waiting(s).into_iter().partition(|r| !r.v("batch").is_null());
    if let Some(g) = first_ready(app, planned) {
        return send(app, &g);
    }
    let held = app.of::<Held>();
    let mut since = held.since.lock();
    if first_ready(app, new.clone()).is_none() {
        *since = None;
        return;
    }
    let t = now();
    let gather = if new.iter().all(|r| r.s("why") == "none") { GATHER_NEW } else { GATHER };
    let last = new.iter().map(|r| r.f("at")).fold(0.0, f64::max);
    if t - *since.get_or_insert(t) < gather || t - last < QUIET.min(gather) {
        return;
    }
    *since = None;
    let told = arrange(s, new);
    if !told.is_empty() {
        say(app, &told, json!({}));
    }
    if let Some(g) = first_ready(app, waiting(s)) {
        send(app, &g);
    }
}

/// 지금 답할 AI 가 있는 첫 묶음. 로그인이 풀린 AI 만 있으면 다시 로그인할 때까지 기다린다.
fn first_ready(app: &A, rows: Vec<Row>) -> Option<Group> {
    let ready = |g: &Group| reply::candidates(app, &turn(g, 0)).iter().any(|c| !engines::signed_out(app, c.ai.name()));
    order::groups(rows).into_iter().find(ready)
}

fn turn(g: &Group, reply: i64) -> Turn {
    let r = &g.rows[0];
    let seat = r.json("seat");
    Turn {
        me: r.i("me"),
        reply,
        text: g.text(),
        src: r.s("src").into(),
        forced: g.rows.len() == 1 && r.b("forced"),
        want: seat["want"].as_str().map(String::from),
        here: seat["here"].clone(),
    }
}

/// 모인 말을 한 번 정리한다: 때가 지난 말은 건너뛰고, 같은 링크만 다시 보낸 말은 접고, 차례를 적는다 → 대화에 알릴 글.
fn arrange(s: &Store, rows: Vec<Row>) -> String {
    let (t, total) = (now(), rows.len());
    let since = match () {
        _ if rows.iter().any(|r| ["limit", "join"].contains(&r.s("why"))) => "한도가 풀려서",
        _ if rows.iter().any(|r| r.s("why") == "none") => "AI 가 연결돼서",
        _ if rows.iter().any(|r| r.s("why") == "offline") => "plop 이 꺼져 있던 동안",
        _ => "plop 이 다시 켜져서",
    };
    let (mut live, mut late, mut folded) = (vec![], vec![], 0);
    let mut seen: HashMap<i64, HashSet<String>> = HashMap::new();
    for r in rows {
        if let Some(due) = order::missed(&r, t) {
            set(s, r.i("id"), "skipped", &format!("말한 때({})가 지났어요", clock(due)));
            late.push(format!("「{}」", order::brief(r.s("text"), 20)));
        } else if order::again(&r, seen.entry(r.i("grp")).or_default()) {
            set(s, r.i("id"), "merged", "같은 링크를 다시 보낸 것이라 앞 말에 합쳤어요");
            folded += 1;
        } else {
            live.push(r);
        }
    }
    let plan = order::groups(live);
    for g in &plan {
        s.x("UPDATE held SET tier=?, batch=?, updated=? WHERE state='wait' AND grp=?", (g.tier, t as i64, t, g.id));
    }
    if total < 2 && late.is_empty() {
        return String::new();
    }
    let mut lines = vec![format!("{since} 기다리던 말 {total}개를 {}묶음으로 정리했어요. 이 순서로 차례로 할게요.", plan.len())];
    lines.extend(plan.iter().enumerate().map(|(n, g)| format!("{}. {}", n + 1, g.title(t))));
    if folded > 0 {
        lines.push(format!("같은 링크를 다시 보낸 것 {folded}개는 앞 말에 합쳤어요."));
    }
    if !late.is_empty() {
        let names = late.iter().take(3).cloned().collect::<Vec<_>>().join(", ");
        lines.push(format!("때가 지난 말 {}개는 건너뛰었어요: {names}. 필요하면 다시 보내 주세요.", late.len()));
    }
    lines.join("\n")
}

/// 묶음 하나를 새 답 자리로 다시 묻는다. 예전 자리는 위에 묻혀 보이지 않는다.
fn send(app: &A, g: &Group) {
    let s = &app.store;
    let old = g.rows[0].i("reply");
    let reply = s.add_talk("hub", "", false, json!({"retry_of": old, "held_send": g.id}));
    if let Some(t) = threads::of(s, "talk", old) {
        threads::attach(s, "talk", reply, t);
    }
    s.x("UPDATE held SET state='sent', sent=?, updated=? WHERE state='wait' AND grp=?", (reply, now(), g.id));
    s.changed();
    reply::ask(app, turn(g, reply));
}

/// 묻던 것이 끝났으면 맺는다. 답하지 못했으면 세 번까지 다시 기다리게 한다.
fn settle(s: &Store) {
    let sql = "SELECT h.sent, MAX(h.tries) tries, MIN(h.updated) since, t.id line, t.done, t.failed
               FROM held h LEFT JOIN talk t ON t.id=h.sent WHERE h.state='sent' GROUP BY h.sent";
    for r in s.q(sql, []) {
        let reply = r.i("sent");
        match () {
            _ if r.v("line").is_null() => back(s, reply, 0),
            _ if !r.b("done") && now() - r.f("since") > LONG => close(s, reply, "done", "답이 오래 걸려 기다리지 않고 다음으로 넘어갔어요"),
            _ if !r.b("done") => {}
            _ if r.b("failed") && r.i("tries") + 1 < TRIES => back(s, reply, 1),
            _ if r.b("failed") => close(s, reply, "failed", "세 번 해 봤지만 답하지 못했어요"),
            _ => answered(s, reply),
        }
    }
}

/// 묻던 묶음을 다시 기다리게 하고 그 답 자리를 거둔다.
fn back(s: &Store, reply: i64, tries: i64) {
    s.x("UPDATE held SET state='wait', sent=NULL, batch=NULL, tries=tries+?, updated=? WHERE state='sent' AND sent=?", (tries, now(), reply));
    s.x("DELETE FROM talk WHERE id=?", [reply]);
    s.x("DELETE FROM thread_items WHERE kind='talk' AND ref=?", [reply]);
    s.changed();
}

fn close(s: &Store, reply: i64, state: &str, note: &str) {
    s.x("UPDATE held SET state=?, note=NULLIF(?,''), updated=? WHERE sent=?", (state, note, now(), reply));
    s.changed();
}

/// 답한 묶음: 예전 자리에 아래에서 답했다고 적고, 때가 걸린 말에서 생긴 일은 줄 맨 앞으로.
fn answered(s: &Store, reply: i64) {
    let ex = s.talk_extra(reply);
    let id = |j: &Value| j.as_i64().or(j["id"].as_i64());
    let jobs: Vec<i64> = ["moved", "then"].iter().flat_map(|k| ex[*k]["jobs"].as_array().into_iter().flatten().filter_map(id)).collect();
    let rows = s.q("SELECT reply, tier FROM held WHERE sent=?", [reply]);
    if !jobs.is_empty() && rows.iter().any(|r| r.i("tier") == order::URGENT_TIER) {
        s.reorder(&jobs);
    }
    for r in rows {
        s.x("UPDATE talk SET text=text||? WHERE id=? AND text NOT LIKE ?", (format!("\n\n{BELOW}"), r.i("reply"), format!("%{BELOW}")));
    }
    close(s, reply, "done", "");
}

fn set(s: &Store, id: i64, state: &str, note: &str) {
    s.x("UPDATE held SET state=?, note=NULLIF(?,''), updated=? WHERE id=?", (state, note, now(), id));
}

// ---------------------------------------------------------------- 보기와 고르기
fn listing(s: &Store) -> Vec<Value> {
    let sql =
        "SELECT * FROM held WHERE state IN ('wait','sent') OR (updated>? AND state IN ('skipped','failed','canceled')) ORDER BY pin DESC, wrote, id LIMIT 30";
    s.q(sql, [now() - 86400.0])
        .iter()
        .map(|r| {
            json!({"id": r.i("id"), "grp": r.i("grp"), "state": r.s("state"), "why": r.s("why"), "title": order::brief(r.s("text"), 40),
                   "at": clock(r.f("wrote")), "note": r.s("note")})
        })
        .collect()
}

fn r_list(app: &A, _: &Rq) -> Res {
    Ok(Reply::Json(json!({"ok": true, "wait": count(&app.store), "items": listing(&app.store)})))
}

/// POST /held/<번호> {"act": "drop"(빼기) | "first"(앞으로) | "go"(다시 넣기)}
fn r_act(app: &A, rq: &Rq) -> Res {
    let s = &app.store;
    let Some(r) = s.one("SELECT * FROM held WHERE id=?", [rq.n(0)]) else { return bad(400, "받아 둔 말 목록에 없어요.") };
    let (id, state) = (r.i("id"), r.s("state"));
    match rq.body()?.get("act").map(st).unwrap_or("") {
        "drop" if !["wait", "skipped", "failed"].contains(&state) => return bad(400, "이미 보낸 말이라 뺄 수 없어요."),
        "drop" => set(s, id, "canceled", "사람이 뺐어요"),
        "first" if state != "wait" => return bad(400, "기다리는 말만 앞으로 뺄 수 있어요."),
        "first" => {
            let top = s.n("SELECT IFNULL(MAX(pin),0) FROM held WHERE state='wait'", []);
            s.x("UPDATE held SET pin=?, updated=? WHERE state='wait' AND grp=?", (top + 1, now(), r.i("grp")));
        }
        "go" if !["skipped", "failed", "canceled"].contains(&state) => return bad(400, "건너뛰었거나 뺀 말만 다시 넣을 수 있어요."),
        "go" => {
            // 때가 지나 건너뛴 말도 지금 쓴 말로 보고 다시 묻는다
            s.x("UPDATE held SET state='wait', tries=0, batch=NULL, sent=NULL, note=NULL, wrote=?, updated=? WHERE id=?", (now(), now(), id));
        }
        _ => return bad(400, "act 는 drop(빼기), first(앞으로), go(다시 넣기) 가운데 하나여야 해요."),
    }
    s.changed();
    Ok(Reply::Json(json!({"ok": true, "items": listing(s)})))
}

/// POST /capture/held {items: [{text, at, rid?}], src?}: 폰이 plop 에 닿지 못하는 동안 맡아 둔 말. 글마다 제 번호로 한 번만 받는다.
fn r_receive(app: &A, rq: &Rq) -> Res {
    let s = &app.store;
    let body = rq.body()?;
    let src = if matches!(rq.from, Peer::Phone(_)) { "phone" } else { body.get("src").map(st).filter(|s| !s.is_empty()).unwrap_or("phone") };
    let mut items = parcel(body.get("items").unwrap_or(&Value::Null))?;
    if let [(_, text, None)] = &items[..] {
        return Ok(Reply::Json(super::take(app, Line { text: text.clone(), src: src.into(), ..Default::default() })?));
    }
    items.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut accepted = vec![];
    for (at, text, rid) in &items {
        let Some(rid) = rid else {
            offline(app, text, src, *at);
            continue;
        };
        let key = json!({"rid": rid, "held": text, "at": at, "src": src});
        once::run(s, key.as_object().unwrap_or(&Map::new()), || {
            offline(app, text, src, *at);
            Ok(json!({"held": true}))
        })?;
        accepted.push(rid.clone());
    }
    let mut out = json!({"ok": true, "held": items.len(), "wait": count(s)});
    if !accepted.is_empty() {
        out["accepted"] = json!(accepted);
    }
    Ok(Reply::Json(out))
}

type Parcel = (f64, String, Option<String>);

/// 꾸러미의 글들 (쓴 때, 글, 보내기 번호). 번호는 모두 있거나 모두 없어야 한다.
fn parcel(v: &Value) -> Result<Vec<Parcel>, Bad> {
    let list = v.as_array().filter(|a| (1..=50).contains(&a.len())).ok_or(Bad::new(400, "글은 한 번에 1개부터 50개까지 보낼 수 있어요."))?;
    let numbered = list.iter().any(|x| !x["rid"].is_null());
    let mut out: Vec<Parcel> = vec![];
    for x in list {
        let text = Some(st(&x["text"])).filter(|t| !t.trim().is_empty()).ok_or(Bad::new(400, "비어 있는 글이 있어요."))?;
        let rid = x["rid"].as_str().filter(|r| once::valid(r)).map(String::from);
        if numbered && (rid.is_none() || out.iter().any(|o| o.2 == rid)) {
            return bad(400, "맡아 둔 글마다 서로 다른 보내기 번호가 필요해요.");
        }
        let at = num(&x["at"]);
        if !(0.0..1e12).contains(&at) {
            return bad(400, "글을 쓴 시각을 확인해 주세요.");
        }
        out.push((at, text.into(), rid));
    }
    Ok(out)
}

fn routes(r: &mut Router) {
    r.get("/held", r_list);
    r.post("/held/{n}", r_act);
    r.post("/capture/held", r_receive);
}

fn state(app: &A, out: &mut Map<String, Value>) {
    let n = count(&app.store);
    if n > 0 {
        let items: Vec<Value> = listing(&app.store).into_iter().filter(|x| x["state"] == "wait").take(10).collect();
        out.insert("held".into(), json!({"wait": n, "items": items}));
    }
}

pub(super) fn tables(s: &Store) {
    s.script(TABLE);
}

fn start(app: &A) {
    tables(&app.store);
    restore(&app.store);
}

pub const PIECE: Piece = Piece { name: "held", routes, state, start, every: 3, tick, ..Piece::NONE };

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::memory_store;

    fn store() -> Store {
        let s = memory_store();
        tables(&s);
        s
    }

    fn told(s: &Store, text: &str, why: &Why, ago: f64) -> Turn {
        let t = Turn { forced: false, ..open(s, &Line { text: text.into(), src: "hub".into(), ..Default::default() }) };
        add(s, &t, why, now() - ago);
        s.set_talk(t.reply, "받아 뒀어요.", true, false, None);
        t
    }

    /// 묶음을 보낸 것처럼 적고 새 답 자리를 준다.
    fn sent(s: &Store) -> i64 {
        let g = order::groups(waiting(s)).remove(0);
        let reply = s.add_talk("hub", "", false, json!({"held_send": g.id}));
        s.x("UPDATE held SET state='sent', sent=?, updated=? WHERE grp=?", (reply, now(), g.id));
        reply
    }

    fn states(s: &Store) -> Vec<String> {
        s.q("SELECT state FROM held ORDER BY id", []).iter().map(|r| r.s("state").to_string()).collect()
    }

    #[test]
    fn waiting_words_are_put_in_order_once() {
        let s = store();
        let limit = Why::Limit { ai: "Claude".into(), until: None };
        told(&s, "앱 화면 만들어 줘", &limit, 5000.0);
        told(&s, "https://a.kr/x 요약해 줘", &limit, 4000.0);
        told(&s, "https://a.kr/x", &Why::Join, 3000.0);
        told(&s, "10분 뒤 알려 줘", &limit, 2000.0);
        let said = arrange(&s, waiting(&s));
        assert_eq!(states(&s), ["wait", "wait", "merged", "skipped"]);
        let lines: Vec<&str> = said.lines().collect();
        assert_eq!(lines[0], "한도가 풀려서 기다리던 말 4개를 2묶음으로 정리했어요. 이 순서로 차례로 할게요.");
        assert_eq!(lines[1..3], ["1. 「링크 요약해 줘」", "2. 「앱 화면 만들어 줘」"]);
        assert!(lines[4].starts_with("때가 지난 말 1개는 건너뛰었어요: 「10분 뒤 알려 줘」."), "{said}");
        assert!(waiting(&s).iter().all(|r| r.b("batch")));
    }

    #[test]
    fn one_word_is_answered_without_a_notice() {
        let s = store();
        told(&s, "고래는 왜 물을 뿜어?", &Why::NoAi, 5.0);
        assert_eq!(arrange(&s, waiting(&s)), "");
    }

    #[test]
    fn a_failed_answer_is_asked_again_three_times() {
        let s = store();
        told(&s, "고래는 왜 물을 뿜어?", &Why::NoAi, 5.0);
        for want in ["wait", "wait", "failed"] {
            let reply = sent(&s);
            settle(&s);
            assert_eq!(states(&s), ["sent"], "아직 답하는 중");
            s.set_talk(reply, "답하지 못했어요.", true, true, None);
            settle(&s);
            assert_eq!(states(&s), [want]);
        }
    }

    #[test]
    fn an_answer_below_is_told_at_the_old_place() {
        let s = store();
        let t = told(&s, "고래는 왜 물을 뿜어?", &Why::NoAi, 5.0);
        let reply = sent(&s);
        s.set_talk(reply, "숨을 쉬는 거예요.", true, false, None);
        settle(&s);
        settle(&s);
        assert_eq!(states(&s), ["done"]);
        assert_eq!(s.one("SELECT text FROM talk WHERE id=?", [t.reply]).unwrap().s("text"), format!("받아 뒀어요.\n\n{BELOW}"));
    }

    #[test]
    fn a_restart_keeps_what_was_cut() {
        let s = store();
        told(&s, "묻던 말", &Why::NoAi, 5.0);
        let reply = sent(&s);
        let cut = open(&s, &Line { text: "끊긴 말".into(), att: format!("{ATT_MARK}- 사진: 1.png"), ..Default::default() });
        s.set_talk(cut.reply, &format!("{CUT}. 다시 물어봐 주세요."), true, true, None);
        restore(&s);
        restore(&s);
        assert_eq!(states(&s), ["wait", "wait"]);
        assert!(s.one("SELECT id FROM talk WHERE id=?", [reply]).is_none(), "묻던 자리는 거둔다");
        assert_eq!(waiting(&s)[1].s("text"), format!("끊긴 말{ATT_MARK}- 사진: 1.png"));
    }

    #[test]
    fn a_parcel_needs_its_own_numbers() {
        let of = |v: Value| parcel(&v).map(|p| p.len()).map_err(|b| b.msg);
        assert_eq!(of(json!([{"text": "하나", "at": 1.0, "rid": "phone-0001"}, {"text": "둘", "at": 2.0, "rid": "phone-0002"}])), Ok(2));
        assert!(of(json!([{"text": "하나", "rid": "phone-0001"}, {"text": "둘", "rid": "phone-0001"}])).is_err());
        assert!(of(json!([{"text": " "}])).is_err());
        assert!(of(json!([])).is_err());
    }
}
