//! 고른 까닭을 말하는 데 쓰는 조사와 문장 조각(server/route.py 의 _ga·_ro·WHY).
use regex::Regex;
use std::sync::LazyLock;

/// 마지막 소리의 받침: 0 없음, 1 있음, 2 ㄹ. 영어와 숫자는 읽는 소리대로 본다(Neon 네온 1, Sol 솔 2, Opus 오푸스 0, 5.6 육 1).
fn batchim(word: &str) -> u8 {
    static RIEUL: LazyLock<Regex> = LazyLock::new(|| Regex::new("[a-z]l$|le$").unwrap());
    static CLOSED: LazyLock<Regex> = LazyLock::new(|| Regex::new("[a-z][nm]e?$|ng$|[aeiou][ckpbt]$").unwrap());
    let w = word.trim_end();
    match w.chars().last() {
        Some(c) if ('가'..='힣').contains(&c) => match (c as u32 - 0xAC00) % 28 {
            0 => 0,
            8 => 2,
            _ => 1,
        },
        Some('0' | '3' | '6') => 1,
        Some('1' | '7' | '8') => 2,
        _ if RIEUL.is_match(w) => 2,
        _ => CLOSED.is_match(w) as u8,
    }
}

/// "클로드가", "로컬이"
pub fn ga(w: &str) -> String {
    format!("{w}{}", if batchim(w) > 0 { "이" } else { "가" })
}

/// 영어 낱말 뒤의 조사는 띄우고 한글 뒤는 붙인다.
fn apart(w: &str, josa: &str) -> String {
    let korean = w.trim_end().chars().last().is_some_and(|c| ('가'..='힣').contains(&c));
    format!("{}{}{josa}", w.trim_end(), if korean { "" } else { " " })
}

/// "Gemini 가", "로컬 모델이"
pub fn ga_apart(w: &str) -> String {
    apart(w, if batchim(w) > 0 { "이" } else { "가" })
}

/// "Gemini 는", "로컬 모델은"
pub fn neun_apart(w: &str) -> String {
    apart(w, if batchim(w) > 0 { "은" } else { "는" })
}

/// "Claude로", "모델로", "높음으로"
pub fn ro(w: &str) -> String {
    format!("{w}{}", if batchim(w) == 1 { "으로" } else { "로" })
}

/// "…(이)라 OO에게 맡겼어요" 의 앞부분. 모르는 종류면 None.
pub fn why(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "research" => "찾아보고 조사하는 일이라",
        "longread" => "긴 자료를 읽고 정리하는 일이라",
        "media" => "그림·영상·음성을 다루는 일이라",
        "code" => "코드를 만들고 고치는 일이라",
        "write" => "글을 공들여 쓰는 일이라",
        "files" => pc!("PC 의 파일과 연결된 도구를 다루는 일이라"),
        "think" => "깊이 따져 봐야 하는 일이라",
        "simple" => "가볍게 끝나는 일이라",
        "big" => "여러 단계로 오래 걸리는 일이라",
        _ => return None,
    })
}

/// 화면에 보일 특기 이름.
pub fn trait_name(kind: &str) -> &'static str {
    match kind {
        "research" => "찾아보고 조사하기",
        "longread" => "긴 자료 읽기",
        "media" => "그림·영상·음성",
        "code" => "코드",
        "write" => "글쓰기",
        "files" => pc!("PC 파일·도구 다루기"),
        "think" => "깊이 따지기",
        "simple" => "가벼운 일",
        "big" => "오래 걸리는 큰 일",
        _ => "",
    }
}

/// 고르지 않고 정해진 경우의 한 줄. extra 는 밀려난 AI 의 이름이나 까닭의 앞부분.
pub fn fixed(how: &str, label: &str, extra: &str) -> String {
    let to = format!("{label}에게");
    match how {
        "named" => format!("{} 하라고 하셔서 {to} 맡겼어요.", ro(label)),
        "resume" => format!("하던 대화를 이어서 {} 해요.", ga(label)),
        "local" => format!("이 분류는 내 컴퓨터 안에서만 하기로 해서 {to} 맡겼어요."),
        "wait" => format!("맡을 수 있는 AI가 모두 한도에 도달해 {to} 다시 맡겨요."),
        "cool" => format!("가장 알맞은 {} 한도에 도달해 {to} 맡겼어요.", ga(extra)),
        "chosen_rest" => format!("직접 고르신 {} 지금 쓸 수 없어서 {to} 대신 맡겼어요.", ga(extra)),
        "hands" => format!("화면을 직접 누르는 일이라 {to} 맡겼어요."),
        "handoff" => format!("{extra} {} 이어받았어요.", ga(label)),
        "short" => format!("{extra} 남은 한도로는 끝까지 하기 어려워서 {to} 맡겼어요."),
        "finish" => format!("완주는 고성능 모델만 맡을 수 있어 {to} 맡겼어요."),
        "review" => format!("만든 AI 와 다른 AI 가 보도록 {to} 검토를 맡겼어요."),
        _ => format!("직접 고르셔서 {to} 맡겼어요."),
    }
}
