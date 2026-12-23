//! 서버가 꺼졌는지: 지켜보는 주소를 두드려 두 번 잇달아 답이 없으면 알리고, 다시 켜지면 카드를 내린다.
use super::card::{self, News};
use super::sources::{self, Source};
use super::Live;
use crate::prelude::*;
use crate::store::NewMsg;
use std::time::Duration;

/// 사람이 더한 서버 [{id, label, url, project?, at}]
const MINE: &str = "server_user";
/// 설정 파일에 적혀 있지만 사람이 뺀 것 [id]
const HIDDEN: &str = "server_hidden";
/// 서버마다 하는 일 {id: {"do": "notify" | "ask" | "run"}}
const ITEMS: &str = "server_items";
/// 이만큼 잇달아 답이 없어야 꺼진 것으로 친다. 한 번 늦은 것으로 놀라게 하지 않는다
const MISSES: u32 = 2;
const MOST: usize = 40;

/// 지켜보는 서버 하나.
#[derive(Clone)]
pub struct Server {
    pub id: String,
    pub label: String,
    pub url: String,
    pub project: Option<String>,
    /// notify(알리기만), ask(맡길지 묻기), run(바로 맡기기)
    pub way: String,
    pub mine: bool,
}

/// 답이 없는 서버의 지금.
#[derive(Clone, Default)]
pub struct Down {
    misses: u32,
    since: f64,
    /// 이미 알린 것. 다시 켜지면 이것을 내린다
    pub key: Option<String>,
    /// plop 을 다시 켠 뒤 한 번은 앞에 남은 카드를 거둔다
    swept: bool,
}

impl Down {
    pub fn since(&self) -> String {
        hm(self.since)
    }
}

/// 끝의 / 만 다른 주소는 같은 주소다.
fn bare(url: &str) -> &str {
    url.trim().trim_end_matches('/')
}

pub fn list(s: &Store) -> Vec<Server> {
    let (c, over) = (sources::read(s, "server"), sources::saved(s));
    let hidden = |t: &&Value| !over[HIDDEN].as_array().into_iter().flatten().any(|h| *h == t["id"]);
    let config = c.raw["targets"].as_array().into_iter().flatten().filter(hidden).map(|t| (t, false));
    let mine = over[MINE].as_array().into_iter().flatten().map(|t| (t, true));
    let mut out: Vec<Server> = vec![];
    for (t, mine) in config.chain(mine) {
        let (id, url) = (st(&t["id"]), st(&t["url"]));
        if id.is_empty() || url.is_empty() || out.iter().any(|x| bare(&x.url) == bare(url)) {
            continue;
        }
        let way = [st(&over[ITEMS][id]["do"]), st(&c.raw["do"])].into_iter().find(|w| ["notify", "ask", "run"].contains(w)).unwrap_or("ask");
        out.push(Server {
            id: id.into(),
            label: t["label"].as_str().unwrap_or(id).into(),
            url: url.into(),
            project: t["project"].as_str().map(String::from),
            way: way.into(),
            mine,
        });
    }
    out
}

/// 서버 하나의 하는 일을 바꾼다. 없는 서버거나 모르는 값이면 false.
pub fn set_way(s: &Store, id: &str, way: &str) -> bool {
    if !["notify", "ask"].contains(&way) || !list(s).iter().any(|x| x.id == id) {
        return false;
    }
    sources::save(s, |all| all[ITEMS][id] = json!({"do": way}));
    true
}

/// 두드려 볼 수 있는 주소인가.
fn valid(url: &str) -> bool {
    let host = |rest: &str| !rest.split(['/', '?', '#']).next().unwrap_or("").rsplit('@').next().unwrap_or("").trim_start_matches(':').is_empty();
    url.chars().count() <= 300 && !url.contains(char::is_whitespace) && ["http://", "https://"].iter().any(|p| url.strip_prefix(p).is_some_and(host))
}

/// 이 주소의 컴퓨터 이름.
pub fn host(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, r)| r).split(['/', '?', '#']).next().unwrap_or("");
    let rest = rest.rsplit('@').next().unwrap_or(rest);
    match rest.strip_prefix('[') {
        Some(v6) => v6.split(']').next().unwrap_or(v6),
        None => rest.split(':').next().unwrap_or(rest),
    }
}

/// 지켜볼 서버를 더한다. 이미 지켜보던 것이면 new 가 false 다.
pub fn add(app: &A, label: &str, url: &str, project: Option<&str>) -> Result<Value, Bad> {
    let (s, url) = (&app.store, bare(url));
    if !valid(url) {
        return bad(400, "http:// 나 https:// 로 시작하는 주소여야 해요.");
    }
    if let Some(it) = list(s).iter().find(|x| bare(&x.url) == url) {
        return Ok(json!({"id": it.id, "label": it.label, "url": url, "new": false}));
    }
    let label = match head(&one_line(label), 30) {
        l if l.is_empty() => host(url).to_string(),
        l => l,
    };
    let targets = sources::read(s, "server").raw["targets"].clone();
    let known = targets.as_array().into_iter().flatten().find(|t| bare(st(&t["url"])) == url && truthy(&t["id"]));
    let out = match known {
        Some(t) => {
            sources::save(s, |all| list_of(&mut all[HIDDEN]).retain(|x| *x != t["id"]));
            json!({"id": t["id"], "label": t["label"].as_str().unwrap_or(st(&t["id"])), "url": url, "new": true})
        }
        None => {
            let id = slug(&label, url);
            let mut it = json!({"id": id, "label": label, "url": url, "at": now() as i64});
            if let Some(p) = project.filter(|p| !p.is_empty()) {
                it["project"] = json!(head(p, 60));
            }
            sources::save(s, |all| {
                let mine = list_of(&mut all[MINE]);
                mine.retain(|x| x["id"] != id.as_str());
                mine.push(it);
                mine.drain(..mine.len().saturating_sub(MOST));
            });
            json!({"id": id, "label": label, "url": url, "new": true})
        }
    };
    turn_on(app)?;
    Ok(out)
}

/// 배열이 아니면 빈 배열로 만들어 준다.
fn list_of(v: &mut Value) -> &mut Vec<Value> {
    if !v.is_array() {
        *v = json!([]);
    }
    v.as_array_mut().expect("바로 위에서 배열로 만들었다")
}

/// 서버를 더하면 지켜보기도 켠다.
pub fn turn_on(app: &A) -> Result<(), Bad> {
    match sources::read(&app.store, "server").on {
        true => Ok(()),
        false => sources::set(app, "server", &json!({"on": true})),
    }
}

fn slug(label: &str, url: &str) -> String {
    let base: String = label.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '-' }).collect();
    let base = base.split('-').filter(|p| !p.is_empty()).collect::<Vec<_>>().join("-");
    format!("u-{}-{}", if base.is_empty() { "srv" } else { cut_id(&base) }, &sha256_hex(url.as_bytes())[..6])
}

fn cut_id(s: &str) -> &str {
    &s[..s.len().min(24)]
}

/// 지켜보기에서 뺀다. 되돌릴 수 있게 뺀 것을 준다. 없으면 None.
pub fn remove(app: &A, id: &str) -> Option<Value> {
    let s = &app.store;
    let it = list(s).into_iter().find(|x| x.id == id)?;
    let url = bare(&it.url).to_string();
    let targets = sources::read(s, "server").raw["targets"].clone();
    // 같은 주소를 여러 곳에 적어 두었으면 모두 뺀다. 하나만 빼면 가려져 있던 다른 하나가 다시 나타난다
    let same = |t: &Value| t["id"] == id || bare(st(&t["url"])) == url;
    sources::save(s, |all| {
        list_of(&mut all[MINE]).retain(|t| !same(t));
        let hidden = list_of(&mut all[HIDDEN]);
        for t in targets.as_array().into_iter().flatten().filter(|t| same(t)) {
            if !hidden.contains(&t["id"]) {
                hidden.push(t["id"].clone());
            }
        }
    });
    card::drop_quietly(s, id);
    app.of::<Live>().down.lock().remove(id);
    Some(json!({"id": id, "label": it.label, "url": it.url}))
}

/// 주소가 살아 있나. 답이 오기만 하면 켜진 것이다(5xx 는 아니다).
pub fn answers(url: &str) -> bool {
    knock(url, Duration::from_secs(6))
}

pub fn knock(url: &str, limit: Duration) -> bool {
    let mut c = ureq::Agent::config_builder().timeout_global(Some(limit)).http_status_as_error(false).user_agent("plop-signals");
    if ["127.0.0.1", "localhost", "::1"].contains(&host(url)) {
        c = c.proxy(None); // 이 PC 안의 것은 회사 대리 서버를 거치지 않는다
    }
    let agent: ureq::Agent = c.build().into();
    agent.get(url).call().is_ok_and(|r| r.status().as_u16() < 500)
}

/// 지켜보는 서버를 한 번씩 두드린다.
pub fn look(app: &A, _: &Source, up: &dyn Fn(&str) -> bool) {
    for it in list(&app.store) {
        let live = app.of::<Live>();
        let was = live.down.lock().get(&it.id).cloned().unwrap_or_default();
        let next = if up(&it.url) { back(app, &it, was) } else { missed(app, &it, was) };
        live.down.lock().insert(it.id, next);
    }
}

/// 답이 왔다.
fn back(app: &A, it: &Server, was: Down) -> Down {
    match &was.key {
        Some(key) => {
            let mins = ((now() - was.since) / 60.0).round().max(1.0);
            if key.starts_with("notify:") {
                tell(&app.store, it, &format!("{} · 다시 켜졌어요 (꺼져 있던 시간 약 {mins}분).", it.label), false);
            } else {
                card::resolve(&app.store, key, &format!("{} 서버가 다시 켜졌어요(꺼져 있던 시간 약 {mins}분).", it.label), Some(&it.id));
            }
        }
        None if !was.swept => card::drop_quietly(&app.store, &it.id),
        None => {}
    }
    Down { swept: true, ..Down::default() }
}

fn missed(app: &A, it: &Server, mut d: Down) -> Down {
    d.misses += 1;
    if d.misses == 1 {
        d.since = now();
    }
    if d.misses < MISSES || d.key.is_some() {
        return d;
    }
    let (name, at, stamp) = (&it.label, d.since(), (d.since * 1000.0) as i64);
    if it.way == "notify" {
        d.key = Some(format!("notify:{}:{stamp}", it.id));
        tell(&app.store, it, &format!("{name} · 꺼졌어요 ({at}쯤부터)."), true);
        return d;
    }
    let key = format!("server:{}:{stamp}", it.id);
    d.key = Some(key.clone());
    card::fire(
        app,
        News {
            source: "server",
            key,
            title: format!("{name} 서버 꺼짐"),
            ask: format!("{name} 서버가 {at}쯤부터 응답이 없어요. 원인을 찾아 다시 켜 볼까요?"),
            task: format!(
                "{name} 서버({})가 {at}쯤부터 응답하지 않아요. 이 {} 에서 그 서버의 기록(로그)과 프로세스를 보고 왜 꺼졌는지 찾고, 다시 켤 수 있으면 다시 켜 주세요. \
                 집 인터넷이 끊긴 것인지도 먼저 확인해 주세요.",
                it.url,
                pc!("PC")
            ),
            text: format!("{name} {} 응답 없음 {}번", it.url, d.misses),
            who: it.id.clone(),
            project: it.project.clone(),
            ask_only: it.way != "run", // 이 서버만 '묻기'로 정해 두었을 수 있다
            ..News::default()
        },
    );
    d
}

/// 알리기만 하는 서버의 소식.
fn tell(s: &Store, it: &Server, text: &str, down: bool) {
    s.msg_send(NewMsg {
        agent: "servers".into(),
        text: text.into(),
        kind: if down { "alert" } else { "info" }.into(),
        label: Some("서버 감시".into()),
        level: Some(if down { 3 } else { 5 }),
        nid: Some(format!("srv-{}", it.id)),
        ..NewMsg::default()
    });
}
