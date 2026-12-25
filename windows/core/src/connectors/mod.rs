//! 바깥 연결(server/connectors.py): 캘린더, 메일, 드라이브를 AI 에 이미 이어 둔 연결로 쓴다.
//! plop 은 이 길의 열쇠를 갖지 않는다. 잇는 것도 끊는 것도 그 AI 의 계정에서 하고, 여기서는 무엇이 이어졌는지만 안다.
//!
//!   words  글이 어느 연결을 말하고 무엇을 바라는지
//!   known  AI 마다 이어진 것과 그 도구의 이름
//!   open   대화에 보기 도구를 열고, 일에 다루는 법을 적는다
//!   ask    연결을 읽어 답하게 묻기(지켜보기, 내 기능, 빈 시간)
//!   free   캘린더의 빈 시간
mod ask;
mod free;
mod known;
mod open;
#[cfg(test)]
mod tests;
mod words;
use crate::extend;
use crate::prelude::*;

pub use ask::{ask, list, seats, Ask, Miss, ALL_CALENDARS, ERROR_NOTE};
pub use known::{brought, holders, listed, met, others, paused, used};
pub use open::{clock, first, for_talk, job_note, on_second_look, own, Link};

/// 이만큼 지난 앎은 오래됐다고 알린다
const OLD: f64 = 7.0 * 86400.0;
/// 한 번이라도 알아본 PC 에서는 하루에 한 번 다시 본다
const DAILY: f64 = 86400.0;
/// 읽지 못했을 때 이만큼 지난 앎이면 다시 알아본다
const STALE: f64 = 6.0 * 3600.0;

pub struct Kind {
    pub id: &'static str,
    /// 도구의 이름표(permissions/services.rs)와 같은 말
    pub label: &'static str,
    can_read: &'static str,
    can_write: &'static str,
    /// 커넥터 화면에서 찾을 이름
    product: &'static str,
}

const fn kind(id: &'static str, label: &'static str, can_read: &'static str, can_write: &'static str, product: &'static str) -> Kind {
    Kind { id, label, can_read, can_write, product }
}

pub const KINDS: [Kind; 3] = [
    kind("calendar", "캘린더", "일정 보기", "일정 적기", "Google Calendar 를"),
    kind("mail", "메일", "메일 읽기", "초안 쓰기", "Gmail 을"),
    kind("drive", "드라이브", "파일 찾고 읽기", "파일 올리고 고치기", "Google Drive 를"),
];

/// 할 일 목록. 내 기능이 읽기만 하고, 설정의 '바깥 연결'에는 나오지 않는다.
const TRACKERS: [Kind; 2] = [kind("linear", "Linear", "이슈 보기", "", "Linear 를"), kind("jira", "Jira", "이슈 보기", "", "Atlassian 을")];

pub fn find(id: &str) -> Option<&'static Kind> {
    KINDS.iter().chain(&TRACKERS).find(|k| k.id == id)
}

impl Kind {
    /// 잇는 법 한 줄. 설정의 connectors.how 로 바꿀 수 있다.
    pub fn how(&self) -> String {
        let own = &conf::get()["connectors"]["how"][self.id];
        match own.as_str().filter(|h| !h.is_empty()) {
            Some(own) => head(own, 300),
            None => format!("Claude 앱이나 claude.ai 의 설정 → 커넥터에서 {} 한 번 연결하면 돼요. 연결한 뒤 다시 말하면 바로 써요.", self.product),
        }
    }

    /// 지금 쓸 수 없으면 사용자에게 할 말.
    pub fn shut(&self, s: &Store) -> Option<String> {
        if paused(self.id) {
            return Some(format!("{} 연결은 꺼 두셨어요. 설정의 '바깥 연결'에서 다시 켤 수 있어요.", self.label));
        }
        if !holders(s, self.id).is_empty() {
            return None;
        }
        if known::at(s) == 0.0 {
            return Some(format!("{} 연결을 아직 알아보지 못했어요. 잠시 뒤 다시 말해 주세요.", self.label));
        }
        Some(format!("{} 쪽은 아직 연결되지 않았어요. {}", self.label, self.how()))
    }
}

/// 화면과 `/connectors` 가 읽는 상태.
fn status(s: &Store) -> Value {
    let at = known::at(s);
    let item = |k: &Kind| {
        let via = known::having(s, k.id);
        let state = match () {
            _ if paused(k.id) => "paused",
            _ if !via.is_empty() => "on",
            _ if at > 0.0 => "off",
            _ => "unknown",
        };
        let can = if state == "on" { known::can(s, k, &via[0]) } else { vec![] };
        let how = if ["on", "paused"].contains(&state) { String::new() } else { k.how() };
        json!({"kind": k.id, "label": k.label, "state": state, "via": via, "can": can, "how": how})
    };
    let seen = if at > 0.0 { json!(at as i64) } else { Value::Null };
    json!({"items": KINDS.iter().map(item).collect::<Vec<_>>(), "at": seen, "old": at > 0.0 && now() - at > OLD, "error": known::error(s)})
}

/// 대화 AI 에게 주는 한 줄 현황.
pub fn line(s: &Store) -> String {
    let word = |state: &str| match state {
        "on" => "연결됨",
        "off" => "연결 안 됨",
        "paused" => "꺼 둠",
        _ => "아직 알아보지 않음",
    };
    let all = status(s);
    let items = all["items"].as_array().into_iter().flatten();
    format!("바깥 연결: {}", items.map(|i| format!("{} {}", st(&i["label"]), word(st(&i["state"])))).collect::<Vec<_>>().join(", "))
}

fn r_status(app: &A, _: &Rq) -> Res {
    extend::look_at_servers(app, false);
    Ok(status(&app.store).into())
}

/// {"refresh": true} 뒤에서 다시 알아보기, {"off": ["mail"]} 쓰지 않을 연결.
fn r_change(app: &A, rq: &Rq) -> Res {
    let d = rq.json()?;
    let again = truthy(&d["refresh"]);
    if let Some(off) = d["off"].as_array() {
        let off: Vec<&str> = KINDS.iter().map(|k| k.id).filter(|id| off.iter().any(|x| x == id)).collect();
        conf::patch("connectors", json!({"off": off})).map_err(|e| Bad::new(500, e))?;
        app.store.changed();
    }
    if again {
        extend::look_at_servers(app, true);
    }
    let mut out = status(&app.store);
    out["refreshing"] = json!(again);
    Ok(out.into())
}

/// 아직 알아본 적이 없으면 알아보기 시작한다. "잠시 뒤 다시"라고 했으니 그때는 답이 있어야 한다.
pub fn learn(app: &A) {
    if known::at(&app.store) == 0.0 {
        extend::look_at_servers(app, true);
    }
}

/// 연결을 읽지 못했다. 그사이 로그인이 풀렸거나 다른 AI 에 새로 이어졌을 수 있다.
pub fn missed(app: &A) {
    if now() - known::at(&app.store) > STALE {
        extend::look_at_servers(app, true);
    }
}

fn routes(r: &mut Router) {
    r.get("/connectors", r_status);
    r.post("/connectors", r_change);
    r.get("/calendar/free", free::r_free);
}

fn state(app: &A, out: &mut Map<String, Value>) {
    let all = status(&app.store);
    let items = all["items"].as_array().into_iter().flatten();
    let brief: Vec<Value> = items.map(|i| json!({"kind": i["kind"], "label": i["label"], "state": i["state"]})).collect();
    out.insert("connectors".into(), json!(brief));
}

/// 쓰지 않는 사람의 PC 에서는 스스로 알아보지 않는다: 달아 둔 MCP 서버를 하나씩 켜 보는 물음이라 가볍지 않다.
fn tick(app: &A) {
    let at = known::at(&app.store);
    if at > 0.0 && now() - at > DAILY {
        extend::look_at_servers(app, true);
    }
}

pub const PIECE: Piece = Piece { name: "connectors", routes, state, every: 3600, tick, ..Piece::NONE };
