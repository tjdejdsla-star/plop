//! 처음 켠 사람에게 보이는 안내(server/firstrun.py). 장면은 web/welcome 이 그리고, 여기는 고른 값과 끝난 때를 적는다.
//!
//! 끝난 뒤에는 "처음 해 볼 것"을 보인다. 적은 것이 아니라 실제로 한 일을 보고 끝났는지 안다.
mod folders;

use crate::prelude::*;
use crate::{awake, engines, permissions, workfolders};

const KEY: &str = "firstrun";
const VIEWS: [&str; 2] = ["simple", "detail"];

fn status(app: &A) -> Value {
    let rec = app.store.get(KEY);
    let view = VIEWS.into_iter().find(|v| conf::get()["view"] == json!(v)).unwrap_or(VIEWS[0]);
    let mut notify = json!({"asked": truthy(&rec["notify_asked"])});
    if !rec["notify_allowed"].is_null() {
        notify["allowed"] = rec["notify_allowed"].clone();
    }
    let mut out = json!({
        "done_at": rec["done_at"], "ai": engines::connections(app), "perm": permissions::level(), "notify": notify,
        "suggest": crate::suggest::enabled(&app.store), "awake": awake::status(app)["on"], "view": view, "storage": home(), "folders": folders::used(app),
    });
    if engines::none_ready(app) {
        out["no_ai"] = json!(true);
    }
    out
}

/// 첨부 파일과 새 자료를 두는 폴더.
fn home() -> Value {
    let at = conf::workshop_dir();
    json!({"name": at.file_name().unwrap_or_default().to_string_lossy(), "short": workfolders::short(&at), "path": at.to_string_lossy(), "outputs": workfolders::short(&conf::drafts_dir())})
}

/// 고른 것을 한꺼번에 살핀 뒤에 적는다. 하나라도 틀리면 아무것도 적지 않는다.
fn finish(app: &A, rq: &Rq) -> Res {
    let d = Value::Object(rq.body()?);
    let flag = |k: &str| match &d[k] {
        Value::Null => Ok(None),
        Value::Bool(b) => Ok(Some(*b)),
        _ => bad(400, format!("{k} 는 true 또는 false 여야 해요.")),
    };
    let suggest = flag("suggest")?;
    let (stay, notify, dirs) = (flag("awake")?, flag("notify")?, folders::chosen(&workfolders::Ground::now(), &d["folders"])?);
    let mut patch = Map::new();
    if !d["perm"].is_null() {
        patch.extend(permissions::level_patch(&d["perm"]).map_err(|why| Bad::new(400, why))?);
    }
    match &d["view"] {
        Value::Null => {}
        v if VIEWS.contains(&st(v)) => drop(patch.insert("view".into(), v.clone())),
        _ => return bad(400, "view 는 simple 또는 detail 이에요."),
    }
    conf::save(Value::Object(patch)).and_then(|_| if stay.is_some() { awake::set(stay, None) } else { Ok(()) }).map_err(|e| Bad::new(500, e))?;
    // 예전 앱에서 이 항목을 보내지 않았다면 안내 중의 선택을 유지한다.
    if suggest.is_some() || (!finished(&app.store) && !crate::suggest::enabled(&app.store)) {
        crate::suggest::turn(&app.store, suggest.unwrap_or(false));
    }
    let mut rec = record(app);
    rec["done_at"] = json!(now() as i64);
    rec["closed"] = json!(false);
    rec.as_object_mut().map(|r| r.shift_remove("reset"));
    if let Some(ok) = notify {
        rec["notify_asked"] = json!(true);
        rec["notify_allowed"] = json!(ok);
    }
    if !dirs.is_empty() {
        rec["folders"] = json!(dirs);
    }
    app.store.set(KEY, rec);
    let made = folders::link(app, &dirs)?;
    app.store.changed();
    let mut out = status(app);
    out["projects"] = json!(made);
    Ok(out.into())
}

fn record(app: &A) -> Value {
    match app.store.get(KEY) {
        v @ Value::Object(_) => v,
        _ => json!({}),
    }
}

/// 처음 안내를 다시 보인다. 고른 설정은 그대로 두고, 이미 쓰던 자료라도 다시 켤 때 끝낸 것으로 치지 않는다.
fn again(app: &A) -> Res {
    // 설정을 저장하기 전부터 먼저 찾아오기를 쓰던 사용자는 다시 안내를 열어도 그대로 둔다.
    if finished(&app.store) && crate::suggest::enabled(&app.store) {
        crate::suggest::turn(&app.store, true);
    }
    let mut rec = record(app);
    rec.as_object_mut().map(|r| r.shift_remove("done_at"));
    (rec["closed"], rec["reset"]) = (json!(false), json!(true));
    app.store.set(KEY, rec);
    app.store.changed();
    Ok(status(app).into())
}

/// "처음 해 볼 것" 닫기.
fn close(app: &A, rq: &Rq) -> Res {
    let mut rec = record(app);
    rec["closed"] = json!(rq.body()?.get("close").is_none_or(truthy));
    app.store.set(KEY, rec.clone());
    app.store.changed();
    Ok(json!({"ok": true, "todo": todo(&app.store, &rec, crate::link::paired(app))}).into())
}

fn todo(s: &Store, rec: &Value, phone: bool) -> Vec<Value> {
    let since = num(&rec["done_at"]);
    if since == 0.0 || truthy(&rec["closed"]) {
        return vec![];
    }
    let sent = s.n("SELECT EXISTS(SELECT 1 FROM jobs WHERE created>=?1) OR EXISTS(SELECT 1 FROM talk WHERE role='me' AND at>=?1)", [since]) > 0;
    // plop 이 스스로 둔 예약(하루 정리)은 치지 않는다
    let booked = s.n("SELECT EXISTS(SELECT 1 FROM sched WHERE created>=? AND IFNULL(src,'')!='plop')", [since]) > 0;
    let list = [("send", sent), ("phone", phone), ("schedule", booked)];
    if list.iter().all(|t| t.1) {
        return vec![];
    }
    list.iter().map(|(id, done)| json!({"id": id, "done": done})).collect()
}

pub(crate) fn finished(s: &Store) -> bool {
    truthy(&s.get(KEY)["done_at"])
}

/// 처음 안내를 아직 마치지 않았나.
pub fn waiting(app: &A) -> bool {
    !finished(&app.store)
}

fn state(app: &A, out: &mut Map<String, Value>) {
    let rec = app.store.get(KEY);
    let mut first = json!({"show": waiting(app), "todo": todo(&app.store, &rec, crate::link::paired(app))});
    if engines::none_ready(app) {
        first["no_ai"] = json!(true); // 안내가 끝난 뒤에도 알린다: 화면이 "AI 를 하나 이어 주세요" 띠를 띄운다
    }
    out.insert("firstrun".into(), first);
}

/// 이미 써 온 자료라면 안내를 끝낸 것으로 친다. 다시 보기는 설정 맨 아래에 있다.
fn start(app: &A) {
    let mut rec = record(app);
    if rec["done_at"].is_null() && !truthy(&rec["reset"]) && app.store.n("SELECT EXISTS(SELECT 1 FROM jobs)", []) > 0 {
        rec["done_at"] = json!(now() as i64);
        rec["closed"] = json!(true);
        app.store.set(KEY, rec);
    }
}

pub const PIECE: Piece = Piece {
    name: "firstrun",
    routes: |r| {
        r.get("/firstrun", |app, _| Ok(status(app).into()));
        r.post("/firstrun", finish);
        r.post("/firstrun/todo", close);
        r.post("/firstrun/reset", |app, _| again(app));
    },
    state,
    start,
    ..Piece::NONE
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{memory_store, NewJob};

    #[test]
    fn first_things_to_try_close_by_what_was_really_done() {
        let s = memory_store();
        crate::schedule::row::table(&s);
        assert!(todo(&s, &json!({}), false).is_empty());
        let rec = json!({"done_at": now() - 5.0});
        let done = |phone| todo(&s, &rec, phone).iter().map(|t| (st(&t["id"]).to_string(), t["done"] == true)).collect::<Vec<_>>();
        let want = |send, phone, booked| [("send", send), ("phone", phone), ("schedule", booked)].map(|(id, d)| (id.to_string(), d)).to_vec();
        assert_eq!(done(true), want(false, true, false));
        s.add_job(NewJob { title: "표 만들기".into(), ..Default::default() });
        assert_eq!(done(false), want(true, false, false));
        s.x("INSERT INTO sched(text,src,created) VALUES('하루 정리','plop',?1)", [now()]);
        assert_eq!(done(false), want(true, false, false));
        s.x("INSERT INTO sched(text,src,created) VALUES('날씨','hub',?1)", [now()]);
        assert_eq!(done(false), want(true, false, true));
        assert!(todo(&s, &rec, true).is_empty());
        assert!(todo(&s, &json!({"done_at": 1, "closed": true}), false).is_empty());
    }

    #[test]
    fn the_guide_says_where_new_things_are_kept() {
        let plop = crate::testing::Plop::new();
        let kept = &status(&plop.app)["storage"];
        assert_eq!(st(&kept["path"]), conf::workshop_dir().to_string_lossy());
        assert!(!st(&kept["name"]).is_empty() && !st(&kept["short"]).is_empty());
    }

    #[test]
    fn the_first_guide_can_be_seen_again() {
        let plop = crate::testing::Plop::new();
        let app = &plop.app;
        app.store.set(KEY, json!({"done_at": 5, "closed": true, "notify_asked": true}));
        app.store.add_job(NewJob { title: "표 만들기".into(), ..Default::default() });
        assert!(crate::suggest::enabled(&app.store));
        assert!(!waiting(app) && again(app).is_ok() && waiting(app));
        assert!(crate::suggest::enabled(&app.store));
        start(app);
        assert!(waiting(app), "쓰던 자료가 있어도 다시 보기로 한 것은 남는다");
        assert_eq!(record(app)["notify_asked"], true);
    }
}

#[test]
fn first_run_waits_for_memo_choice_and_honors_saved_preferences() {
    let p = crate::testing::Plop::new();
    let s = p.store();
    assert!(!crate::suggest::enabled(s));
    assert_eq!(p.call("POST", "/firstrun", json!({"suggest": "no"})), Err(400));
    assert!(!finished(s));
    s.set(KEY, json!({"done_at": 1}));
    assert!(crate::suggest::enabled(s));
    crate::suggest::turn(s, false);
    assert!(!crate::suggest::enabled(s));
    s.set(KEY, json!({"reset": true}));
    crate::suggest::turn(s, true);
    assert!(crate::suggest::enabled(s));
}
