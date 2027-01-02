//! 여러 AI 로 견주기(server/aiflow.py 의 race): 같은 일을 AI 마다 따로 맡기고, 다 끝나면 카드 한 장에서 하나를 고른다.
//! 고친 것은 고를 때까지 원본에 넣지 않고 자리에 둔다. 고른 안만 넣고 나머지는 버린다(버린 것은 되살릴 수 있다).
use super::{about, capture, moves, tasks, Line};
use crate::choice::{self, Question};
use crate::engines::{self, Auth, Role};
use crate::prelude::*;
use crate::{drafts, models, rules, site, threads, work};
use std::collections::HashMap;

const MOST: usize = 4;
const ENDED: [&str; 3] = ["done", "failed", "canceled"];
const ASK: &str = "여러 AI의 결과 중 어느 것으로 할까요?";
const WHY: &str = "선택한 결과만 원본에 합치고 나머지는 버려요. 버린 결과는 복원할 수 있어요.";
const FEW: &str = "비교하려면 AI가 둘 이상 필요해요. 지금 쓸 수 있는 AI가 부족해요.";

/// 견줄 AI 하나: 맡길 이름("claude", "claude:opus")과 보일 이름.
pub type Seat = (String, String);

fn key(group: &str) -> String {
    format!("race:{group}")
}

/// 이 일이 든 묶음의 이름과 기록 {jobs: [{job, engine, label}], thread, at, card, picked, over}.
fn of(s: &Store, job: i64) -> Option<(String, Value)> {
    let group = st(&s.get(&format!("race_of:{job}"))).to_string();
    let rec = s.get(&key(&group));
    rec.is_object().then_some((group, rec))
}

/// 아직 고르지 않은 견주기에 든 일인가. 그동안은 원본에 넣지 않는다.
pub fn waits(s: &Store, job: i64) -> bool {
    of(s, job).is_some_and(|(_, r)| r["picked"].is_null() && r["over"].is_null())
}

fn jobs(rec: &Value) -> Vec<i64> {
    rec["jobs"].as_array().into_iter().flatten().map(|j| int(&j["job"])).collect()
}

fn label(rec: &Value, job: i64) -> String {
    rec["jobs"].as_array().into_iter().flatten().find(|j| j["job"] == job).map(|j| st(&j["label"]).into()).unwrap_or_default()
}

/// 한도에 닿아 다른 AI 가 이어받았으면 정말 한 AI 의 이름으로. 이름이 같아지면 번호를 붙인다.
fn true_names(s: &Store, rec: &mut Value) {
    let mut seen: Vec<String> = vec![];
    for j in rec["jobs"].as_array_mut().into_iter().flatten() {
        let did = s.job(int(&j["job"])).and_then(|row| row.os("engine").map(String::from)).unwrap_or_default();
        let mut name = st(&j["label"]).to_string();
        if !did.is_empty() && st(&j["engine"]).split(':').next() != Some(&did) {
            name = engines::get(&did).map_or(did, |e| e.label());
        }
        if seen.contains(&name) {
            name = format!("{name} {}", seen.iter().filter(|x| x.starts_with(&name)).count() + 1);
        }
        seen.push(name.clone());
        j["label"] = json!(name);
    }
}

/// 기록 한 군데를 고친다. 이미 정해진 묶음이면 None.
fn settle(s: &Store, group: &str, part: Value) -> Option<Value> {
    let _one = s.lock();
    let mut rec = s.get(&key(group));
    if !rec.is_object() || !rec["picked"].is_null() {
        return None;
    }
    for (k, v) in part.as_object().into_iter().flatten() {
        rec[k] = v.clone();
    }
    s.set(&key(group), rec.clone());
    Some(rec)
}

/// 하나라도 아직 하고 있는 견주기의 일에 표를 단다: `race: {group, label, engine}`. 화면이 한 카드에 AI 마다 한 줄로 모은다.
pub fn tag(s: &Store, items: &mut [Value]) {
    let mut known: HashMap<String, bool> = HashMap::new();
    for it in items {
        let job = int(if it["kind"] == "job" { &it["id"] } else { &it["job"] });
        let Some((group, rec)) = Some(job).filter(|j| *j > 0).and_then(|j| of(s, j)) else { continue };
        let goes = *known.entry(group.clone()).or_insert_with(|| {
            let ended = |j: &i64| s.job(*j).is_none_or(|j| ENDED.contains(&j.s("status")));
            ["card", "picked", "over"].iter().all(|k| rec[k].is_null()) && !jobs(&rec).iter().all(ended)
        });
        let lane = rec["jobs"].as_array().into_iter().flatten().find(|j| j["job"] == job);
        if let Some(lane) = lane.filter(|_| goes) {
            it["race"] = json!({"group": group, "label": lane["label"], "engine": lane["engine"]});
        }
    }
}

/// 한 견주기에 든 서로 다른 AI 의 일인가. 저마다 제 자리에서 하므로 한 스레드여도 나란히 돈다. 같은 AI 의 두 모델은 나누던 이야기를 함께 써서 하나씩.
pub fn side_by_side(s: &Store, a: i64, b: i64) -> bool {
    let (Some((one, rec)), Some((other, _))) = (of(s, a), of(s, b)) else { return false };
    let ai =
        |job: i64| rec["jobs"].as_array().into_iter().flatten().find(|j| j["job"] == job).map(|j| st(&j["engine"]).split(':').next().unwrap_or("").to_string());
    one == other && ai(a) != ai(b)
}

/// 일하는 AI 에게: 서로 묻거나 나누지 않게.
pub fn job_note(s: &Store, job: i64) -> &'static str {
    if waits(s, job) {
        "\n\n[여러 AI 로 비교하기] 같은 일을 다른 AI 도 따로 하고 있다. 사용자가 결과를 비교해 하나를 고른다. 네 방식대로 끝까지 완성한다."
    } else {
        ""
    }
}

fn seats(app: &A, said: &Value) -> Result<Vec<Seat>, Bad> {
    let mut out: Vec<Seat> = vec![];
    for name in said.as_array().into_iter().flatten().filter_map(Value::as_str) {
        let (engine, model) = name.split_once(':').unwrap_or((name, ""));
        let Some(e) = engines::get(engine) else { return bad(404, "없는 AI예요.") };
        if !e.available() || engines::resting(app, engine).is_some() {
            return bad(409, "고른 AI 가운데 지금 쓸 수 없는 것이 있어요. 설정 > AI 에서 확인해 주세요.");
        }
        let label = if model.is_empty() { e.label() } else { format!("{} {}", e.label(), models::label(engine, model)) };
        if !out.iter().any(|x| x.0 == name) {
            out.push((name.into(), label));
        }
    }
    if out.len() < 2 {
        for (e, _) in engines::chain(app, Role::Work, None).into_iter().filter(|(e, _)| e.auth() != Auth::Local) {
            if out.len() < 2 && !out.iter().any(|x| x.0.split(':').next() == Some(e.name())) {
                out.push((e.name().into(), e.label()));
            }
        }
    }
    out.truncate(MOST);
    if out.len() < 2 {
        return bad(409, FEW);
    }
    Ok(out)
}

/// 보낸 말을 AI 마다 일 하나씩으로.
pub(super) fn take(app: &A, line: Line) -> Result<Value, Bad> {
    let seats = seats(app, &line.here["race"])?;
    Ok(start(app, line, &seats))
}

pub fn start(app: &A, line: Line, seats: &[Seat]) -> Value {
    let s = &app.store;
    let Line { text, src, att, mut here, .. } = line;
    let bare = rules::strip_tag(text.trim()).0.to_string();
    let project = [&here["project"], &here["room"]].iter().find_map(|p| threads::project(s, p.as_str()?, true));
    let thread = here["thread"].as_i64().unwrap_or_else(|| threads::open(s, project.as_deref(), &moves::title(&text)));
    here["thread"] = json!(thread);
    let me = s.add_talk("me", &format!("{}{att}", text.trim()), true, json!({}));
    threads::attach(s, "talk", me, thread);
    if let Some(j) = about::meant(s, &here, &bare) {
        drafts::passed(s, j.i("id"));
    }
    let whole = format!("{}{}{att}", text.trim(), st(&here["refs"]));
    let parts: Vec<Value> = seats
        .iter()
        .map(|(engine, _)| {
            let from = tasks::From { text: whole.clone(), src: &src, want: Some(engine), here: &here, handed: false };
            tasks::add(app, &from, std::slice::from_ref(&bare)).parts.remove(0)
        })
        .collect();
    let ids: Vec<i64> = parts.iter().map(|p| int(&p["id"])).collect();
    let group = format!("r{}", ids[0]);
    let list: Vec<Value> = ids.iter().zip(seats).map(|(id, (engine, label))| json!({"job": id, "engine": engine, "label": label})).collect();
    // 기록이 일보다 먼저다: 빨리 끝난 일이 그 전에 원본에 들어가지 않게
    s.set(&key(&group), json!({"jobs": list, "thread": thread, "at": now()}));
    ids.iter().for_each(|id| s.set(&format!("race_of:{id}"), group.as_str()));
    let names = seats.iter().map(|x| x.1.as_str()).collect::<Vec<_>>().join(", ");
    let task = moves::title(parts[0]["title"].as_str().filter(|t| !t.is_empty()).unwrap_or(&bare));
    let say = format!("‘{task}’ 작업을 {names}에게 따로 맡겼어요. 모두 끝나면 결과를 비교해서 보여 드릴게요.");
    let reply = s.add_talk("hub", &say, true, json!({"reply_to": me, "trace": {"jobs": ids}, "ack": {"by": "race"}}));
    threads::attach(s, "talk", reply, thread);
    for id in &ids {
        s.update_job(*id, json!({"status": "queued", "step": 1}));
    }
    work::kick(app);
    s.changed();
    json!({"parts": parts, "talk": {"id": me, "reply_id": reply}, "thread": thread, "group": group, "jobs": ids, "say": say})
}

/// 다 끝났으면 고르는 카드를 낸다. 하나만 끝까지 갔으면 견줄 것이 없으니 그 안을 넣을지만 묻는다.
fn close(app: &A, group: &str) {
    let s = &app.store;
    let good: Vec<i64> = {
        let _one = s.lock();
        let rec = s.get(&key(group));
        let all: Vec<Row> = jobs(&rec).into_iter().filter_map(|j| s.job(j)).collect();
        let ended = |j: &Row| ENDED.contains(&j.s("status"));
        if !rec["card"].is_null() || !rec["picked"].is_null() || !all.iter().all(ended) {
            return;
        }
        if settle(s, group, json!({"card": 0})).is_none() {
            return;
        }
        all.iter().filter(|j| j.s("status") == "done").map(|j| j.i("id")).collect()
    };
    let mut rec = s.get(&key(group));
    true_names(s, &mut rec);
    settle(s, group, json!({"jobs": rec["jobs"]}));
    if good.len() < 2 {
        settle(s, group, json!({"over": now()}));
        good.iter().for_each(|j| site::only_one(app, *j));
        s.changed();
        return;
    }
    let one = |j: &i64| json!({"label": label(&rec, *j), "does": s.job(*j).map(|j| threads::head_of(&j)), "job": j});
    let (q, options) = (json!(ASK), json!(good.iter().map(one).collect::<Vec<_>>()));
    let why = if good.iter().any(|j| site::mark(app, *j).held) { json!(WHY) } else { Value::Null };
    let card = Question { q: &q, options: &options, rec: &Value::Null, why: &why, hold: false, via: "race", race: Some(group), then: None };
    if let Ok(id) = choice::create(s, good[good.len() - 1], &card) {
        settle(s, group, json!({"card": id}));
    }
}

/// 이 안으로 정한다: 자리에 둔 것을 원본에 넣고 나머지 안은 버린다.
pub fn pick(app: &A, group: &str, job: i64) -> Result<Value, Bad> {
    let s = &app.store;
    let rec = s.get(&key(group));
    if !jobs(&rec).contains(&job) {
        return bad(404, "비교 기록을 찾지 못했어요.");
    }
    site::still(app, job)?;
    if settle(s, group, json!({"picked": job, "picked_at": now()})).is_none() {
        return bad(409, "이미 골랐어요.");
    }
    if let Some(card) = rec["card"].as_i64().filter(|c| *c > 0) {
        choice::drop_card(s, card, "다른 곳에서 골랐어요");
    }
    let name = label(&rec, job);
    let mut out = if site::mark(app, job).held { site::put_in(app, job) } else { json!({"ok": true, "say": format!("{name}의 결과로 정했어요.")}) };
    if out["result"].is_object() && out["ok"] == true {
        out["say"] = json!(format!("{name}의 결과를 원본에 합쳤어요."));
        out["undo"] = site::undo_call(job);
    }
    s.note_quiet(job, "여러 AI의 결과 중 이 결과를 골랐어요.");
    for other in jobs(&rec).into_iter().filter(|j| *j != job) {
        if site::leave(app, other) {
            s.note_quiet(other, "비교한 결과 중 다른 것을 골라서 이 결과는 원본에 합치지 않았어요.");
        }
    }
    s.changed();
    (out["picked"], out["group"]) = (json!(job), json!(group));
    Ok(out)
}

/// 결과의 '원본에 합치기'를 카드보다 먼저 눌렀을 때: 그 안을 고른 것이다.
pub fn put(app: &A, job: i64) -> Option<Result<Value, Bad>> {
    let (group, _) = of(&app.store, job).filter(|_| waits(&app.store, job))?;
    Some(pick(app, &group, job))
}

/// 고르지 않기로 했다. 안은 모두 제자리에 두고, 결과에서 하나씩 넣거나 버릴 수 있다.
pub fn leave_all(s: &Store, group: &str) {
    settle(s, group, json!({"over": now()}));
}

fn view(app: &A, rq: &Rq) -> Res {
    let rec = app.store.get(&key(rq.s(0)));
    if !rec.is_object() {
        return bad(404, "비교 기록을 찾지 못했어요.");
    }
    let one = |j: &Value| {
        let row = app.store.job(int(&j["job"])).unwrap_or_default();
        json!({"job": j["job"], "engine": j["engine"], "label": j["label"], "status": row.v("status"), "summary": threads::head_of(&row)})
    };
    let list: Vec<Value> = rec["jobs"].as_array().into_iter().flatten().map(one).collect();
    let card = rec["card"].as_i64().filter(|c| *c > 0);
    Ok(json!({"group": rq.s(0), "thread": rec["thread"], "jobs": list, "card": card, "picked": rec["picked"]}).into())
}

/// POST /race {engines?, 그 밖은 /capture 와 같은 칸}.
fn open(app: &A, rq: &Rq) -> Res {
    let mut d = rq.body()?;
    let who = d.shift_remove("engines").filter(Value::is_array).unwrap_or_else(|| json!([]));
    d.insert("race".into(), who);
    capture::send(app, rq, d)
}

fn tick(app: &A) {
    let open = app.store.q("SELECT substr(k,6) AS name FROM kv WHERE k>='race:' AND k<'race;' AND v NOT LIKE '%\"card\":%'", []);
    open.iter().for_each(|r| close(app, r.s("name")));
}

pub const PIECE: Piece = Piece {
    name: "race",
    routes: |r| {
        r.post("/race", open);
        r.get("/race/{s}", view);
    },
    every: 3,
    tick,
    ..Piece::NONE
};
