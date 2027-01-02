//! 알림을 메신저로도 보내고, 거기서 쓴 말을 받는다(server/channels, server/bridges.py). 사용자가 이어 둔 것만 켜진다.
//!
//! 설정 파일의 "channels" 에 통로마다 한 칸이 있다. 키는 키 보관소에 두고 여기에는 그 이름만 적는다.
//!   "telegram": {"type": "telegram", "key": "telegram-bot", "chat_id": 1234, "events": ["ask", "failed", "msg"], "inbound": true}
//!   "slack": {"type": "slack", "key": "slack-bot", "user": "U012ABC", "watch": ["C012ABC"], "events": […], "inbound": true, "off": true}
//!   "ntfy": {"type": "webhook", "url": "https://ntfy.sh/내주제", "format": "text", "events": ["ask", "done"]}
//! events: ask(확인), failed(멈춤), done(끝남), msg(에이전트의 말). 적지 않으면 급한 것(등급 1~3)만 보낸다.
//!
//! 메신저에서 온 말은 바깥에서 온 것이라 권한 단계의 바깥 상한(perm_outside)을 따르고, 확인 카드에는 답하지 못한다.
mod hook;
mod slack;
mod telegram;
#[cfg(test)]
mod tests;

use crate::diag::{self, Problem};
use crate::prelude::*;
use crate::store::scrub;
use crate::talk::{self, Line};
use crate::{i18n, keybox, notice};
use parking_lot::Mutex;
use std::collections::HashMap;
use std::sync::mpsc::{sync_channel, SyncSender};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

const TYPES: [&str; 3] = ["telegram", "slack", "webhook"];
/// 이어 줄 때 처음 켜 두는 알림
const EVENTS: [&str; 3] = ["ask", "failed", "msg"];
/// 대화의 답을 기다렸다가 메신저에 옮기는 시간(초)
const ANSWER: f64 = 240.0;
const LINE: usize = 8000;
/// plop 이 켜지기 전에 쓴 말로 보는 여유(초). 두 컴퓨터의 시계는 조금 다르다
const SLACK_CLOCK: f64 = 5.0;

/// 이어 둔 통로 하나.
#[derive(Clone, PartialEq)]
struct Channel {
    name: String,
    conf: Value,
}

/// 저장소가 알린 것 하나.
struct News {
    kind: String,
    title: String,
    text: String,
    extra: Value,
}

/// 바깥 서비스가 들어주지 않은 까닭. say 는 화면에 그대로 보여도 된다.
#[derive(Debug)]
struct Trouble {
    /// 답의 번호. 닿지 못했으면 0
    code: u16,
    say: String,
    /// 이만큼(초) 쉬었다가 다시 하라고 했다
    wait: Option<u64>,
}

impl Trouble {
    fn new(code: u16, say: impl Into<String>) -> Trouble {
        Trouble { code, say: say.into(), wait: None }
    }
}

type Sent = Result<(), Trouble>;

#[derive(Default)]
struct Post {
    line: OnceLock<SyncSender<News>>,
    /// 지금 읽고 있는 통로: 이름 → 읽기 시작할 때의 설정
    readers: Mutex<HashMap<String, Channel>>,
}

impl Channel {
    /// 적혀 있는 통로 모두. 꺼 둔 것도 있다.
    fn all() -> Vec<Channel> {
        let c = conf::get();
        let rows = c["channels"].as_object().into_iter().flatten();
        rows.map(|(n, v)| Channel { name: n.clone(), conf: v.clone() }).filter(|c| TYPES.contains(&c.kind())).collect()
    }

    fn on() -> Vec<Channel> {
        Channel::all().into_iter().filter(|c| !truthy(&c.conf["off"])).collect()
    }

    fn of(kind: &str) -> Option<Channel> {
        Channel::all().into_iter().find(|c| c.kind() == kind)
    }

    fn kind(&self) -> &str {
        st(&self.conf["type"])
    }

    fn label(&self) -> &str {
        match self.kind() {
            "telegram" => "텔레그램",
            "slack" => "Slack",
            _ => &self.name,
        }
    }

    fn key(&self) -> Result<String, Trouble> {
        keybox::value(st(&self.conf["key"])).ok_or(Trouble::new(0, "키 보관소에 봇 키가 없어요"))
    }

    fn wants(&self, s: &Store, n: &News) -> bool {
        if ["clear", "test"].contains(&n.kind.as_str()) {
            return false; // 폰의 알림만 쓰는 신호
        }
        if ["done", "failed", "turn"].contains(&n.kind.as_str()) && self.asked(s, int(&n.extra["id"])) {
            return true;
        }
        let Some(events) = self.conf["events"].as_array() else { return n.level() <= 3 || truthy(&n.extra["rewrite"]) };
        let has = |k: &str| events.iter().any(|e| e == k);
        has(&n.kind) || n.kind == "turn" && (has("ask") || has("failed"))
    }

    /// 여기서 맡긴 일인가. 고른 알림과 상관없이 그 끝은 여기서 알린다.
    fn asked(&self, s: &Store, job: i64) -> bool {
        s.n("SELECT COUNT(*) FROM jobs j JOIN entries e ON e.id=j.entry_id WHERE j.id=? AND e.src=?", (job, self.kind())) > 0
    }

    fn send(&self, n: &News) -> Sent {
        match self.kind() {
            "telegram" => telegram::send(self, &n.words(), notice::quiet_at(now())),
            "slack" => slack::send(self, &n.words()),
            _ => hook::send(self, n),
        }
    }
}

impl News {
    /// 급한 정도: 1 답 기다림, 3 문제, 4 끝남, 6 소식.
    fn level(&self) -> i64 {
        match (int(&self.extra["level"]), self.kind.as_str()) {
            (0, "ask" | "turn") => 1,
            (0, "failed" | "alert") => 3,
            (0, "msg") => 6,
            (0, _) => 4,
            (n, _) => n,
        }
    }

    fn words(&self) -> String {
        let head = match self.kind.as_str() {
            "ask" => "확인 필요",
            "turn" => "내 차례",
            "done" => "끝남",
            "failed" => "멈춤",
            _ => "",
        };
        let mark = if head.is_empty() { String::new() } else { format!("[{}] ", i18n::note(head)) };
        scrub(format!("{mark}{}\n{}", self.title, self.text).trim(), 0)
    }
}

// ---------------------------------------------------------------- 알리기
/// 저장소 자물쇠를 쥔 채 불리기도 하므로 줄에만 세운다. 통로가 느리거나 죽어도 plop 은 멈추지 않는다.
fn notify(app: &A, kind: &str, title: &str, text: &str, extra: &Value) {
    if Channel::on().is_empty() {
        return;
    }
    let post = app.of::<Post>();
    let line = post.line.get_or_init(|| {
        let (tx, queue) = sync_channel::<News>(500);
        let app = app.clone();
        App::thread("메신저로 알리기", move || queue.iter().for_each(|n| deliver(&app, &n)));
        tx
    });
    let _ = line.try_send(News { kind: kind.into(), title: title.into(), text: text.into(), extra: extra.clone() });
}

fn deliver(app: &A, n: &News) {
    for c in Channel::on() {
        if c.wants(&app.store, n) {
            tell(app, &c, "ch", c.send(n), |why| format!("{}에 알림을 보내지 못했어요({why}).", c.label()));
        }
    }
}

/// 되고 안 되고를 화면의 문제 줄에 옮긴다. what: ch(보내기), in(받기)
fn tell(app: &A, c: &Channel, what: &str, done: Sent, say: impl Fn(&str) -> String) {
    let id = format!("link:{what}:{}", c.name);
    match done {
        Ok(()) => diag::clear(app, &id),
        Err(t) => {
            note!("알림 통로 {} ({what}): {}", c.name, t.say);
            diag::raise(app, Problem { id, kind: "link", name: c.label().into(), say: say(&t.say), fix: None });
        }
    }
}

// ---------------------------------------------------------------- 받기
/// 받기를 켠 통로마다 읽는 스레드 하나. 설정이 바뀌거나 꺼지면 앞의 것은 스스로 끝난다(reading).
fn tick(app: &A) {
    let post = app.of::<Post>();
    for c in Channel::on().into_iter().filter(|c| truthy(&c.conf["inbound"]) && c.kind() != "webhook") {
        let mut readers = post.readers.lock();
        if readers.get(&c.name) == Some(&c) {
            continue;
        }
        readers.insert(c.name.clone(), c.clone());
        let app = app.clone();
        App::thread("메신저 읽기", move || {
            match c.kind() {
                "telegram" => telegram::read(&app, &c),
                _ => slack::read(&app, &c),
            }
            let post = app.of::<Post>();
            let mut readers = post.readers.lock();
            if readers.get(&c.name) == Some(&c) {
                readers.remove(&c.name);
            }
        });
    }
    let on: Vec<String> = Channel::on().into_iter().map(|c| c.name).collect();
    for c in Channel::all().into_iter().filter(|c| !on.contains(&c.name)) {
        ["ch", "in"].iter().for_each(|what| diag::clear(app, &format!("link:{what}:{}", c.name)));
    }
}

/// 이 설정 그대로 계속 읽어도 되나.
fn reading(app: &A, c: &Channel) -> bool {
    !app.closing() && app.of::<Post>().readers.lock().get(&c.name) == Some(c) && Channel::on().contains(c)
}

/// 쉬는 동안에도 꺼진 것을 곧 알아챈다.
fn rest(app: &A, c: &Channel, seconds: u64) {
    let end = Instant::now() + Duration::from_secs(seconds);
    while Instant::now() < end && reading(app, c) {
        std::thread::sleep(Duration::from_millis(500));
    }
}

/// 메신저에서 쓴 말을 맡기고, 어떻게 됐는지 같은 자리에 답한다. wrote 는 쓴 때.
fn hand_in(app: &A, src: &str, text: &str, wrote: f64, say: impl Fn(&str) + Send + 'static) {
    let text = head(text, LINE);
    if wrote > 0.0 && wrote < app.born - SLACK_CLOCK {
        talk::held::offline(app, &text, src, wrote);
        return say(&i18n::note("plop 이 꺼져 있던 동안 보낸 메시지라 받아 뒀어요. 순서대로 할게요."));
    }
    answer(app, Line { text, src: src.into(), mode: "auto".into(), ..Line::default() }, say);
}

/// 말 하나를 맡기고, 일로 올렸는지나 대화의 답을 say 로 옮긴다.
pub fn answer(app: &A, line: Line, say: impl Fn(&str) + Send + 'static) {
    let out = match talk::take(app, line) {
        Ok(out) => out,
        Err(b) => return say(&i18n::note(&b.msg)),
    };
    let jobs = out["parts"].as_array().map_or(0, Vec::len);
    if jobs > 0 {
        return say(&i18n::note(&format!("일 목록에 올렸어요 ({jobs}개).")));
    }
    let Some(reply) = out["talk"]["reply_id"].as_i64() else { return };
    let app = app.clone();
    App::thread("메신저에 답하기", move || {
        let done = || app.store.one("SELECT text FROM talk WHERE id=? AND done=1", [reply]).map(|r| r.s("text").to_string());
        match app.store.wait_for(ANSWER, done) {
            Some(text) => say(&scrub(&i18n::note(&text), 0)),
            None => say(&i18n::note("아직 답을 쓰는 중이에요. 다 되면 plop 에서 볼 수 있어요.")),
        }
    });
}

/// 긴 글을 보낼 수 있는 길이(UTF-16)로 나눈다. 되도록 줄 끝에서 자른다.
fn pieces(text: &str, most: usize) -> Vec<String> {
    let (mut out, mut now, mut size) = (vec![], String::new(), 0);
    for line in text.split_inclusive('\n') {
        if size > 0 && size + line.encode_utf16().count() > most {
            out.push(std::mem::take(&mut now));
            size = 0;
        }
        for c in line.chars() {
            if size + c.len_utf16() > most {
                out.push(std::mem::take(&mut now));
                size = 0;
            }
            now.push(c);
            size += c.len_utf16();
        }
    }
    out.push(now);
    out.retain(|p| !p.trim().is_empty());
    out
}

// ---------------------------------------------------------------- 주소
/// 이어 둔 것을 켜고 끈다. {"on": true}
fn switch(app: &A, rq: &Rq) -> Res {
    let Some(on) = rq.json()?["on"].as_bool() else { return bad(400, "on 은 true·false 예요.") };
    let Some(mut c) = Channel::of(rq.s(0)) else {
        return bad(404, if rq.s(0) == "slack" { "먼저 Slack 봇을 이어 주세요." } else { "먼저 텔레그램 봇을 이어 주세요." });
    };
    if on && c.kind() == "slack" && st(&c.conf["user"]).is_empty() {
        return bad(400, "받을 사람(user)을 먼저 정해 주세요.");
    }
    if on && c.kind() == "slack" {
        slack::from_now(&app.store, &c); // 꺼 둔 동안 쌓인 말을 한꺼번에 맡기지 않는다
    }
    c.conf["off"] = json!(!on);
    save(&c)?;
    tick(app);
    app.store.changed();
    Ok(json!({"on": on}).into())
}

fn save(c: &Channel) -> Result<(), Bad> {
    conf::patch("channels", json!({c.name.as_str(): c.conf})).map_err(|e| Bad::new(500, e))
}

fn routes(r: &mut Router) {
    r.get("/channels/telegram/link", |app, _| Ok(telegram::status(app).into()));
    r.post("/channels/telegram/link", telegram::link);
    r.get("/channels/slack/link", |_, _| Ok(slack::status().into()));
    r.post("/channels/slack/link", slack::link);
    r.post("/channels/{telegram|slack}", switch);
}

pub const PIECE: Piece = Piece { name: "channels", routes, every: 10, tick, notify, ..Piece::NONE };
