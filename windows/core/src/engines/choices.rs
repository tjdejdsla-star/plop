//! 모델 고르는 창에 보일 쉬운 말(server/modelchoice.py): GET /engines?models=1 의 choices, rest, off_why.
use super::{codex, menu, resting, resting_models, Auth, E};
use crate::app::A;
use crate::models::numbered;
use crate::route::{finishes, EFFORTS};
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
    ("haiku", "Haiku", "아주 가볍게", "짧은 일만, 노력은 못 골라요", false),
];
const GEMINI: [(&str, &str, &str, &str); 5] = [
    ("neon", "Neon", "가장 똑똑하게", "생각이 많은 일·코드에"),
    ("argon", "Argon", "정확하게 찾아보기", "조사에, 모르면 모른다고 해요"),
    ("carbon", "Carbon", "글 잘 쓰게", "글쓰기·정리에"),
    ("helium", "Helium", "빠르고 똑똑하게", "가벼운 코드·파일 일에"),
    ("hydrogen", "Hydrogen", "빠르고 가볍게", "짧은 질문·가벼운 작업에"),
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
            Some((_, name, title, note, effort)) => choice(m, &numbered(name, m), title, note, if *effort { EFFORTS.to_vec() } else { vec![] }),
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
            Some((_, name, title, note)) => choice(b, &numbered(name, b), title, note, sorted(had)),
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

/// 내 PC 와 호환 API에서 대화할 수 있는 모델.
fn local(models: &[String], here: bool) -> Vec<Value> {
    let note = if here { pc!("이 PC 안에서, 사용량 없이") } else { "" };
    models
        .iter()
        .filter(|m| menu::writes(m))
        .map(|m| {
            let name = m.rsplit('/').next().unwrap_or(m);
            choice(m, name, name, note, vec![])
        })
        .collect()
}

/// 작성칸에서 밀어 고르는 모델: 집안마다 가장 새 것 하나, 가벼운 것부터(choices 는 센 것·새 것부터 온다). 집안이 하나뿐이면 고를 것이 없다.
fn ladder(choices: &[Value]) -> Vec<Value> {
    static WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[^\W\d_]+|\d[\d.]*").unwrap());
    static MAKER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^(gpt|gemini)[- ]").unwrap());
    let mut best: Vec<(String, Value)> = vec![];
    for c in choices {
        let name = MAKER.replace(st(&c["name"]), "");
        let (version, words): (Vec<&str>, Vec<&str>) = WORD.find_iter(&name).map(|w| w.as_str()).partition(|w| w.starts_with(|x: char| x.is_ascii_digit()));
        let family = words.join(" ");
        if best.iter().any(|(f, _)| *f == family.to_lowercase()) {
            continue;
        }
        let short = [vec![family.as_str()], version].concat().join(" ");
        let mut one = json!({"id": c["id"], "name": short.trim(), "efforts": c["efforts"]});
        if c["finish"] == true {
            one["finish"] = json!(true);
        }
        best.push((family.to_lowercase(), one));
    }
    if best.len() < 2 {
        return vec![];
    }
    best.into_iter().rev().map(|(_, one)| one).collect()
}

/// 쓸 수 없는 AI 의 까닭 한 줄.
fn off_why(e: &E) -> &'static str {
    match (e.auth(), e.place()) {
        (Auth::Local, _) => pc!("이 PC 의 모델 프로그램이 꺼져 있어요"),
        (_, None) => pc!("이 PC 에 설치되어 있지 않아서 고를 수 없어요"),
        _ => "지금은 연결되지 않아 고를 수 없어요",
    }
}

/// 엔진 줄 하나에 고를 모델과, 쉬거나 못 쓰는 까닭을 붙인다. 모델 목록은 프로그램에 물어보느라 몇 초 걸릴 수 있다.
pub fn decorate(app: &A, e: &E, row: &mut Value) {
    if let Some(until) = resting(app, e.name()) {
        row["rest"] = json!(format!("사용량을 모두 써서 대기 중이에요 · {}에 풀려요", when_ko(until)));
        row["rest_until"] = json!(until as i64);
    }
    if row["ok"] != true {
        row["off_why"] = json!(off_why(e));
        return;
    }
    let tired = resting_models(app, e.name());
    let mut models = e.models();
    models.extend(menu::own(app, e.name()).into_iter().filter(|m| !models.contains(m)).collect::<Vec<_>>());
    models.retain(|m| (e.kind() != "openai" || menu::writes(m)) && !tired.iter().any(|(t, _)| m.contains(t.as_str())));
    row["choices"] = json!(match e.kind() {
        "claude_code" => claude(&models),
        "agy" => gemini(&models),
        "codex" => codex(&models),
        _ => local(&models, e.auth() == Auth::Local),
    });
    for c in row["choices"].as_array_mut().into_iter().flatten() {
        if finishes(st(&c["id"])) {
            c["finish"] = json!(true);
        }
    }
    row["ladder"] = json!(ladder(row["choices"].as_array().map_or(&[], Vec::as_slice)));
    row["models"] = json!(models);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::util::*;

    #[test]
    fn gemma_is_the_only_chat_model_in_a_mixed_library() {
        let ids = ["phonon-40m-multilingual", "text-embedding-embeddinggemma-300m-qat", "text-embedding-nomic-embed-text-v1.5", "google/gemma-4-26b-a4b"];
        let choices = local(&ids.map(String::from), true);
        assert_eq!(choices.len(), 1);
        assert_eq!(choices[0]["id"], ids[3]);
        assert!(ladder(&choices).is_empty());
        for id in ["gradium/Phonon-31m-en", "test/Qwen3-TTS-12Hz", "whisper-large-v3", "bge-reranker-v2"] {
            assert!(!menu::writes(id), "{id}");
        }
        for id in ["smollm2-360m-instruct", "qwen2-audio-7b-instruct", "chat-ttsish", "gpt-4o-audio-preview"] {
            assert!(menu::writes(id), "{id}");
        }
    }

    #[test]
    fn gemini_names_are_gathered_by_family() {
        let list: Vec<String> = ["gemini-3-hydrogen-high", "gemini-3-neon-low", "gemini-3-neon-high", "claude-x"].map(String::from).to_vec();
        let got = gemini(&list);
        assert_eq!(
            got[0],
            json!({"id": "gemini-3-neon", "name": "Neon 3", "title": "가장 똑똑하게", "note": "생각이 많은 일·코드에", "efforts": ["low", "high"]})
        );
        assert_eq!((got.len(), &got[1]["name"]), (2, &json!("Hydrogen 3")));
    }

    #[test]
    fn the_slider_goes_from_light_to_strong_one_model_a_family() {
        let names = |list: &[&str]| -> Vec<String> {
            let choices: Vec<Value> = list.iter().map(|n| choice(n, n, "", "", vec![])).collect();
            ladder(&choices).iter().map(|c| st(&c["name"]).to_string()).collect()
        };
        assert_eq!(
            names(&["GPT-6.3-Astra", "GPT-6.2-Astra", "GPT-6.2-Sol", "GPT-6.1 Terra", "GPT-6-Luna", "GPT-5.6-Luna"]),
            ["Luna 6", "Terra 6.1", "Sol 6.2", "Astra 6.3"]
        );
        assert_eq!(names(&["Fable", "Opus", "Sonnet", "Haiku"]), ["Haiku", "Sonnet", "Opus", "Fable"]);
        assert!(names(&["Gemma"]).is_empty());
    }

    #[test]
    fn a_time_is_said_in_words() {
        let nine = midnight(now()) + 9.0 * 3600.0;
        assert_eq!(when_ko(nine), "오늘 오전 9시");
        assert_eq!(when_ko(midnight(now()) + 86400.0 + 15.5 * 3600.0), "내일 오후 3시 30분");
    }
}
