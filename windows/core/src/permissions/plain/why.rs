//! 카드의 까닭과, 이름표를 단 줄들. 까닭은 AI 의 말이고 이름표 줄은 plop 이 읽은 것이라 서로 섞지 않는다.
use super::*;

/// 보내는 곳이나 내용이 명령에 적혀 있지 않을 때
pub const UNSEEN: &str = "명령만 봐서는 알 수 없어요";

/// AI 가 적은 설명을 한 줄로. 이름으로 끝나는 글에는 마침표를 붙이지 않는다. 한국어 화면에 영어 설명은 싣지 않는다.
pub fn said(say: &str) -> String {
    let s = clip(&one_line(say), 120);
    if crate::i18n::home() == "ko" && !crate::i18n::shape::has_hangul(&s) {
        return String::new();
    }
    let bare = s.trim_end_matches('.');
    if let Some(aim) = bare.strip_suffix('요').unwrap_or(bare).strip_suffix("려고") {
        return [aim, "려고", " 해요."].concat();
    }
    let end = if bare.ends_with(['요', '다']) { "." } else { "" };
    format!("{bare}{end}")
}

fn at_step(step: &str) -> String {
    format!("'{step}' 단계에서 요청했어요.")
}

fn at_work(title: &str) -> String {
    format!("'{title}' 작업 중에 요청했어요.")
}

fn intended(step: &str) -> String {
    format!("'{step}' 단계에서 하려던 일이에요.")
}

/// 설명을 적지 않는 도구의 까닭: 일이 지금 하는 단계, 없으면 일의 이름. 꼭 필요한 동작이라고 단정하지는 않는다.
pub fn doing(job: Option<&Row>) -> String {
    let Some(j) = job else { return String::new() };
    match (step(j), named(j.s("title"))) {
        (step, _) if !step.is_empty() => at_step(&step),
        (_, title) if !title.is_empty() => at_work(&title),
        _ => String::new(),
    }
}

/// 작은따옴표 안에 넣을 이름.
pub fn named(t: &str) -> String {
    crate::threads::text::step_name(t).trim().replace('\'', "’")
}

fn step(j: &Row) -> String {
    let plan = crate::store::plan_of(j);
    let now = crate::store::progress_steps(&plan).find(|p| p["s"] == "c");
    now.map(|p| named(st(&p["t"]))).unwrap_or_default()
}

/// 일이 끝난 뒤에 볼 카드의 이유. 그때는 하는 중이 아니라 하려던 것이다.
pub fn meant(say: &str, job: &Row) -> String {
    let step = step(job);
    or(said(say), &if step.is_empty() { step } else { intended(&step) })
}

/// 물음과 같은 동작을 이유로 되풀이하지 않는다. 새 정보가 든 단계나 설명은 남긴다.
pub fn purpose<'a>(question: &str, why: &'a str, line: &str) -> &'a str {
    let why = why.trim().strip_prefix("이유: ").unwrap_or(why.trim());
    if why.is_empty() || why == question || line.lines().any(|row| row == why) {
        return "";
    }
    let name = why
        .strip_prefix('\'')
        .and_then(|s| s.split_once('\''))
        .map(|(n, _)| n)
        .filter(|n| why == at_step(n) || why == at_work(n) || why == intended(n))
        .unwrap_or(why);
    let base = if question.ends_with("메일을 보낼까요?") { "메일을 보내도 될까요?" } else { question };
    let aim = name.trim_end_matches('.').strip_suffix(" 해요").and_then(|a| a.strip_suffix("려고"));
    if name.replace(" 쓰고 보내기", " 보내기") == noun(base) || aim.is_some_and(|a| stem(base).is_some_and(|s| a == s || a == format!("{s}으"))) {
        return "";
    }
    why
}

/// 카드의 이유 한 줄: 적어 둔 까닭, 없으면 지금 하는 단계.
pub fn reason(say: &str, job: Option<&Row>) -> String {
    or(said(say), &doing(job))
}

/// 이름표를 단 줄들과 마지막 한마디. 값이 빈 줄은 뺀다. 한 칸은 한 줄이라, 값 속의 줄바꿈이 다른 이름표로 읽히지 않는다.
pub fn rows(named: &[(&str, &str)], last: &str) -> String {
    debug_assert!(named.iter().all(|(k, _)| role(k).is_some()), "{named:?}");
    let mut lines: Vec<String> = named.iter().map(|(k, v)| (k, one_line(v))).filter(|(_, v)| !v.is_empty()).map(|(k, v)| format!("{k}: {v}")).collect();
    lines.push(last.into());
    stack(&lines)
}

/// 빈 줄을 빼고 줄을 바꿔 잇는다.
pub fn stack(lines: &[String]) -> String {
    lines.iter().map(|l| l.trim()).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n")
}

/// 사람에게 하는 말이 드는 칸의 이름
pub const SPOKEN: [&str; 7] = ["text", "message", "body", "content", "prompt", "question", "query"];

/// 카드에 옮겨 적는 글의 길이
pub const SEEN: usize = 50;

/// 메일이나 메시지의 본문은 'name=...'처럼 보여도 사람이 쓴 그대로 둔다.
pub fn quote(text: &str) -> String {
    let all = one_line(&crate::store::scrub(text, 0));
    if all.is_empty() {
        return all;
    }
    let n = all.chars().count();
    if n <= SEEN {
        return format!("\"{all}\"");
    }
    let short = clip(&all, SEEN);
    format!("\"{}…\" (모두 {n}자)", short.trim_end_matches('…'))
}

/// 폼과 묶음 자료에서만 항목 이름을 풀어 쓴다. 따옴표 안에는 보내는 글만 둔다.
pub fn letter<S: AsRef<str>>(parts: &[S]) -> String {
    let mut fields = vec![];
    let text = parts.iter().map(|p| flat(p.as_ref(), &mut fields)).filter(|p| !p.trim().is_empty()).collect::<Vec<_>>().join(", ");
    let note = quote(&text);
    let fields = cut(&one_line(&crate::store::scrub(&fields.join(", "), 0)), SEEN);
    [note, fields].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", ")
}

fn flat(text: &str, fields: &mut Vec<String>) -> String {
    static PAIRS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[\w.\[\]-]+=[^&]*(?:&[\w.\[\]-]+=[^&]*)*$").unwrap());
    fn walk(name: &str, v: &Value, add: &mut dyn FnMut(&str, &str)) {
        match v {
            Value::Object(m) => m.iter().for_each(|(k, v)| walk(k, v, add)),
            Value::Array(all) => all.iter().for_each(|v| walk(name, v, add)),
            Value::String(s) => add(name, s),
            v => add(name, &v.to_string()),
        }
    }
    let (mut said, mut rest) = (vec![], vec![]);
    let mut add = |name: &str, v: &str| {
        let label = match name {
            _ if name.is_empty() || SPOKEN.contains(&name) => return said.push(v.to_string()),
            "count" | "qty" | "quantity" => "수량",
            "name" => "이름",
            "city" => "도시",
            "date" => "날짜",
            "title" | "subject" => "제목",
            "model" => "모델",
            "role" => "역할",
            "max_tokens" | "max_output_tokens" => "답변 길이 제한",
            _ => return rest.push(format!("{name}: {v}")),
        };
        fields.push(format!("{label}: {v}"));
    };
    match serde_json::from_str::<Value>(text) {
        Ok(v @ (Value::Object(_) | Value::Array(_))) => walk("", &v, &mut add),
        _ if PAIRS.is_match(text) => text.split('&').filter_map(|p| p.split_once('=')).for_each(|(k, v)| add(k, &from_url(v))),
        _ => return text.into(),
    }
    said.append(&mut rest);
    said.join(", ")
}
