//! 종류마다 읽은 줄을 그릴 칸으로. 그릴 것이 모자라면 None 이고, 그러면 표만 보인다.
use super::rows::{Row, Sheet};
use super::Form;
use crate::rich::read::number;
use regex::Regex;
use serde_json::{json, Value};
use std::sync::LazyLock;

/// 도식에 담는 것. 이보다 많으면 한눈에 보이지 않으니 표로 보낸다
const ROWS: usize = 10;
const KIDS: usize = 6;
const SIDE: usize = 4;
const LANES: usize = 4;
/// 이어짐의 가운데. 문지기를 거쳐 본체로 가듯 차례로 지난다
const MIDS: usize = 3;

macro_rules! rx {
    ($($name:ident = $pat:expr;)*) => { $(static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new($pat).expect("고정 정규식"));)* };
}
rx! {
    SPAN = r"^(\d+(?:\.\d+)?)\s*([가-힣a-zA-Z]*)(?:\s*[~\-–]\s*(\d+(?:\.\d+)?)\s*([가-힣a-zA-Z]*))?$";
    WAY = r"^(.+?)\s*(?:->|=>|→|>)\s*(.+)$";
    UNIT = r"^[-+−–]?[\d,]+(?:\.\d+)?\s*(\D{0,6})$";
}

pub(super) fn draw(form: Form, s: &Sheet) -> Option<Value> {
    let drawn = match form {
        Form::Change => change(s),
        Form::Gain => gain(s),
        Form::Compare => compare(s),
        Form::Can => can(s),
        Form::Share => share(s),
        Form::Number => count(s),
        Form::Split => split(s),
        Form::Steps => Some(json!({"steps": list(s, &["name", "sub"], 2)?})),
        Form::Progress => progress(s),
        Form::Decide => decide(s),
        Form::Cycle => cycle(s),
        Form::Time => time(s),
        Form::Story => Some(json!({"rows": list(s, &["at", "name", "sub"], 2)?})),
        Form::Hub => hub(s),
        Form::Talk => talk(s),
        Form::Tree => tree(s),
    }?;
    let mut drawn = drawn;
    // 제목 줄의 둘째 칸은 이름이 필요 없는 종류에서만 제목 아래 한마디다
    if ![Form::Gain, Form::Compare, Form::Number].contains(&form) && s.top.has(1) {
        drawn["note"] = json!(s.top.at(1));
    }
    Some(drawn)
}

/// 줄마다 하나. 모자라거나 너무 많으면 None.
fn list(s: &Sheet, names: &[&str], least: usize) -> Option<Vec<Value>> {
    enough(s.rows.iter().map(|r| r.show(names)).collect(), least)
}

fn enough(rows: Vec<Value>, least: usize) -> Option<Vec<Value>> {
    (least..=ROWS).contains(&rows.len()).then_some(rows)
}

// ---------------------------------------------------------------- 달라짐과 견줌
fn change(s: &Sheet) -> Option<Value> {
    let full = s.rows.iter().all(|r| r.has(1) && r.has(2));
    full.then_some(json!({"rows": list(s, &["of", "was", "now"], 1)?}))
}

/// 모든 줄이 같은 단위일 때만 한 잣대에 놓을 수 있다.
fn gain(s: &Sheet) -> Option<Value> {
    let mut rows = list(s, &["name", "wasText", "nowText"], 1)?;
    let mut unit: Option<String> = None;
    let mut most = 0.0_f64;
    for (r, out) in s.rows.iter().zip(&mut rows) {
        for (i, key) in [(1, "was"), (2, "now")] {
            let text = r.at(i);
            let one = UNIT.captures(text)?[1].trim().to_string();
            if *unit.get_or_insert_with(|| one.clone()) != one {
                return None;
            }
            let n = number(text).filter(|n| *n >= 0.0)?;
            most = most.max(n);
            out[key] = json!(n);
        }
    }
    let max = if unit.as_deref() == Some("%") && most <= 100.0 { 100.0 } else { most };
    let names = if s.top.has(1) && s.top.has(2) { [s.top.at(1), s.top.at(2)] } else { ["전", "후"] };
    (max > 0.0).then_some(json!({"max": max, "names": names, "rows": rows}))
}

fn compare(s: &Sheet) -> Option<Value> {
    (s.top.has(1) && s.top.has(2)).then_some(json!({"cols": [s.top.at(1), s.top.at(2)], "rows": list(s, &["name", "a", "b"], 2)?}))
}

fn can(s: &Sheet) -> Option<Value> {
    let is = |r: &Row, words: &[&str]| words.contains(&r.at(0).to_lowercase().as_str());
    let of = |words: &[&str]| s.rows.iter().filter(|r| is(r, words) && r.has(1)).map(|r| r.at(1)).collect::<Vec<_>>();
    let (yes, no) = (of(&["o", "ㅇ", "○", "됨", "되는 것", "되는 일", "가능"]), of(&["x", "✕", "×", "안 됨", "안 되는 것", "안 되는 일", "불가"]));
    let fits = !yes.is_empty() && !no.is_empty() && yes.len() + no.len() == s.rows.len() && yes.len().max(no.len()) <= ROWS;
    fits.then_some(json!({"yes": yes, "no": no}))
}

/// 이름과 값. text 는 적은 그대로의 값이다.
fn values(s: &Sheet, least: usize) -> Option<(f64, Vec<Value>)> {
    let mut rows = list(s, &["name", "text", "sub"], least)?;
    for (r, out) in s.rows.iter().zip(&mut rows) {
        out["value"] = json!(number(r.at(1)).filter(|n| *n >= 0.0)?);
    }
    Some((rows.iter().filter_map(|r| r["value"].as_f64()).fold(0.0, f64::max), rows))
}

fn share(s: &Sheet) -> Option<Value> {
    let (most, rows) = values(s, 2)?;
    (most > 0.0).then_some(json!({"rows": rows}))
}

fn count(s: &Sheet) -> Option<Value> {
    let (most, rows) = values(s, 2)?;
    // 백 점, 열 점 만점이나 % 는 만점까지, 나머지는 가장 큰 값까지
    let all = |end: &str| s.rows.iter().all(|r| r.at(1).trim_end().ends_with(end));
    let max = if all("%") && most <= 100.0 {
        100.0
    } else {
        ["/100", "/ 100", "/10", "/ 10", "/5", "/ 5"].into_iter().find(|e| all(e)).and_then(|e| number(e.trim_start_matches(['/', ' ']))).unwrap_or(most)
    };
    let mut out = json!({"max": max, "rows": rows});
    if s.top.has(1) {
        out["value"] = json!(s.top.at(1));
    }
    (most > 0.0 && most <= max).then_some(out)
}

// ---------------------------------------------------------------- 흐름
fn split(s: &Sheet) -> Option<Value> {
    let mut parts: Vec<Value> = vec![];
    for r in &s.rows {
        if r.group || parts.is_empty() {
            parts.push(if r.group { r.show(&["name", "value"]) } else { json!({}) });
            parts.last_mut()?["steps"] = json!([]);
        }
        if r.group {
            continue;
        }
        let one = r.show(&["name", "sub", "value"]);
        let steps = parts.last_mut()?["steps"].as_array_mut()?;
        match steps.last_mut() {
            Some(up) if r.depth > 0 => push(up, "to", one),
            _ => steps.push(one),
        }
    }
    let whole = |p: &Value| {
        let steps = p["steps"].as_array().map_or(&[][..], Vec::as_slice);
        let kids = |x: &Value| x["to"].as_array().map_or(0, Vec::len);
        let all = steps.len() + steps.iter().map(kids).sum::<usize>();
        (2..=ROWS + KIDS).contains(&all) && steps.iter().all(|x| kids(x) <= KIDS)
    };
    ((1..=3).contains(&parts.len()) && parts.iter().all(whole)).then_some(json!({"parts": parts}))
}

fn push(up: &mut Value, key: &str, one: Value) {
    match up[key].as_array_mut() {
        Some(all) => all.push(one),
        None => up[key] = json!([one]),
    }
}

fn progress(s: &Sheet) -> Option<Value> {
    let mut steps = list(s, &["name", "", "sub"], 2)?;
    for (r, out) in s.rows.iter().zip(&mut steps) {
        out["state"] = json!(match r.at(1) {
            "마침" | "끝" | "끝남" | "완료" | "됨" | "done" => "done",
            "지금" | "하는 중" | "진행 중" | "now" => "now",
            "남음" | "아직" | "앞으로" | "대기" | "" => "left",
            _ => return None,
        });
        out.as_object_mut()?.shift_remove("key");
    }
    Some(json!({"steps": steps}))
}

fn decide(s: &Sheet) -> Option<Value> {
    let rooted = s.rows.first().is_some_and(|r| r.depth == 0) && s.rows.iter().skip(1).all(|r| r.depth > 0);
    let (from, rest) = if rooted { s.rows.split_at(1) } else { s.rows.split_at(0) };
    let full = rest.iter().all(|r| r.has(0) && r.has(1));
    let rows = full.then(|| enough(rest.iter().map(|r| r.show(&["when", "then"])).collect(), 2)).flatten()?;
    let mut out = json!({"rows": rows});
    if let Some(r) = from.first() {
        out["from"] = r.show(&["name", "sub"]);
    }
    Some(out)
}

fn cycle(s: &Sheet) -> Option<Value> {
    let (back, steps): (Vec<&Row>, Vec<&Row>) = s.rows.iter().partition(|r| ["다시", "돌아가기", "되풀이"].contains(&r.at(0)));
    let steps = enough(steps.iter().map(|r| r.show(&["name", "sub"])).collect(), 2)?;
    Some(json!({"steps": steps, "back": back.first().map_or("", |r| r.at(1))}))
}

// ---------------------------------------------------------------- 때
/// 때가 모두 같은 단위의 수면 길이대로, 아니면 고르게.
fn time(s: &Sheet) -> Option<Value> {
    let mut rows = list(s, &["at", "name", "sub"], 2)?;
    let end = rows.last().filter(|r| r["name"].is_null() || r["name"] == "끝").cloned();
    if end.is_some() {
        rows.pop();
    }
    let read = |v: &Value| {
        let c = SPAN.captures(v["at"].as_str()?)?;
        let unit = c.get(4).or(c.get(2)).map_or("", |m| m.as_str()).to_string();
        Some((c[1].parse::<f64>().ok()?, c.get(3).and_then(|m| m.as_str().parse::<f64>().ok()), unit))
    };
    let stop = end.as_ref().and_then(read).map(|e| e.0);
    if let Some(at) = rows.iter().map(read).collect::<Option<Vec<_>>>().filter(|a| a.iter().all(|x| x.2 == a[0].2)) {
        let mut long: Vec<f64> = at.windows(2).map(|w| w[0].1.unwrap_or(w[1].0) - w[0].0).collect();
        let last = at.last()?;
        let rest = long.iter().sum::<f64>() / long.len().max(1) as f64;
        long.push(last.1.or(stop).map_or(rest, |e| e - last.0));
        if long.iter().all(|n| *n > 0.0) {
            rows.iter_mut().zip(long).for_each(|(r, n)| r["len"] = json!(n));
        }
    }
    let mut out = json!({"spans": enough(rows, 2)?});
    if let Some(e) = end {
        out["end"] = e["at"].clone();
    }
    Some(out)
}

// ---------------------------------------------------------------- 관계
pub(super) fn side(word: &str) -> Option<&'static str> {
    Some(match word {
        "들어옴" | "들어오는 것" => "from",
        "가운데" => "mid",
        "나감" | "나가는 것" => "to",
        _ => return None,
    })
}

fn hub(s: &Sheet) -> Option<Value> {
    let of = |want: &str| s.rows.iter().filter(|r| side(r.at(0)) == Some(want) && r.has(1)).map(|r| r.show(&["", "name", "sub"])).collect::<Vec<_>>();
    let (from, mid, to) = (of("from"), of("mid"), of("to"));
    let fits =
        (1..=MIDS).contains(&mid.len()) && from.len() + to.len() > 1 && from.len().max(to.len()) <= SIDE && from.len() + to.len() + mid.len() == s.rows.len();
    fits.then(|| json!({"from": from, "mid": mid, "to": to}))
}

/// `누가 > 누구`.
pub(super) fn way(text: &str) -> Option<(String, String)> {
    WAY.captures(text).map(|c| (c[1].trim().to_string(), c[2].trim().to_string()))
}

fn talk(s: &Sheet) -> Option<Value> {
    let mut who: Vec<String> = vec![];
    let mut place = |name: String| match who.iter().position(|w| *w == name) {
        Some(i) => i,
        None => {
            who.push(name);
            who.len() - 1
        }
    };
    let mut says = vec![];
    for r in s.rows.iter().filter(|r| r.has(1)) {
        // 화살표가 없으면 혼자 하는 일이다
        let (a, b) = way(r.at(0)).unwrap_or((r.at(0).into(), r.at(0).into()));
        let mut one = r.show(&["", "name"]);
        one["a"] = json!(place(a));
        one["b"] = json!(place(b));
        says.push(one);
    }
    (2..=LANES).contains(&who.len()).then_some(json!({"who": who, "says": enough(says, 2)?}))
}

fn tree(s: &Sheet) -> Option<Value> {
    let (root, rest) = s.rows.split_first().filter(|(r, _)| r.depth == 0)?;
    let mut to: Vec<Value> = vec![];
    // 들여 쓴 깊이가 하나뿐이면 그것이 곧 부분이다
    let top = rest.iter().map(|r| r.depth).min()?;
    for r in rest {
        match to.last_mut().filter(|_| r.depth > top) {
            Some(up) => push(up, "items", json!(r.at(0))),
            None => to.push(r.show(&["name", "sub", "value"])),
        }
    }
    (2..=KIDS).contains(&to.len()).then_some(json!({"from": root.show(&["name", "sub"]), "to": to}))
}

// ---------------------------------------------------------------- 표
/// 도식을 모르는 화면과 복사한 글에 갈 표. 제목이 첫 칸이다.
pub(super) fn table(form: Form, s: &Sheet) -> Vec<Vec<String>> {
    let named = [Form::Compare, Form::Gain].contains(&form) && s.top.has(2);
    let head = match form {
        _ if named => [s.top.at(1), s.top.at(2)],
        Form::Change | Form::Gain => ["전", "후"],
        _ => ["", ""],
    };
    let mut rows = vec![vec![s.top.at(0).to_string(), head[0].into(), head[1].into()]];
    rows.extend(s.rows.iter().map(|r| {
        let lead = "· ".repeat(r.depth.min(1));
        vec![format!("{lead}{}", r.at(0)), r.at(1).into(), r.at(2).into()]
    }));
    let wide = (0..3).rev().find(|i| rows.iter().any(|r| !r[*i].is_empty())).unwrap_or(0) + 1;
    rows.iter_mut().for_each(|r| r.truncate(wide.max(2)));
    if !s.foot.is_empty() {
        let mut last = vec![String::new(); wide.max(2)];
        last[0] = s.foot.clone();
        rows.push(last);
    }
    rows
}
