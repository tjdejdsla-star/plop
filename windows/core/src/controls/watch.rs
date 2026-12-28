//! 꺼지면 알림. 고른 것만 1분마다 보고, 두 번 잇달아 꺼져 있으면 한 번 알리거나 맡길지 묻는다. 아무것도 켜거나 끄지 않는다.
use super::*;
use crate::signals::{self, News};
use crate::store::NewMsg;

const KEY: &str = "watch_controls";
/// 꺼졌을 때 하는 일 {id: "ask"}. 적힌 것이 없으면 알리기만
const WAYS: &str = "watch_ways";

#[derive(Default)]
pub struct Watch {
    /// 잇달아 꺼져 있던 수
    miss: u32,
    /// 알렸으면 꺼진 것을 처음 본 때
    down: Option<f64>,
    /// 맡길지 묻고 있는 카드. 다시 켜지면 내린다
    card: Option<String>,
    /// plop 을 다시 켠 뒤 한 번은 앞에 남은 카드를 거둔다
    swept: bool,
}

impl Watch {
    pub fn down(&self) -> Option<f64> {
        self.down
    }

    /// 이번에 본 것을 적고, 알릴 것이 있으면 (켜졌나, 꺼진 때)를 준다.
    fn look(&mut self, state: &str, mine: bool) -> Option<(bool, f64)> {
        match state {
            "on" => {
                self.miss = 0;
                self.down.take().map(|at| (true, at))
            }
            "off" if !mine => {
                self.miss += 1;
                (self.miss == 2 && self.down.is_none()).then(|| (false, *self.down.insert(now() - 60.0)))
            }
            _ => None,
        }
    }
}

pub fn load(app: &A) {
    let panel = app.of::<Panel>();
    let mut all = panel.watched.lock();
    for id in app.store.get(KEY).as_array().into_iter().flatten().filter_map(Value::as_str) {
        all.entry(id.into()).or_default();
    }
}

/// notify(알리기만), ask(맡길지 묻기).
pub fn way(s: &Store, id: &str) -> &'static str {
    if s.get(WAYS)[id] == "ask" {
        "ask"
    } else {
        "notify"
    }
}

/// 화면의 "꺼지는지 지켜보기" {on} 와 "꺼지면" {do}
pub fn set(app: &A, rq: &Rq) -> Res {
    let (id, d) = (rq.s(0), rq.json()?);
    if find(id).is_none() {
        return bad(404, "그런 항목은 없어요.");
    }
    if let Some(way) = d["do"].as_str() {
        if !["notify", "ask"].contains(&way) {
            return bad(400, "'알리기만'이나 '맡길지 묻기'만 돼요.");
        }
        let mut all = app.store.get(WAYS);
        all[id] = json!(way);
        app.store.set(WAYS, all);
        return ok();
    }
    let on = truthy(&d["on"]);
    let panel = app.of::<Panel>();
    let ids: Vec<String> = {
        let mut all = panel.watched.lock();
        if on {
            all.entry(id.into()).or_default();
        } else {
            all.remove(id);
        }
        all.keys().cloned().collect()
    };
    app.store.set(KEY, json!(ids));
    Ok(json!({"ok": true, "watch": on}).into())
}

/// 두드려 보는 데 몇 초 걸릴 수 있어 따로 돈다.
pub fn tick(app: &A) {
    if app.of::<Panel>().watched.lock().is_empty() {
        return;
    }
    let app = app.clone();
    App::thread("watch", move || {
        if round(&app) {
            told(&app, false);
        }
    });
}

/// 한 번 둘러본다. 알린 것이 있으면 true.
/// 꺼짐과 다시 켜짐은 같은 알림 이름(nid)을 써서, 다시 켜지면 앞의 '꺼졌어요' 알림을 소리 없이 바꿔 쓴다.
pub(super) fn round(app: &A) -> bool {
    let panel = app.of::<Panel>();
    let ids: Vec<String> = panel.watched.lock().keys().cloned().collect();
    let mut moved = false;
    for c in ids.iter().filter_map(|id| find(id)) {
        let id = st(&c["id"]);
        let state = status(&panel, &c, true);
        // plop 에서 직접 끈 것은 장애가 아니다
        let mine =
            panel.doing.lock().get(id).is_some_and(|d| d.busy.is_some() || truthy(&d.last["ok"]) && c["actions"][st(&d.last["action"])]["expect"] == "off");
        if state == "on" {
            sweep(app, id);
        }
        let Some((on, at)) = panel.watched.lock().get_mut(id).and_then(|w| w.look(state, mine)) else { continue };
        let name = label(&c);
        moved = true;
        let card = panel.watched.lock().get_mut(id).and_then(|w| w.card.take());
        if let Some(key) = card {
            let mins = ((now() - at) / 60.0).round().max(1.0);
            signals::resolve(&app.store, &key, &format!("다시 켜졌어요: {name} (꺼져 있던 시간 약 {mins}분)."), Some(&who(id)));
            continue;
        }
        if !on && way(&app.store, id) == "ask" {
            ask(app, id, name, at);
            continue;
        }
        let (kind, level, text) = if on {
            ("info", 5, format!("{name} · 다시 켜졌어요 (꺼져 있던 시간 약 {}분).", ((now() - at) / 60.0).round().max(1.0)))
        } else {
            ("alert", 3, format!("{name} · 꺼졌어요 ({}쯤부터). plop 설정의 '켜고 끄기'에서 다시 켤 수 있어요.", hm(at)))
        };
        app.store.msg_send(NewMsg {
            agent: "servers".into(),
            label: Some("서버 감시".into()),
            kind: kind.into(),
            level: Some(level),
            nid: Some(format!("srv-{id}")),
            open: Some("set:mac".into()),
            text,
            ..NewMsg::default()
        });
    }
    moved
}

/// 신호에 적는 이름.
fn who(id: &str) -> String {
    format!("ctl:{id}")
}

/// 켜져 있는 것을 처음 보면 지난번에 남은 카드를 말없이 내린다.
fn sweep(app: &A, id: &str) {
    let first = app.of::<Panel>().watched.lock().get_mut(id).is_some_and(|w| w.card.is_none() && !std::mem::replace(&mut w.swept, true));
    if first {
        signals::drop_quietly(&app.store, &who(id));
    }
}

/// 맡길지 묻는 카드. 맡기면 AI 가 까닭을 찾고 다시 켠다.
fn ask(app: &A, id: &str, name: &str, at: f64) {
    let (key, since) = (format!("server:{}:{}", who(id), (at * 1000.0) as i64), hm(at));
    if let Some(w) = app.of::<Panel>().watched.lock().get_mut(id) {
        (w.card, w.swept) = (Some(key.clone()), true);
    }
    signals::fire(
        app,
        News {
            source: "server",
            key,
            title: format!("{name} 꺼짐"),
            ask: format!("{name}: {since}쯤부터 꺼져 있어요. 원인을 찾아 다시 켜 볼까요?"),
            task: format!(
                "이 {} 의 {name} 프로그램이 {since}쯤부터 꺼져 있어요(plop 설정 > 서비스 항목 {id}). 기록(로그)과 프로세스를 보고 왜 꺼졌는지 찾고, \
                 다시 켤 수 있으면 다시 켜 주세요.",
                pc!("PC")
            ),
            text: format!("{name} 꺼짐"),
            who: who(id),
            ask_only: true,
            ..News::default()
        },
    );
}
