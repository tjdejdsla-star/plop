//! AI 와 모델의 이름표. 고르는 일은 pick(분배표)이 하고, 여기는 이름을 사람 말로 바꾸기만 한다.
use crate::store::Row;
use crate::util::*;
use regex::Regex;
use serde_json::{json, Value};
use std::sync::LazyLock;

/// 어느 집안의 AI 인가: claude · gemini · codex · local · tool(모름)
pub fn family(engine: &str, model: &str) -> &'static str {
    let e = format!("{engine} {model}").to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| e.contains(w));
    match () {
        _ if has(&["claude", "opus", "sonnet", "haiku", "fable", "클로드"]) => "claude",
        _ if has(&["agy", "gemini", "제미나이"]) => "gemini",
        _ if has(&["codex", "gpt", "openai"]) => "codex",
        _ if e.trim().is_empty() => "tool",
        _ => "local",
    }
}

/// Codex 가 말하는 모델 이름을 화면에 보일 글로: gpt-5 → GPT-5
pub fn codex_label(model: &str) -> String {
    let m = model.trim();
    if m.is_empty() || m.eq_ignore_ascii_case("codex") {
        return "모델 미확인".into();
    }
    match m.get(..4) {
        Some(p) if p.eq_ignore_ascii_case("gpt-") => format!("GPT-{}", &m[4..]),
        _ => m.to_string(),
    }
}

pub fn valid_model(name: &str) -> bool {
    static OK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[A-Za-z0-9][A-Za-z0-9._:/+-]{0,119}$").unwrap());
    !["auto", "default", "codex"].contains(&name.to_lowercase().as_str()) && OK.is_match(name)
}

pub fn label(engine: &str, model: &str) -> String {
    let f = family(engine, model);
    if f == "codex" && !model.is_empty() {
        return codex_label(model);
    }
    const NAMES: [(&str, &str); 12] = [
        ("opus", "Opus"),
        ("sonnet", "Sonnet"),
        ("haiku", "Haiku"),
        ("fable", "Fable"),
        ("argon", "Gemini Argon"),
        ("carbon", "Gemini Carbon"),
        ("neon", "Gemini Neon"),
        ("helium", "Gemini Helium"),
        ("hydrogen", "Gemini Hydrogen"),
        ("flash", "Gemini Flash"),
        ("gemma", "Gemma"),
        ("qwen", "Qwen"),
    ];
    let m = model.to_lowercase();
    if let Some((_, l)) = NAMES.iter().find(|(w, _)| m.contains(w)) {
        return l.to_string();
    }
    match f {
        "claude" => "Claude",
        "gemini" => "Gemini",
        "codex" => "Codex",
        "local" => pc!("내 PC AI"),
        _ => "",
    }
    .into()
}

/// 고른 까닭과 이름표에 쓰는 짧은 이름: claude-opus-4 → Opus, gemini-4-hydrogen-low → Hydrogen. 모르는 모델이면 빈 글.
pub fn short(model: &str) -> &'static str {
    const NAMES: [(&str, &str); 12] = [
        ("flash", "Flash"),
        ("orchestrator", "Orchestrator"),
        ("gemma", "Gemma"),
        ("fable", "Fable"),
        ("opus", "Opus"),
        ("sonnet", "Sonnet"),
        ("haiku", "Haiku"),
        ("neon", "Neon"),
        ("argon", "Argon"),
        ("carbon", "Carbon"),
        ("helium", "Helium"),
        ("hydrogen", "Hydrogen"),
    ];
    let m = model.to_lowercase();
    NAMES.iter().find(|(k, _)| m.contains(k)).map(|x| x.1).unwrap_or("")
}

pub fn effort_label(effort: &str) -> &'static str {
    match effort {
        "low" => "낮음",
        "medium" => "보통",
        "high" => "높음",
        "xhigh" => "아주 높음",
        "max" => "최대",
        _ => "",
    }
}

/// 이 일을 맡은(맡을) AI. 다른 AI 가 이어받은 일에는 앞 모델을 붙이지 않는다. 모르면 빈 객체.
pub fn display_pick(j: &Row) -> Value {
    let mut pick = j.json("pick");
    if !pick.is_object() {
        pick = json!({});
    }
    let engine = j.os("engine").or(pick["engine"].as_str()).unwrap_or("").to_string();
    let was_codex = st(&pick["engine"]).to_lowercase().contains("codex");
    if !engine.to_lowercase().contains("codex") {
        return if was_codex { json!({"engine": engine}) } else { pick };
    }
    if truthy(&pick["engine"]) && pick["engine"] != engine {
        pick = json!({});
    }
    let model = [j.s("model"), st(&pick["model"])].into_iter().find(|m| valid_model(m)).map(String::from);
    pick["engine"] = json!(engine);
    if !truthy(&pick["label"]) {
        pick["label"] = json!("Codex");
    }
    match model {
        Some(m) => {
            pick["model_label"] = json!(codex_label(&m));
            pick["model"] = json!(m);
        }
        None if !truthy(&pick["model_label"]) || pick["model_label"] == "Codex" => pick["model_label"] = json!("모델 미확인"),
        None => {}
    }
    pick
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names() {
        assert_eq!(label("claude", "claude-opus-5-6"), "Opus");
        assert_eq!(label("codex", "gpt-5.6-codex"), "GPT-5.6-codex");
        assert_eq!(label("local", ""), pc!("내 PC AI"));
        assert_eq!(family("agy", ""), "gemini");
        assert!(!valid_model("auto"));
    }
}
