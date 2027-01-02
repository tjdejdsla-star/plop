//! 텔레그램 봇: 잇기(봇에게 온 첫 말로 대화 번호를 찾는다), 보내기, 받기.
//! 주소에 봇 키가 들어 있으므로 오류 글을 화면이나 기록에 옮기지 않고 정해 둔 말만 쓴다.
use super::{hand_in, pieces, reading, rest, save, tell, Channel, Sent, Trouble, EVENTS};
use crate::prelude::*;
use crate::threads::text::rx;
use crate::{i18n, keybox, outside};
use parking_lot::Mutex;
use std::time::{Duration, Instant};

const API: &str = "https://api.telegram.org";
const KEY: &str = "telegram-bot";
/// 새 말이 올 때까지 텔레그램이 답을 미루는 시간(초)
const HOLD: u64 = 40;
const HOLD_LINK: u64 = 20;
const QUICK: u64 = 20;
/// 첫 말을 기다리는 시간
const WAIT: Duration = Duration::from_secs(600);
/// 다른 곳에서 읽던 것이 비켜날 때까지 봐주는 시간
const BUSY: Duration = Duration::from_secs(60);
/// 잇기 전에 쌓인 말로 엉뚱한 사람과 이어지지 않게, 이보다 앞서 쓴 말은 넘긴다(초)
const FRESH: f64 = 300.0;
/// 한 번에 보낼 수 있는 길이는 4096
const MOST: usize = 4000;
const TAKEN: &str = "이 봇을 다른 프로그램이 이미 읽고 있어요. plop 전용 봇을 따로 만들어 주세요.";
const STEPS: [&str; 4] = [
    "텔레그램에서 @BotFather 를 찾아 /newbot 을 보내요.",
    "봇 이름과 아이디(끝이 bot)를 정하면 키(숫자:글자)를 줘요.",
    "그 키를 여기 붙여 넣어요. plop 은 키를 키 보관소에만 둬요.",
    "만든 봇과의 대화를 열고 아무 말이나 한 번 보내요. plop 이 대화 번호를 자동으로 찾아요.",
];
rx!(TOKEN, r"^\d{5,12}:[A-Za-z0-9_-]{30,60}$");

/// 잇는 중인 것: (몇 번째로 시작한 것인가, 화면에 줄 상태)
#[derive(Default)]
struct Linking(Mutex<(u64, Value)>);

struct Bot {
    base: String,
    key: String,
}

impl Bot {
    fn of(c: &Channel) -> Result<Bot, Trouble> {
        Ok(Bot { base: base(&c.conf), key: c.key()? })
    }

    fn call(&self, method: &str, body: Value, limit: u64) -> Result<Value, Trouble> {
        let ask = outside::agent(0, Duration::from_secs(limit)).post(format!("{}/bot{}/{method}", self.base, self.key));
        let mut got = ask.header("Content-Type", "application/json").send(body.to_string().as_bytes()).map_err(|e| Trouble::new(0, outside::why(&e)))?;
        let code = got.status().as_u16();
        let v: Value = got.body_mut().read_json().unwrap_or_default();
        if code == 200 && v["ok"] == true {
            return Ok(v["result"].clone());
        }
        let say = match code {
            401 | 404 => "봇 키가 맞지 않아요".into(),
            403 => "봇과의 대화가 막혀 있어요".into(),
            409 => TAKEN.into(),
            429 => "너무 자주 보내 잠시 막혔어요".into(),
            _ => format!("텔레그램이 거절했어요({code})"),
        };
        Err(Trouble { code, say, wait: v["parameters"]["retry_after"].as_u64() })
    }

    /// 새로 온 말. from 앞의 것은 받은 것으로 친다.
    fn news(&self, from: i64, hold: u64) -> Result<Vec<Value>, Trouble> {
        let ask = json!({"offset": from, "timeout": hold, "allowed_updates": ["message"]});
        Ok(self.call("getUpdates", ask, hold + QUICK)?.as_array().cloned().unwrap_or_default())
    }

    fn say(&self, chat: &Value, text: &str, quiet: bool) -> Sent {
        for part in pieces(text, MOST) {
            self.call("sendMessage", json!({"chat_id": chat, "text": part, "disable_web_page_preview": true, "disable_notification": quiet}), QUICK)?;
        }
        Ok(())
    }

    /// 어디까지 받았나를 적어 두는 자리. 번호는 봇마다 따로 센다.
    fn seat(&self) -> String {
        format!("telegram_offset:{}", self.key.split(':').next().unwrap_or(""))
    }
}

/// 설정의 "api" 는 텔레그램의 서버 프로그램을 스스로 돌리는 사람이 적는다.
fn base(conf: &Value) -> String {
    Some(st(&conf["api"])).filter(|a| !a.is_empty()).unwrap_or(API).trim_end_matches('/').into()
}

pub fn send(c: &Channel, text: &str, quiet: bool) -> Sent {
    Bot::of(c)?.say(&c.conf["chat_id"], text, quiet)
}

// ---------------------------------------------------------------- 받기
pub fn read(app: &A, c: &Channel) {
    let bot = match Bot::of(c) {
        Ok(b) => b,
        Err(t) => {
            lost(app, c, Err(t));
            return rest(app, c, 60);
        }
    };
    let seat = bot.seat();
    while reading(app, c) {
        if waiting(app) {
            rest(app, c, 2); // 같은 봇을 둘이 읽으면 텔레그램이 하나를 끊는다
            continue;
        }
        match bot.news(int(&app.store.get(&seat)), HOLD) {
            Ok(list) => {
                lost(app, c, Ok(()));
                for u in list {
                    // 맡기기 전에 적는다. 꺼졌다 켜져도 같은 말을 두 번 맡기지 않게
                    app.store.set(&seat, int(&u["update_id"]) + 1);
                    take(app, c, &u["message"]);
                }
            }
            Err(t) => {
                let wait = t.wait.unwrap_or(15).clamp(1, 300);
                lost(app, c, Err(t));
                rest(app, c, wait);
            }
        }
    }
}

fn lost(app: &A, c: &Channel, done: Sent) {
    tell(app, c, "in", done, |why| format!("텔레그램에서 쓴 말을 받지 못하고 있어요({why})."));
}

fn same(a: &Value, b: &Value) -> bool {
    let word = |v: &Value| v.as_str().map_or_else(|| v.to_string(), String::from);
    !a.is_null() && word(a) == word(b)
}

/// 이은 사람이 봇과 둘이 있는 대화에서 쓴 것만 받는다. 봇의 이름을 알면 누구나 말을 걸 수 있다.
fn take(app: &A, c: &Channel, m: &Value) {
    let chat = c.conf["chat_id"].clone();
    if !same(&m["chat"]["id"], &chat) || !same(&m["from"]["id"], &chat) {
        return;
    }
    let from = c.clone();
    let say = move |text: &str| drop(send(&from, text, false));
    let text = st(&m["text"]).trim();
    if text.is_empty() {
        return say(&i18n::note("지금은 글만 받을 수 있어요."));
    }
    if !text.starts_with("/start") {
        hand_in(app, "telegram", text, num(&m["date"]), say);
    }
}

// ---------------------------------------------------------------- 잇기
fn waiting(app: &A) -> bool {
    app.of::<Linking>().0.lock().1["state"] == "waiting"
}

/// {"state": none|waiting|linked|busy|timeout, "bot", "linked", "on", "why", "steps"}
pub fn status(app: &A) -> Value {
    let mut out = app.of::<Linking>().0.lock().1.clone();
    if !out.is_object() {
        out = json!({"state": "none"});
    }
    if let Some(c) = Channel::of("telegram").filter(|c| !c.conf["chat_id"].is_null()) {
        out["linked"] = json!(c.name);
        out["on"] = json!(!truthy(&c.conf["off"]));
        if out["state"] == "none" {
            out["state"] = json!("linked");
        }
    }
    out["error"] = out["why"].clone();
    out["steps"] = json!(STEPS);
    out
}

pub fn link(app: &A, rq: &Rq) -> Res {
    let d = rq.json()?;
    let key = st(&d["token"]).trim().to_string();
    if !TOKEN.is_match(&key) {
        return bad(400, "텔레그램 봇 키 형식이 아니에요(숫자:글자).");
    }
    let bot = Bot { base: base(&Channel::of("telegram").map(|c| c.conf).unwrap_or_default()), key };
    let me = bot.call("getMe", json!({}), QUICK).map_err(|t| match t.code {
        0 => Bad::new(409, format!("텔레그램에 연결하지 못했어요({}).", t.say)),
        code => Bad::new(400, format!("키가 맞지 않아요({code}).")),
    })?;
    let name = st(&me["username"]).to_string();
    let turn = {
        let linking = app.of::<Linking>();
        let mut now_ = linking.0.lock();
        *now_ = (now_.0 + 1, json!({"state": "waiting", "bot": name, "at": now()}));
        now_.0
    };
    let app2 = app.clone();
    App::thread("텔레그램 잇기", move || {
        let end = wait(&app2, &bot, &name, turn);
        let linking = app2.of::<Linking>();
        let mut now_ = linking.0.lock();
        if let Some(state) = end.filter(|_| now_.0 == turn) {
            now_.1 = state;
        }
        drop(now_);
        super::tick(&app2);
        app2.store.changed();
    });
    Ok(status(app).into())
}

/// 봇에게 말을 건 사람을 기다린다 → 화면에 줄 끝 상태. 그 사이 다시 이으면 None.
fn wait(app: &A, bot: &Bot, name: &str, turn: u64) -> Option<Value> {
    let (start, since) = (Instant::now(), now());
    let (mut from, mut taken) = (0, None::<Instant>);
    let end = |state: &str, why: &str| Some(json!({"state": state, "bot": name, "why": why, "at": now()}));
    while start.elapsed() < WAIT && !app.closing() {
        if app.of::<Linking>().0.lock().0 != turn {
            return None;
        }
        match bot.news(from, HOLD_LINK) {
            Ok(list) => {
                taken = None;
                for u in &list {
                    from = int(&u["update_id"]) + 1;
                    let m = &u["message"];
                    if m["chat"]["type"] == "private" && m["from"]["is_bot"] != true && num(&m["date"]) > since - FRESH {
                        return match join(app, bot, &m["chat"]["id"], from) {
                            Ok(linked) => Some(json!({"state": "linked", "bot": name, "linked": linked, "who": who(&m["from"]), "at": now()})),
                            Err(b) => end("failed", &b.msg),
                        };
                    }
                }
            }
            Err(t) if t.code == 409 && taken.get_or_insert_with(Instant::now).elapsed() > BUSY => return end("busy", TAKEN),
            Err(t) => std::thread::sleep(Duration::from_secs(t.wait.unwrap_or(3).clamp(1, 30))),
        }
    }
    end("timeout", "10분 안에 봇에게 온 말이 없어요. 봇에게 말을 보낸 뒤 다시 이어 주세요.")
}

/// 이어진 사람을 화면에서 알아보게.
fn who(from: &Value) -> String {
    let name = one_line(&format!("{} {}", st(&from["first_name"]), st(&from["last_name"])));
    head(if name.is_empty() { st(&from["username"]) } else { &name }, 60)
}

/// 찾은 대화를 설정에 적는다 → 통로 이름. 키는 이때 보관소에 넣는다. 잇다 만 키가 쓰던 봇의 것을 덮지 않게.
fn join(app: &A, bot: &Bot, chat: &Value, from: i64) -> Result<String, Bad> {
    keybox::put(&app.store, &json!({"name": KEY, "value": bot.key, "hosts": ["api.telegram.org"]}))?;
    let mut c = Channel::of("telegram").unwrap_or(Channel { name: "telegram".into(), conf: json!({}) });
    let events = if c.conf["events"].is_array() { c.conf["events"].clone() } else { json!(EVENTS) };
    for (k, v) in
        [("type", json!("telegram")), ("key", json!(KEY)), ("chat_id", chat.clone()), ("events", events), ("inbound", json!(true)), ("off", json!(false))]
    {
        c.conf[k] = v;
    }
    app.store.set(&bot.seat(), from);
    save(&c)?;
    let hello = i18n::note("plop 과 이어졌어요. 여기서 보낸 말은 plop 에 맡겨지고, 확인할 일은 여기로 알려 줄게요.");
    let _ = bot.say(chat, &hello, false);
    Ok(c.name)
}
