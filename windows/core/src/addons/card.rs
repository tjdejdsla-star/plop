//! 기능과 에이전트가 준 카드, 오늘 자료를 화면이 믿고 그릴 수 있는 모양으로(server/card.py). 모르는 칸은 버린다.
use crate::prelude::*;

const TONES: [&str; 2] = ["warn", "bad"];

fn text(v: &Value, n: usize) -> Value {
    let t = match v {
        Value::String(s) => head(&one_line(s), n),
        Value::Number(x) => x.to_string(),
        _ => String::new(),
    };
    if t.is_empty() {
        Value::Null
    } else {
        json!(t)
    }
}

/// 빈 칸은 뺀다.
fn with(cells: Vec<(&str, Value)>) -> Value {
    let full = |v: &Value| !v.is_null() && v.as_array().is_none_or(|l| !l.is_empty());
    Value::Object(cells.into_iter().filter(|(_, v)| full(v)).map(|(k, v)| (k.to_string(), v)).collect())
}

fn list(v: &Value, most: usize, each: impl Fn(&Value) -> Value) -> Value {
    v.as_array().into_iter().flatten().take(most).map(each).filter(|v| !v.is_null() && *v != json!({})).collect()
}

fn tone(v: &Value) -> Value {
    TONES.iter().find(|t| *v == **t).map_or(Value::Null, |t| json!(t))
}

fn time(v: &Value) -> Value {
    Some(st(v)).filter(|t| t.len() == 5 && super::when::clock(t).is_some()).map_or(Value::Null, |t| json!(t))
}

fn row(v: &Value) -> Value {
    if text(&v["title"], 80).is_null() {
        return Value::Null;
    }
    with(vec![
        ("time", time(&v["time"])),
        ("end", time(&v["end"])),
        ("title", text(&v["title"], 80)),
        ("sub", text(&v["sub"], 120)),
        ("tag", text(&v["tag"], 20)),
        ("tone", tone(&v["tone"])),
    ])
}

fn section(v: &Value) -> Value {
    let (lines, rows) = (list(&v["lines"], 12, |x| text(x, 160)), list(&v["rows"], 20, row));
    if lines == json!([]) && rows == json!([]) {
        return Value::Null;
    }
    with(vec![("title", text(&v["title"], 40)), ("sub", text(&v["sub"], 80)), ("lines", lines), ("rows", rows)])
}

fn number(v: &Value) -> Value {
    with(vec![("value", text(&v["value"], 12)), ("unit", text(&v["unit"], 8)), ("label", text(&v["label"], 60))])
}

/// 쓸 것이 없으면 Null.
pub fn clean(c: &Value) -> Value {
    if !c.is_object() {
        return Value::Null;
    }
    let big = Some(number(&c["big"])).filter(|b| !b["value"].is_null()).unwrap_or(Value::Null);
    let stats = list(&c["stats"], 3, |x| Some(number(x)).filter(|n| !n["value"].is_null() && !n["label"].is_null()).unwrap_or(Value::Null));
    let meter = match c["meter"]["value"].as_f64() {
        Some(v) => with(vec![
            ("value", json!((v.clamp(0.0, 100.0) * 10.0).round() / 10.0)),
            ("label", text(&c["meter"]["label"], 40)),
            ("note", text(&c["meter"]["note"], 60)),
            ("tone", tone(&c["meter"]["tone"])),
        ]),
        None => Value::Null,
    };
    // plop 안의 주소만 연다
    let path = Some(st(&c["open"]["path"])).filter(|p| p.starts_with('/') && !p.starts_with("//") && p.len() <= 200);
    let open = path.map_or(Value::Null, |p| json!({"label": text(&c["open"]["label"], 20).as_str().unwrap_or("자세히"), "path": p}));
    let mut out = with(vec![
        ("title", text(&c["title"], 80)),
        ("sub", text(&c["sub"], 160)),
        ("tone", tone(&c["tone"])),
        ("big", big),
        ("stats", stats),
        ("rows", list(&c["rows"], 12, row)),
        ("meter", meter),
        ("sections", list(&c["sections"], 6, section)),
        ("note", text(&c["note"], 300)),
        ("open", open),
    ]);
    if out == json!({}) {
        return Value::Null;
    }
    out["v"] = json!(1);
    out
}

/// 날짜 꼴인가: 2026-12-01
pub fn is_day(t: &str) -> bool {
    t.len() == 10 && t.parse::<chrono::NaiveDate>().is_ok()
}

/// 하루의 일정 한 줄. 시각이 없으면 하루 종일이고, off 는 쉬는 날이다.
fn event(v: &Value) -> Value {
    let mut out = row(v);
    if !out.is_null() {
        for (k, val) in [("grades", text(&v["grades"], 20)), ("off", if v["off"] == true { json!(true) } else { Value::Null })] {
            if !val.is_null() {
                out[k] = val;
            }
        }
    }
    out
}

/// 챙길 것 한 줄. key 와 cal 은 그 에이전트가 되돌려 받아 고칠 때 쓴다.
fn due(v: &Value) -> Value {
    if text(&v["title"], 80).is_null() {
        return Value::Null;
    }
    with(vec![
        ("title", text(&v["title"], 80)),
        ("day", Some(st(&v["day"])).filter(|d| is_day(d)).map_or(Value::Null, |d| json!(d))),
        ("time", time(&v["time"])),
        ("sub", text(&v["sub"], 80)),
        ("grades", text(&v["grades"], 20)),
        ("key", text(&v["key"], 200)),
        ("cal", text(&v["cal"], 200)),
    ])
}

fn fact(v: &Value) -> Value {
    if text(&v["label"], 20).is_null() || text(&v["value"], 40).is_null() {
        return Value::Null;
    }
    let more = list(&v["more"], 12, |x| text(x, 40));
    with(vec![("label", text(&v["label"], 20)), ("value", text(&v["value"], 40)), ("tone", tone(&v["tone"])), ("more", more)])
}

/// 에이전트가 보낸 오늘 자료에서 화면에 보일 것만.
pub fn today(d: &Value) -> Value {
    let round = |v: &Value| v.as_f64().map_or(Value::Null, |n| json!(n.round() as i64));
    let w = &d["weather"];
    let weather = with(vec![("temp", round(&w["temp"])), ("low", round(&w["low"])), ("high", round(&w["high"])), ("text", text(&w["text"], 30))]);
    with(vec![
        ("title", text(&d["title"], 20)),
        ("weather", if weather == json!({}) { Value::Null } else { weather }),
        ("line", list(&d["line"], 16, |v| Some(event(v)).filter(|e| !e["time"].is_null()).unwrap_or(Value::Null))),
        ("due", list(&d["due"], 12, due)),
        ("facts", list(&d["facts"], 6, fact)),
        ("events", list(&d["events"], 20, event)),
        ("note", text(&d["note"], 300)),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_day_keeps_only_what_the_screen_draws() {
        let d = today(&json!({
            "title": "일터", "agent": "home", "weather": {"temp": 3.6, "text": "구름 조금", "wind": 3}, "line": [{"time": "09:10", "title": "회의"}, {"title": "때 없음"}],
            "due": [{"title": "책 반납", "day": "2026-12-32", "time": "25:00"}, {"day": "2026-12-01"}], "facts": [{"label": "저녁", "value": "찌개", "more": ["밥", ""]}],
            "events": [{"title": "쉬는 날", "off": true}], "note": "", "events2": 1,
        }));
        let want = json!({
            "title": "일터", "weather": {"temp": 4, "text": "구름 조금"}, "line": [{"time": "09:10", "title": "회의"}], "due": [{"title": "책 반납"}],
            "facts": [{"label": "저녁", "value": "찌개", "more": ["밥"]}], "events": [{"title": "쉬는 날", "off": true}],
        });
        assert_eq!(d, want);
        assert_eq!(today(&json!("글")), json!({}));
    }

    #[test]
    fn only_known_cells_with_something_in_them_stay() {
        let c = clean(&json!({
            "title": "정리", "x": 1, "tone": "red", "open": {"path": "//evil.example"},
            "sections": [{"title": "요점", "lines": ["연수 하나", ""]}, {"title": "빈 칸", "lines": []}],
            "rows": [{"time": "09:00", "title": "회의"}, {"time": "10:00"}, {"time": "언젠가", "title": "산책"}],
        }));
        assert_eq!(
            c,
            json!({"v": 1, "title": "정리", "sections": [{"title": "요점", "lines": ["연수 하나"]}], "rows": [{"time": "09:00", "title": "회의"}, {"title": "산책"}]})
        );
        assert!(clean(&json!({"x": 1})).is_null() && clean(&json!("글")).is_null());
    }
}
