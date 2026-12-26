//! 값이 놓일 자리(0~1)와 눈금.
use super::data::Data;
use super::text::{brief, digits, round, ticks};
use super::value::timely;
use serde_json::{json, Value};

/// 가장 작은 것과 가장 큰 것.
pub fn bounds(vals: impl IntoIterator<Item = f64>) -> (f64, f64) {
    vals.into_iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| (v.min(lo), v.max(hi)))
}

#[derive(Clone, Copy)]
pub struct Scale {
    pub lo: f64,
    pub hi: f64,
}

impl Scale {
    /// zero 면 0 을 꼭 담는다.
    pub fn of(vals: impl IntoIterator<Item = f64>, zero: bool) -> Scale {
        let (lo, hi) = bounds(vals.into_iter().chain(zero.then_some(0.0)));
        match (lo < hi, zero) {
            (true, _) => Scale { lo, hi },
            (_, true) => Scale { lo: 0.0, hi: 1.0 },
            _ => Scale { lo: lo - 1.0, hi: hi + 1.0 },
        }
    }

    pub fn at(self, v: f64) -> f64 {
        round((v - self.lo) / (self.hi - self.lo), 4).clamp(0.0, 1.0)
    }

    /// 0 에서 시작하는 막대.
    pub fn bar(self, v: Option<f64>, tone: usize) -> Value {
        v.map_or(json!([]), |v| json!([[self.at(v.min(0.0)), self.at(v.max(0.0)), tone]]))
    }

    pub fn has_zero_inside(self) -> bool {
        self.lo < 0.0 && self.hi > 0.0
    }
}

pub fn with_limit(d: &Data, vals: &[f64]) -> Vec<f64> {
    vals.iter().copied().chain(d.limit.iter().map(|l| l.1)).collect()
}

pub fn put_limit(g: &mut Value, d: &Data, scale: Scale) {
    if let Some((name, v)) = &d.limit {
        g["limit"] = json!({"p": scale.at(*v), "text": format!("{name} {}", d.show(*v))});
    }
}

/// 세로 눈금이 있는 자리: 두 끝을 눈금에 맞춘다. low 면 가장 낮은 값 아래에 글 자리를 둔다.
pub fn axis(d: &Data, vals: &[f64], zero: bool, low: bool) -> (Value, Scale) {
    let s = Scale::of(with_limit(d, vals), zero);
    let flat = zero && vals.iter().all(|v| *v == 0.0);
    let (marks, step) = if flat { (vec![0.0, 1.0], 1.0) } else { ticks(s.lo, s.hi, 3.0) };
    let (first, last) = (marks[0], marks[marks.len() - 1]);
    let room = if low && s.lo - first < (last - first) * 0.12 { (last - first) * 0.16 } else { 0.0 };
    let scale = Scale::of([first - room, last], false);
    let (digits, top) = (digits([step]), first.abs().max(last.abs()));
    let mark = |t: &f64| json!({"p": scale.at(*t), "text": brief(*t, &d.unit, d.korean, digits, top)});
    let mut g = json!({"ticks": marks.iter().map(mark).collect::<Vec<_>>()});
    if scale.has_zero_inside() {
        g["zero"] = json!(scale.at(0.0));
    }
    put_limit(&mut g, d, scale);
    (g, scale)
}

/// 값의 이름마다 진하기. 지난해와 올해처럼 때를 견주면 가장 뒤의 것이 진하다.
pub fn tones(names: &[String]) -> Vec<usize> {
    let n = names.len();
    if timely(names) {
        (0..n).rev().collect()
    } else {
        (0..n).collect()
    }
}

pub fn legend(names: &[String]) -> Value {
    names.iter().zip(tones(names)).map(|(n, t)| json!({"name": n, "tone": t})).collect()
}
