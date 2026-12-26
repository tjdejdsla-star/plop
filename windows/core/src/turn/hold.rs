//! 밖으로 보내는 허용은 몇 초 뒤에 한다. 그 안에 취소하면 아무 일도 없던 것이 된다.
//! 기다리는 것은 kv 에 두어 카드마다 보인다. plop 이 그사이 꺼지면 보내지 않은 것이다.
use crate::permissions::plain;
use crate::prelude::*;
use crate::threads::text::rx;
use crate::{lastask, ship};

rx!(DOES, r"(\S+)도 될까요\?$");

const KEY: &str = "ask_hold";
/// 이보다 오래 기다리라는 말은 듣지 않는다
const MAX: f64 = 10.0;

fn all(s: &Store) -> Map<String, Value> {
    s.get(KEY).as_object().cloned().unwrap_or_default()
}

/// 카드에 실을 기다림. 없으면 None.
pub fn of(s: &Store, ask: i64) -> Option<Value> {
    let got = s.get(KEY)[ask.to_string()].clone();
    let left = num(&got["until"]) - now();
    (got.is_object() && left > -1.0).then(|| {
        let left = (left.max(0.0) * 10.0).round() / 10.0;
        let mut out = json!({"left": left, "until": got["until"], "text": got["text"], "undo": {"path": format!("/ask/{ask}/undo"), "body": {}}});
        if got["learns"] == true {
            out["once"] = super::once_call(ask);
        }
        out
    })
}

/// 이 답은 조금 뒤에 해야 하나. 그러면 기다릴 초.
pub fn asked(a: &Row, d: &Value) -> Option<f64> {
    let sec = num(&d["after"]);
    let fits = d["allow"] == true && sec > 0.0 && sec <= MAX && a.s("status") == "pending";
    // 기다리는 사이 물음의 기한이 지나면 허락이 없던 것이 된다
    (fits && a.of("expires").is_none_or(|e| e - now() > sec + 1.0)).then_some(sec)
}

/// '올려도 될까요?' → '{n}초 뒤에 올려요'
fn words(a: &Row) -> String {
    if a.s("kind") == lastask::KIND {
        return format!("{{n}}초 뒤에 {}", lastask::does(st(&a.json("more")["yes_label"])).unwrap_or("진행해요"));
    }
    let asked = plain::of_row(a).filter(|_| a.b("tool_name")).map_or(String::new(), |p| p.text);
    let does = match DOES.captures(&asked) {
        Some(m) => format!("{}요", &m[1]),
        None if a.s("kind") == ship::KIND => "올려요".into(),
        None => "보내요".into(),
    };
    format!("{{n}}초 뒤에 {does}")
}

/// 기다렸다가 한다. 이미 기다리는 중이면 그것을 그대로 준다.
pub fn put(app: &A, a: &Row, sec: f64, run: impl FnOnce(&A) + Send + 'static) -> Value {
    let (s, id) = (&app.store, a.i("id"));
    let (until, text) = (now() + sec, words(a));
    {
        let _g = s.lock();
        if let Some(h) = of(s, id) {
            return h;
        }
        let mut list = all(s);
        list.insert(id.to_string(), json!({"until": until, "text": text, "learns": a.b("sig")}));
        s.set(KEY, Value::Object(list));
    }
    s.changed();
    let held = app.clone();
    App::thread("5초 뒤에 보내기", move || {
        std::thread::sleep(std::time::Duration::from_secs_f64(sec));
        if take(&held.store, id, Some(until)) {
            run(&held);
            held.store.changed();
        }
    });
    of(s, id).unwrap_or(Value::Null)
}

/// 기다림을 없앤다. 때를 주면 바로 그 기다림일 때만(취소하고 다시 누른 것은 다른 기다림이다).
fn take(s: &Store, ask: i64, until: Option<f64>) -> bool {
    let _g = s.lock();
    let mut list = all(s);
    let mine = |h: &Value| until.is_none_or(|t| num(&h["until"]) == t);
    if !list.get(&ask.to_string()).is_some_and(mine) {
        return false;
    }
    list.shift_remove(&ask.to_string());
    s.set(KEY, Value::Object(list));
    true
}

/// 취소한다. 기다리던 것이 없으면 false.
pub fn drop(s: &Store, ask: i64) -> bool {
    let hit = take(s, ask, None);
    if hit {
        s.changed();
    }
    hit
}

pub fn forget(s: &Store) {
    s.del(KEY);
}
