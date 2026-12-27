//! 로그인이 풀렸거나 곧 끝날 AI 의 소식(server/detect.py 의 login_news). 같은 일은 한 번만 알린다.
use crate::prelude::*;
use regex::Regex;
use std::sync::LazyLock;

/// 끝나기 이만큼 앞서 한 번 알린다.
const SOON: f64 = 3.0 * 86400.0;
const DAY: f64 = 86400.0;
const TOLD: &str = "ai_login_told";

/// 상태 명령의 답에 적힌, 로그인이 끝나는 때. 알려 주지 않는 도구도 있다.
pub fn ends(said: &str) -> Option<f64> {
    static END: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#""loginExpiresAt"\s*:\s*"(\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d)"#).unwrap());
    let at = chrono::NaiveDateTime::parse_from_str(&END.captures(said)?[1], "%Y-%m-%dT%H:%M:%S").ok()?;
    Some(at.and_utc().timestamp() as f64) // 세계 표준시로 적힌다
}

/// 방금 찾은 AI 들(link::scan)을 앞의 기록과 견주어 알린다.
pub fn tell(app: &A, tools: &[Value]) {
    let told = app.store.get(TOLD);
    let (news, keep) = news(tools, &told, now());
    if keep != told {
        app.store.set(TOLD, keep.clone());
    }
    for (id, title, text) in news {
        app.store.notify("alert", &title, &text, json!({"level": 3, "open": "set:ai", "nid": format!("login-{id}")}));
    }
    let back = |(id, state): (&String, &Value)| (*state == "ready" && !told[id].is_null() && told[id] != "ready").then(|| format!("login-{id}"));
    let back: Vec<String> = keep.as_object().into_iter().flatten().filter_map(back).collect();
    if !back.is_empty() {
        app.store.notify("clear", "", "", json!({"nids": back})); // 다시 로그인했다
    }
}

/// (AI, 제목, 글)들과 다음에 견줄 기록 {AI: ready | soon:며칠째 | out}.
fn news(tools: &[Value], told: &Value, now: f64) -> (Vec<(String, String, String)>, Value) {
    let (mut news, mut keep) = (vec![], json!({}));
    for t in tools {
        let (id, name, was) = (st(&t["id"]), st(&t["name"]), &told[st(&t["id"])]);
        let (state, word) = match st(&t["state"]) {
            "ready" => match t["ends"].as_f64().filter(|end| (0.0..SOON).contains(&(end - now))) {
                None => (json!("ready"), None),
                Some(end) => {
                    let title = format!("{name} 로그인이 {} 끝나요", fmt("%-m월 %-d일", end));
                    (json!(format!("soon:{}", (end / DAY) as i64)), Some((title, pc!("그 전에 PC 의 설정 > AI 연결에서 다시 로그인해 두면 끊기지 않아요."))))
                }
            },
            // 쓰던 AI 만. 처음부터 로그인하지 않은 AI 는 알릴 것이 아니다
            "login" if !was.is_null() => (
                json!("out"),
                Some((format!("{name} 로그인이 풀렸어요"), pc!("PC 의 설정 > AI 연결에서 로그인을 누르면 이어져요. 그때까지는 다른 AI 가 대신 답해요."))),
            ),
            _ => (was.clone(), None),
        };
        if let Some((title, text)) = word.filter(|_| state != *was) {
            news.push((id.into(), title, text.into()));
        }
        if !state.is_null() {
            keep[id] = state;
        }
    }
    (news, keep)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sign_in_that_ended_or_soon_will_is_told_once() {
        let now = 1_798_000_000.0;
        let look = |state: &str, ends: f64, told: Value| {
            let (list, keep) = news(&[json!({"id": "claude", "name": "Claude", "state": state, "ends": ends})], &told, now);
            (list.len(), keep)
        };
        let ready = || json!({"claude": "ready"});
        assert_eq!(look("login", 0.0, ready()), (1, json!({"claude": "out"})));
        assert_eq!(look("login", 0.0, json!({"claude": "out"})).0, 0);
        assert_eq!(look("login", 0.0, json!({})), (0, json!({})), "처음부터 쓰지 않던 AI");
        assert_eq!(look("none", 0.0, ready()), (0, ready()), "잠깐 확인하지 못한 것은 바뀐 것이 아니다");
        let (n, keep) = look("ready", now + DAY, ready());
        assert_eq!((n, look("ready", now + DAY, keep).0, look("ready", now + 9.0 * DAY, ready()).0), (1, 0, 0));
    }

    #[test]
    fn the_end_is_read_from_the_status() {
        assert_eq!(ends(r#"{"loggedIn": true, "loginExpiresAt": "2026-12-25T00:00:00.000Z"}"#), Some(1_798_156_800.0));
        assert_eq!(ends(r#"{"loggedIn": true}"#), None);
    }
}
