//! 기능이 준 카드를 화면이 믿고 그릴 수 있는 모양으로(server/card.py clean_card). 모르는 칸은 버린다.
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

#[cfg(test)]
mod tests {
    use super::*;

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
