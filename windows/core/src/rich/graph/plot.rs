//! 눈금 위에 그리는 모양: 선, 나란한 선, 분포, 흩어진 점, 격자.
use super::data::Data;
use super::scale::{axis, bounds, legend, tones};
use super::text::{brief, digits, own, round, short, ticks, width, write};
use super::value::{number, when};
use super::POINTS;
use fancy_regex::Regex;
use serde_json::{json, Value};
use std::collections::{BTreeSet, HashSet};
use std::sync::LazyLock;

rx! {
    // "방문자(명)" 처럼 이름에 붙은 단위
    NAMED_UNIT = r"^(.*?)\s*[(\[]([^()\[\]]{1,8})[)\]]$";
    AFTER_NUMBER = r"^[-+\d,.\s]+";
}

/// 값의 크기가 너무 달라 한 눈금에 놓으면 하나가 바닥에 눕는가.
pub fn apart(d: &Data) -> bool {
    let top = |k: usize| d.cells.iter().filter_map(|r| r[k]).fold(0.0, |a: f64, v| a.max(v.abs()));
    let tops: Vec<f64> = (0..d.wide).map(top).filter(|t| *t > 0.0).collect();
    let (lo, hi) = bounds(tops.iter().copied());
    tops.len() > 1 && hi > lo * 25.0
}

/// 점이 많으면 모양이 남게 줄인다: 토막마다 가장 높은 곳과 낮은 곳, 끊긴 자리는 언제나 남긴다.
fn thin(cells: &[Vec<Option<f64>>]) -> Vec<usize> {
    let (n, w) = (cells.len(), cells[0].len());
    if n <= POINTS {
        return (0..n).collect();
    }
    let cuts = (POINTS / (2 * w)).max(2);
    let mut keep = BTreeSet::from([0, n - 1]);
    for (c, k) in (0..cuts).flat_map(|c| (0..w).map(move |k| (c, k))) {
        let part = c * n / cuts..(c + 1) * n / cuts;
        keep.extend(ends(part.clone().filter_map(|i| cells[i][k].map(|v| (v, i)))).into_iter().flat_map(|(hi, lo)| [hi.1, lo.1]));
        keep.extend(part.filter(|i| *i > 0 && cells[*i][k].is_none() && cells[*i - 1][k].is_some()));
    }
    keep.into_iter().collect()
}

/// 가장 큰 것과 가장 작은 것. 같으면 앞의 것.
fn ends(all: impl Iterator<Item = (f64, usize)>) -> Option<((f64, usize), (f64, usize))> {
    all.fold(None, |seen, x| {
        let (hi, lo) = seen.unwrap_or((x, x));
        Some((if x.0 > hi.0 { x } else { hi }, if x.0 < lo.0 { x } else { lo }))
    })
}

/// 날짜 사이가 고르지 않으면 그 간격대로 놓는다. 고르면 None.
fn places(labels: &[&String]) -> Option<Vec<f64>> {
    let got = labels.iter().map(|l| when(l)).collect::<Option<Vec<_>>>()?;
    let kind = &got.first()?.0;
    if got.iter().any(|g| g.0 != *kind) {
        return None;
    }
    let mut x: Vec<f64> = got.iter().map(|g| g.1).collect();
    if let Some(turn) = kind.turn() {
        for i in 1..x.len() {
            x[i] += ((x[i - 1] - x[i]) / turn).ceil().max(0.0) * turn;
        }
    }
    let (least, most) = bounds(x.windows(2).map(|w| w[1] - w[0]));
    let (first, last) = (x[0], x[x.len() - 1]);
    (least > 0.0 && most >= least * 1.6).then(|| x.iter().map(|v| round((v - first) / (last - first), 4)).collect())
}

pub fn line(d: &Data) -> Value {
    let used: Vec<usize> = (0..d.wide).filter(|k| d.cells.iter().any(|r| r[*k].is_some())).collect();
    let cells: Vec<Vec<Option<f64>>> = d.cells.iter().map(|r| used.iter().map(|k| r[*k]).collect()).collect();
    let keep = thin(&cells);
    let (mut g, scale) = axis(d, &d.flat, false, used.len() < 3 && keep.len() <= 60);
    let names: Vec<String> = if d.wide > 1 { used.iter().map(|k| d.series()[*k].clone()).collect() } else { d.names.clone() };
    let tones = tones(&names);
    let pts = |j: usize| keep.iter().map(|i| cells[*i][j].map(|v| scale.at(v))).collect::<Vec<_>>();
    let said = |i: &usize| {
        let one = |(j, k): (usize, &usize)| if used.len() > 1 { format!("{} {}", names[j], d.text(*i, *k)) } else { d.text(*i, *k) };
        format!("{} {}", d.labels[*i], used.iter().enumerate().map(one).collect::<Vec<_>>().join(", "))
    };
    g["kind"] = json!("line");
    g["x"] = keep.iter().map(|i| short(&d.labels[*i], 9.0)).collect();
    g["lines"] = (0..used.len()).map(|j| json!({"name": names[j], "tone": tones[j], "pts": pts(j)})).collect();
    g["notes"] = notes(d, &used, &cells, &keep);
    g["say"] = keep.iter().map(said).collect();
    g["table"] = json!(true);
    if let Some(xs) = places(&keep.iter().map(|i| &d.labels[*i]).collect::<Vec<_>>()) {
        g["xs"] = json!(xs);
    }
    if used.len() > 1 {
        g["legend"] = legend(&names);
    }
    g
}

/// 선 위에 적을 값: 하나면 가장 높은 곳과 낮은 곳, 둘이면 위의 선은 높은 곳, 아래의 선은 낮은 곳. 빽빽한 선은 높은 곳만.
fn notes(d: &Data, used: &[usize], cells: &[Vec<Option<f64>>], keep: &[usize]) -> Value {
    let mut out = vec![];
    if used.len() < 3 {
        for (j, k) in used.iter().enumerate() {
            let Some((hi, lo)) = ends(keep.iter().enumerate().filter_map(|(a, i)| cells[*i][j].map(|v| (v, a)))) else { continue };
            let mut put = |(_, a): (f64, usize), up: bool| out.push(json!({"i": a, "line": j, "text": d.text(keep[a], *k), "up": up}));
            if j == 0 {
                put(hi, true);
            }
            if hi.0 > lo.0 && (used.len() == 1 || j == 1) && keep.len() <= 60 {
                put(lo, false);
            }
        }
    }
    json!(out)
}

pub fn multi(d: &Data) -> Value {
    let (names, apart) = (d.series(), apart(d));
    let one = |k: usize| {
        let mut one = d.column(k);
        if one.flat.is_empty() {
            return None;
        }
        let cut = NAMED_UNIT.captures(names[k].as_str()).ok().flatten();
        let title = cut.as_ref().map_or(names[k].as_str(), |m| m.get(1).map_or("", |x| x.as_str()));
        match &cut {
            Some(m) => one.unit = m[2].into(),
            None if apart => one.unit.clear(),
            None => {}
        }
        one.names = vec![names[k].clone()];
        let mut g = line(&one);
        g.as_object_mut()?.shift_remove("table");
        g["title"] = json!(title);
        Some(g)
    };
    json!({"kind": "multi", "charts": (0..d.wide.min(12)).filter_map(one).collect::<Vec<_>>(), "table": true})
}

pub fn hist(d: &Data) -> Value {
    let vals = d.values();
    let tails: HashSet<_> = d.labels.iter().map(|l| AFTER_NUMBER.replace(l, "")).collect();
    let unit = match tails.iter().next() {
        Some(t) if d.unit.is_empty() && tails.len() == 1 => crate::util::head(t, 6),
        _ => d.unit.clone(),
    };
    let (lo, hi) = bounds(vals.iter().copied());
    let (edges, step) = ticks(lo, hi, ((vals.len() as f64).log2() + 1.0).ceil().clamp(4.0, 12.0));
    let mut count = vec![0usize; edges.len() - 1];
    for v in vals {
        let at = ((v - edges[0]) / step + 1e-9) as usize;
        count[at.min(edges.len() - 2)] += 1;
    }
    let digits = digits(edges.iter().copied().chain([step]));
    let bare = Data { unit: String::new(), digits: 0, ..d.clone() };
    let (mut g, scale) = axis(&bare, &count.iter().map(|c| *c as f64).collect::<Vec<_>>(), true, false);
    if let Some(marks) = g["ticks"].as_array_mut() {
        marks.retain(|t| !t["text"].as_str().is_some_and(|s| s.contains('.')));
    }
    let edge = |v: f64| brief(v, "", d.korean, digits, v.abs());
    let most = count.iter().max().copied().unwrap_or(0);
    let col = |(i, c): (usize, &usize)| {
        let bars = if *c > 0 { json!([[0, scale.at(*c as f64), usize::from(*c != most)]]) } else { json!([]) };
        json!({"name": edge(edges[i]), "bars": bars, "text": if *c > 0 && count.len() <= 12 { c.to_string() } else { String::new() }})
    };
    let say = |(i, c): (usize, &usize)| format!("{}~{} {c}{}", write(edges[i], "", digits), write(edges[i + 1], &unit, digits), d.say("개", ""));
    g["kind"] = json!("columns");
    g["joined"] = json!(true);
    g["cols"] = count.iter().enumerate().map(col).collect();
    g["end"] = json!(edge(edges[edges.len() - 1]));
    g["say"] = count.iter().enumerate().map(say).collect();
    if !unit.is_empty() {
        g["unit"] = json!(unit);
    }
    g
}

pub fn dots(d: &Data) -> Value {
    let got: Vec<(usize, f64, f64)> = d.cells.iter().enumerate().filter_map(|(i, r)| r[0].zip(r[1]).map(|(a, b)| (i, a, b))).take(1500).collect();
    let bare = Data { korean: d.korean, ..Data::default() };
    let (gx, x) = axis(&bare, &got.iter().map(|p| p.1).collect::<Vec<_>>(), false, false);
    let (mut g, y) = axis(&bare, &got.iter().map(|p| p.2).collect::<Vec<_>>(), false, false);
    let names = if d.names.iter().any(|n| !n.is_empty()) { d.series() } else { vec![d.say("가로", "x").into(), d.say("세로", "y").into()] };
    // 이름은 짚은 것과 가장자리에 있는 것부터 보인다
    let far = |j: &usize| (x.at(got[*j].1) - 0.5).abs().max((y.at(got[*j].2) - 0.5).abs());
    let mut show: Vec<usize> = (0..got.len()).collect();
    show.sort_by(|a, b| d.hot.contains(&got[*b].0).cmp(&d.hot.contains(&got[*a].0)).then(far(b).total_cmp(&far(a))));
    show.truncate(12);
    if d.labels.iter().all(|l| *l == d.labels[0]) || d.labels.iter().all(|l| number(l).is_some()) {
        show.clear();
    }
    g["kind"] = json!("scatter");
    g["pts"] = got.iter().map(|(i, a, b)| json!([x.at(*a), y.at(*b), short(&d.labels[*i], 10.0), d.dim(*i)])).collect();
    g["show"] = json!(show);
    g["xticks"] = gx["ticks"].clone();
    g["xname"] = json!(names[0]);
    g["yname"] = json!(names[1]);
    g["table"] = json!(true);
    g["say"] = got.iter().map(|(i, ..)| format!("{} {} {}, {} {}", d.labels[*i], names[0], d.text(*i, 0), names[1], d.text(*i, 1))).collect();
    if let Some(o) = g.as_object_mut() {
        o.shift_remove("zero");
    }
    g
}

pub fn grid(d: &Data) -> Value {
    // 옆으로 너무 길면 눕힌다
    let lay = d.wide > 31 && d.labels.len() <= 31;
    let (down, across) = if lay { (d.series(), d.labels.clone()) } else { (d.labels.clone(), d.series()) };
    let at = |i: usize, k: usize| if lay { (k, i) } else { (i, k) };
    let (lo, hi) = bounds(d.flat.iter().copied());
    let from = if (0.0..hi * 0.6).contains(&lo) { 0.0 } else { lo };
    let level = |v: f64| if hi == lo { 1.0 } else { round((v - from) / (hi - from), 3) };
    let cell = |i: usize, k: usize| {
        let (i, k) = at(i, k);
        d.cells[i][k].map_or(json!([null, ""]), |v| json!([level(v), write(v, "", own(v, d.digits))]))
    };
    let said = |i: usize, k: usize| {
        let (r, c) = at(i, k);
        format!("{} {} {}", down[i], across[k], d.text(r, c))
    };
    let (n, w) = (down.len().min(60), across.len());
    let rows: Vec<Value> = (0..n).map(|i| json!({"name": down[i], "cells": (0..w).map(|k| cell(i, k)).collect::<Vec<_>>()})).collect();
    let widest = rows.iter().flat_map(|r| r["cells"].as_array().into_iter().flatten()).map(|c| width(c[1].as_str().unwrap_or(""))).fold(0.0, f64::max);
    let say: Vec<Vec<String>> = (0..n).map(|i| (0..w).map(|k| said(i, k)).collect()).collect();
    let mut g = json!({"kind": "grid", "cols": across, "rows": rows, "table": true, "say": say});
    if w <= 8 && widest <= if w > 5 { 4.0 } else { 5.0 } {
        g["words"] = json!(true);
    }
    g
}
