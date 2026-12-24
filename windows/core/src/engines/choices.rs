//! 모델 고르는 창에 보일 쉬운 말(server/modelchoice.py): GET /engines?models=1 의 choices, rest, off_why.
use super::{codex, menu, resting, resting_models, Auth, E};
use crate::app::A;
use crate::route::EFFORTS;
use crate::util::{local_now, st};
use chrono::{Datelike, Local, TimeZone, Timelike};
use regex::Regex;
use serde_json::{json, Value};
use std::sync::LazyLock;

/// (이름에 든 말, 이름, 제목, 한 줄 설명, 노력을 고를 수 있나)
const CLAUDE: [(&str, &str, &str, &str, bool); 4] = [
    ("fable", "Fable", "가장 깊게", "어렵고 큰 일에, 사용량이 빨리 차요", true),
    ("opus", "Opus", "꼼꼼하게", "대부분의 일에 알맞아요", true),
    ("sonnet", "Sonnet", "빠르고 넉넉하게", "가벼운 일·대화에", true),
    ("haiku", "Haiku", "아주 가볍게", "짧은 일만, 공들이는 정도는 못 골라요", false),
];
const GEMINI: [(&str, &str, &str, &str); 5] = [
    ("neon", "Neon", "가장 똑똑하게", "생각이 많은 일·코드에"),
    ("argon", "Argon", "정확하게 찾아보기", "조사에, 모르면 모른다고 해요"),
    ("carbon", "Carbon", "글 잘 쓰게", "글쓰기·정리에"),
    ("helium", "Helium", "빠르고 똑똑하게", "가벼운 코드·파일 일에"),
    ("hydrogen", "Hydrogen", "빠르고 가볍게", "짧은 물음·가벼운 일에"),
];

/// "오늘 오후 3시 29분", "내일 오전 9시", "12월 8일(화) 오후 3시 29분"
pub fn when_ko(at: f64) -> String {
    let Some(t) = Local.timestamp_opt(at as i64, 0).earliest() else { return String::new() };
    let half = if t.hour() < 12 { "오전" } else { "오후" };
    let hour = if t.hour() % 12 == 0 { 12 } else { t.hour() % 12 };
    let clock = if t.minute() == 0 { format!("{half} {hour}시") } else { format!("{half} {hour}시 {}분", t.minute()) };
    match (t.date_naive() - local_now().date_naive()).num_days() {
        0 => format!("오늘 {clock}"),
        1 => format!("내일 {clock}"),
        _ => {
            let week = ["월", "화", "수", "목", "금", "토", "일"][t.weekday().num_days_from_monday() as usize];
            format!("{}월 {}일({week}) {clock}", t.month(), t.day())
        }
    }
}

fn choice(id: &str, name: &str, title: &str, note: &str, efforts: Vec<&str>) -> Value {
    json!({"id": id, "name": name, "title": title, "note": note, "efforts": efforts})
}

fn plain(id: &str, efforts: Vec<&str>) -> Value {
    choice(id, id, id, "", efforts)
}

fn claude(models: &[String]) -> Vec<Value> {
    let known = |m: &String| CLAUDE.iter().find(|c| m.to_lowercase().contains(c.0));
    models
        .iter()
        .map(|m| match known(m) {
            Some((_, name, title, note, effort)) => choice(m, name, title, note, if *effort { EFFORTS.to_vec() } else { vec![] }),
            None => plain(m, vec![]),
        })
        .collect()
}

/// Gemini 는 "이름-노력" 이 모델 하나씩이라, 이름으로 묶고 노력을 따로 고르게 한다.
fn gemini(models: &[String]) -> Vec<Value> {
    let mut families: Vec<(&str, Vec<&str>)> = vec![];
    for m in models.iter().filter(|m| m.starts_with("gemini-") && !m.contains("orchestrator")) {
        let effort = EFFORTS.iter().find(|e| m.ends_with(&format!("-{e}")));
        let base = effort.map(|e| &m[..m.len() - e.len() - 1]).unwrap_or(m);
        if !families.iter().any(|(b, _)| *b == base) {
            families.push((base, vec![]));
        }
        if let (Some(e), Some(f)) = (effort, families.iter_mut().find(|(b, _)| *b == base)) {
            f.1.push(e);
        }
    }
    let order = |b: &str| GEMINI.iter().position(|g| b.contains(g.0)).unwrap_or(GEMINI.len());
    families.sort_by_key(|(b, _)| order(b));
    let sorted = |had: &[&str]| EFFORTS.iter().filter(|e| had.contains(e)).copied().collect::<Vec<_>>();
    families
        .iter()
        .map(|(b, had)| match GEMINI.get(order(b)) {
            Some((_, name, title, note)) => choice(b, name, title, note, sorted(had)),
            None => plain(b, sorted(had)),
        })
        .collect()
}

fn codex(models: &[String]) -> Vec<Value> {
    let note = |i: usize| if i == 0 { "ChatGPT 구독으로, 가장 새 모델" } else { "ChatGPT 구독으로" };
    models
        .iter()
        .enumerate()
        .map(|(i, m)| {
            let (name, had) = codex::label(m);
            let efforts = EFFORTS.iter().filter(|e| had.iter().any(|h| h == *e)).copied().collect();
            choice(m, &name, &name, note(i), efforts)
        })
        .collect()
}

/// 내 PC 의 모델. 글을 쓰지 않는 것(문장을 숫자로 바꾸는 것)은 뺀다.
fn local(models: &[String], here: bool) -> Vec<Value> {
    let note = if here { pc!("이 PC 안에서, 사용량 없이") } else { "" };
    models
        .iter()
        .filter(|m| !m.to_lowercase().contains("embed"))
        .map(|m| {
            let name = m.rsplit('/').next().unwrap_or(m);
            choice(m, name, name, note, vec![])
        })
        .collect()
}

/// 밀어서 고르는 자리: 계열마다 가장 새 모델 하나씩, 가벼운 것부터. choices 는 센 것과 새 것부터 온다. 고를 것이 하나뿐이면 비운다.
fn ladder(choices: &[Value]) -> Vec<Value> {
    static NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^(?:gpt|gemini)[- ]").unwrap());
    static WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[^\W\d_]+|\d[\d.]*").unwrap());
    let mut out: Vec<(String, Value)> = vec![];
    for c in choices {
        let name = NAME.replace(st(&c["name"]), "").to_string();
        let (version, family): (Vec<&str>, Vec<&str>) = WORD.find_iter(&name).map(|m| m.as_str()).partition(|w| w.starts_with(|c: char| c.is_ascii_digit()));
        let family = family.join(" ");
        if out.iter().all(|(f, _)| !f.eq_ignore_ascii_case(&family)) {
            let mut one = c.clone();
            one["name"] = json!([&[family.as_str()], version.as_slice()].concat().join(" ").trim());
            one.as_object_mut().unwrap().retain(|k, _| !["title", "note"].contains(&k.as_str()));
            out.push((family, one));
        }
    }
    if out.len() > 1 {
        out.into_iter().rev().map(|(_, c)| c).collect()
    } else {
        vec![]
    }
}

/// 쓸 수 없는 AI 의 까닭 한 줄.
fn off_why(e: &E) -> &'static str {
    match (e.auth(), e.place()) {
        (Auth::Local, _) => pc!("이 PC 의 모델 프로그램이 꺼져 있어요"),
        (_, None) => pc!("이 PC 에 깔려 있지 않아서 고를 수 없어요"),
        _ => "지금은 연결되지 않아 고를 수 없어요",
    }
}

/// 엔진 줄 하나에 고를 모델과, 쉬거나 못 쓰는 까닭을 붙인다. 모델 목록은 프로그램에 물어보느라 몇 초 걸릴 수 있다.
pub fn decorate(app: &A, e: &E, row: &mut Value) {
    if let Some(until) = resting(app, e.name()) {
        row["rest"] = json!(format!("사용량을 다 써서 쉬어요 · {}에 풀려요", when_ko(until)));
        row["rest_until"] = json!(until as i64);
    }
    if row["ok"] != true {
        row["off_why"] = json!(off_why(e));
        return;
    }
    let tired = resting_models(app, e.name());
    let mut models = e.models();
    models.extend(menu::own(app, e.name()).into_iter().filter(|m| !models.contains(m)).collect::<Vec<_>>());
    models.retain(|m| !tired.iter().any(|(t, _)| m.contains(t.as_str())));
    let mut choices = match e.kind() {
        "claude_code" => claude(&models),
        "agy" => gemini(&models),
        "codex" => codex(&models),
        _ => local(&models, e.auth() == Auth::Local),
    };
    for c in choices.iter_mut().filter(|c| crate::route::finishes(st(&c["id"]))) {
        c["finish"] = json!(true); // 완주를 맡길 만큼 센 모델
    }
    row["ladder"] = json!(ladder(&choices));
    row["choices"] = json!(choices);
    row["models"] = json!(models);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::util::*;

    #[test]
    fn gemini_names_are_gathered_by_family() {
        let list: Vec<String> = ["gemini-3-hydrogen-high", "gemini-3-neon-low", "gemini-3-neon-high", "claude-x"].map(String::from).to_vec();
        let got = gemini(&list);
        assert_eq!(
            got[0],
            json!({"id": "gemini-3-neon", "name": "Neon", "title": "가장 똑똑하게", "note": "생각이 많은 일·코드에", "efforts": ["low", "high"]})
        );
        assert_eq!((got.len(), &got[1]["name"]), (2, &json!("Hydrogen")));
    }

    #[test]
    fn a_slider_gets_the_newest_of_each_family_from_light_to_strong() {
        let of = |names: &[&str]| ladder(&names.iter().map(|n| plain(n, vec![])).collect::<Vec<_>>());
        let names = |list: &[&str]| of(list).iter().map(|c| st(&c["name"]).to_string()).collect::<Vec<_>>();
        let gpt = ["GPT-6.3-Astra", "GPT-6.2-Astra", "GPT-6.2-Sol", "GPT-6.1 Terra", "GPT-6-Luna", "GPT-5.6-Luna"];
        assert_eq!(names(&gpt), ["Luna 6", "Terra 6.1", "Sol 6.2", "Astra 6.3"]);
        assert_eq!(names(&["Fable", "Opus", "Sonnet", "Haiku"]), ["Haiku", "Sonnet", "Opus", "Fable"]);
        assert_eq!((names(&["Gemma"]).len(), &of(&gpt)[0]), (0, &json!({"id": "GPT-6-Luna", "name": "Luna 6", "efforts": []})));
        let strong = ["fable", "claude-opus-5-6", "sonnet", "haiku", "gpt-6.3-astra", "gpt-6.1-terra", "gemini-4-neon", "gemini-4-carbon", "gemma", ""];
        let strong: Vec<&str> = strong.into_iter().filter(|m| crate::route::finishes(m)).collect();
        assert_eq!(strong, ["fable", "claude-opus-5-6", "gpt-6.3-astra", "gemini-4-neon"]);
    }

    #[test]
    fn a_time_is_said_in_words() {
        let nine = midnight(now()) + 9.0 * 3600.0;
        assert_eq!(when_ko(nine), "오늘 오전 9시");
        assert_eq!(when_ko(midnight(now()) + 86400.0 + 15.5 * 3600.0), "내일 오후 3시 30분");
    }
}
