//! 아이폰과 잇기(server/link.py). QR 한 번으로 짝짓고, 같은 Wi-Fi 나 중계로 온 폰을 잠긴 길로 받는다.
//!
//! noise 잠금 · frames 틀 · session 폰 하나와의 대화 · request 폰이 부른 주소 · relay 중계 줄 · lan 같은 Wi-Fi 문 ·
//! far 다른 컴퓨터에 붙기 · pipe 그 길에 여러 요청 싣기 · home 이 PC 의 열쇠 · devices 짝지은 폰 · pair 짝 표 · family 내 계정의 기기를 저절로 잇는 말 · mail 잠근 알림 · worry 이어지지 않을 때 알리기 · routes 화면이 부르는 주소.
//! 바이트까지 지킬 약속은 link/docs/PROTOCOL.md 에 있다. 이미 나간 앱이 그대로 붙어야 해서 바꾸지 않는다.
pub mod adopt;
mod bonjour;
mod devices;
mod family;
pub mod far;
mod frames;
mod home;
mod journal;
mod lan;
pub use lan::PORT as NEAR;
pub mod mail;
pub(crate) mod noise;
mod pair;
pub mod pipe;
pub(crate) mod relay;
mod request;
mod routes;
mod session;
#[cfg(test)]
mod tests;
mod wire;
mod worry;

use crate::i18n;
use crate::prelude::*;
use devices::{Device, Devices, Push};
pub use home::pc_name;
use home::Home;
use noise::Raw;
use pair::Ticket;
use parking_lot::Mutex;
pub(crate) use request::{closed, GIVE, TAKE};
use session::Line;
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use tokio::sync::watch;

/// 붙은 뒤 이 안에 열쇠를 대지 못하면 끊는다.
const HELLO_SECONDS: u64 = 10;

pub const PIECE: Piece = Piece { name: "link", routes: routes::routes, start, stop, every: 60, tick, ..Piece::NONE };
/// 폰이 어느 길로 왔는지 요청에 붙이는 머리말. 폰이 스스로 붙인 것은 받지 않고(request 의 TAKE) 여기서만 단다.
pub const WAY: &str = "x-plop-via";
/// 폰의 설정 화면이 기기 목록이 있는지 이 이름으로 안다.
pub const DEVICES: Piece = Piece { name: "link_devices", ..Piece::NONE };
/// 기기가 이어졌다는 알림을 누르면 여는 자리.
const SEE_DEVICES: &str = "set:devices";

#[derive(Default)]
struct Slot(OnceLock<Option<Arc<Link>>>);

/// 연결. 설정에서 껐으면(link.off) None.
pub fn of(app: &A) -> Option<Arc<Link>> {
    let off = || truthy(&conf::get()["link"]["off"]) || std::env::var("PLOP_LINK_OFF").is_ok_and(|v| v == "1");
    app.of::<Slot>().0.get_or_init(|| (!off()).then(|| Arc::new(Link::new(conf::data())))).clone()
}

/// 짝지은 폰이 있나.
pub fn paired(app: &A) -> bool {
    of(app).is_some_and(|l| l.paired())
}

fn start(app: &A) {
    let Some(link) = of(app) else { return };
    // 짝지은 적이 없으면 열쇠도 만들지 않는다
    if link.dir.join("home.json").exists() {
        link.kept();
    }
    app.rt.spawn(relay::keep(app.clone(), link.clone()));
    link.turned(app);
}

fn tick(app: &A) {
    if let Some(link) = of(app) {
        link.family_rest(app);
    }
    worry::look(app);
}

fn stop(app: &A) {
    if let Some(link) = of(app) {
        link.lines.lock().iter().for_each(|l| l.end("shutdown"));
        link.turn.send_modify(|n| *n += 1);
    }
}

struct Kept {
    home: Home,
    devices: Mutex<Devices>,
    family: Mutex<Option<family::Word>>,
}

/// 중계의 방과, 그 방의 주인임을 보이는 열쇠.
pub struct Room {
    pub relay: String,
    pub name: String,
    pub token: String,
}

pub struct Link {
    dir: PathBuf,
    kept: OnceLock<Kept>,
    ticket: Mutex<Option<Ticket>>,
    lines: Mutex<Vec<Arc<Line>>>,
    health: Mutex<relay::Health>,
    door: Mutex<lan::Door>,
    /// 이을 까닭이 바뀔 때마다 하나씩 오른다(새 폰, 짝 표, 중계 켜고 끄기)
    turn: watch::Sender<u64>,
    /// 마지막 알림을 중계가 받지 않은 까닭. 보내지면 비운다
    unsent: Mutex<Option<&'static str>>,
    log: journal::Journal,
    agent: OnceLock<ureq::Agent>,
}

impl Link {
    fn new(data: PathBuf) -> Link {
        let dir = data.join("link");
        Link {
            log: journal::Journal::open(dir.join("log.jsonl")),
            dir,
            kept: OnceLock::new(),
            ticket: Mutex::default(),
            lines: Mutex::default(),
            health: Mutex::default(),
            door: Mutex::default(),
            turn: watch::Sender::new(0),
            unsent: Mutex::default(),
            agent: OnceLock::new(),
        }
    }

    fn kept(&self) -> &Kept {
        self.kept.get_or_init(|| {
            let home = Home::open(self.dir.parent().unwrap_or(&self.dir), &home::Kept);
            let mut devices = Devices::load(self.dir.join("devices.json"), &home.secret);
            if home.fresh && !devices.list.is_empty() {
                // 자료만 다른 PC 로 옮겨 온 때다. 폰은 앞의 열쇠로만 이 PC 를 알아봐서 남겨 두어도 붙지 못한다
                devices.list.clear();
                devices.save();
                self.log.note(pc!("이 PC 의 연결 키가 바뀌어 폰을 다시 연결해야 해요"), "");
            }
            if self.is_copy(&home) {
                self.log.note("다른 plop 의 키를 복사해 온 사본이라 폰 연결을 켜지 않음", "");
            }
            let family = Mutex::new(family::Word::load(&home));
            Kept { home, devices: Mutex::new(devices), family }
        })
    }

    fn home(&self) -> &Home {
        &self.kept().home
    }

    /// 이 컴퓨터의 공개 열쇠. 저 자신에게 붙으려는 것을 안다.
    pub fn face(&self) -> noise::Raw {
        self.home().public
    }

    /// 이 PC 가 주인인 중계의 방. 중계를 꺼 두었으면 None.
    pub fn room(&self) -> Option<Room> {
        let home = self.home();
        relay::may_dial().then(|| Room { relay: relay::address(), name: home.room.clone(), token: noise::b64(&home.token) })
    }

    fn is_copy(&self, home: &Home) -> bool {
        home.copy && !truthy(&conf::get()["link"]["allow_copy"]) && !std::env::var("PLOP_LINK_COPY").is_ok_and(|v| v == "1")
    }

    fn paired(&self) -> bool {
        self.kept.get().is_some_and(|k| !k.devices.lock().list.is_empty())
    }

    // ---------------------------------------------------------------- 언제 열어 두나
    /// 이을 폰이 있나: 짝지은 폰, 살아 있는 짝 표, 저절로 올 내 폰, 아직 인사를 마치지 않은 줄.
    fn needed(&self) -> bool {
        let Some(k) = self.kept.get() else { return false };
        let awaited = || self.ticket.lock().as_ref().is_some_and(Ticket::alive) || k.family.lock().is_some();
        let someone = || self.paired() || awaited() || !self.lines.lock().is_empty();
        !self.is_copy(&k.home) && someone()
    }

    fn relay_needed(&self) -> bool {
        relay::may_dial() && self.needed()
    }

    /// 폰 QR 만 봐도 윈도우 방화벽이 묻지 않게 중계를 쓸 수 있으면 첫 연결 뒤에 연다.
    /// Mac 에서 컴퓨터용 주소를 복사할 때는 상대가 중계를 꺼도 Wi-Fi·Tailscale 로 닿아야 한다.
    fn lan_needed(&self) -> bool {
        let computer = || cfg!(target_os = "macos") && self.ticket.lock().as_ref().is_some_and(Ticket::awaits_computer);
        conf::get()["link"]["lan"] != false && self.needed() && (self.paired() || !relay::may_dial() || computer())
    }

    /// 이을 까닭이 바뀌었다. 문을 열거나 닫고 중계에도 알린다.
    fn turned(self: &Arc<Self>, app: &A) {
        self.door.lock().settle(app, self);
        self.turn.send_modify(|n| *n += 1);
    }

    fn relay_is(&self, online: bool, error: Option<String>) {
        let mut h = self.health.lock();
        if let Some(e) = error.as_ref().filter(|e| h.error.as_ref() != Some(*e)) {
            note!("중계: {e}");
        } else if online {
            note!("중계에 이어짐");
        }
        h.now(online, error);
    }

    fn hints(&self) -> Vec<String> {
        self.door.lock().hints()
    }

    // ---------------------------------------------------------------- 짝짓기
    /// 새 짝 표. 앞의 표는 못 쓰게 된다. far 면 다른 컴퓨터에 붙여 넣을 주소다.
    fn start_pairing(self: &Arc<Self>, app: &A, far: bool) -> Value {
        self.kept();
        let ticket = Ticket::new(far);
        let left = ticket.left();
        *self.ticket.lock() = Some(ticket);
        self.turned(app);
        let (link, app) = (self.clone(), app.clone());
        app.rt.clone().spawn(async move {
            tokio::time::sleep(Duration::from_secs_f64(left + 1.0)).await;
            link.turned(&app); // 아무도 오지 않았으면 닫는다
        });
        self.pairing()
    }

    fn cancel_pairing(self: &Arc<Self>, app: &A) {
        *self.ticket.lock() = None;
        self.turned(app);
    }

    fn pairing(&self) -> Value {
        let hints = self.hints();
        let t = self.ticket.lock();
        t.as_ref().filter(|t| t.alive()).map_or(Value::Null, |t| t.show(self.home(), &relay::address(), &hints))
    }

    /// 폰을 들일지. 아는 기기면 들이고, 처음이면 짝 표를 본다. 안 되면 폰에 알려 줄 까닭.
    fn admit(self: &Arc<Self>, app: &A, key: &Raw, said: &Map<String, Value>, via: &str) -> Result<Device, &'static str> {
        let word = |k: &str, n: usize| head(said.get(k).and_then(Value::as_str).unwrap_or(""), n);
        let (id, name, at) = (noise::device(key), word("name", 60), now() as i64);
        let pair = said.get("pair").and_then(Value::as_str);
        let mut all = self.kept().devices.lock();
        if let Some(d) = all.get(&id) {
            if !noise::raw32(&d.key).is_some_and(|k| noise::same(&k, key)) {
                return Err("unknown-device");
            }
            if d.expired() {
                let gone = all.remove(&id).map(|d| d.name).unwrap_or_default();
                drop(all);
                self.log.note("오래 안 쓴 기기를 끊었어요", &gone);
                self.turned(app);
                return Err("unknown-device");
            }
            // 이미 허용한 Mac도 새 주소를 붙여 넣었다면 그 대기는 끝낸다. 자동 접속이나 예전 주소는 건드리지 않는다.
            if let Some(code) = pair {
                let mut ticket = self.ticket.lock();
                if ticket.as_ref().is_some_and(|t| t.awaits_computer() && t.fits(code)) {
                    *ticket = None;
                }
            }
            (d.seen, d.via) = (at, via.into());
            if !name.is_empty() {
                d.name = name;
            }
            return Ok(d.clone());
        }
        let pair = pair.ok_or("unknown-device")?;
        let is_mine = self.kept().family.lock().as_ref().is_some_and(|w| w.fits(pair));
        {
            let mut ticket = self.ticket.lock();
            if !is_mine {
                ticket.as_ref().filter(|t| t.fits(pair)).ok_or("pair-expired")?;
            }
            if all.list.len() >= devices::MAX {
                return Err("too-many-devices");
            }
            if !is_mine {
                *ticket = None; // 한 번만 쓴다
            }
        }
        let d = Device {
            name: if name.is_empty() { "phone".into() } else { name },
            key: noise::b64(key),
            kind: word("kind", 20),
            app: word("app", 20),
            lang: word("lang", 12),
            added: at,
            seen: at,
            via: via.into(),
            screen: None,
            push: None,
            id,
        };
        all.list.push(d.clone());
        all.save();
        drop(all);
        self.turned(app);
        self.log.note("새 기기를 연결했어요", &d.name);
        if is_mine {
            // 컴퓨터 앞에서 QR 을 찍은 것이 아니라서, 이 컴퓨터에도 알린다
            app.store.notify("msg", "새 기기가 연결됐어요", &d.name, json!({"nid": "link-new", "level": 3, "open": SEE_DEVICES}));
        } else {
            self.tell_others(app, &d);
        }
        Ok(d)
    }

    /// 내가 하지 않은 연결이면 바로 알 수 있게, 먼저 이어 둔 폰에 알린다.
    fn tell_others(self: &Arc<Self>, app: &A, new: &Device) {
        let others: Vec<String> = self.listening().into_iter().map(|(id, _)| id).filter(|id| *id != new.id).collect();
        if others.is_empty() {
            return;
        }
        let note = mail::Note {
            title: i18n::note("새 기기가 연결됐어요"),
            body: format!("{}\n{}", new.name, i18n::note(pc!("모르는 기기면 설정 > PC > 기기에서 끊어 주세요."))),
            collapse: Some("link-new".into()),
            only: Some(others),
            data: Map::from_iter([("open".into(), json!(SEE_DEVICES))]),
            ..mail::Note::default()
        };
        let link = self.clone();
        app.rt.spawn_blocking(move || mail::send(&link, &note));
    }

    // ---------------------------------------------------------------- 이어진 폰
    fn joined(&self, line: &Arc<Line>) {
        self.lines.lock().push(line.clone());
        // 인사를 나누는 사이에 끊은 폰은 forget 이 이 줄을 보지 못했다
        if !self.kept().devices.lock().list.iter().any(|d| d.id == line.device) {
            line.end("forgotten");
        }
    }

    fn left(self: &Arc<Self>, app: &A, line: &Arc<Line>) {
        self.lines.lock().retain(|l| !Arc::ptr_eq(l, line));
        self.kept().devices.lock().save(); // 마지막으로 쓴 때
        self.turned(app);
    }

    /// 폰 하나를 끊고 잊는다. 모르는 번호면 false.
    fn forget(self: &Arc<Self>, app: &A, id: &str) -> bool {
        let gone = self.kept().devices.lock().remove(id);
        self.lines.lock().iter().filter(|l| l.device == id).for_each(|l| l.end("forgotten"));
        if let Some(d) = &gone {
            self.log.note("기기를 끊었어요", &d.name);
            self.family_waits();
        }
        self.turned(app);
        gone.is_some()
    }

    fn set_push(&self, id: &str, push: Option<Push>) -> bool {
        // 폰이 이 PC 안쪽이나 집 안 주소로 보내게 하지 못한다
        let push = push.map(|p| Push { url: p.url.filter(|u| mail::outside(u)), ..p });
        let on = push.is_some();
        let saved = self.kept().devices.lock().set_push(id, push);
        if saved && on {
            *self.unsent.lock() = None;
        }
        saved
    }

    /// 예전 번호로 보낸 알림의 늦은 답이 그새 등록한 새 번호를 지우지 않게 한다.
    fn lost_push(&self, id: &str, old: &Push, alert: bool) -> bool {
        {
            let mut devices = self.kept().devices.lock();
            if !devices.get(id).is_some_and(|d| d.push.as_ref() == Some(old)) || !devices.set_push(id, None) {
                return false;
            }
        }
        if let Ok(rt) = tokio::runtime::Handle::try_current() {
            for line in self.lines.lock().iter().filter(|l| l.device == id) {
                let line = line.clone();
                let mut request = json!({"t": "push_needed"});
                if alert {
                    request["failed_alert"] = json!(old.id);
                }
                rt.spawn(async move { line.say(request).await });
            }
        }
        true
    }

    /// 짝지은 폰 하나. 끊은 폰이면 None.
    pub fn device(&self, id: &str) -> Option<Device> {
        self.kept().devices.lock().get(id).cloned()
    }

    /// 지금 이어져 있나.
    pub fn is_here(&self, id: &str) -> bool {
        self.lines.lock().iter().any(|l| l.device == id)
    }

    /// 그 폰이 이 컴퓨터의 화면을 볼 수 있게 할지. 모르는 번호면 false.
    pub fn set_watch(&self, id: &str, on: bool) -> bool {
        let mut all = self.kept().devices.lock();
        let Some(d) = all.get(id) else { return false };
        d.screen = Some(on);
        all.save();
        true
    }

    /// 짝지은 폰 하나를 지어낸다.
    #[cfg(test)]
    pub fn welcome(&self, id: &str, name: &str) {
        let d =
            Device { id: id.into(), key: noise::b64(&noise::random::<32>()), name: name.into(), added: now() as i64, seen: now() as i64, ..Device::default() };
        self.kept().devices.lock().list.push(d);
    }

    /// 연결 기록에 한 줄 남긴다.
    pub fn wrote(&self, text: &str, name: &str) {
        self.log.note(text, name);
    }

    /// 지난번 알림이 한 대에도 가지 않은 까닭.
    pub fn unsent(&self) -> Option<&'static str> {
        *self.unsent.lock()
    }

    /// 알림을 받겠다고 한 폰의 번호.
    pub fn listening(&self) -> Vec<(String, Push)> {
        self.kept.get().map(|k| k.devices.lock().listening()).unwrap_or_default()
    }

    // ---------------------------------------------------------------- 화면
    /// 밖에서도 연결(중계) 켜기·끄기. 바로 바뀌고 설정에 남는다.
    fn set_relay(self: &Arc<Self>, app: &A, on: bool) -> Result<(), String> {
        conf::patch("link", json!({"relay_on": on}))?;
        self.log.note(if on { "외부 연결(중계)을 켰어요" } else { "외부 연결(중계)을 껐어요" }, "");
        self.turned(app);
        Ok(())
    }

    fn device_list(&self) -> Vec<Value> {
        let live: Vec<(String, &str)> = self.lines.lock().iter().map(|l| (l.device.clone(), l.via)).collect();
        let all = self.kept().devices.lock();
        let row = |d: &Device| {
            let via: Vec<&str> = live.iter().filter(|(id, _)| *id == d.id).map(|(_, v)| *v).collect();
            json!({"id": d.id, "name": d.name, "kind": d.kind, "added": d.added, "seen": d.seen, "via": via, "push": d.push.is_some(), "screen": d.may_watch()})
        };
        all.list.iter().map(row).collect()
    }

    fn status(&self) -> Value {
        let copy = self.is_copy(self.home());
        let (online, trouble) = {
            let h = self.health.lock();
            (h.online, h.error.clone())
        };
        let trouble = if copy { Some("copy".into()) } else { trouble.or_else(|| (!relay::on()).then(|| "off".into())) };
        let lan = {
            let mut d = self.door.lock();
            // 폰이 없어 닫아 둔 것은 안 되는 것이 아니다
            let on = d.port.is_some() || d.error.is_none() && !copy && conf::get()["link"]["lan"] != false;
            json!({"on": on, "port": d.port, "hints": d.hints(), "bonjour": d.signed(), "error": d.error})
        };
        json!({"ok": true, "v": mail::VERSION, "mac": home::pc_name(), "mac_family": "", "room": self.home().room, "relay": relay::address(),
            "relay_online": online, "relay_error": trouble, "relay_on": relay::on(), "relay_say": relay::SAY, "lan": lan,
            "devices": self.device_list(), "pairing": self.pairing(), "family": family::chosen(), "events": self.log.last(8)})
    }
}
