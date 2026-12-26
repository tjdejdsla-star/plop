//! 가로로 눕는 모양들과, 이름이 짧으면 세로로 서는 막대와 쌓기.
use super::data::Data;
use super::scale::{axis, legend, put_limit, tones, with_limit, Scale};
use super::text::{digits, own, round, widest, write};
use super::value::number;
use super::FOLD;
use fancy_regex::Regex;
use serde_json::{json, Value};
use std::sync::LazyLock;

rx! {
    PART = r"^\D*([0-9][0-9,]*(?:\.[0-9]+)?|\.[0-9]+)\s*/\s*([0-9][0-9,]*(?:\.[0-9]+)?|\.[0-9]+)";
    PORTION = r"\d\s*/\s*\d|%";
    TOTAL = r"(?i)합계|총합|결과|남은|최종|순이익|현재|total|net|final|end";
}

/// "31/40권" 이나 "18%" 처럼 전체 가운데 얼마인지 적은 글인가.
pub fn is_part(raw: &str) -> bool {
    PORTION.is_match(raw).unwrap_or(false)
}

pub fn rows(all: Vec<Value>) -> Value {
    let long = all.len() > FOLD + 2;
    let mut g = json!({"kind": "rows", "rows": all});
    if long {
        g["fold"] = json!(FOLD);
    }
    g
}

fn row(name: &str, bars: Value, text: String) -> Value {
    json!({"name": name, "lanes": [{"bars": bars, "text": text}]})
}

fn named(names: [(&str, usize); 2]) -> Value {
    names.iter().map(|(n, t)| json!({"name": n, "tone": t})).collect()
}

pub fn bar(d: &Data) -> Value {
    let n = d.labels.len();
    let slim = widest(&d.labels) <= if n <= 6 { 5.0 } else { 3.2 };
    if d.wide == 1 && (slim && n <= 12 || n <= 31 && d.timely()) {
        return columns(d);
    }
    let scale = Scale::of(with_limit(d, &d.flat), true);
    let names = d.series();
    let tones = tones(&names);
    let lane = |i: usize, k: usize| json!({"bars": scale.bar(d.cells[i][k], if d.wide > 1 { tones[k] } else { d.dim(i) }), "text": d.text(i, k)});
    let one = |(i, l): (usize, &String)| json!({"name": l, "lanes": (0..d.wide).map(|k| lane(i, k)).collect::<Vec<_>>()});
    let mut g = rows(d.labels.iter().enumerate().map(one).collect());
    if d.wide > 1 {
        g["legend"] = legend(&names);
    }
    if scale.lo < 0.0 {
        g["zero"] = json!(scale.at(0.0));
    }
    put_limit(&mut g, d, scale);
    g
}

fn columns(d: &Data) -> Value {
    let (mut g, scale) = axis(d, &d.flat, true, false);
    // 막대가 많으면 짚은 것과 가장 높은 것에만 값을 적는다
    let many = d.labels.len() > 8;
    let top = d.cells.iter().position(|r| r[0] == d.flat.iter().copied().reduce(f64::max));
    let told = |i: usize| !many || if d.hot.is_empty() { top == Some(i) } else { d.hot.contains(&i) };
    let one = |(i, l): (usize, &String)| {
        let text = d.cells[i][0].map_or(if many { String::new() } else { "–".into() }, |v| if told(i) { d.bare(v) } else { String::new() });
        json!({"name": l, "bars": scale.bar(d.cells[i][0], d.dim(i)), "text": text})
    };
    g["kind"] = json!("columns");
    g["cols"] = d.labels.iter().enumerate().map(one).collect();
    g["say"] = d.labels.iter().enumerate().map(|(i, l)| json!(format!("{l} {}", d.text(i, 0)))).collect();
    if many {
        g["table"] = json!(true);
    }
    g
}

/// 비율을 적는 글. 0 이나 전부가 아닌데 그렇게 보이지 않게 한다.
fn percent(d: &Data, x: f64) -> String {
    match x {
        x if (0.0995..0.99).contains(&x) || x == 0.0 || x == 1.0 => write(x * 100.0, "%", 0),
        x if (0.001..0.9995).contains(&x) => format!("{:.1}%", x * 100.0).replace(".0%", "%"),
        x if x > 0.5 => d.say("99.9% 이상", ">99.9%").into(),
        _ => d.say("0.1% 미만", "<0.1%").into(),
    }
}

pub fn share(d: &Data) -> Value {
    let total: f64 = d.flat.iter().sum();
    let part: Vec<f64> = d.cells.iter().map(|r| r[0].unwrap_or(0.0).abs() / total).collect();
    let text = |i: usize| match d.unit.as_str() {
        "%" if (99.0..=101.0).contains(&total) => d.text(i, 0),
        "%" => percent(d, part[i]),
        _ => format!("{} · {}", percent(d, part[i]), d.text(i, 0)),
    };
    let rest = |i: usize| matches!(d.labels[i].as_str(), "기타" | "그 외" | "나머지" | "Other" | "Others");
    let mut order: Vec<usize> = (0..part.len()).collect();
    order.sort_by(|a, b| rest(*a).cmp(&rest(*b)).then(part[*b].total_cmp(&part[*a])));
    if part.len() > 6 {
        // 조각이 많으면 이어 붙인 막대로는 견줄 수 없다
        let top = part.iter().copied().fold(0.0, f64::max);
        return rows(order.iter().map(|i| row(&d.labels[*i], json!([[0, round(part[*i] / top, 4), 0]]), text(*i))).collect());
    }
    let one = |(tone, i): (usize, &usize)| json!({"name": d.labels[*i], "f": round(part[*i], 4), "text": text(*i), "tone": tone});
    json!({"kind": "share", "parts": order.iter().enumerate().map(one).collect::<Vec<_>>()})
}

/// 쌓을 것이 여섯을 넘으면 작은 것끼리 하나로.
fn piles(d: &Data) -> (Vec<String>, Vec<Vec<f64>>) {
    let (names, cells) = (d.series(), d.cells.iter().map(|r| r.iter().map(|v| v.unwrap_or(0.0)).collect::<Vec<_>>()).collect::<Vec<_>>());
    if d.wide <= 6 {
        return (names, cells);
    }
    let sum = |k: usize| cells.iter().map(|r| r[k]).sum::<f64>();
    let mut order: Vec<usize> = (0..d.wide).collect();
    order.sort_by(|a, b| sum(*b).total_cmp(&sum(*a)));
    let (keep, small) = order.split_at_mut(5);
    keep.sort_unstable();
    let less = |r: &Vec<f64>| keep.iter().map(|k| r[*k]).chain([small.iter().map(|k| r[*k]).sum()]).collect();
    (keep.iter().map(|k| names[*k].clone()).chain([d.say("기타", "Other").to_string()]).collect(), cells.iter().map(less).collect())
}

pub fn stack(d: &Data) -> Value {
    let (names, cells) = piles(d);
    let sums: Vec<f64> = cells.iter().map(|r| r.iter().sum()).collect();
    let digits = digits(cells.iter().flatten().copied().chain(sums.iter().map(|s| round(*s, 2))));
    let tell = |v: f64| write(v, &d.unit, own(v, digits));
    let slim = widest(&d.labels) <= 5.0 && sums.len() <= 8 || d.timely() && sums.len() <= 24;
    let (mut g, scale) = if slim { axis(d, &sums, true, false) } else { (json!({}), Scale::of(with_limit(d, &sums), true)) };
    let tones = tones(&names);
    let pile = |r: &Vec<f64>| {
        let mut run = 0.0;
        let mut on = |(k, v): (usize, &f64)| {
            run += v;
            json!([scale.at(run - v), scale.at(run), tones[k]])
        };
        r.iter().enumerate().filter(|(_, v)| **v != 0.0).map(&mut on).collect::<Value>()
    };
    let each = d.labels.iter().zip(&cells).zip(&sums);
    if slim {
        let say = |((l, r), sum): ((&String, &Vec<f64>), &f64)| {
            format!("{l} {}: {}", tell(*sum), names.iter().zip(r).map(|(n, v)| format!("{n} {}", tell(*v))).collect::<Vec<_>>().join(", "))
        };
        let top = |sum: f64| if sums.len() <= 8 { d.bare(sum) } else { String::new() };
        g["kind"] = json!("columns");
        g["cols"] = each.clone().map(|((l, r), sum)| json!({"name": l, "bars": pile(r), "text": top(*sum)})).collect();
        g["say"] = each.map(say).map(Value::from).collect();
    } else {
        g = rows(each.map(|((l, r), sum)| row(l, pile(r), tell(*sum))).collect());
        put_limit(&mut g, d, scale);
    }
    g["legend"] = legend(&names);
    g["table"] = json!(true);
    g
}

pub fn goal(d: &Data) -> Value {
    let one = |(i, l): (usize, &String)| {
        let raw = d.raw[i][0].as_str();
        let both = PART.captures(raw).ok().flatten();
        let percent = d.unit == "%" || raw.contains('%');
        let goal = d.cells[i].get(1).copied().flatten();
        let (v, goal) = match &both {
            Some(m) => (number(&m[1]), number(&m[2])),
            None => (d.cells[i][0], goal.or(percent.then_some(100.0))),
        };
        // 목표가 없거나 0 이면 몇 퍼센트라고 말할 수 없다
        let Some((v, goal)) = v.zip(goal.filter(|g| *g > 0.0)) else { return row(l, json!([[0, 1, 5]]), d.text(i, 0)) };
        let part = v / goal;
        let mut bars = json!([[0, 1, 5]]);
        if let (true, Some(b)) = (part > 0.0, bars.as_array_mut()) {
            b.push(json!([0, round(part.min(1.0), 4), 0]));
        }
        let mut out = row(l, bars, write(part * 100.0, "%", 0).replace('−', "-"));
        if goal != 100.0 || !percent {
            let of = || if d.wide > 1 { d.text(i, 1) } else { d.show(goal) };
            out["sub"] = json!(if both.is_some() { raw.to_string() } else { format!("{} / {}", d.text(i, 0), of()) });
        }
        out
    };
    rows(d.labels.iter().enumerate().map(one).collect())
}

pub fn change(d: &Data) -> Value {
    let Scale { lo, hi } = Scale::of(d.cells.iter().flat_map(|r| &r[..2]).flatten().copied(), false);
    // 0 이 멀면 차이가 보이게 자른다(막대가 아니라 점이라 괜찮다)
    let lo = if (0.0..hi * 0.5).contains(&lo) { 0.0 } else { lo - (hi - lo) * 0.08 };
    let scale = Scale::of([lo, hi], false);
    let one = |(i, l): (usize, &String)| {
        let (a, b) = (d.cells[i][0], d.cells[i][1]);
        let line = a.zip(b).filter(|(a, b)| a != b).map(|(a, b)| [json!([scale.at(a.min(b)), scale.at(a.max(b)), 3])]);
        let mut out = row(l, line.into_iter().flatten().collect(), d.pair(i, " → ", 0, 1));
        out["lanes"][0]["dots"] = [(a, 2), (b, 0)].iter().filter_map(|(v, t)| v.map(|v| json!([scale.at(v), t]))).collect();
        out
    };
    let or = |k: usize, other| if d.names[k].is_empty() { other } else { d.names[k].as_str() };
    let mut g = rows(d.labels.iter().enumerate().map(one).collect());
    g["legend"] = named([(or(0, d.say("전", "Before")), 2), (or(1, d.say("후", "After")), 0)]);
    g
}

pub fn range(d: &Data) -> Value {
    let scale = Scale::of(d.cells.iter().flat_map(|r| &r[..2]).flatten().copied(), false);
    let one = |(i, l): (usize, &String)| {
        let mut got: Vec<(f64, usize)> = d.cells[i][..2].iter().enumerate().filter_map(|(k, v)| v.map(|v| (v, k))).collect();
        got.sort_by(|a, b| a.0.total_cmp(&b.0));
        match got[..] {
            [(a, j), (b, k)] if a != b => row(l, json!([[scale.at(a), scale.at(b), d.dim(i)]]), d.pair(i, " ~ ", j, k)),
            _ => {
                let mut out = row(l, json!([]), d.text(i, got.first().map_or(0, |g| g.1)));
                out["lanes"][0]["dots"] = got.first().map(|g| json!([scale.at(g.0), 0])).into_iter().collect();
                out
            }
        }
    };
    let mut g = rows(d.labels.iter().enumerate().map(one).collect());
    if scale.has_zero_inside() {
        g["zero"] = json!(scale.at(0.0));
    }
    g
}

pub fn funnel(d: &Data) -> Value {
    let top = d.flat.iter().copied().fold(0.0, f64::max);
    let mut last = None;
    let one = |(i, l): (usize, &String)| {
        let v = d.cells[i][0];
        let mut out = row(l, v.map_or(json!([]), |v| json!([[0, round(v / top, 4), 0]])), d.text(i, 0));
        if let Some((v, last)) = v.zip(last.filter(|n| *n != 0.0)) {
            let part = write(v / last * 100.0, "%", 0);
            out["sub"] = json!(d.say("앞 단계의 {1}", "{1} of previous").replace("{1}", &part));
        }
        last = v.or(last);
        out
    };
    rows(d.labels.iter().enumerate().map(one).collect())
}

/// 처음 값에서 더하고 뺀 것이 차례로 이어진다. 첫 줄과, 합계라고 적었거나 앞을 다 더한 값과 같은 마지막 줄은 바닥에서 선다.
pub fn flow(d: &Data) -> Value {
    let (mut run, n) = (0.0, d.labels.len());
    let mut step = |(i, r): (usize, &Vec<Option<f64>>)| {
        let Some(v) = r[0] else { return (run, run, 1) };
        let same = i == n - 1 && f64::abs(v - run) < 1e-6 * v.abs().max(1.0);
        let whole = i == 0 || i > 1 && (TOTAL.is_match(&d.labels[i]).unwrap_or(false) || same);
        let from = if whole { 0.0 } else { run };
        run = from + v;
        (
            from,
            run,
            if whole {
                0
            } else if v >= 0.0 {
                1
            } else {
                3
            },
        )
    };
    let spans: Vec<(f64, f64, usize)> = d.cells.iter().enumerate().map(&mut step).collect();
    let scale = Scale::of(spans.iter().flat_map(|s| [s.0, s.1]), true);
    let one = |(i, (a, b, tone)): (usize, &(f64, f64, usize))| {
        let up = *tone != 0 && d.cells[i][0].is_some_and(|v| v > 0.0) && d.wrote(i, 0).is_none();
        let bars = if a == b { json!([]) } else { json!([[scale.at(a.min(*b)), scale.at(a.max(*b)), tone]]) };
        row(&d.labels[i], bars, format!("{}{}", if up { "+" } else { "" }, d.text(i, 0)))
    };
    let mut g = rows(spans.iter().enumerate().map(one).collect());
    g["legend"] = named([(d.say("늘어난 것", "Up"), 1), (d.say("줄어든 것", "Down"), 3)]);
    if scale.lo < 0.0 {
        g["zero"] = json!(scale.at(0.0));
    }
    g
}
