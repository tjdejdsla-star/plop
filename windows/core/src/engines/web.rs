//! AI 화면의 주소: GET·POST /engines, 다시 찾기, 연결 단추(server/server.py 의 r_engines, server/detect.py 의 install).
use super::{choices, connect, get, link, set, E};
use crate::prelude::*;
use crate::route::cards::{Ai, TRAITS};
use crate::route::words::trait_name;
use regex::Regex;
use std::sync::LazyLock;

/// 고르는 방식에 적을 수 있는 값. 앞의 것이 기본값이다.
const ROUTE: [(&str, &[&str]); 5] = [
    ("mode", &["best", "order"]),
    ("save", &["balance", "quality", "save"]),
    ("missions", &["big", "off", "always"]),
    ("council", &["big", "off", "always"]),
    ("council_style", &["review", "both"]),
];

/// 화면의 AI 칸 전체.
fn view(app: &A) -> Value {
    let c = conf::get();
    let mut route: Map<String, Value> =
        ROUTE.iter().map(|(k, can)| (k.to_string(), json!(can.iter().find(|v| c["route"][*k] == **v).unwrap_or(&can[0])))).collect();
    route.insert("learn".into(), json!(c["route"]["learn"] != false));
    route.insert("pace".into(), json!(if c["route"]["pace"] == "off" { "off" } else { "auto" }));
    json!({"engines": rows(app), "roles": c["roles"], "route": route, "connect": link::state(app)})
}

/// 다른 AI 보다 잘하는 일 넷까지(많이 앞서는 것부터).
fn good(e: &E) -> Vec<&'static str> {
    // 모델 목록은 프로그램에게 물어야 알아서, 상태를 만들 때는 비워 둔다
    let ai = Ai {
        name: e.name().into(),
        label: e.label(),
        kind: e.kind().into(),
        auth: e.auth(),
        models: None,
        efforts: Default::default(),
        conf: set::conf_of(e.name()),
        linked: false,
    };
    let weight = ai.goods("");
    let mut list: Vec<(&str, f64)> = TRAITS.iter().filter_map(|t| Some((*t, *weight.get(*t).filter(|w| **w >= 0.5)?))).collect();
    list.sort_by(|a, b| b.1.total_cmp(&a.1));
    list.into_iter().take(4).map(|(t, _)| trait_name(t)).collect()
}

/// 엔진 줄마다 잘하는 일과 연결 상태를 붙인다.
fn rows(app: &A) -> Vec<Value> {
    let state = link::state(app);
    let mut rows = set::overview(app);
    for r in &mut rows {
        if let Some(e) = get(st(&r["name"])) {
            r["good"] = json!(good(&e));
        }
        if let Some(l) = link::of_engine(&state, st(&r["name"])) {
            r["link"] = l;
        }
    }
    rows
}

fn show(app: &A, rq: &Rq) -> Res {
    let mut out = view(app);
    if rq.q_on("models") {
        // 모델 목록은 프로그램마다 따로 물어야 해서 한꺼번에 묻는다
        let rows = out["engines"].as_array_mut().map(std::mem::take).unwrap_or_default();
        let asked: Vec<_> = rows
            .into_iter()
            .map(|mut r| {
                let app = app.clone();
                std::thread::spawn(move || {
                    if let Some(e) = get(st(&r["name"])) {
                        choices::decorate(&app, &e, &mut r);
                    }
                    r
                })
            })
            .collect();
        out["engines"] = asked.into_iter().filter_map(|t| t.join().ok()).collect();
    }
    if let Some(e) = conf::error() {
        out["config_error"] = json!(e);
    }
    Ok(out.into())
}

/// 역할, 고르는 방식, 능력 카드를 고친다. 하나라도 틀리면 아무것도 쓰지 않는다.
fn save(app: &A, rq: &Rq) -> Res {
    let d = rq.json()?;
    let mut patch = Map::new();
    if !d["route"].is_null() {
        patch.insert("route".into(), route_of(&d["route"])?);
    }
    if !d["cards"].is_null() {
        patch.insert("engines".into(), cards_of(&d["cards"])?);
    }
    if !d["roles"].is_null() || patch.is_empty() {
        patch.insert("roles".into(), roles_of(&d["roles"])?);
    }
    if let Err(e) = conf::save(Value::Object(patch)) {
        return bad(400, format!("설정을 저장하지 못했어요: {}", head(&e, 120)));
    }
    app.store.changed();
    Ok(view(app).into())
}

fn route_of(r: &Value) -> Result<Value, Bad> {
    let given = r.as_object().filter(|m| !m.is_empty());
    let fits = |m: &Map<String, Value>| {
        ROUTE.iter().all(|(k, can)| m.get(*k).is_none_or(|v| can.iter().any(|c| v == c))) && m.get("learn").is_none_or(Value::is_boolean)
    };
    let Some(m) = given.filter(|m| fits(m)) else {
        return bad(
            400,
            "route 는 {\"mode\": \"best\" 또는 \"order\", \"save\": \"quality\"·\"balance\"·\"save\", \"learn\": true·false, \
             \"missions\"·\"council\": \"off\"·\"big\"·\"always\", \"council_style\": \"review\"·\"both\"} 로 적어요.",
        );
    };
    let mut now = conf::get()["route"].clone();
    for (k, v) in m.iter().filter(|(k, _)| *k == "learn" || ROUTE.iter().any(|(r, _)| r == k)) {
        now[k] = v.clone();
    }
    Ok(now)
}

fn roles_of(r: &Value) -> Result<Value, Bad> {
    static NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(plan|talk|work)(:[a-z]+)?$").unwrap());
    let Some(given) = r.as_object().filter(|m| !m.is_empty()) else {
        return bad(400, "roles 가 필요해요. 예: {\"roles\": {\"work\": [\"claude\", \"local\"]}}");
    };
    let mut roles = conf::get()["roles"].clone();
    for (role, refs) in given {
        let Some(list) = refs.as_array().filter(|l| !l.is_empty() && NAME.is_match(role)) else {
            return bad(400, "역할 이름은 plan, talk, work 이고 값은 엔진 이름 목록이어야 해요.");
        };
        for r in list {
            let name = r.as_str().map(|s| s.split(':').next().unwrap_or("").trim()).or(r["engine"].as_str());
            let Some(name) = name else { return bad(400, "엔진은 \"이름\" 또는 \"이름:모델\" 로 적어요.") };
            if get(name).is_none() {
                return bad(400, format!("모르는 엔진이에요: {name}"));
            }
        }
        roles[role] = refs.clone();
    }
    Ok(roles)
}

/// AI 능력 카드: {"엔진 이름": {"level": 3, "web": false, "good": ["write"], …} 또는 null(고친 것을 지운다)}
fn cards_of(cards: &Value) -> Result<Value, Bad> {
    let Some(cards) = cards.as_object().filter(|m| !m.is_empty()) else {
        return bad(
            400,
            "cards 는 {\"엔진 이름\": {\"level\": 1~5, \"web\"·\"tools\"·\"see\"·\"hear\": true·false, \"context\": 천 토큰, \"note\": \"...\", \"good\": [...]}} 로 적어요.",
        );
    };
    let mut engines = conf::get()["engines"].clone();
    for (name, card) in cards {
        if get(name).is_none() {
            return bad(400, format!("모르는 엔진이에요: {name}"));
        }
        if !engines[name].is_object() {
            engines[name] = json!({});
        }
        let Some(mine) = engines[name].as_object_mut() else { continue };
        match card {
            Value::Null => {
                mine.shift_remove("card");
                mine.shift_remove("good");
            }
            Value::Object(changes) => card_into(mine, changes)?,
            _ => return bad(400, "카드는 {\"level\": 3, ...} 형식이거나 null 이어야 해요."),
        }
    }
    Ok(engines)
}

fn card_into(mine: &mut Map<String, Value>, changes: &Map<String, Value>) -> Result<(), Bad> {
    let mut card = mine.get("card").and_then(Value::as_object).cloned().unwrap_or_default();
    for (k, v) in changes {
        let fits = match k.as_str() {
            "good" if v.is_null() => {
                mine.shift_remove("good");
                continue;
            }
            "good" => {
                if !v.as_array().is_some_and(|l| l.iter().all(|x| TRAITS.iter().any(|t| x == t))) {
                    return bad(400, format!("good 은 다음 가운데 고른 목록이에요: {}", TRAITS.join(" ")));
                }
                mine.insert("good".into(), v.clone());
                continue;
            }
            "web" | "tools" | "see" | "hear" | "hands" => v.is_boolean(),
            "level" => v.as_i64().is_some_and(|n| (1..=5).contains(&n)),
            "context" => v.as_f64().is_some_and(|n| n > 0.0 && n <= 100_000.0),
            "note" => v.is_string(),
            _ => return bad(400, "카드에 적을 수 있는 것은 web, tools, see, hear, hands, context, level, note, good 이에요."),
        };
        if v.is_null() {
            card.shift_remove(k);
        } else if fits {
            card.insert(k.clone(), if k == "note" { json!(head(st(v).trim(), 200)) } else { v.clone() });
        } else {
            return bad(400, format!("{k} 값이 맞지 않아요. level 은 1~5, web·tools·see·hear 는 true·false, context 는 천 토큰 수예요."));
        }
    }
    if card.is_empty() {
        mine.shift_remove("card");
    } else {
        mine.insert("card".into(), Value::Object(card));
    }
    Ok(())
}

fn scan(app: &A, _: &Rq) -> Res {
    super::find::forget();
    let out = link::scan(app);
    crate::usage::look_again(app);
    Ok(out.into())
}

fn join(app: &A, rq: &Rq) -> Res {
    let d = rq.json()?;
    Ok(connect::begin(app, st(&d["id"]), st(&d["do"]))?.into())
}

pub const PIECE: Piece = Piece {
    name: "engines",
    also: &[("aimore", 1), ("aiops", 1), ("aiaccounts", 1)],
    every: 60,
    tick: |app| {
        super::warm::tidy(app);
        link::hourly(app);
        super::menu::tick(app);
        super::newer::tick(app);
    },
    stop: super::warm::close,
    routes: |r| {
        r.get("/engines", show);
        r.post("/engines", save);
        r.post("/engines/scan", scan);
        r.post("/engines/connect", join);
        super::accounts::routes(r);
        super::more::routes(r);
        super::menu::routes(r);
        super::doctor::routes(r);
    },
    state: |app, out| {
        out.insert("engines".into(), json!(rows(app)));
        if let Some(b) = link::compose_block(app) {
            out.insert("compose_block".into(), b);
        }
    },
    start: link::start,
    ..Piece::NONE
};
