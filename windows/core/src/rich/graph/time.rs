//! 기간: 줄마다의 시작과 끝을 한 갈래의 때로 맞춰 그린다.
use super::data::Data;
use super::rows::rows;
use super::scale::Scale;
use super::value::{date, when, yearless, Kind, Moment};
use chrono::Datelike;
use serde_json::{json, Value};

type Span = Option<(f64, f64)>;

/// 두 칸에 때를 하나씩, 또는 한 칸에 "1/5~1/9".
fn ends(r: &[String]) -> Option<(Moment, Moment)> {
    let at = |i: usize| r.get(i).and_then(|c| when(c));
    let (mut a, mut b) = (at(0), at(1));
    if let Some((x, y)) = r.first().filter(|_| a.is_none()).and_then(|c| c.split_once('~')) {
        (a, b) = (when(x), when(y));
    }
    Some((a.clone().or_else(|| b.clone())?, b.or(a)?))
}

/// 갈래가 다른 줄은 None.
pub fn spans(d: &Data) -> (Kind, Vec<Span>) {
    let mut all: Vec<Option<(Moment, Moment)>> = d.raw.iter().map(|r| ends(r)).collect();
    let has = |k: Kind| all.iter().flatten().any(|(a, b)| a.0 == k || b.0 == k);
    if has(Kind::Date) && has(Kind::Day) {
        // 해를 적은 것과 안 적은 것이 섞이면 달과 날로만
        all = all.into_iter().map(|s| s.map(|(a, b)| (yearless(a), yearless(b)))).collect();
    }
    let same: Vec<&Kind> = all.iter().flatten().filter(|(a, b)| a.0 == b.0).map(|(a, _)| &a.0).collect();
    let many = |k: &Kind| same.iter().filter(|x| **x == k).count();
    let Some(kind) = same.iter().rev().max_by_key(|k| many(k)).map(|k| (*k).clone()) else { return (Kind::Date, vec![None; all.len()]) };
    let mut first = None;
    let mut fit = |(a, b): (Moment, Moment)| {
        if a.0 != kind || b.0 != kind {
            return None;
        }
        let (mut x, mut y) = (a.1, b.1);
        if let (Some(turn), Some(first)) = (kind.turn(), first) {
            if x < first - turn / 2.0 {
                (x, y) = (x + turn, y + turn);
            }
        }
        if y < x {
            y = kind.turn().map_or(x, |turn| y + turn);
        }
        first.get_or_insert(x);
        Some((x, y))
    };
    let got = all.into_iter().map(|s| s.and_then(&mut fit)).collect();
    (kind, got)
}

/// 종류를 적지 않았어도 기간이라고 볼 만한가: 모든 줄의 두 칸이 때다.
pub fn all_spans(d: &Data) -> bool {
    !d.raw.is_empty() && d.raw.iter().all(|r| r.iter().all(|c| when(c).is_some())) && spans(d).1.iter().all(Option::is_some)
}

/// 아래 눈금의 글.
fn name(kind: &Kind, v: f64, long: bool) -> String {
    match kind {
        Kind::Date if long => format!("{}.{}", date(v).year(), date(v).month()),
        Kind::Date | Kind::Day => format!("{}/{}", date(v).month(), date(v).day()),
        Kind::Clock => format!("{:02}:{:02}", v as i64 / 60 % 24, v as i64 % 60),
        Kind::Year => format!("{}", v.round_ties_even()),
        Kind::Nth(of) if of == "d" && v.round_ties_even() == 0.0 => "D-day".into(),
        Kind::Nth(of) if of == "d" => format!("D{:+}", v.round_ties_even()),
        Kind::Nth(of) if of.is_ascii() => format!("{of} {}", v.round_ties_even()),
        Kind::Nth(of) => format!("{}{of}", v.round_ties_even()),
    }
}

pub fn time(d: &Data) -> Value {
    let (kind, got) = spans(d);
    let scale = Scale::of(got.iter().flatten().flat_map(|(a, b)| [*a, *b]), false);
    let row = |(i, l): (usize, &String)| {
        let mut said: Vec<&str> = d.raw[i].iter().take(2).map(String::as_str).filter(|c| !c.is_empty()).collect();
        said.dedup();
        let text = if said.is_empty() { d.say("미정", "TBD").to_string() } else { said.join(" ~ ") };
        let mut lane = json!({"bars": [], "text": text});
        match got[i] {
            Some((a, b)) if a == b => lane["dots"] = json!([[scale.at(a), 0]]),
            Some((a, b)) => lane["bars"] = json!([[scale.at(a), scale.at(b), d.dim(i)]]),
            None => {}
        }
        json!({"name": l, "lanes": [lane]})
    };
    let mut marks: Vec<Value> = vec![];
    for p in [0.0, 0.5, 1.0] {
        let t = name(&kind, scale.lo + (scale.hi - scale.lo) * p, scale.hi - scale.lo > 700.0);
        if marks.iter().all(|m| m["text"] != t.as_str()) {
            marks.push(json!({"p": p, "text": t}));
        }
    }
    let mut g = rows(d.labels.iter().enumerate().map(row).collect());
    g["marks"] = json!(marks);
    g
}
