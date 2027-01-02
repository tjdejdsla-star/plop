//! Slack 봇: 잇기, 내 DM 으로 알림 보내기, DM 과 지켜보는 채널의 멘션 받기.
//! 봇에 줄 권한: chat:write, im:history, im:write, 채널을 지켜볼 때는 channels:history.
use super::{hand_in, pieces, reading, rest, save, tell, Channel, Sent, Trouble, EVENTS};
use crate::prelude::*;
use crate::threads::text::rx;
use crate::{keybox, outside};
use std::time::Duration;

const API: &str = "https://slack.com/api";
const KEY: &str = "slack-bot";
const QUIET: Duration = Duration::from_secs(20);
const MOST: usize = 3500;
/// 지켜보는 채널의 수
const WATCH: usize = 5;
/// 꺼져 있던 동안의 말은 하루치까지만 받는다(초)
const BACK: f64 = 86400.0;
rx!(TOKEN, r"^xoxb-[A-Za-z0-9-]{10,200}$");
rx!(PERSON, r"^[UW][A-Z0-9]{6,20}$");
rx!(ROOM, r"^[CG][A-Z0-9]{6,20}$");
rx!(LINK, r"<(https?://[^|>]+)(?:\|[^>]*)?>");
rx!(NAMED, r"<[#@!][^|>]*\|([^>]*)>");

struct Bot {
    base: String,
    key: String,
}

impl Bot {
    fn of(c: &Channel) -> Result<Bot, Trouble> {
        Ok(Bot { base: base(&c.conf), key: c.key()? })
    }

    fn call(&self, method: &str, form: &[(&str, &str)]) -> Result<Value, Trouble> {
        let body: String = form.iter().map(|(k, v)| format!("{k}={}", url_part(v))).collect::<Vec<_>>().join("&");
        let ask = outside::agent(0, QUIET).post(format!("{}/{method}", self.base)).header("Authorization", format!("Bearer {}", self.key));
        let sent = ask.header("Content-Type", "application/x-www-form-urlencoded; charset=utf-8").send(body.as_bytes());
        let mut got = sent.map_err(|e| Trouble::new(0, outside::why(&e)))?;
        let code = got.status().as_u16();
        let wait = got.headers().get("retry-after").and_then(|v| v.to_str().ok()?.parse().ok());
        let v: Value = got.body_mut().read_json().unwrap_or_default();
        if v["ok"] == true {
            return Ok(v);
        }
        Err(Trouble { code, say: refused(code, st(&v["error"])), wait })
    }

    fn say(&self, room: &str, thread: Option<&str>, text: &str) -> Sent {
        for part in pieces(text, MOST) {
            let mut form = vec![("channel", room), ("text", &part), ("unfurl_links", "false")];
            form.extend(thread.map(|t| ("thread_ts", t)));
            self.call("chat.postMessage", &form)?;
        }
        Ok(())
    }

    /// 그 사람과의 DM.
    fn dm(&self, c: &Channel) -> Result<String, Trouble> {
        let user = st(&c.conf["user"]);
        if user.is_empty() {
            return Err(Trouble::new(0, "받을 사람(user)이 비어 있어요"));
        }
        Ok(st(&self.call("conversations.open", &[("users", user)])?["channel"]["id"]).to_string())
    }
}

fn base(conf: &Value) -> String {
    Some(st(&conf["api"])).filter(|a| !a.is_empty()).unwrap_or(API).trim_end_matches('/').into()
}

/// Slack 이 준 오류의 이름을 쉬운 말로.
fn refused(code: u16, error: &str) -> String {
    match error {
        "invalid_auth" | "not_authed" | "account_inactive" | "token_revoked" | "token_expired" => "봇 키가 맞지 않아요".into(),
        "missing_scope" => "봇에 필요한 권한이 없어요. Slack 앱 설정에서 권한을 추가하고 다시 설치해 주세요".into(),
        "channel_not_found" | "not_in_channel" => "봇이 그 채널에 들어 있지 않아요".into(),
        "user_not_found" | "users_not_found" => "받을 사람(user)을 찾지 못했어요".into(),
        "ratelimited" => "너무 자주 물어 잠시 막혔어요".into(),
        e if !e.is_empty() && e.len() <= 40 && e.bytes().all(|b| b.is_ascii_lowercase() || b == b'_') => format!("Slack 이 거절했어요({e})"),
        _ => format!("Slack 이 거절했어요({code})"),
    }
}

pub fn send(c: &Channel, text: &str) -> Sent {
    let bot = Bot::of(c)?;
    bot.say(&bot.dm(c)?, None, text)
}

// ---------------------------------------------------------------- 받기
/// 방마다 어디까지 받았나: {방: "초.마이크로초"}
fn seat(c: &Channel) -> String {
    format!("slack_seen:{}", c.name)
}

/// 지난 말은 넘기고 지금부터 읽게 한다.
pub fn from_now(s: &Store, c: &Channel) {
    s.del(&seat(c));
}

pub fn read(app: &A, c: &Channel) {
    let every = Some(int(&c.conf["every"])).filter(|n| *n > 0).unwrap_or(5).clamp(3, 300) as u64;
    let mut ready = None;
    while reading(app, c) {
        let done = match &ready {
            Some(r) => round(app, c, r),
            None => open(c).map(|r| ready = Some(r)),
        };
        let wait = match &done {
            Ok(()) => every * ready.as_ref().map_or(1, |r| r.rooms.len() as u64),
            Err(t) => t.wait.unwrap_or(20).clamp(1, 300),
        };
        tell(app, c, "in", done, |why| format!("Slack 에서 쓴 말을 받지 못하고 있어요({why})."));
        rest(app, c, wait);
    }
}

/// 읽을 준비: 봇, 봇의 아이디, 읽을 방(첫째가 DM).
pub struct Ready {
    bot: Bot,
    me: String,
    rooms: Vec<String>,
}

pub fn open(c: &Channel) -> Result<Ready, Trouble> {
    let bot = Bot::of(c)?;
    let me = st(&bot.call("auth.test", &[])?["user_id"]).to_string();
    let mut rooms = vec![bot.dm(c)?];
    rooms.extend(c.conf["watch"].as_array().into_iter().flatten().filter_map(Value::as_str).filter(|r| ROOM.is_match(r)).take(WATCH).map(String::from));
    Ok(Ready { bot, me, rooms })
}

pub fn round(app: &A, c: &Channel, r: &Ready) -> Sent {
    let (s, seat) = (&app.store, seat(c));
    for (i, room) in r.rooms.iter().enumerate() {
        let mut seen = s.get(&seat);
        if !seen.is_object() {
            seen = json!({});
        }
        let after = st(&seen[room]).to_string();
        if after.is_empty() {
            seen[room] = json!(format!("{:.6}", now()));
            s.set(&seat, seen);
            continue;
        }
        let got = r.bot.call("conversations.history", &[("channel", room), ("oldest", &after), ("limit", "100")])?;
        let mut news: Vec<&Value> = got["messages"].as_array().into_iter().flatten().filter(|m| stamp(m) > at(&after)).collect();
        news.sort_by(|a, b| stamp(a).total_cmp(&stamp(b)));
        for m in news {
            seen[room] = m["ts"].clone();
            s.set(&seat, seen.clone()); // 맡기기 전에 적는다. 꺼졌다 켜져도 두 번 맡기지 않게
            if stamp(m) > now() - BACK {
                take(app, c, r, room, i == 0, m);
            }
        }
    }
    Ok(())
}

fn at(ts: &str) -> f64 {
    ts.parse().unwrap_or(0.0)
}

fn stamp(m: &Value) -> f64 {
    at(st(&m["ts"]))
}

/// 정해 둔 사람이 쓴 것만. 채널에서는 봇을 부른 말만 받는다.
fn take(app: &A, c: &Channel, r: &Ready, room: &str, dm: bool, m: &Value) {
    let user = st(&c.conf["user"]);
    if user.is_empty() || m["user"] != user || !m["bot_id"].is_null() || !m["subtype"].is_null() {
        return;
    }
    let call = format!("<@{}>", r.me);
    let raw = st(&m["text"]);
    if !dm && !raw.contains(&call) {
        return;
    }
    let text = plain(&raw.replace(&call, ""));
    if text.is_empty() {
        return;
    }
    let thread = [&m["thread_ts"], &m["ts"]].into_iter().find_map(Value::as_str).unwrap_or("").to_string();
    let (c, room) = (c.clone(), room.to_string());
    hand_in(app, "slack", &text, stamp(m), move |text| {
        let _ = Bot::of(&c).and_then(|b| b.say(&room, Some(&thread), text));
    });
}

/// Slack 의 표시(<주소|이름>, &amp;)를 사람이 쓴 글로 되돌린다.
fn plain(raw: &str) -> String {
    let text = LINK.replace_all(raw, "$1");
    let text = NAMED.replace_all(&text, "$1");
    text.replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&").trim().to_string()
}

// ---------------------------------------------------------------- 잇기
/// 이어 두었는지. 키와 사람의 아이디는 말하지 않는다.
pub fn status() -> Value {
    let c = Channel::of("slack").filter(|c| !st(&c.conf["key"]).is_empty());
    let on = c.as_ref().is_some_and(|c| !truthy(&c.conf["off"]));
    json!({"linked": c.is_some(), "on": on})
}

pub fn link(app: &A, rq: &Rq) -> Res {
    let d = rq.json()?;
    let (key, user, room) = (st(&d["token"]).trim(), st(&d["user"]).trim(), st(&d["channel"]).trim());
    if !TOKEN.is_match(key) {
        return bad(400, "Slack 봇 키 형식이 아니에요(xoxb- 로 시작).");
    }
    if !user.is_empty() && !PERSON.is_match(user) {
        return bad(400, "user 는 Slack 사용자 아이디(U로 시작)예요.");
    }
    if !room.is_empty() && !ROOM.is_match(room) {
        return bad(400, "channel 은 Slack 채널 아이디(C로 시작)예요.");
    }
    // 처음에는 꺼진 채로 넣는다. 켜는 것은 사람이 한 번 더 고른다
    let mut c = Channel::of("slack").unwrap_or(Channel { name: "slack".into(), conf: json!({"off": true}) });
    let bot = Bot { base: base(&c.conf), key: key.into() };
    let me = bot.call("auth.test", &[]).map_err(|t| match t.code {
        0 => Bad::new(409, format!("Slack 에 연결하지 못했어요({}).", t.say)),
        _ => Bad::new(400, format!("{}.", t.say)),
    })?;
    keybox::put(&app.store, &json!({"name": KEY, "value": key, "hosts": ["slack.com"]}))?;
    let events = if c.conf["events"].is_array() { c.conf["events"].clone() } else { json!(EVENTS) };
    for (k, v) in [("type", json!("slack")), ("key", json!(KEY)), ("events", events), ("inbound", json!(true))] {
        c.conf[k] = v;
    }
    if !user.is_empty() {
        c.conf["user"] = json!(user);
    }
    if !room.is_empty() {
        c.conf["watch"] = json!([room]);
    }
    save(&c)?;
    let (on, known) = (!truthy(&c.conf["off"]), !st(&c.conf["user"]).is_empty());
    let note = match (on, known) {
        (true, _) => "연결했어요. 내 DM 과 멘션을 몇 초마다 확인해요.",
        (_, true) => "꺼진 채로 넣었어요. 켜면 내 DM 과 멘션을 몇 초마다 읽어요.",
        _ => "꺼진 채로 넣었어요. 받을 사람(user)을 정하고 켜면 그 사람의 DM 과 멘션을 몇 초마다 읽어요.",
    };
    Ok(json!({"ok": true, "team": head(&one_line(st(&me["team"])), 60), "bot": head(&one_line(st(&me["user"])), 60), "on": on, "note": note}).into())
}
