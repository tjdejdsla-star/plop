//! 사전 하나. 통째로 맞는 글, 틀("{1}개 남았어요")에 맞는 글, 나눠서 맞는 글 차례로 찾는다.
//! 틀이 이천 개가 넘어 정규식으로 만들면 메모리를 수십 MB 쓴다. 그래서 글자를 그대로 견주는 작은 맞추기를 쓴다.
use super::shape::*;
use crate::util::*;
use crate::{conf, web};
use parking_lot::Mutex;
use serde_json::{json, Map, Value};
use std::collections::HashMap;

enum Seg {
    Lit(String),
    Hole(u8),
}

struct Mold {
    segs: Vec<Seg>,
    say: Value,
    /// 글자 수(많이 맞는 틀부터 본다)
    weight: usize,
    /// 가장 긴 글자 덩어리. 이것이 없으면 볼 것도 없다
    anchor: String,
    /// 자리와 말이 이어진 짧은 틀("{1} 메모"). 사용자가 적은 글도 이 꼴이라 다 옮겨질 때만 쓴다
    tied: bool,
    /// 따옴표 안이 사용자가 지은 이름이 아니라 plop 의 권한 종류 이름인 틀. 이때만 따옴표 안도 옮긴다
    kinds: bool,
}

pub struct Book {
    pub code: String,
    exact: HashMap<String, Value>,
    molds: Vec<Mold>,
    seen: Mutex<HashMap<String, String>>,
}

impl Book {
    /// 담긴 사전 위에 사용자가 더한 말을 얹은 것.
    pub fn strings(code: &str) -> Value {
        let file = format!("locales/{code}.json");
        let mine = std::fs::read_to_string(conf::data().join(&file)).ok();
        let mut all = Map::new();
        for text in web::text(&file).into_iter().chain(mine) {
            let v = parse(&text);
            let from = if v["strings"].is_object() { &v["strings"] } else { &v };
            all.extend(from.as_object().cloned().unwrap_or_default());
        }
        Value::Object(all)
    }

    pub fn open(code: &str) -> Option<Book> {
        let Value::Object(all) = Self::strings(code) else { return None };
        let mut b = Book { code: code.into(), exact: HashMap::with_capacity(all.len()), molds: vec![], seen: Mutex::default() };
        for (k, v) in all {
            if k.starts_with('_') || !truthy(&v) {
                continue;
            }
            if let Some(m) = mold(&k, &v) {
                b.molds.push(m);
            }
            if let Some((k, v)) = bare_half(&k, &v) {
                b.exact.entry(k).or_insert(v);
            }
            b.exact.insert(k, v);
        }
        b.molds.sort_by_key(|m| std::cmp::Reverse(m.weight));
        (!b.exact.is_empty()).then_some(b)
    }

    pub fn say(&self, s: &str) -> String {
        self.tr(s, 0)
    }

    fn tr(&self, s: &str, depth: u8) -> String {
        let core = s.trim();
        if core.is_empty() || !has_hangul(core) {
            return s.to_string();
        }
        if core.len() != s.len() {
            let at = s.len() - s.trim_start().len();
            return format!("{}{}{}", &s[..at], self.tr(core, depth), &s[at + core.len()..]);
        }
        if let Some(hit) = self.seen.lock().get(s) {
            return hit.clone();
        }
        let whole = self.whole(s, depth);
        let out = match whole {
            Some(v) if left(&v) == 0 || split(s, SENTENCES).len() == 1 => v,
            // 틀의 자리 하나가 다음 문장까지 삼켜 한글이 남았으면, 문장마다 나눈 쪽이 나을 때가 있다
            Some(v) => Some(self.pieces(s, depth, SENTENCES)).filter(|cut| left(cut) < left(&v)).unwrap_or(v),
            // 반쯤만 옮긴 글은 섞어 보이지 않고 원문 그대로 둔다
            None => Some(self.pieces(s, depth, 0)).filter(|cut| left(cut) as f64 <= 0.15 * left(s).max(1) as f64).unwrap_or_else(|| s.into()),
        };
        let mut seen = self.seen.lock();
        if seen.len() > 4000 {
            seen.clear();
        }
        seen.insert(s.into(), out.clone());
        out
    }

    /// 한 덩어리를 통째로: 그대로, 앞뒤 꾸밈을 빼고, 틀로. 못 하면 None.
    fn whole(&self, s: &str, depth: u8) -> Option<String> {
        if let Some(v) = self.exact.get(s) {
            return Some(pick(v, None));
        }
        if let Some(days) = weekdays(s) {
            let short = |d: &str| self.exact.get(&format!("{d}요일")).map(|v| head(&pick(v, None), 3)).unwrap_or_else(|| d.into());
            return Some(days.into_iter().map(short).collect::<Vec<_>>().join(", "));
        }
        let (lead, core, tail) = trim(s);
        if !core.is_empty() && core != s {
            if let Some(v) = self.exact.get(core) {
                return Some(format!("{lead}{}{tail}", pick(v, None)));
            }
            if let Some(v) = self.exact.get(&format!("{core}{}", tail.trim())) {
                return Some(format!("{lead}{}", pick(v, None)));
            }
        }
        if depth > 3 {
            return None;
        }
        let size = count(s); // 영어 이름이나 시각이 길게 들어가도 틀에 걸리게 한글만 센다
        self.molds
            .iter()
            .filter(|m| m.weight as f64 >= 0.35 * size as f64 && (m.weight >= 2 || size <= 4)) // 짧은 틀이 긴 글 한가운데에 걸리지 않게
            .filter(|m| s.contains(m.anchor.as_str()))
            .find_map(|m| {
                let mut got = vec![];
                if !fits(&m.segs, s, &mut got) || got.iter().any(|(_, v)| across(v)) {
                    return None;
                }
                let out = self.fill(m, &got, depth);
                (!m.tied || left(&out) == 0).then_some(out)
            })
    }

    /// 잡힌 자리를 옮긴 글에 넣는다.
    fn fill(&self, m: &Mold, got: &[(u8, &str)], depth: u8) -> String {
        let number = got.iter().map(|(_, v)| v.trim()).find(|v| !v.is_empty() && v.chars().all(|c| c.is_ascii_digit() || c == '.' || c == ','));
        let text = pick(&m.say, number);
        let mut out = String::with_capacity(text.len() + 16);
        for seg in segs(&text) {
            match seg {
                Seg::Lit(l) => out.push_str(&l),
                Seg::Hole(n) => match got.iter().find(|(k, _)| *k == n) {
                    None => out.push_str(&format!("{{{n}}}")),
                    Some((_, v)) => {
                        let v = bare(v);
                        let quoted = !m.kinds && out.ends_with(['\'', '"', '‘', '“', '「', '『']); // 따옴표 안은 제목이나 이름이라 그대로
                        if !has_hangul(v) || quoted {
                            out.push_str(v);
                        } else {
                            let t = self.tr(v, depth + 1);
                            out.push_str(&settle(&out, v, t));
                        }
                    }
                },
            }
        }
        out
    }

    fn pieces(&self, s: &str, depth: u8, level: usize) -> String {
        if level >= LEVELS {
            return s.to_string();
        }
        let parts = split(s, level);
        if parts.len() == 1 {
            return self.pieces(s, depth, level + 1);
        }
        let one = |(i, p): (usize, &&str)| {
            if i % 2 == 1 || !has_hangul(p) {
                return p.to_string();
            }
            self.whole(p, depth).unwrap_or_else(|| self.pieces(p, depth, level + 1))
        };
        parts.iter().enumerate().map(one).collect()
    }
}

/// 권한 카드의 "허용하면 …"은 앱이 앞말을 붙여 보이느라 떼고 보낸다(store/asks.rs). 뗀 글도 같은 사전으로 옮긴다.
fn bare_half(k: &str, v: &Value) -> Option<(String, Value)> {
    let rest = k.strip_prefix("허용하면 ").or_else(|| k.strip_prefix("거절하면 "))?;
    let say = ["If you allow this, ", "If you decline, ", "If you deny, "].iter().find_map(|l| v.as_str()?.strip_prefix(l))?;
    let first = say.chars().next()?;
    Some((rest.into(), json!(format!("{}{}", first.to_uppercase(), &say[first.len_utf8()..]))))
}

/// 옮긴 조각이 문장 가운데 들어가면 첫 글자를 작게: "Tomorrow night" → "tomorrow night"
fn settle(before: &str, was: &str, t: String) -> String {
    let inside = before.trim_end().chars().last().is_some_and(|c| !".!?:'\"“‘".contains(c));
    let mut c = t.chars();
    let capital = c.next().is_some_and(|c| c.is_ascii_uppercase()) && c.next().is_some_and(|c| c.is_ascii_lowercase());
    if inside && capital && !was.starts_with(|c: char| c.is_ascii_alphabetic()) && !proper(&t) {
        return t[..1].to_lowercase() + &t[1..];
    }
    t
}

/// 수에 따라 다른 말({"one", "other"}) 가운데 하나.
fn pick(v: &Value, n: Option<&str>) -> String {
    if let Value::String(s) = v {
        return s.clone();
    }
    let one = n.is_some_and(|n| n.replace(',', "").parse::<f64>() == Ok(1.0));
    let (a, b) = if one { ("one", "other") } else { ("other", "one") };
    st(v.get(a).or(v.get(b)).unwrap_or(&json!(""))).to_string()
}

/// "{1}개 남았어요" → [자리 1, "개 남았어요"]
fn segs(key: &str) -> Vec<Seg> {
    let mut out = vec![];
    let mut lit = String::new();
    let mut rest = key;
    while let Some(at) = rest.find('{') {
        let inner =
            rest[at + 1..].split_once('}').and_then(|(n, tail)| n.parse::<u8>().ok().filter(|_| n.bytes().all(|b| b.is_ascii_digit())).map(|n| (n, tail)));
        match inner {
            Some((n, tail)) => {
                lit.push_str(&rest[..at]);
                if !lit.is_empty() {
                    out.push(Seg::Lit(std::mem::take(&mut lit)));
                }
                out.push(Seg::Hole(n));
                rest = tail;
            }
            None => {
                lit.push_str(&rest[..at + 1]);
                rest = &rest[at + 1..];
            }
        }
    }
    lit.push_str(rest);
    if !lit.is_empty() {
        out.push(Seg::Lit(lit));
    }
    out
}

/// 자리가 있는 글만 틀로 만든다.
fn mold(key: &str, say: &Value) -> Option<Mold> {
    let segs = segs(key);
    if !segs.iter().any(|s| matches!(s, Seg::Hole(_))) {
        return None;
    }
    let lits: Vec<&str> = segs.iter().filter_map(|s| if let Seg::Lit(l) = s { Some(l.as_str()) } else { None }).filter(|l| !l.trim().is_empty()).collect();
    let near = |i: usize, from_end: bool| match segs.get(i) {
        Some(Seg::Lit(l)) if from_end => l.strip_suffix(char::is_whitespace).unwrap_or(l).chars().last().is_some_and(hangul),
        Some(Seg::Lit(l)) => l.strip_prefix(char::is_whitespace).unwrap_or(l).chars().next().is_some_and(hangul),
        _ => false,
    };
    let touching = segs.iter().enumerate().any(|(i, s)| matches!(s, Seg::Hole(_)) && (i > 0 && near(i - 1, true) || near(i + 1, false)));
    let weight = lits.iter().map(|l| l.chars().count()).sum();
    let anchor = lits.iter().max_by_key(|l| l.chars().count()).map(|l| l.trim().to_string()).unwrap_or_default();
    let few = lits.iter().map(|l| count(l)).sum::<usize>() < if key.ends_with('기') { 6 } else { 5 };
    Some(Mold { say: say.clone(), weight, anchor, tied: touching && few, kinds: key.starts_with("'{1}' 종류"), segs })
}

/// 틀에 맞나. 자리는 되도록 짧게 잡는다. 같은 자리가 두 번 나오면 처음 것을 쓴다.
fn fits<'a>(segs: &[Seg], s: &'a str, got: &mut Vec<(u8, &'a str)>) -> bool {
    match segs {
        [] => s.is_empty(),
        [Seg::Lit(l), rest @ ..] => s.strip_prefix(l.as_str()).is_some_and(|s| fits(rest, s, got)),
        [Seg::Hole(n), rest @ ..] => {
            let mut try_at = |at: usize| {
                let had = got.len();
                if !got.iter().any(|(k, _)| k == n) {
                    got.push((*n, &s[..at]));
                }
                fits(rest, &s[at..], got) || {
                    got.truncate(had);
                    false
                }
            };
            let first = s.chars().next().map(char::len_utf8).unwrap_or(usize::MAX);
            if first > s.len() {
                return false; // 자리는 한 글자 이상
            }
            match rest.first() {
                None => try_at(s.len()),
                Some(Seg::Lit(l)) => {
                    let mut from = first;
                    while let Some(at) = s[from..].find(l.as_str()).map(|i| i + from) {
                        if try_at(at) {
                            return true;
                        }
                        from = at + s[at..].chars().next().map(char::len_utf8).unwrap_or(1);
                    }
                    false
                }
                Some(_) => s.char_indices().skip(1).map(|(i, _)| i).any(try_at),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn book(pairs: Value) -> Book {
        let all = pairs.as_object().unwrap().clone();
        let molds = all.iter().filter_map(|(k, v)| mold(k, v)).collect();
        Book { code: "en".into(), exact: all.into_iter().collect(), molds, seen: Mutex::default() }
    }

    #[test]
    fn molds_catch_their_holes() {
        let b = book(json!({
            "{1}에 {2}개 남았어요": {"one": "{2} left in {1}", "other": "{2} are left in {1}"}, "오늘 밤": "Tonight", "메모": "Memo", "{1} 메모": "{1} memo",
            "'{1}' 스레드를 열었어요": "Opened '{1}'",
        }));
        assert_eq!(b.say("오늘 밤에 3개 남았어요"), "3 are left in tonight");
        assert_eq!(b.say("Gemini에 1개 남았어요"), "1 left in Gemini");
        assert_eq!(b.say("'여행 준비' 스레드를 열었어요."), "'여행 준비' 스레드를 열었어요.");
        assert_eq!(b.say("'여행 준비' 스레드를 열었어요"), "Opened '여행 준비'");
        assert_eq!(b.say("여행 메모"), "여행 메모"); // 사용자가 적은 말은 반만 옮기지 않는다
    }

    #[test]
    fn a_kind_of_permission_is_translated_inside_quotes() {
        let b = book(json!({"'{1}' 종류의 작업이에요. 처음 한 번만 확인해요.": "This is a '{1}' action.", "프로그램 실행": "Run programs"}));
        assert_eq!(b.say("'프로그램 실행' 종류의 작업이에요. 처음 한 번만 확인해요."), "This is a 'Run programs' action.");
    }

    #[test]
    fn the_half_after_if_you_allow_is_translated_too() {
        let (k, v) = bare_half("허용하면 지워져요.", &json!("If you allow this, it will be deleted.")).unwrap();
        assert_eq!((k.as_str(), v), ("지워져요.", json!("It will be deleted.")));
        assert!(bare_half("지워져요.", &json!("Deleted.")).is_none());
    }

    #[test]
    fn a_hole_does_not_swallow_the_next_sentence() {
        let b = book(json!({"받는 곳: {1}.": "To: {1}.", "되돌리기 어려워요.": "It’s hard to undo.", "‘{1}’ 스레드를 지웠어요": "Deleted ‘{1}’"}));
        assert_eq!(b.say("받는 곳: api.example.com. 되돌리기 어려워요."), "To: api.example.com. It’s hard to undo.");
        assert_eq!(b.say("‘지민이, 상담 준비’ 스레드를 지웠어요"), "Deleted ‘지민이, 상담 준비’");
    }

    #[test]
    fn joined_lines_are_translated_piece_by_piece() {
        let b = book(json!({"다 했어요": "All done", "기다리는 중": "Waiting"}));
        assert_eq!(b.say("다 했어요 · 기다리는 중"), "All done · Waiting");
        assert_eq!(b.say("다 했어요. 모르는 말이 길게 이어져요"), "다 했어요. 모르는 말이 길게 이어져요");
    }
}
