//! 보고의 문지기: 마지막 답에서 '끝남 카드'에 보일 것과 '과정 보기'에 보일 것을 나눠 꺼내고, 사람에게 보이기 전에 거른다
//! (server/outgate.py, judge.py). 여기서는 규칙으로만 다듬는다. 그래도 걸리는 보고는 rewrite.rs 가 가벼운 AI 로 한 번 고쳐 쓴다.
use super::lines::{self, Change};
use super::plain::{has, rx, sub};
use super::words::{brand, fit, not_korean, numbered, say, sentences, soften, techy, Level};
use super::{blocks, next, plain};
use crate::util::*;
use serde_json::{json, Value};
use std::path::Path;

pub const HEAD_MAX: usize = 120;
pub const SIDE_MAX: usize = 60;
pub const LINES: usize = 3;
/// 핵심 줄: 몇 개, 이름과 내용의 길이
pub const POINTS: usize = 4;
pub const NAME_MAX: usize = 8;
pub const POINT_MAX: usize = 90;
pub const MISSED_MAX: usize = 120;
const EVIDENCE_MAX: usize = 140;
/// 한 문장이 이보다 길면 두 이야기가 붙은 것이라 고쳐 쓴다
const ONE_MAX: usize = 80;
/// 한 말이 이보다 긴데 카드에 실을 것이 한 줄뿐이면 알아낸 것이 글에만 있다
const LONG_SAID: usize = 200;
const HEAD_SENTENCES: usize = 3;
pub const SAID_MAX: usize = 4500;
const MORE_LEN: usize = 90;
const SHOW_FILES: usize = 6;
const JUDGE_MAX: usize = 110;

pub const JUDGE_RULE: &str = include_str!("judge.txt");

// 직접 하실 것으로 남겨도 되는 것 / AI 가 할 수 있어 남기면 안 되는 것
rx!(
    MINE_OK,
    r"비우기|지우기|삭제|로그인|인증|본인|결제|구매|충전|잔액|비밀번호|약관|동의|서명|가져오|가지고 오|챙기|들고|가서|방문|만나|전화|고르|골라|선택|정해 주|마음에 드는|올리|게시|보내|발송|제출|신청|등록하기|업로드|붙이기|꽂|연결해 주|켜 주|눌러 주|허용해 주|승인"
);
rx!(
    MINE_AI,
    r"확인하기|확인해|살펴|읽어|읽기|검토|돌려|실행|시험|테스트|설치|고치|수정|정리|옮기|복사|저장|찾아|찾기|만들|다시 켜|재시작|껐다|끄기|켜기|조사|비교|정하기|결정|판단|알아보"
);

// 결과 대신 한도·오류 안내 글만 온 것
rx!(
    BROKEN_EN,
    r"(?i)quota (reached|exceeded)|rate.?limit(ed)? (reached|exceeded)|usage limit|limit reached|upgrade your (plan|subscription)|try again later|internal server error|overloaded|you've hit your|resets? in \d"
);
rx!(BROKEN_KO, r"한도(에|가)?\s*(닿아|찼|다 차)|사용량(을)? 다 (써|썼)|답을 받지 못|결과를 받지 못|결과가 비어");
rx!(LIMIT_WORD, r"(?i)quota|rate.?limit|usage limit|limit|한도|사용량");
const BROKEN_LIMIT: &str = "사용량 한도에 닿아 결과를 받지 못했어요.";
const BROKEN_ERROR: &str = "AI 쪽 오류로 결과를 받지 못했어요.";

// 판단 한 줄
rx!(
    JUDGE_EMPTY,
    r"^\s*(없음|없어요|없습니다|해당\s*없음|-|특이\s*사항\s*없음)\s*[.]?\s*$|(특별한|별다른|큰)\s*(위험|문제|득실|대안|주의할\s*점)[은는이가]?\s*(없|딱히)|^\s*(잘|무사히|문제\s*없이)\s*(됐|되었|끝났|마쳤)"
);
rx!(JUDGE_ASKS, r"(까요|하시겠어요|원하시면[^.]*|하세요|해\s*보세요|하시길\s*바라요|권해요|추천해요)\s*[.!]?\s*$|\?\s*$");
rx!(JUDGE_BETTER, r"(?i)더\s*나은\s*(길|방법|도구)|나은\s*길|대안|better");
rx!(JUDGE_TRADE, r"(?i)득실|얻고\s*잃|맞바꿈|trade");
rx!(JUDGE_RISK, r"(?i)위험|주의|조심|risk");
rx!(JUDGE_USE, r"(쓰면|하면)\s*더|이미\s*있");
rx!(PUNCT, r#"[\s.,·!?~'"()\[\]…-]+"#);

/// 말 전체가 짧은 한도·오류 안내뿐인가. 우리말 꼴은 보고에도 나올 수 있어 아주 짧을 때만 본다.
pub fn is_broken(s: &str) -> bool {
    let s = one_line(s);
    let n = s.chars().count();
    n > 0 && n < 400 && (s == BROKEN_LIMIT || s == BROKEN_ERROR || has(&BROKEN_EN, &s) || (n < 120 && has(&BROKEN_KO, &s)))
}

pub fn about_limit(s: &str) -> bool {
    has(&LIMIT_WORD, s)
}

fn broken_head(s: &str) -> &'static str {
    if s != BROKEN_ERROR && about_limit(s) {
        BROKEN_LIMIT
    } else {
        BROKEN_ERROR
    }
}

/// 보고 하나. jobs.report 에 `value()` 를 적는다.
#[derive(Clone, Debug, Default)]
pub struct Report {
    /// 맡긴 일의 제목
    pub title: String,
    pub head: String,
    /// 요약 다음으로 알아야 할 것(이름, 내용). 결과 카드의 표
    pub points: Vec<[String; 2]>,
    pub changes: Vec<Change>,
    pub evidence: Vec<String>,
    pub missed: String,
    pub said: String,
    /// 사람만 할 수 있는 것(제목, 어떻게, 언제)
    pub mine: Vec<[String; 3]>,
    /// AI 가 할 수 있어 뺀 것
    pub dropped: Vec<String>,
    pub more: Vec<String>,
    pub show: Vec<(String, String)>,
    /// 다음 걸음. 줄이 아예 없었으면 None(나중에 가벼운 AI 가 채운다)
    pub next: Option<Vec<Value>>,
    pub judge: Option<Value>,
    pub broken: bool,
    /// 바뀐 것 줄이 없다
    pub silent: bool,
    /// 다듬기 앞에 걸린 것
    pub found: Vec<Issue>,
    /// 가벼운 AI 가 고쳐 썼다
    pub rewritten: bool,
}

/// 걸린 것 하나(종류, 어디). 종류: lang 우리말이 아님, plain 어려운 말, long 김, nochange 바뀐 것이 비었음, inner 문서 안 번호, thin 카드에 실을 것이 없음.
pub type Issue = (&'static str, &'static str);

/// 마지막 답을 읽고 규칙으로 다듬는다. summary 는 이미 꺼낸 요약.
pub fn gate(title: &str, text: &str, summary: &str, level: Level) -> Report {
    finish(read(title, text, summary), text, level)
}

/// 읽기만 한다. 걸린 것(found)이 있으면 finish 앞에 가벼운 AI 로 고쳐 쓸 수 있다.
pub fn read(title: &str, text: &str, summary: &str) -> Report {
    let mut r = Report { title: title.into(), head: summary.into(), said: lines::last_words(text), ..Default::default() };
    if lines::last(text, "요약").is_none() && (is_broken(&r.head) || is_broken(&r.said)) {
        let head = broken_head(if r.head.is_empty() { &r.said } else { &r.head });
        return Report { head: head.into(), said: head.into(), next: Some(vec![]), broken: true, ..Default::default() };
    }
    for [title, how, when] in lines::all(text, r"내가\s*할\s*일").iter().take(LINES).map(|s| lines::columns::<3>(s)) {
        if mine_ok(&title) {
            r.mine.push([title, how, when]);
        } else if !title.is_empty() {
            r.dropped.push(title);
        }
    }
    r.points = lines::all(text, "핵심").iter().filter_map(|s| lines::point(s)).take(POINTS).collect();
    r.silent = lines::raw(text, r"바뀐\s*것").is_empty();
    r.changes = lines::all(text, r"바뀐\s*것").iter().filter_map(|s| lines::change(s)).take(LINES).collect();
    r.evidence = lines::all(text, "근거").into_iter().take(LINES).collect();
    r.missed = lines::last(text, r"못\s*한\s*것").unwrap_or_default();
    let mut steps = lines::raw(text, "다음");
    steps.sort_by_key(|s| !s.starts_with("마저 고치기"));
    r.next = (!steps.is_empty()).then(|| next::clean(steps.iter().map(|s| Value::from(brand(s)))));
    r.found = r.issues();
    r
}

/// 읽은 보고를 규칙으로 마무리한다.
pub fn finish(mut r: Report, text: &str, level: Level) -> Report {
    if r.broken {
        return r;
    }
    r.tidy(level);
    r.more = more(text, level, &r.mine);
    r.show = show(text, level);
    r.judge = judge(text, level, &r.head);
    if let Some(n) = r.judge.as_ref().map(|j| norm(st(&j["text"]))) {
        // 판단과 같은 말은 '더 알아둘 것'에서 뺀다
        r.more.retain(|m| norm(m) != n && !(n.chars().count() > 12 && (norm(m).contains(&n) || n.contains(&norm(m)))));
    }
    r
}

/// 직접 하실 것으로 남겨도 되나. 애매하면 남긴다(사람이 지우기는 쉽다).
fn mine_ok(title: &str) -> bool {
    !title.is_empty() && (has(&MINE_OK, title) || !has(&MINE_AI, title))
}

impl Report {
    /// 이름을 맞추고, 카드에 보이면 안 되는 것을 걷고, 길이를 맞춘다. 펼쳐 보는 것에만 수준을 따른다.
    pub fn tidy(&mut self, level: Level) {
        let line = |s: &str, n: usize| plain::one_line(&fit(&brand(&plain::one_line(s, true)), n), false);
        let soft = |s: &str, n: usize| line(&or(soften(s), s), n);
        self.head = or(say(&soft(&self.head, HEAD_MAX)), "끝났어요.");
        for c in &mut self.changes {
            c.before = line(&soften(&c.before), SIDE_MAX);
            c.after = soft(&c.after, SIDE_MAX);
        }
        for [name, text] in &mut self.points {
            *name = head(&line(name, NAME_MAX + 4), NAME_MAX + 4);
            *text = say(&soft(text, POINT_MAX + 30));
        }
        self.missed = say(&line(&soften(&self.missed), MISSED_MAX));
        self.evidence = self.evidence.iter().map(|e| line(&soften(e), EVIDENCE_MAX)).filter(|e| !e.is_empty()).collect();
        self.said = brand(&self.said);
        if self.said.chars().count() > SAID_MAX {
            self.said = format!("{}…", head(&self.said, SAID_MAX).trim_end());
        }
        let own = |s: &str, n: usize| plain::one_line(&fit(&brand(&plain::one_line(s, true)), n), level.places());
        for m in &mut self.mine {
            *m = [own(&m[0], 40), own(&m[1], 160), own(&m[2], 40)];
        }
    }

    /// 걸리는 것. 비면 좋은 보고다.
    pub fn issues(&self) -> Vec<Issue> {
        let changes: Vec<String> = self.changes.iter().map(|c| format!("{} {}", c.before, c.after)).collect();
        let points = self.told();
        let mut out = vec![];
        let parts: [(&str, Vec<&String>); 5] = [
            ("head", vec![&self.head]),
            ("points", vec![&points]),
            ("missed", vec![&self.missed]),
            ("changes", changes.iter().collect()),
            ("evidence", self.evidence.iter().collect()),
        ];
        out.extend(parts[..3].iter().filter(|p| numbered(p.1[0])).map(|p| ("inner", p.0)));
        for (name, texts) in parts {
            if texts.iter().any(|t| techy(t, &self.title)) {
                out.push(("plain", name));
            }

            if texts.iter().any(|t| not_korean(t, true)) {
                out.push(("lang", name));
            }
        }
        let long = |t: &String| sentences(t).iter().any(|x| x.chars().count() > ONE_MAX);
        let told: [(&str, bool); 4] = [
            ("head", long(&self.head)),
            ("points", self.points.iter().any(|p| long(&p[1]))),
            ("missed", long(&self.missed)),
            ("evidence", self.evidence.iter().any(long)),
        ];
        out.extend(told.into_iter().filter(|x| x.1).map(|x| ("long", x.0)));
        if not_korean(&self.said, false) {
            out.push(("lang", "said"));
        }
        if sentences(&self.head).len() > HEAD_SENTENCES || self.head.chars().count() > HEAD_MAX + 40 {
            out.push(("long", "head"));
        }
        if self.points.iter().any(|[name, text]| name.chars().count() > NAME_MAX + 4 || text.chars().count() > POINT_MAX + 30) {
            out.push(("long", "points"));
        }
        if self.points.is_empty() && self.changes.is_empty() && self.said.chars().count() > LONG_SAID {
            out.push(("thin", "points"));
        }
        if self.silent && self.changes.is_empty() {
            out.push(("nochange", "changes"));
        }
        let mut seen = std::collections::HashSet::new();
        out.retain(|i| seen.insert(*i));
        out
    }

    /// 핵심 줄을 이어 붙인 글.
    pub fn told(&self) -> String {
        self.points.iter().map(|p| p.join(" ")).collect::<Vec<_>>().join(" ")
    }

    /// 고쳐 쓴 까닭의 종류. 규칙으로만 다듬었으면 비어 있다.
    pub fn fixed(&self) -> Vec<&'static str> {
        let mut kinds: Vec<&str> = self.found.iter().filter(|_| self.rewritten).map(|i| i.0).collect();
        kinds.sort();
        kinds.dedup();
        kinds
    }

    pub fn value(&self, level: Level) -> Value {
        let places = level.places();
        let names = |list: &[Issue]| list.iter().map(|(k, w)| format!("{k}:{w}")).collect::<Vec<_>>();
        // 바뀐 것도 더 알 것도 없는 일이 있다. 줄이 없던 것은 남은 흠으로 세지 않는다
        let left: Vec<Issue> = self.issues().into_iter().filter(|i| !["nochange", "thin"].contains(&i.0)).collect();
        let mut v = json!({
            "v": 1, "level": level.id(), "head": self.head,
            "changes": self.changes.iter().map(|c| json!({"before": c.before, "after": c.after})).collect::<Vec<_>>(),
            "evidence": self.evidence, "missed": self.missed,
            "mine": self.mine.iter().map(|m| json!({"title": m[0], "note": m[1], "when": m[2]})).collect::<Vec<_>>(),
            "dropped": self.dropped.iter().map(|t| json!({"title": t})).collect::<Vec<_>>(),
            "gate": {"issues": names(&self.found), "fixed": self.fixed(), "by": if self.rewritten { "model" } else { "rule" }, "ok": left.is_empty()},
        });
        if !self.points.is_empty() {
            v["points"] = self.points.iter().map(|[name, text]| json!({"name": name, "text": text})).collect();
        }
        if !left.is_empty() {
            v["gate"]["left"] = json!(names(&left));
        }
        if self.broken {
            v["broken"] = json!(true);
        }
        if !self.said.is_empty() {
            let said = say(&self.said);
            v["said_blocks"] = json!(blocks::blocks(&said, places, None).into_iter().take(120).collect::<Vec<_>>());
            v["said"] = json!(plain::md_plain(&said, places));
        }
        if let Some(n) = &self.next {
            v["next"] = json!(n);
            v["next_by"] = json!("ai");
        }
        if !self.more.is_empty() {
            v["more"] = json!(self.more);
        }
        if !self.show.is_empty() {
            v["show_files"] = self.show.iter().map(|(p, c)| json!({"path": p, "caption": c})).collect();
        }
        if let Some(j) = &self.judge {
            v["judge"] = j.clone();
        }
        v
    }
}

fn or(s: String, other: &str) -> String {
    if s.is_empty() {
        other.into()
    } else {
        s
    }
}

/// 더 알아둘 것. 사람만 할 수 있는 것은 목록으로 쌓지 않고 맨 앞에 보인다.
fn more(text: &str, level: Level, mine: &[[String; 3]]) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for raw in lines::all(text, r"더\s*알아\s*둘\s*것") {
        let s = cut(&one_line(&say(&plain::one_line(&raw, level.places()))), MORE_LEN);
        if !s.is_empty() && !out.contains(&s) && out.len() < LINES {
            out.push(s);
        }
    }
    let own = mine.iter().map(|m| format!("직접 하실 것: {}", m.iter().filter(|x| !x.is_empty()).cloned().collect::<Vec<_>>().join(" · ")));
    own.chain(out).collect()
}

/// 결과 화면에 바로 보일 파일(자리, 설명). 있는지는 보일 때 본다.
fn show(text: &str, level: Level) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = vec![];
    for [place, note] in lines::all(text, r"보여\s*줄\s*것").iter().map(|s| lines::columns::<2>(s)) {
        let p = super::files::relative(Path::new(&super::files::unwrap(&place)));
        if !p.is_empty() && out.len() < SHOW_FILES && !out.iter().any(|(q, _)| *q == p) {
            out.push((p, head(&plain::one_line(&note, level.places()), 40)));
        }
    }
    out
}

fn norm(s: &str) -> String {
    sub(&PUNCT, s, |_| String::new()).to_lowercase()
}

/// '판단: 종류 | 문장' 한 줄. 빈말, 묻는 말, 요약과 같은 말은 버린다.
fn judge(text: &str, level: Level, head_line: &str) -> Option<Value> {
    let raw = lines::last(text, "판단").filter(|s| !has(&JUDGE_EMPTY, s))?;
    let (kind, body) = match raw.split_once('|') {
        Some((k, b)) => (k.trim().to_string(), b.trim().to_string()),
        None => match raw.split_once([':', '：']) {
            Some((k, b)) if k.chars().count() < 8 => (k.trim().into(), b.trim().into()),
            _ => (String::new(), raw.clone()),
        },
    };
    let t = one_line(&say(&plain::one_line(body.trim_matches([' ', '-']), level.places())));
    if has(&JUDGE_ASKS, &t) || has(&JUDGE_EMPTY, &t) || t.chars().count() < 8 || not_korean(&t, true) {
        return None;
    }
    let (n, h) = (norm(&t), norm(head_line));
    if n == h || (n.chars().count() > 12 && h.contains(&n)) {
        return None;
    }
    let kinds = [(&JUDGE_BETTER, "better", "더 나은 길"), (&JUDGE_TRADE, "trade", "득실"), (&JUDGE_RISK, "risk", "위험")];
    let hit = [kind.as_str(), t.as_str()].iter().find_map(|s| kinds.iter().find(|(re, _, _)| has(re, s)).map(|k| (k.1, k.2)));
    let (kind, label) = hit.unwrap_or(if has(&JUDGE_USE, &t) { ("better", "더 나은 길") } else { ("risk", "위험") });
    Some(json!({"kind": kind, "label": label, "text": fit(&t, JUDGE_MAX)}))
}
