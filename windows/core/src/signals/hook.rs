//! 다른 프로그램이 보내는 알림: POST /signal {"title", "text", "who"?, "project"?, "id"?}, 머리말 X-Plop-Key.
//!
//! 이 PC 안에서만 받는다. 열쇠는 만들 때 한 번만 보여 주고 지문(sha256)만 남긴다.
use super::card::{self, News};
use super::{sources, Live};
use crate::prelude::*;

const KEY: &str = "signals_hook_key_sha";
const HEADER: &str = "X-Plop-Key";
const OFF: &str = "외부 알림 받기가 꺼져 있어요.";

/// 어디로 어떻게 보내면 되는지.
pub fn info(app: &A) -> Value {
    let url = format!("{}/signal", app.url());
    let example = format!(
        "Invoke-RestMethod -Method Post -Uri {url} -Headers @{{\"{HEADER}\"=\"<키>\"}} -ContentType \"application/json; charset=utf-8\" \
         -Body '{{\"title\": \"배포 끝\", \"text\": \"…\"}}'"
    );
    json!({
        "url": url, "path": "/signal", "header": HEADER, "own_key": truthy(&app.store.get(KEY)),
        "per_min": sources::read(&app.store, "hook").per_min(), "example": example,
    })
}

/// 지문끼리 견준다: 견주는 데 걸린 시간으로 열쇠를 짐작할 수 없다.
fn fits(s: &Store, key: &str) -> bool {
    !key.is_empty() && s.get(KEY) == sha256_hex(key.as_bytes()).as_str()
}

/// 1분에 받을 수 있는 만큼만.
fn in_time(app: &A, per_min: i64) -> bool {
    let live = app.of::<Live>();
    let mut hits = live.hits.lock();
    let at = now();
    hits.retain(|t| at - t < 60.0);
    if hits.len() as i64 >= per_min {
        return false;
    }
    hits.push(at);
    true
}

pub fn receive(app: &A, rq: &Rq) -> Res {
    let (s, d) = (&app.store, rq.json()?);
    if !crate::agents::keys::narrow(app, rq, "signal")? && !fits(s, rq.header("x-plop-key").unwrap_or("")) {
        return bad(401, "키가 맞지 않아요.");
    }
    let c = sources::read(s, "hook");
    if !in_time(app, c.per_min()) {
        return bad(429, format!("1분에 {}번까지만 받아요. 잠시 뒤 다시 보내 주세요.", c.per_min()));
    }
    if !c.on {
        return bad(409, OFF);
    }
    let title = head(&one_line(st(&d["title"])), 40);
    if title.chars().count() < 2 {
        return bad(400, "title 이 비어 있어요.");
    }
    let name = match &d["id"] {
        Value::String(id) if !id.is_empty() => head(id, 80),
        Value::Number(n) => n.to_string(),
        _ => stamp(),
    };
    let id = card::fire(
        app,
        News {
            source: "hook",
            key: format!("hook:{name}"),
            ask: format!("{title} 알림이 왔어요. 확인하고 처리해 둘까요?"),
            task: format!("외부에서 '{title}' 알림이 왔어요. 무슨 일인지 확인하고 필요한 것을 처리해 주세요."),
            title,
            text: head(st(&d["text"]), 4000),
            who: d["who"].as_str().filter(|w| !w.is_empty()).unwrap_or("hook").into(),
            project: d["project"].as_str().map(String::from),
            ..News::default()
        },
    );
    Ok(json!({"ok": true, "id": id}).into())
}

fn stamp() -> String {
    ((now() * 1000.0) as i64).to_string()
}

/// POST /signals/hook {"action": "info" | "rotate" | "forget" | "test"}
pub fn act(app: &A, rq: &Rq) -> Res {
    let s = &app.store;
    let with = |more: Value| {
        let mut out = info(app);
        for (k, v) in more.as_object().into_iter().flatten() {
            out[k] = v.clone();
        }
        Ok(out.into())
    };
    match st(&rq.json()?["action"]) {
        "" | "info" => with(json!({})),
        "rotate" => {
            let key = token(48);
            s.set(KEY, sha256_hex(key.as_bytes()));
            s.changed();
            with(json!({"key": key, "say": "새 키예요. 지금만 보여요. 예전 키로 온 알림은 더 받지 않아요."}))
        }
        "forget" => {
            s.del(KEY);
            s.changed();
            with(json!({"say": "키를 지웠어요. 다시 받으려면 새 키를 만들어 주세요."}))
        }
        "test" => trial(app),
        _ => bad(400, "action 은 info·rotate·forget·test 중 하나예요."),
    }
}

/// 시험 알림: 길이 이어졌는지만 보고 카드는 바로 닫는다.
fn trial(app: &A) -> Res {
    let s = &app.store;
    if !sources::read(s, "hook").on {
        return bad(409, OFF);
    }
    let id = card::fire(
        app,
        News {
            source: "hook",
            key: format!("hook:test:{}", stamp()),
            title: "테스트 알림".into(),
            ask: "테스트로 보낸 외부 알림이 도착했어요.".into(),
            task: "테스트 알림이에요. 할 일은 없어요.".into(),
            text: "테스트".into(),
            who: "test".into(),
            ask_only: true,
            ..News::default()
        },
    );
    let Some(id) = id else {
        return Ok(json!({"ok": false, "say": "거르기 말(이 말이 있을 때만)에 걸려 스레드를 열지 않았어요."}).into());
    };
    let thread = card::close_trial(s, id);
    Ok(json!({"ok": true, "thread": thread, "say": "테스트 알림이 정상적으로 도착했어요."}).into())
}
