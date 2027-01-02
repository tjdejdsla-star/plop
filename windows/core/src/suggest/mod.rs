//! 찾아온 것(server/suggest.py): 원하실 만한 새 자료를 하루 한 번 인터넷에서 찾아 메모 화면의 '찾아온 것'에 둔다. 담으면 메모가 된다.
//!
//!   shelf  찾아온 것을 두는 자리와 손짓(담기, 관심 없음, 맡기기)
//!   find   아는 것을 모아 AI 에게 찾게 하고(know), 답을 걸러 둔다
//!   fit    찾아온 것을 읽고 지금 하는 일의 모습에 대어 보아 카드를 채운다
//!   ahead  그것을 화면을 열기 앞에 조용히 해 둔다
//!   more   하나를 골라 더 알아본다
//!
//! 스스로 "이렇게 적용해 볼까요?" 하고 묻는 카드는 내지 않는다. 먼저 묻는 길은 메모 하나뿐이다.
mod ahead;
mod find;
mod fit;
mod know;
mod more;
pub mod shelf;
#[cfg(test)]
mod tests;
use crate::prelude::*;
pub use know::folder;
pub use more::dig;
use parking_lot::Mutex;
use shelf::Shelf;
use std::sync::LazyLock;

const CONF: &str = "suggest_conf";
const NEXT: &str = "suggest_next";
const LAST: &str = "suggest_last";
const DAY: f64 = 86400.0;
/// 컴퓨터가 꺼져 있어 이보다 오래 놓쳤으면 그날은 건너뛴다
const LATE: f64 = 3.0 * 3600.0;
const GONE: &str = "그 제안은 없어요.";
/// `to` 를 모르는 앞 판의 폰 앱은 카드의 주소에 suggest 가 있어야 메모의 찾아온 것을 연다.
static OPEN: LazyLock<Value> = LazyLock::new(|| json!({"label": "보기", "path": "/suggest"}));

// ---------------------------------------------------------------- 설정
pub(crate) struct Conf {
    on: bool,
    /// 매일 찾는 때("07:30")
    at: String,
    /// 한 번에 찾는 수
    n: usize,
    /// 새로 찾으면 메신저로 한 줄 알린다
    tell: bool,
    /// AI 를 기다리는 시간(초)
    timeout: u64,
}

/// 시각(하루의 몇 초째). "07:30" 꼴이 아니면 None.
fn clock(at: &str) -> Option<f64> {
    let (h, m) = at.split_once(':').filter(|(h, m)| h.len() == 2 && m.len() == 2)?;
    let (h, m): (u32, u32) = (h.parse().ok()?, m.parse().ok()?);
    (h < 24 && m < 60).then_some(f64::from(h * 3600 + m * 60))
}

/// 설정 파일의 suggest 에 화면에서 바꾼 것을 덮는다.
fn conf(s: &Store) -> Conf {
    let (file, mine) = (conf::get()["suggest"].clone(), s.get(CONF));
    let v = |k: &str| if mine[k].is_null() { &file[k] } else { &mine[k] };
    Conf {
        on: v("on").as_bool().unwrap_or_else(|| crate::firstrun::finished(s)) && *v("off") != true,
        at: Some(st(v("at"))).filter(|a| clock(a).is_some()).unwrap_or("07:30").into(),
        n: v("n").as_i64().unwrap_or(5).clamp(1, 8) as usize,
        tell: *v("tell") != false,
        timeout: v("timeout").as_u64().unwrap_or(420).clamp(30, 900),
    }
}

pub(crate) fn enabled(s: &Store) -> bool {
    conf(s).on
}

/// 먼저 찾아오기를 켜고 끈다.
pub fn turn(s: &Store, on: bool) {
    let mut c = s.get(CONF).as_object().cloned().unwrap_or_default();
    c.insert("on".into(), json!(on));
    s.set(CONF, Value::Object(c));
    plan(s);
}

/// 다음에 찾을 때를 적는다.
fn plan(s: &Store) {
    let (at, now) = (clock(&conf(s).at).unwrap_or(0.0), now());
    let next = (0..3).map(|n| midnight(midnight(now) + n as f64 * DAY + DAY / 2.0) + at).find(|t| *t > now);
    s.set(NEXT, json!(next));
}

// ---------------------------------------------------------------- 찾는 중
/// 켜져 있는 동안 들고 있는 것.
#[derive(Default)]
struct Now {
    finding: Mutex<bool>,
    /// 자료를 내 일에 대어 보는 동안 쥐고 있다. 틀려서 끝나도 저절로 놓인다
    fitting: Mutex<()>,
}

pub fn busy(app: &A) -> bool {
    *app.of::<Now>().finding.lock()
}

/// 뒤에서 찾기 시작한다. 이미 찾는 중이었으면 false.
pub fn begin(app: &A) -> bool {
    let now = app.of::<Now>();
    if std::mem::replace(&mut *now.finding.lock(), true) {
        return false;
    }
    let app = app.clone();
    App::thread("자료 찾기", move || {
        let mut found = vec![];
        crate::pieces::safely("suggest", "자료 찾기", || found = find::run(&app));
        *now.finding.lock() = false;
        app.store.changed();
        // 화면에는 바로 올리고, 알림은 내 일에 대어 본 뒤에 구체적인 말로 보낸다
        crate::pieces::safely("suggest", "자료 대어 보기", || ahead::work(&app));
        find::tell(&app.store, &found);
    });
    true
}

// ---------------------------------------------------------------- 주소
pub fn info(app: &A) -> Value {
    let (s, c) = (&app.store, conf(&app.store));
    let mut out = json!({"on": c.on, "at": c.at, "n_pick": c.n, "busy": busy(app), "next": if c.on { s.get(NEXT) } else { Value::Null }});
    let last = s.get(LAST);
    if last.is_object() {
        out["last"] = last;
    }
    out
}

fn list(app: &A, _: &Rq) -> Res {
    let mut out = info(app);
    let shelf = Shelf::read(&app.store);
    let show = |list: Vec<&Value>, most: usize| list.into_iter().take(most).map(|i| shelf::public(&app.store, i)).collect::<Vec<_>>();
    out["new"] = json!(show(shelf.fresh(), shelf::NEW));
    out["kept"] = json!(show(shelf.kept(), 30));
    out["hidden"] = json!(show(shelf.hidden(), 20));
    out["more_busy"] = json!(["new", "kept"].iter().any(|k| out[*k].as_array().is_some_and(|l| l.iter().any(|i| i["more"]["state"] == "busy"))));
    Ok(out.into())
}

fn run(app: &A, _: &Rq) -> Res {
    let new = begin(app);
    app.store.changed();
    let say = if new { "원하실 만한 자료를 찾기 시작했어요." } else { "지금 찾고 있어요." };
    Ok(json!({"ok": true, "say": format!("{say} 다 되면 메모의 '찾아온 것'에 올려 둘게요."), "busy": true, "already": !new}).into())
}

fn act(app: &A, rq: &Rq) -> Res {
    let (id, what) = (rq.n(0), rq.s(1));
    let done = if what == "more" { more::start(app, id) } else { shelf::act(&app.store, id, what) };
    let (item, say) = done.ok_or(Bad::new(404, GONE))?;
    Ok(json!({"ok": true, "item": item, "say": say}).into())
}

fn apply(app: &A, rq: &Rq) -> Res {
    let d = rq.json()?;
    let (item, say) = shelf::apply(app, rq.n(0), st(&d["line"]), st(&d["note"]))?;
    Ok(json!({"ok": true, "item": item, "say": say}).into())
}

fn settings(app: &A, rq: &Rq) -> Res {
    let (s, d) = (&app.store, rq.json()?);
    let mut c = s.get(CONF).as_object().cloned().unwrap_or_default();
    if let Some(on) = d["on"].as_bool() {
        c.insert("on".into(), json!(on));
    }
    if !d["at"].is_null() {
        clock(st(&d["at"])).ok_or(Bad::new(400, "시각은 07:30 같은 형식이어야 해요."))?;
        c.insert("at".into(), d["at"].clone());
    }
    if !d["n"].is_null() {
        let n = d["n"].as_i64().ok_or(Bad::new(400, "개수는 1~8 이에요."))?;
        c.insert("n".into(), json!(n.clamp(1, 8)));
    }
    s.set(CONF, Value::Object(c));
    plan(s);
    s.changed();
    Ok(info(app).into())
}

fn routes(r: &mut Router) {
    r.get("/suggest", list);
    r.post("/suggest/run", run);
    r.post("/suggest/settings", settings);
    r.post("/suggest/{n}/apply", apply);
    r.post("/suggest/{n}/{open|keep|unkeep|hide|unhide|more|later}", act);
}

// ---------------------------------------------------------------- 본체에 끼우기
fn state(app: &A, out: &mut Map<String, Value>) {
    let shelf = Shelf::read(&app.store);
    let n = shelf.fresh().into_iter().take(shelf::NEW).filter(|i| !truthy(&i["seen"])).count();
    out.insert("suggest".into(), json!({"n": n, "busy": busy(app), "on": conf(&app.store).on}));
}

fn start(app: &A) {
    if app.store.get(NEXT).is_null() {
        plan(&app.store);
    }
}

fn tick(app: &A) {
    let s = &app.store;
    if conf(s).on {
        ahead::poke(app);
    }
    let next = num(&s.get(NEXT));
    if next > now() {
        return;
    }
    plan(s);
    if next > 0.0 && now() - next <= LATE && conf(s).on {
        begin(app);
    }
}

pub const PIECE: Piece = Piece { name: "suggest", routes, state, start, every: 60, tick, ..Piece::NONE };
