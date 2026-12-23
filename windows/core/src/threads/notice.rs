//! 알림 한 줄에 열쇠 하나(server/notifkey.py). 어느 칸에 놓을지, 같은 것끼리 묶기, 하나를 읽으면 함께 읽을 것을 이 열쇠로 정한다.
//!
//! 열쇠: 스레드가 있으면 `t:<스레드>`, 없으면 `s:<보낸 곳>|<제목 꼴>|<날짜>`(제목 꼴 = 첫 줄의 숫자·시각을 # 로).
//! 칸: me(내 차례) · news(할 일 없는 경고) · log(기록만) · none(내가 쓴 말).
//! 저장된 글은 고치지 않는다. 읽을 때 묶는다.
use super::text::rx;
use crate::conf;
use crate::store::Store;
use crate::util::*;
use serde_json::{json, Value};

rx!(NUM, r"\d+(?:[.,:]\d+)*");

/// 묶인 것 가운데 내려 보낼 수
const KIDS: usize = 30;
/// 함께 읽을 것을 찾을 때 훑는 최근 글 수
const SCAN: i64 = 400;

fn shape(text: &str) -> String {
    let line = text.trim().lines().next().unwrap_or("");
    head(&one_line(&NUM.replace_all(line, "#")), 50)
}

pub fn key(src: &str, text: &str, day: &str) -> String {
    format!("s:{}|{}|{day}", if src.is_empty() { "-" } else { src }, shape(text))
}

/// 설정 notify.news_view: alerts(기본, 경고만) · group(보고 글도) · brief(하루 정리만) · off
pub fn view() -> &'static str {
    match st(&conf::get()["notify"]["news_view"]) {
        "group" => "group",
        "brief" => "brief",
        "off" => "off",
        _ => "alerts",
    }
}

/// 글 하나가 놓일 칸(m 은 Store::msg_public 꼴).
pub fn place(m: &Value, view: &str) -> &'static str {
    let kind = st(&m["kind"]);
    if m["from"] != "agent" || kind == "reply" {
        return "none";
    }
    if m["waiting"] == true {
        return "me";
    }
    let quiet = truthy(&m["quiet"]) || m["level"] == 5 || kind == "ask" || m["status"] == "settled";
    let shown = match view {
        "off" => false,
        "alerts" => kind == "alert",
        "brief" => kind == "alert" || st(&m["nid"]).starts_with("brief-"),
        _ => true,
    };
    if quiet || !shown {
        "log"
    } else {
        "news"
    }
}

fn msg_key(m: &Value) -> String {
    key(st(&m["agent"]), st(&m["text"]), st(&m["day"]))
}

/// 글마다 칸(place)·열쇠(key)·횟수(n)를 달고, 소식은 같은 열쇠끼리 가장 새 것 하나로 합친다. 앞선 것은 kids 로.
pub fn fold(msgs: Vec<Value>) -> Vec<Value> {
    let view = view();
    let mut out: Vec<(Option<String>, Value)> = vec![];
    for mut m in msgs {
        let at = place(&m, view);
        m["place"] = json!(at);
        m["key"] = if at == "none" { Value::Null } else { json!(msg_key(&m)) };
        m["n"] = json!(1);
        if at != "news" {
            out.push((None, m));
            continue;
        }
        let by_day = view == "group" && m["kind"] != "alert";
        let group = if by_day { format!("g:{}|{}", st(&m["agent"]), st(&m["day"])) } else { msg_key(&m) };
        if let Some(i) = out.iter().rposition(|(g, _)| g.as_ref() == Some(&group)) {
            let (_, old) = out.remove(i);
            m = join(m, old);
            if by_day {
                m["key"] = json!(group);
            }
        }
        out.push((Some(group), m));
    }
    out.into_iter().map(|x| x.1).collect()
}

fn join(mut m: Value, old: Value) -> Value {
    let first = st(&old["text"]).lines().next().unwrap_or("");
    let mut kids = vec![json!({"id": old["id"], "day": old["day"], "at": old["at"], "text": head(first, 80)})];
    kids.extend(old["kids"].as_array().into_iter().flatten().take(KIDS - 1).cloned());
    m["kids"] = json!(kids);
    m["n"] = json!(int(&old["n"]) + 1);
    if old["unread"] == true {
        m["unread"] = json!(true);
    }
    m
}

/// 한 줄로 묶여 보이는 다른 글들. 그 줄을 읽으면 함께 읽음이 된다.
pub fn same(s: &Store, id: i64) -> Vec<i64> {
    let ids = |m: &Value| -> Vec<i64> { std::iter::once(&m["id"]).chain(m["kids"].as_array().into_iter().flatten().map(|k| &k["id"])).map(int).collect() };
    let rows = fold(s.msg_list(SCAN, None));
    let mine = rows.iter().map(ids).find(|v| v.contains(&id)).unwrap_or_default();
    mine.into_iter().filter(|i| *i != id).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn msg(id: i64, text: &str) -> Value {
        json!({"id": id, "agent": "mail", "from": "agent", "kind": "alert", "text": text, "day": "2026-12-23", "at": "10:00", "unread": id == 1})
    }

    #[test]
    fn the_same_alert_is_one_line() {
        let out = fold(vec![msg(1, "메일 3통이 왔어요"), msg(2, "디스크가 찼어요"), msg(3, "메일 12통이 왔어요\n자세히")]);
        assert_eq!(out.iter().map(|m| int(&m["id"])).collect::<Vec<_>>(), [2, 3]);
        assert_eq!((&out[1]["n"], &out[1]["unread"], &out[1]["kids"][0]["id"]), (&json!(2), &json!(true), &json!(1)));
    }

    #[test]
    fn questions_wait_for_me_and_reports_stay_in_the_log() {
        let mut m = msg(1, "보고");
        m["kind"] = json!("say");
        assert_eq!(place(&m, "alerts"), "log");
        assert_eq!(place(&m, "group"), "news");
        m["waiting"] = json!(true);
        assert_eq!(place(&m, "alerts"), "me");
        m["from"] = json!("me");
        assert_eq!(place(&m, "alerts"), "none");
    }
}
