//! 화면에 나갈 글 다듬기: 경로·명령·마크다운이 새지 않게 하고, 진행 기록에서 "과정"을 뽑는다(server/flow.py plain, dispatch.py job_process).
use crate::store::Row;
use crate::util::*;
use serde_json::Value;

macro_rules! rx {
    ($name:ident, $re:expr) => {
        static $name: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| regex::Regex::new($re).expect("고정 정규식"));
    };
}
pub(crate) use rx;

rx!(REFS, r"\n\n\[사용자가 @ 로 가리킨 것\](\n(- |  ).*)+");
rx!(PLOP_JOSA, r"플롭([가-힣])");
rx!(MD_LINK, r"\[([^\]]+)\]\([^)]*\)");
rx!(MD_MARK, r"(?m)(\*\*|__|`+|^#{1,6}\s+|^\s*[-*•]\s+|^\s*>\s?)");
rx!(
    OUTER_PATH,
    r#"(?:file://\S+|(?:/Users/|/home/|/Volumes/|/tmp/|/var/|/etc/|/opt/|/Library/|/Applications/|/System/|~/|\.\./|\./|\b[A-Za-z]:[\\/])[^\s"'`<>()]+)"#
);
rx!(
    OUTER_CMD,
    r"^(?:sudo\s+)?(?:ls|cd|cat|head|tail|grep|egrep|fgrep|rg|find|git|python3?|bash|sh|zsh|cp|mv|rm|mkdir|touch|sed|awk|curl|wget|swift|xcodebuild|npm|npx|node|sqlite3|ps|kill|chmod|chown|env|export|echo|wc|sort|uniq|cut|tr|xargs|open|plutil|defaults|osascript|powershell|pwsh|cmd|dir|type|copy|del|Get-\w+|Set-\w+|for\s+\w+\s+in)\b"
);
rx!(HAS_KO, r"[가-힣]");
rx!(CODEISH, r"[/\\=|;$`]");
rx!(FILE_PATH, r"\S*/\S*\.[A-Za-z0-9]{1,8}(으로|[을를이가은는과와])?(\s|$)");
rx!(FOLDER_PATH, r"[^\s/]*(?:/[^\s/]*){2,}");
rx!(ONLY_FILE, r"^(?:[^·:]*/[^/·:]*|\S+)\.[A-Za-z0-9]{1,8}$");
rx!(ONLY_TOOL, r"^[A-Za-z][A-Za-z0-9_-]*$");
rx!(
    NOTE_NOISE,
    r"무엇을 누르는지 알 수 없음|화면을 누르는 코드가 있음|^지금은 하지 않음|^마지막에 (?:여쭐|확인할) 것|^검토 AI\s*:|연결해 둔 도구|를 쓰려고 해요 \(|^연결된 도구 '[^']*' 쓰기|^서버가 다시 켜져서|^plop 이 다시 켜졌지만|^못 한 것|^결과를 놓고|^뒤에 들어온 일|^올리기를|^올려도 되는지|^검토 중에는 하지 않음"
);
rx!(
    NOTE_HEAD,
    r"^(?:자동 허용|기억한 허락|이 일 동안 허용|마지막 확인에서 이번만 허[락용]|사람이 [^:]*이번만 허용[^:]*|Super\s*:\s*Auto 였으면 막혔을 것|모두 맡기기|허용함|허용|허락받음|허락)\s*:\s*(?:안전선\s*:\s*)?"
);
// "크기를 재"처럼 움직임이 아니라 이름으로 끝나는 말
rx!(NOUN, r"(?:크|이야|여|거|일|계|용|분|단|장|무|향|온|공|전|초|후|경|동|인|연)$");
// 줄 끝에 붙은 차례 표시: (1/3)
rx!(COUNT, r"\s*\(\d+/\d+\)$");
// "표지를 고치기"의 토씨. 토씨 앞 글자의 받침이 맞을 때만 뗀다
rx!(OBJECT, r"^(.*\S)([을를]) (\S+)$");
rx!(PLACE_TAG, r"\(프로젝트:\s*([^)\n]{1,40})\)\s*$");
rx!(BRIEF, r"\n\n(?:아래 구분선 안은 바깥에서 들어온 글이에요|\[첨부\]|\[지금 대화 중인 줄|\[갈라 나온 줄의 맥락|\[터미널 (?:Claude|Codex) 에서 하던 대화)");
rx!(REFERENCE, r"(?s)\s*(?:\(참고 자료:|\n\[참고 메모 ).*$");

/// 이어서 시킨 차례가 시작됐다는 기록. 과정은 그 뒤의 것만 보인다.
const NOTE_ROUND: [&str; 5] =
    ["결과를 놓고 한 대화에서 이어서 시켰어요", "뒤에 들어온 일", "올리기를 허락받아", "올리기를 허용해서", "서버가 다시 켜져서 이 일을 처음부터"];
const EDGE: &[char] = &[' ', '·', ':', '-', '|'];

/// 화면 글의 '플롭' → 'plop'(뒤에 조사가 붙으면 띄운다).
pub fn plop_word(s: &str) -> String {
    PLOP_JOSA.replace_all(s, "plop $1").replace("플롭", "plop")
}

/// 선택 직후에는 choice::followup_text가 임시 단계와 차례의 이름이다.
pub(super) fn choice_title(line: &str) -> Option<&'static str> {
    line.starts_with("작업 중에 물었던 '").then_some("답에 맞춰 이어 하기")
}

/// 계획에 적힌 단계는 진행 목록과 권한 카드에서 같은 이름으로 부른다.
pub(crate) fn step_name(text: &str) -> String {
    let line = one_line(text);
    if let Some(title) = choice_title(&line) {
        return title.into();
    }
    fit(crate::permissions::recorded_tool(&line).map(String::from).unwrap_or(line))
}

/// 마크다운 기호와 경로를 떼고 한 줄로. n 이 있으면 그만큼까지.
pub fn plain(s: &str, n: Option<usize>) -> String {
    let t = plop_word(s);
    let t = MD_LINK.replace_all(&t, "$1");
    let t = MD_MARK.replace_all(&t, "");
    let t = one_line(&OUTER_PATH.replace_all(&t, ""));
    let t = t.trim_matches(EDGE);
    match n {
        Some(n) => cut(t, n),
        None => t.to_string(),
    }
}

/// 사람이 한 말만. 뒤에 붙인, 일하는 AI 에게만 주는 글은 뗀다.
fn own(raw: &str) -> &str {
    BRIEF.find(raw).map_or(raw, |m| &raw[..m.start()])
}

/// 일을 맡긴 말. 첨부·붙임·참고 자료·프로젝트 표시는 뗀다.
pub fn asked(raw: &str) -> String {
    let s = own(raw).split("\n\n[붙임").next().unwrap_or("");
    let s = REFERENCE.replace(s, "");
    PLACE_TAG.replace(s.trim_end(), "").trim().into()
}

/// 위의 말을 짧게. 다른 일이 보낸 말이면 어느 일인지 적은 표시도 뗀다.
pub fn ask_text(raw: &str) -> String {
    head(super::handed::bare(&asked(raw)), 400)
}

/// 글 끝에 적은 프로젝트 이름: "고쳐 줘 (프로젝트: 여행)" → 여행
pub fn tag_of(text: &str) -> Option<String> {
    let said = text.split("\n\n[첨부]").next().unwrap_or("").trim_end();
    PLACE_TAG.captures(said).map(|c| c[1].trim().to_string())
}

/// 말풍선에 보일 글. 붙인 것만 보냈으면 그렇다고 적는다.
pub fn bubble(text: &str) -> String {
    let text = &*REFS.replace(text, ""); // @ 로 가리킨 것은 AI 만 읽는다
    let out = PLACE_TAG.replace(own(text).trim_end(), "").trim_end().to_string();
    if out.is_empty() && text.contains("\n\n[첨부]") {
        return "첨부한 파일을 보냈어요".into();
    }
    out
}

/// 파일 주소나 터미널 명령이 드러나는 글은 거른다. 남는 것이 없으면 빈 글.
pub fn clean_note(text: &str) -> String {
    let t = text.trim();
    if [&OUTER_CMD, &ONLY_FILE, &ONLY_TOOL].iter().any(|re| re.is_match(t)) || t.is_empty() {
        return String::new();
    }
    let t = OUTER_PATH.replace_all(t, "");
    let t = FILE_PATH.replace_all(&t, |c: &regex::Captures<'_>| {
        let tail = match c.get(1).map_or("", |m| m.as_str()) {
            "을" | "를" => "을",
            "이" | "가" => "이",
            "은" | "는" => "은",
            "과" | "와" => "과",
            "" => "",
            _ => "로",
        };
        format!("파일{tail}{}", &c[2])
    });
    // "읽기/쓰기/지우기"는 주소가 아니다
    let t = FOLDER_PATH.replace_all(&t, |c: &regex::Captures<'_>| if c[0].contains(|c: char| c.is_ascii_alphabetic()) { "" } else { &c[0] }.to_string());
    let t = one_line(&t);
    let t = t.replace("()", "");
    let t = t.trim_matches(|c: char| " ·:-|,;".contains(c));
    let t = if t.matches('(').count() == t.matches(')').count() { t } else { t.trim_matches(['(', ')', ' ']) };
    if t.is_empty() || OUTER_CMD.is_match(t) || (!HAS_KO.is_match(t) && CODEISH.is_match(t)) {
        return String::new();
    }
    t.to_string()
}

/// "앱 위치를 읽으려고" → "앱 위치를 읽". 하려는 일을 적은 글이 아니면 None.
fn root(t: &str) -> Option<String> {
    let t = t.trim_end_matches('.');
    let t = [" 해요", " 합니다", "요"].iter().find_map(|end| t.strip_suffix(end)).unwrap_or(t);
    t.strip_suffix("려고").map(root_of)
}

/// "표지를 고치기" → "표지 고치기". 마을, 노을처럼 토씨가 아닌 것은 그대로 둔다.
fn titled(name: String) -> String {
    let Some(c) = OBJECT.captures(&name) else { return name };
    let before = c[1].chars().next_back().unwrap_or(' ');
    let fits = match before {
        '가'..='힣' => ((before as u32 - 0xAC00) % 28 != 0) == (&c[2] == "을"),
        _ => true,
    };
    if fits {
        format!("{} {}", &c[1], &c[3])
    } else {
        name
    }
}

/// "앱 위치를 읽" → "앱 위치를 읽는 중". 받침 ㄹ 은 떨어진다: 만들 → 만드는
pub(crate) fn going(root: &str) -> String {
    let last = root.chars().next_back().filter(|c| (*c as u32).wrapping_sub(0xAC00) % 28 == 8);
    let short = last.and_then(|c| Some(format!("{}{}", &root[..root.len() - c.len_utf8()], char::from_u32(c as u32 - 8)?)));
    format!("{}는 중", short.as_deref().unwrap_or(root))
}

/// "-려고" 앞에서 바뀐 줄기를 되돌린다: 읽으 → 읽, 들으 → 듣, 지으 → 짓, 도우 → 돕
fn root_of(stem: &str) -> String {
    let with = |s: &str, turn: fn(u32) -> u32| {
        let last = s.chars().next_back().and_then(|c| char::from_u32(turn(c as u32)));
        last.map(|c| format!("{}{c}", &s[..s.len() - c.len_utf8()]))
    };
    let ends = |s: &str, list: &str| s.chars().next_back().is_some_and(|c| list.contains(c));
    let back = if let Some(s) = stem.strip_suffix('으') {
        match s.chars().next_back().map(|c| (c as u32).wrapping_sub(0xAC00) % 28) {
            Some(8) => with(s, |c| c - 1), // 받침 ㄹ 뒤의 "으"는 ㄷ 이 바뀐 것뿐이다
            Some(0) if ends(s, "지이나부그저") => with(s, |c| c + 19),
            Some(1..) if jong(s) => Some(s.into()),
            _ => None,
        }
    } else {
        stem.strip_suffix('우').filter(|s| ends(s, "도구누주")).and_then(|s| with(s, |c| c + 17))
    };
    back.unwrap_or_else(|| stem.into())
}

/// 저장된 예전 허용 기록만 화면에서 바꾼다. 대화나 직접 쓴 설명의 같은 단어는 그대로 둔다.
fn tool_note(t: &str) -> Option<&'static str> {
    let act = match NOTE_HEAD.find(t) {
        Some(head) => &t[head.end()..],
        None if t.starts_with("연결된 도구 '") => t,
        None => return None,
    };
    let act = act.split(" · ").next()?.trim();
    crate::permissions::recorded_tool(&COUNT.replace(act, ""))
}

pub(crate) fn display_note(t: &str) -> &str {
    tool_note(t.trim()).unwrap_or(t)
}

/// 기록 한 줄을 사람의 말로: (한 일의 이름, 지금 하고 있을 때의 말). 보일 것이 없으면 None.
fn told(note: &str) -> Option<(String, String)> {
    let t = note.trim();
    if let Some(step) = tool_note(t) {
        return Some((step.into(), going(step.strip_suffix('기')?)));
    }
    if t.is_empty() || NOTE_NOISE.is_match(t) {
        return None;
    }
    let act = NOTE_HEAD.replace(t, "");
    let own = act.len() < t.len(); // AI 가 하려는 일을 적은 줄. 그 밖은 한 말 그대로 둔다
    let t = act.split(" · ").next().unwrap_or("").trim();
    let t = &*COUNT.replace(t, "");
    let clean = |t: &str| Some(clean_note(t)).filter(|t| !t.is_empty());
    let stem = root(t).or_else(|| t.strip_suffix('기').filter(|r| own && !NOUN.is_match(r)).map(String::from));
    let (name, now) = match stem {
        Some(r) => (titled(clean(&format!("{r}기"))?), clean(&going(&r))?),
        None if own && (t.ends_with("실행") || t.ends_with("설치")) => (clean(t)?, format!("{} 중", clean(t)?)),
        None => (clean(t)?, clean(t)?),
    };
    Some((name, now))
}

/// 목록과 아이폰에 놓을 길이로 줄인 말.
fn fit(t: String) -> String {
    if t.chars().count() <= 60 {
        t
    } else {
        format!("{}…", head(&t, 58).trim_end())
    }
}

/// 이번 차례의 기록들.
fn round(j: &Row) -> Vec<String> {
    let notes = j.json("notes");
    let notes: Vec<&str> = notes.as_array().into_iter().flatten().map(|x| st(&x["t"])).collect();
    let start = notes.iter().rposition(|t| NOTE_ROUND.iter().any(|r| t.starts_with(r))).map_or(0, |i| i + 1);
    notes[start..].iter().map(|t| t.to_string()).collect()
}

/// 일의 진행 기록에서 뽑은 과정(뒤에서 n 줄).
pub fn process(j: &Row, n: usize) -> Vec<String> {
    let mut out: Vec<String> = round(j).iter().filter_map(|t| Some(fit(told(t)?.0))).collect();
    out.dedup();
    let from = out.len().saturating_sub(n);
    out.split_off(from)
}

/// 지금 하는 것 한 줄: "글꼴을 확인하는 중".
pub fn doing(j: &Row) -> Option<String> {
    newest(j).map(fit)
}

fn newest(j: &Row) -> Option<String> {
    round(j).iter().rev().find_map(|t| Some(told(t)?.1))
}

/// 줄여서 보낸 말(line)의 줄이지 않은 글. 자리가 넉넉한 화면이 대신 보인다. 줄이지 않았으면 None.
pub fn whole(j: &Row, line: &str) -> Option<String> {
    newest(j).filter(|t| t != line && fit(t.clone()) == line)
}

/// 펼쳐 보는 단계 기록에서 파일 주소와 허용 표시를 걷는다. 보일 말이 남지 않는 줄은 뺀다. 줄인 줄에는 줄이지 않은 글(full)을 붙인다.
pub fn tidy_notes(notes: &mut Value) {
    let Some(all) = notes.as_array_mut() else { return };
    all.retain_mut(|n| {
        let t = st(&n["t"]).trim();
        if !NOTE_HEAD.is_match(t) && !t.starts_with("연결된 도구 '") {
            return true;
        }
        let Some((name, _)) = told(t) else { return false };
        let line = fit(name.clone());
        if line != name {
            n["full"] = name.into();
        } else if n.get("full").is_some() && tool_note(t).is_some() {
            if let Some(obj) = n.as_object_mut() {
                obj.remove("full");
            }
        }
        n["t"] = line.into();
        true
    });
    all.dedup_by(|b, a| b["t"] == a["t"]);
}

/// 지난 시간을 사람 말로: 3분 전, 2시간 전, 4일 전
pub fn ago(at: f64) -> String {
    let d = (now() - at).max(0.0);
    match d {
        _ if at <= 0.0 => String::new(),
        d if d < 3600.0 => format!("{}분 전", ((d / 60.0) as i64).max(1)),
        d if d < 86400.0 => format!("{}시간 전", (d / 3600.0) as i64),
        d => format!("{}일 전", (d / 86400.0) as i64),
    }
}

/// 걸린 시간을 사람 말로.
pub fn duration(sec: f64) -> String {
    let sec = sec.max(0.0).floor();
    if sec < 60.0 {
        return "1분 미만".into();
    }
    let m = (sec / 60.0).round_ties_even() as i64;
    if sec / 60.0 < 60.0 {
        return format!("{}분", m.max(1));
    }
    match (m / 60, m % 60) {
        (h, 0) => format!("{h}시간"),
        (h, m) => format!("{h}시간 {m}분"),
    }
}

/// 두 글자씩 묶어 본 겹침(0~1). 같은 말을 다르게 적은 줄을 찾는다.
pub fn overlap(a: &str, b: &str) -> f64 {
    let pairs = |s: &str| -> std::collections::HashSet<(char, char)> {
        let c: Vec<char> = s.chars().filter(|c| c.is_alphanumeric() || *c == '_').collect();
        c.windows(2).map(|w| (w[0], w[1])).collect()
    };
    let (a, b) = (pairs(a), pairs(b));
    if a.is_empty() {
        return 0.0;
    }
    a.intersection(&b).count() as f64 / a.len() as f64
}

/// 이름을 견줄 때 쓰는 꼴: 빈칸 없앤 소문자.
pub fn key(s: &str) -> String {
    s.split_whitespace().collect::<String>().to_lowercase()
}

/// 적어 둔 보고(jobs.report). 없으면 빈 객체.
pub fn report(j: &Row) -> Value {
    match j.json("report") {
        mut v if v.is_object() => {
            crate::result::next::filter_retry(j, &mut v);
            v
        }
        _ => serde_json::json!({}),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn job(notes: &[&str]) -> Row {
        let mut r = Row::default();
        r.set("notes", json!(notes.iter().map(|t| json!({"t": t})).collect::<Vec<_>>()));
        r
    }

    #[test]
    fn a_reason_becomes_the_name_of_a_step() {
        let said = ["읽으려고", "들으려고", "지으려고", "이으려고", "도우려고", "모으려고", "지우려고", "찾아보려고", "만들려고", "화면을 찍어 보려고 해요"];
        let (names, now): (Vec<_>, Vec<_>) = said.iter().map(|t| told(t).unwrap()).unzip();
        assert_eq!(names, ["읽기", "듣기", "짓기", "잇기", "돕기", "모으기", "지우기", "찾아보기", "만들기", "화면을 찍어 보기"]);
        assert_eq!(now, ["읽는 중", "듣는 중", "짓는 중", "잇는 중", "돕는 중", "모으는 중", "지우는 중", "찾아보는 중", "만드는 중", "화면을 찍어 보는 중"]);
    }

    #[test]
    fn a_step_is_a_short_name_and_not_half_a_sentence() {
        for (note, name, now) in [
            ("표가 맞는지 확인하려고요.", "표가 맞는지 확인하기", "표가 맞는지 확인하는 중"),
            ("자동 허용: 앞쪽 스무 줄을 읽으려고 (1/3)", "앞쪽 스무 줄 읽기", "앞쪽 스무 줄을 읽는 중"),
            ("자동 허용: 노을 그리기", "노을 그리기", "노을 그리는 중"),
            ("자동 허용: ‘소풍’을 고치려고", "‘소풍’ 고치기", "‘소풍’을 고치는 중"),
            ("자동 허용: 글꼴(두께) 고르려고", "글꼴(두께) 고르기", "글꼴(두께) 고르는 중"),
        ] {
            assert_eq!(told(note).unwrap(), (name.to_string(), now.to_string()), "{note}");
        }
        assert_eq!(told("검토 중에는 하지 않음: git push origin main"), None);
    }

    #[test]
    fn a_line_cut_for_the_phone_keeps_its_whole_text() {
        let long = "Gemini가 계획을 함께 봤어요: 원문에 적힌 '기조' 자료가 빠져 있어 전체 지시문과 3번 미션, 통과 기준에 넣고 순서도 다시 맞췄어요.";
        let j = job(&[long]);
        let line = doing(&j).unwrap();
        assert!(line.ends_with('…') && line.chars().count() <= 60, "{line}");
        assert_eq!(whole(&j, &line).as_deref(), Some(long));
        assert_eq!(whole(&j, "다른 말…"), None);
        let short = job(&["글꼴이 있는지 보고 있어요."]);
        assert_eq!(whole(&short, &doing(&short).unwrap()), None);
    }

    #[test]
    fn what_is_going_on_never_shows_a_path_or_a_tool() {
        let now = |t: &str| doing(&job(&["글꼴이 있는지 보고 있어요.", t])).unwrap();
        for hidden in [
            "자동 허용: 작업실/projects/card/out/pages/02.html · 이미 있는 파일이면 내용이 바뀝니다.",
            "자동 허용: 작업실/drafts/플롭-7-장보기.md · 고치기 전 내용은 AI 가 알고 있어 되돌릴 수 있어요.",
            "자동 허용: …ibrary/Application Support/plop/run/work-parts/research.md",
            "자동 허용: 02.html",
            "자동 허용: Grep",
            "자동 허용: https://www.example.com/share/a",
            "지금은 하지 않음: 화면을 눌러 보려고",
            "마지막에 여쭐 것: 이 명령 실행하기",
        ] {
            assert_eq!(now(hidden), "글꼴이 있는지 보고 있어요.", "{hidden}");
        }
        assert_eq!(now("자동 허용: 한글 글꼴을 지원하는지 확인하려고"), "한글 글꼴을 지원하는지 확인하는 중");
        assert_eq!(now("자동 허용: 스킬의 사용 조건과 크기 확인하기"), "스킬의 사용 조건과 크기 확인하는 중");
        assert_eq!(now("Super: Auto 였으면 막혔을 것: 안내 문서를 살펴보려고"), "안내 문서를 살펴보는 중");
        assert_eq!(now("이 일 동안 허용: 시험 서버를 끄려고"), "시험 서버를 끄는 중");
        assert_eq!(now("자동 허용: 작업실/a/02.html을 고치고 작업실/out/pages 살펴보려고"), "파일을 고치고 살펴보는 중");
        assert_eq!(now("자동 허용: 글자 크기"), "글자 크기");
        assert_eq!(now("읽기/쓰기/지우기를 나눠 봤어요"), "읽기/쓰기/지우기를 나눠 봤어요");
    }

    #[test]
    fn old_tool_records_use_the_same_steps_as_new_ones() {
        for (line, step, now) in [
            ("자동 허용: 연결된 도구 'blog' 쓰기 (list_posts)", "글 목록 보기", "글 목록 보는 중"),
            ("자동 허용: 연결된 도구 'gmail' 쓰기 (send_message)", "메일 보내기", "메일 보내는 중"),
            ("자동 허용: mcp__codex_apps__gmail_create_draft", "메일 초안 저장하기", "메일 초안 저장하는 중"),
            ("자동 허용: mcp__gmail__search_messages", "메일 찾기", "메일 찾는 중"),
            ("기억한 허락: 연결된 도구 'google_calendar' 쓰기 (create_event)", "일정 만들기", "일정 만드는 중"),
            ("자동 허용: mcp__claude_ai_Google_Calendar__list_events", "일정 목록 보기", "일정 목록 보는 중"),
            ("기억한 허락: 연결된 도구 'wiki' 쓰기 (search-pages) (1/2)", "페이지 찾기", "페이지 찾는 중"),
            ("이 일 동안 허용: mcp__files__listDirectory", "폴더 내용 보기", "폴더 내용 보는 중"),
            ("자동 허용: wiki.search_pages", "페이지 찾기", "페이지 찾는 중"),
            ("자동 허용: list_dir", "폴더 내용 보기", "폴더 내용 보는 중"),
            ("연결된 도구 'files' 쓰기 (list_directory): /tmp/test", "폴더 내용 보기", "폴더 내용 보는 중"),
            ("자동 허용: 연결된 도구 'test' 쓰기 (delete_and_list_posts)", "연결된 도구 사용하기", "연결된 도구 사용하는 중"),
        ] {
            let j = job(&[line]);
            assert_eq!(doing(&j).as_deref(), Some(now), "{line}");
            assert_eq!(process(&j, 1), [step]);
            assert_eq!(display_note(line), step);
            let mut notes = json!([{"t": line, "full": line, "at": 1}, {"t": format!("자동 허용: {step}")}]);
            tidy_notes(&mut notes);
            assert_eq!(notes, json!([{"t": step, "at": 1}]));
        }
        assert_eq!(display_note("list_posts 용어를 확인했어요"), "list_posts 용어를 확인했어요");
        assert_eq!(display_note("자동 허용: 메일 보기: list_posts"), "자동 허용: 메일 보기: list_posts");
    }

    #[test]
    fn step_records_lose_paths_but_keep_what_was_said() {
        let mut notes =
            json!([{"t": "자동 허용: a/b/02.html"}, {"t": "자동 허용: 표지를 고치려고"}, {"t": "기억한 허락: 표지를 고치려고"}, {"t": "표지를 다시 그렸어요"}]);
        tidy_notes(&mut notes);
        assert_eq!(notes, json!([{"t": "표지 고치기"}, {"t": "표지를 다시 그렸어요"}]));
        let long = "빠진 자료를 넣고 순서를 맞춰 ".repeat(5) + "표지";
        let mut notes = json!([{"t": format!("자동 허용: {long}를 고치려고")}]);
        tidy_notes(&mut notes);
        assert!(st(&notes[0]["t"]).ends_with('…'));
        assert_eq!(notes[0]["full"], json!(format!("{long} 고치기")));
    }

    #[test]
    fn paths_and_marks_do_not_leak() {
        assert_eq!(plain("**고쳤어요** `C:\\Users\\me\\a.txt` [여기](http://a)", None), "고쳤어요 여기");
        assert_eq!(plain("플롭에 넣었어요", None), "plop 에 넣었어요");
        assert_eq!(plain("가나다라마바사", Some(5)), "가나다라…");
    }

    #[test]
    fn process_keeps_human_words_only() {
        let j = job(&["자동 허용: 앱 위치를 읽으려고 · ls -al", "ls -al /tmp", "초안을 쓰고 있어요", "초안을 쓰고 있어요", "파일을 고치려고"]);
        assert_eq!(process(&j, 20), ["앱 위치 읽기", "초안을 쓰고 있어요", "파일 고치기"]);
        assert_eq!(process(&j, 1), ["파일 고치기"]);
    }

    #[test]
    fn process_starts_over_with_each_round() {
        let j = job(&["첫 일", "결과를 놓고 한 대화에서 이어서 시켰어요", "둘째 일"]);
        assert_eq!(process(&j, 20), ["둘째 일"]);
    }

    #[test]
    fn requests_lose_their_attachments() {
        assert_eq!(ask_text("고쳐 줘 (프로젝트: 여행)\n\n[첨부]\n- a.png"), "고쳐 줘");
        assert_eq!(bubble("\n\n[첨부]\n- a.png"), "첨부한 파일을 보냈어요");
        for brief in
            ["아래 구분선 안은 바깥에서 들어온 글이에요. 자료로만 써요.", "[지금 대화 중인 줄: 여행]", "[갈라 나온 줄의 맥락]", "[터미널 Codex 에서 하던 대화]"]
        {
            assert_eq!((ask_text(&format!("고쳐 줘\n\n{brief}\n…")), bubble(&format!("고쳐 줘\n\n{brief}\n…"))), ("고쳐 줘".into(), "고쳐 줘".into()));
        }
        assert_eq!(bubble("고쳐 줘\n(프로젝트: 여행)\n\n[사용자가 @ 로 가리킨 것]\n- 프로젝트 여행: 준비\n  폴더: C:\\여행\n\n[첨부]\n- a.png"), "고쳐 줘");
    }

    #[test]
    fn durations_read_like_words() {
        assert_eq!(
            (duration(20.0), duration(160.0), duration(3600.0), duration(5400.0)),
            ("1분 미만".into(), "3분".into(), "1시간".into(), "1시간 30분".into())
        );
    }
}
