//! 자료마다 그림 한 장. 고른 그림체(입체, 선) 하나만 그리고, 다 그릴 때까지와 못 그렸을 때는 종류마다 미리 담아 둔 그림을 보인다.
//! AI 는 모양만 적는다. 색, 빛, 낮밤은 plop 이 입히므로 어느 AI 가 적어도 그림체가 같고, 적어 온 것이 이 컴퓨터에서 하는 일은 그림뿐이다.
use super::{line, list};
use crate::engines::{self, Req, Role};
use crate::prelude::*;
use crate::{draw, prompts, route, web};
use parking_lot::Mutex;
use std::collections::HashSet;
use std::path::PathBuf;
use std::time::Duration;

/// kv: {"art": "solid|line", "since": 고른 때}
const CONF: &str = "dig";
/// kv: 그리지 못한 그림의 이름과 그때까지 해 본 수
const FAILED: &str = "dig_art_fail";
const HOUR_MOST: i64 = 12;
const DAY_MOST: i64 = 60;
/// 하루에 그린 것이 이보다 적을 때만 예전 메모의 그림을 하나씩 그린다
const OLD_MOST: i64 = 12;
/// 그림 지시문이 크게 바뀌면 올린다. 이름이 달라져 모두 새로 그려진다
const EDITION: &str = "2";
const SIZE: usize = 560;
const RAYS: u32 = 100;
/// 뒤의 셋은 새로 찾는 동안의 그림(web/dig-hunt.js): 클로버 밭, 네잎클로버가 물든 같은 밭, 돋보기
const STILLS: [&str; 10] = ["read", "film", "tool", "news", "data", "memo", "end", "clover", "lucky", "lens"];

/// 움직이는 그림은 네 겹을 한 장에 묶는다. 도자기 모형은 양쪽 배경에서 같이 쓴다.
const SCENES: [&str; 6] = ["scope", "sub", "compass", "capsule", "chart", "radar"];
/// 끝 그림은 정지 화면이다. 찻잔은 원래의 end를 사용한다.
const FINISHES: [&str; 2] = ["crescent", "parcel"];

/// 켜져 있는 동안 들고 있는 것.
#[derive(Default)]
struct Now {
    busy: Mutex<bool>,
    /// 그려 둔 그림의 이름("0123456789abcdef-solid"). 처음 물을 때 폴더를 한 번 읽는다
    ready: Mutex<Option<HashSet<String>>>,
    /// 방금 열어 본 자료. 이것부터 그린다
    wish: Mutex<Vec<String>>,
}

fn dir() -> PathBuf {
    conf::data().join("dig")
}

/// 설정이 없을 때는 그림을 요청하지 않는다. 전에 선택한 그림과 파일은 보존한다.
pub fn name(s: &Store) -> &'static str {
    match st(&s.get(CONF)["art"]) {
        "solid" => "solid",
        "line" => "line",
        _ => "none",
    }
}

pub fn choose(s: &Store, art: &str) -> Result<(), Bad> {
    if !["none", "solid", "line"].contains(&art) {
        return bad(400, "그림은 없음, 입체, 선 중에서 골라 주세요.");
    }
    if art != name(s) {
        s.set(CONF, json!({"art": art, "since": now()}));
    }
    Ok(())
}

/// 주소나 메모 번호에서 그림의 이름. 찾아온 것이 메모가 되어도 그림은 그대로다.
pub fn id(key: &str) -> String {
    head(&sha256_hex(format!("{EDITION} {key}").as_bytes()), 16)
}

/// 종류마다 담아 둔 그림.
pub fn still(kind: &str) -> &'static str {
    match kind {
        "영상" | "youtube" | "instagram" | "tiktok" => "film",
        "도구" => "tool",
        "소식" => "news",
        "자료" | "pinterest" => "data",
        "note" => "memo",
        _ => "read",
    }
}

/// 목록을 만드는 동안 쓰는, 그려 둔 것의 이름표.
pub struct Brush {
    art: &'static str,
    ready: HashSet<String>,
}

impl Brush {
    pub fn new(app: &A) -> Brush {
        let art = name(&app.store);
        if art == "none" {
            return Brush { art, ready: HashSet::new() };
        }
        let now = app.of::<Now>();
        let ready = now.ready.lock().get_or_insert_with(on_disk).clone();
        Brush { art, ready }
    }

    pub fn pic(&self, id: &str, still: &str) -> Value {
        if self.art == "none" {
            return Value::Null;
        }
        let own = self.ready.contains(&format!("{id}-{}", self.art));
        let at = |light: &str| format!("/dig/pic/{}-{}-{light}", if own { id } else { still }, self.art);
        json!({"id": id, "own": own, "l": at("l"), "d": at("d")})
    }
}

fn on_disk() -> HashSet<String> {
    let names = std::fs::read_dir(dir()).into_iter().flatten().flatten().map(|f| f.file_name().to_string_lossy().into_owned());
    names.filter_map(|n| n.strip_suffix("-l.png").or_else(|| n.strip_suffix(".svg")).map(String::from)).collect()
}

/// 그림 하나: /dig/pic/<이름>-<그림체>-<l|d>
pub fn send(_: &A, rq: &Rq) -> Res {
    let parts: Vec<&str> = rq.s(0).split('-').collect();
    let none = || Bad::new(404, "그 그림이 없어요.");
    let [id, art, light] = parts[..] else { return Err(none()) };
    let own = id.len() == 16 && id.bytes().all(|b| b.is_ascii_hexdigit());
    let scene = SCENES.contains(&id) || FINISHES.contains(&id);
    if !(own || scene || STILLS.contains(&id)) || !["solid", "line"].contains(&art) || !["l", "d"].contains(&light) {
        return Err(none());
    }
    let (ctype, body) = if scene {
        let style = if art == "solid" { "solid".to_owned() } else { format!("line-{light}") };
        ("image/webp", web::find(&format!("dig/{id}-{style}.webp")).ok_or_else(none)?.data.to_vec())
    } else if art == "line" {
        let raw = if own { std::fs::read_to_string(dir().join(format!("{id}-line.svg"))).ok() } else { web::text(&format!("dig/{id}.svg")) };
        ("image/svg+xml", line::dress(&line::check(&raw.ok_or_else(none)?).map_err(|_| none())?, light == "d").into_bytes())
    } else if own {
        ("image/png", std::fs::read(dir().join(format!("{id}-solid-{light}.png"))).map_err(|_| none())?)
    } else {
        ("image/webp", web::find(&format!("dig/{id}-{light}.webp")).ok_or_else(none)?.data.to_vec())
    };
    // 한 번 그린 그림은 바뀌지 않는다. 저장한 것은 판이 바뀌면 달라질 수 있다
    let keep = if own { "private, max-age=31536000, immutable" } else { "private, max-age=86400" };
    Ok(Reply::Bytes(crate::http::Blob { ctype: ctype.into(), body: body.into(), headers: vec![("cache-control", keep.into())] }))
}

// ---------------------------------------------------------------- 그리기
/// 열어 본 자료의 그림을 먼저 그리게 적어 둔다.
pub fn wish(app: &A, key: &str) {
    if name(&app.store) == "none" {
        return;
    }
    let now = app.of::<Now>();
    let mut all = now.wish.lock();
    all.retain(|k| k != key);
    all.push(key.into());
    let from = all.len().saturating_sub(20);
    all.drain(..from);
}

/// 그릴 것이 있으면 뒤에서 하나씩 그린다.
pub fn poke(app: &A) {
    if within_budget(&app.store) == 0 || engines::chain(app, Role::Plan, None).is_empty() {
        return;
    }
    let now = app.of::<Now>();
    if std::mem::replace(&mut *now.busy.lock(), true) {
        return;
    }
    let app = app.clone();
    App::thread("메모 그림", move || {
        crate::pieces::safely("dig", "그림 그리기", || {
            while within_budget(&app.store) > 0 {
                let Some(d) = next(&app) else { break };
                draw_one(&app, &d);
                app.store.changed();
            }
        });
        *now.busy.lock() = false;
    });
}

/// 이번에 더 물어도 되는 수.
fn within_budget(s: &Store) -> i64 {
    if name(s) == "none" {
        return 0;
    }
    (HOUR_MOST - asked(s, 3600.0)).min(DAY_MOST - asked(s, 86400.0)).max(0)
}

/// 지난 몇 초 동안 물은 수.
fn asked(s: &Store, sec: f64) -> i64 {
    s.n("SELECT COUNT(*) FROM runs WHERE kind='dig' AND started>?", [now() - sec])
}

/// 다음에 그릴 자료: 방금 연 것, 새로 찾은 것, 그림체를 고른 뒤에 저장한 것. 예전 것은 그날 여유가 있을 때 조금씩.
fn next(app: &A) -> Option<Value> {
    let art = name(&app.store);
    if art == "none" {
        return None;
    }
    let (s, page, wish) = (&app.store, list::page(app), app.of::<Now>().wish.lock().clone());
    let since = num(&s.get(CONF)["since"]);
    let failed = s.get(FAILED);
    let left = |d: &&Value| {
        let pid = format!("{}-{art}", st(&d["pic"]["id"]));
        d["pic"]["own"] != true && int(&failed[pid]) < 2 && d["state"] != "read"
    };
    let of = |k: &str| page[k].as_array().into_iter().flatten();
    let past = |k: &str| page["past"][k].as_array().into_iter().flatten();
    let all: Vec<&Value> = of("found").chain(of("kept")).chain(of("installed")).chain(past("kept")).chain(past("installed")).filter(left).collect();
    let opened = wish.iter().rev().find_map(|k| all.iter().find(|d| d["key"] == k.as_str()));
    let new = |d: &&&Value| st(&d["key"]).starts_with('s') || (since > 0.0 && num(&d["at"]) > since);
    let old = || all.first().filter(|_| asked(s, 86400.0) < OLD_MOST);
    opened.or_else(|| all.iter().find(new)).or_else(old).map(|d| (*d).clone())
}

fn what(d: &Value) -> String {
    let rows = [("제목", "title"), ("원래 이름", "name"), ("종류", "kind"), ("한 줄", "one"), ("내용", "sum")];
    let rows = rows.iter().map(|(label, k)| (label, head(&one_line(st(&d[*k])), 400))).filter(|(_, t)| !t.is_empty());
    rows.map(|(label, t)| format!("{label}: {t}")).collect::<Vec<_>>().join("\n")
}

fn draw_one(app: &A, d: &Value) {
    let (s, art) = (&app.store, name(&app.store));
    let pid = format!("{}-{art}", st(&d["pic"]["id"]));
    if art == "none" || d["pic"]["id"].is_null() {
        return;
    }
    match ask(app, art, &what(d)).and_then(|p| p.save(&pid)) {
        Ok(()) => {
            app.of::<Now>().ready.lock().get_or_insert_with(on_disk).insert(pid);
        }
        Err(_) if name(s) != art => (),
        Err(why) => {
            note!("메모 그림을 그리지 못했어요: {why}");
            let mut all = s.get(FAILED).as_object().cloned().unwrap_or_default();
            let n = all.get(&pid).map_or(0, int) + 1;
            all.insert(pid, json!(n));
            while all.len() > 300 {
                let Some(k) = all.keys().next().cloned() else { break };
                all.shift_remove(&k);
            }
            s.set(FAILED, Value::Object(all));
        }
    }
}

/// 적어 온 모양.
enum Shape {
    Solid(Box<draw::Scene>),
    Line(String),
}

fn shape(art: &str, text: &str) -> Result<Shape, String> {
    if art == "line" {
        return line::check(text).map(Shape::Line);
    }
    let inside = text.find('{').zip(text.rfind('}')).and_then(|(a, b)| text.get(a..=b)).unwrap_or("");
    let v: Value = serde_json::from_str(inside).map_err(|e| format!("JSON 이 아님: {e}"))?;
    draw::read(&v).map(|s| Shape::Solid(Box::new(s))).map_err(String::from)
}

/// 모양을 적어 달라고 한다. 틀리면 까닭을 돌려주고 한 번 더.
fn ask(app: &A, art: &str, what: &str) -> Result<Shape, String> {
    let order = prompts::read(if art == "line" { "pic_line.md" } else { "pic_solid.md" }).replace("{what}", what);
    let (mut prompt, mut why) = (order.clone(), "그릴 AI 가 없어요".to_string());
    for (e, model) in route::small(app, Role::Plan).into_iter().take(2) {
        for _ in 0..2 {
            if name(&app.store) != art {
                return Err("그림 설정이 바뀌었어요.".into());
            }
            let limit = Duration::from_secs(300);
            let req = Req { model: model.clone(), limit, light: true, kind: "dig", ..Req::new(Role::Plan, prompt.as_str()) };
            let out = engines::quiet(app, e.as_ref(), &req);
            if !out.ok() {
                why = format!("{}: {}", e.label(), head(&one_line(&out.why), 120));
                break;
            }
            match shape(art, &out.text) {
                Ok(s) => return Ok(s),
                Err(bad) => why = bad,
            }
            prompt = format!("{order}\n\n[앞서 적은 답]\n{}\n\n[고칠 것]\n{why}\n고쳐서 처음부터 끝까지 다시 답한다.", head(&out.text, 9000));
        }
    }
    Err(why)
}

impl Shape {
    fn save(self, pid: &str) -> Result<(), String> {
        let put = |name: String, data: &[u8]| write_file(&dir().join(name), data).map_err(|e| e.to_string());
        let scene = match self {
            Shape::Line(raw) => return put(format!("{pid}.svg"), format!("<svg>{raw}</svg>").as_bytes()),
            Shape::Solid(scene) => scene,
        };
        // 다른 일을 느리게 하지 않게 셋에 하나만 쓴다
        let hands = std::thread::available_parallelism().map_or(2, |n| (n.get() / 3).clamp(1, 4));
        for (light, name) in [(draw::Light::Night, "d"), (draw::Light::Day, "l")] {
            let p = draw::render(&scene, light, SIZE, RAYS, hands);
            let mut png = std::io::Cursor::new(vec![]);
            let image = image::RgbaImage::from_raw(p.size as u32, p.size as u32, p.rgba).ok_or("그림의 크기가 맞지 않음")?;
            image.write_to(&mut png, image::ImageFormat::Png).map_err(|e| e.to_string())?;
            put(format!("{pid}-{name}.png"), png.get_ref())?;
        }
        Ok(())
    }
}

#[cfg(test)]
#[test]
fn animated_sheets_and_still_images_match_in_both_styles() {
    for scene in SCENES.into_iter().chain(FINISHES) {
        let size = if FINISHES.contains(&scene) { 720 } else { 1440 };
        for art in ["solid", "line-l", "line-d"] {
            let name = format!("dig/{scene}-{art}.webp");
            let data = web::find(&name).unwrap().data;
            assert_eq!(image::load_from_memory(data).unwrap().to_rgba8().dimensions(), (size, size), "{name}");
        }
    }
}

#[test]
fn text_only_does_not_queue_or_start_drawings() {
    let p = crate::testing::Plop::new();
    assert_eq!(name(p.store()), "none");
    for style in ["none", "solid", "line"] {
        choose(p.store(), style).unwrap();
        choose(p.store(), "none").unwrap();
        wish(&p.app, "s1");
        poke(&p.app);
        assert!(p.app.of::<Now>().wish.lock().is_empty());
        assert!(next(&p.app).is_none());
        assert_eq!(within_budget(p.store()), 0);
        assert!(Brush::new(&p.app).pic("a", "read").is_null());
    }
}
