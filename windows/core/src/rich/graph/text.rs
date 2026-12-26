//! 값을 글로: 자리 쉼표, 단위, 눈금에 적는 짧은 글, 글의 폭.
use super::value::{mark, CASH};

pub fn round(v: f64, digits: usize) -> f64 {
    format!("{v:.digits$}").parse().unwrap_or(v)
}

/// 글의 폭(한글 한 자를 1로).
pub fn width(s: &str) -> f64 {
    let wide = |c: &char| matches!(c, '\u{1100}'..='\u{11ff}' | '\u{2e80}'..='\u{9fff}' | '\u{a960}'..='\u{a97f}' | '\u{ac00}'..='\u{d7ff}' | '\u{f900}'..='\u{faff}' | '\u{fe30}'..='\u{fe4f}' | '\u{ff00}'..='\u{ff60}');
    let n = s.chars().filter(wide).count();
    n as f64 + 0.56 * (s.chars().count() - n) as f64
}

pub fn widest<'a>(all: impl IntoIterator<Item = &'a String>) -> f64 {
    all.into_iter().map(|s| width(s)).fold(0.0, f64::max)
}

pub fn short(s: &str, most: f64) -> String {
    if width(s) <= most {
        return s.into();
    }
    let mut out = String::new();
    for c in s.chars() {
        out.push(c);
        if width(&out) > most - 0.6 {
            out.pop();
            break;
        }
    }
    format!("{}…", out.trim_end())
}

/// 값들을 구별하는 데 필요한 소수 자리(둘까지. 아주 작은 값은 뜻이 남을 만큼).
pub fn digits(vals: impl IntoIterator<Item = f64>) -> usize {
    let vals: Vec<f64> = vals.into_iter().filter(|v| *v != 0.0).map(f64::abs).collect();
    let top = vals.iter().copied().fold(0.0, f64::max);
    match top {
        0.0 => 0,
        t if t < 0.1 => (1.0 - t.log10().floor()).min(8.0) as usize,
        t if t >= 1000.0 => usize::from(vals.iter().any(|v| v.fract() != 0.0)),
        _ => vals.iter().map(|v| own(*v, 2)).max().unwrap_or(0),
    }
}

/// 이 값을 적을 소수 자리: 뒤에 붙는 0 은 떼고, 함께 정한 자리를 넘지 않는다.
pub fn own(v: f64, digits: usize) -> usize {
    format!("{v:.digits$}").split_once('.').map_or(0, |(_, f)| f.trim_end_matches('0').len())
}

pub fn write(v: f64, unit: &str, digits: usize) -> String {
    let all = format!("{:.digits$}", v.abs());
    let (whole, rest) = all.split_at(all.find('.').unwrap_or(all.len()));
    let mut n = String::new();
    for (i, c) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i) % 3 == 0 {
            n.push(',');
        }
        n.push(c);
    }
    let sign = if v < 0.0 && all.contains(|c| matches!(c, '1'..='9')) { "−" } else { "" };
    match unit.chars().next() {
        Some(c) if CASH.contains(&c) => format!("{sign}{unit}{n}{rest}"),
        Some(c) if c.is_ascii_alphabetic() => format!("{sign}{n}{rest} {unit}"),
        _ => format!("{sign}{n}{rest}{unit}"),
    }
}

/// 눈금에 적는 짧은 글: 1만, 2.5억, 10K. top 은 그 눈금에서 가장 큰 값(한 눈금은 한 가지로 적는다).
pub fn brief(v: f64, unit: &str, korean: bool, digits: usize, top: f64) -> String {
    let sizes = if korean { [(1e12, 1e12, "조"), (1e8, 1e8, "억"), (1e4, 1e4, "만")] } else { [(1e9, 1e9, "B"), (1e6, 1e6, "M"), (1e4, 1e3, "K")] };
    // "만원", "억" 이 단위면 눈금에 "1만" 을 또 붙이지 않는다
    let plain = unit.chars().next().and_then(mark).is_some() || v == 0.0;
    if let Some((_, size, name)) = sizes.into_iter().find(|(from, ..)| !plain && top >= *from) {
        let n = v / size;
        return write(n, "", self::digits([round(n, 2)])) + name;
    }
    write(v, if matches!(unit, "%" | "°" | "도") { unit } else { "" }, digits)
}

/// 깔끔한 눈금 값들과 그 간격.
pub fn ticks(mut lo: f64, mut hi: f64, want: f64) -> (Vec<f64>, f64) {
    if hi <= lo {
        let pad = if hi == 0.0 { 1.0 } else { hi.abs() * 0.1 };
        (lo, hi) = (lo - pad, hi + pad);
    }
    let raw = (hi - lo) / want;
    let base = 10f64.powf(raw.log10().floor());
    let step = [1.0, 2.0, 2.5, 5.0].map(|k| base * k).into_iter().find(|s| *s >= raw * 0.999).unwrap_or(base * 10.0);
    let (first, last) = ((lo / step + 1e-9).floor() as i64, (hi / step - 1e-9).ceil() as i64);
    ((first..=last).map(|k| k as f64 * step).collect(), step)
}
