//! 말로 하는 기억(server/aboutme.py command·handle): "기억해 줘: …", "방금 거 잊어 줘", "뭘 기억하고 있어?" 는 AI 를 거치지 않고 바로 한다.
//! 말 전체가 그 뜻 하나뿐일 때만 잡는다. 앞뒤를 봐야 아는 말은 대화 AI 가 읽고 답 끝에 표시를 남긴다(give.rs).
use super::book::{self, Book, Item, Put};
use super::words::{self, clean, grab, has, norm, rx};
use crate::prelude::*;
use crate::talk::hand;
use fancy_regex::Regex;
use std::sync::LazyLock;

const KEEP: &str = r"기억\s*(?:해\s*(?:줘|둬|놔|주세요|줄래|두세요|둘래)|해\s*(?:놔|둬)\s*(?:줘|주세요)|해)";

/// {KEEP} 자리에 "기억해 줘" 꼴을 넣어 만든다.
fn with_keep(pat: &str) -> Regex {
    Regex::new(&pat.replace("{KEEP}", KEEP)).expect("고정 정규식")
}

static TAIL: LazyLock<Regex> = LazyLock::new(|| {
    with_keep(
        r"(?s)^(?P<x>.+?)[\s,.]*(?:이라고|라고|이라는\s*(?:것|거|걸)|라는\s*(?:것|거|걸)|다는\s*(?:것|거|걸)|인\s*(?:것|거|걸)|(?<=\S)(?:은|는|을|를|도)|(?:으로|로))?\s*(?:꼭\s*|좀\s*|잘\s*)?{KEEP}[\s.!~요]*$",
    )
});
static YES: LazyLock<Regex> = LazyLock::new(|| with_keep(r"^(응|네|어|그래|좋아|맞아)?[\s,.]*{KEEP}[\s.!~요]*$"));

rx! {
    HEAD = r"(?s)^\s*(이거\s*|이건\s*)?기억\s*(해\s*둬|해\s*줘|해\s*놔|해\s*주세요|해|하기|할\s*것)?\s*[:：]\s*(?P<x>.+)$";
    ALWAYS = r"(?s)^\s*(항상|늘|언제나|매번)\s+(?P<x>.+)$";
    FROM_NOW = r"(?s)^\s*(앞으로(?:는|도)?|이제부터(?:는)?|다음부터(?:는)?|지금부터(?:는)?)\s+(?P<x>.+)$";
    HABIT = r"\S(은|는)\s|때(는|마다|에는)|마다|항상|늘|짧게|길게|간단히|자세히|표로|목록으로|존댓말|반말|말투|기준|출처|이모지|(으로|로)\s*(답|불러|써|정리|알려|말)";
    PERIOD = r"^(\d+|한|두|세|네|몇|일|이|삼|사|오)\s*(일|주|주일|달|개월|년|시간|분)|^(일주일|한\s*달|며칠|당분간|오늘|내일|이번)";
    DATED = r"오늘|내일|모레|글피|이번\s*주|다음\s*주|이따|저녁에|아침에|\d+\s*일\s*까지|(월|화|수|목|금|토|일)요일\s*(에|까지)";
    // 날짜만 있는 말은 사정을 말한 것("내 생일은 3월 2일이야")이 아닐 때만 할 일로 본다
    DATE = r"\d+\s*월\s*\d+\s*일|\d+\s*시";
    FACT = r"\S(은|는)\s.*(이야|야|입니다|이에요|예요|이다|임)[\s.!~]*$";
    DO = r"(줘|주세요|줄래|해|해라|하기|할\s*것|마|말아|말\s*것|말고)[\s.!~요]*$";
    ASKS = r"[?？]\s*$|(까|나요|가요|어때|을까|ㄹ까)[\s.!~]*$";
    FORGET = r"(?s)^(?P<x>.*?)[\s,.]*(?:이라는\s*(?:것|거|걸)|라는\s*(?:것|거|걸)|에\s*대한\s*기억|(?<=\S)(?:은|는|을|를|도))?\s*(?:이제\s*|그만\s*)?(?:잊어\s*버려|잊어|까먹어|기억에서\s*(?:지워|빼)|기억\s*(?:지워|삭제해|없애)|기억하지\s*(?:마|말아|마세요|말고))\s*(?:줘|주세요|줄래|버려|도\s*돼)?[\s.!~요]*$";
    ALL = r"^(기억\s*(한|하는|해\s*둔)?\s*(거|것|걸|내용)?\s*)?(다|전부|모두|싹|전체)\s*$|^(나에\s*대해|내\s*기억|기억)\s*(다|전부|모두|싹)?$";
    LAST = r"^(방금|아까|마지막|금방)\s*(기억한|말한|적은|넣은)?\s*(거|것|걸|기억)?$";
    LIST = r"(뭘|뭐|무얼|무엇을?|어떤\s*(걸|것을?|게))\s*기억|기억\s*(하고\s*있는|하는|한|해\s*둔)\s*(거|것|게|걸|내용)\s*(뭐|뭔|보여|알려|말해|있)|기억\s*목록|(나에\s*대해|나를)\s*(뭐|뭘|얼마나)\s*(알|기억)";
    WIPE = r"^(나에\s*대해\s*)?기억\s*(한|하는|해\s*둔|하고\s*있는)?\s*(거|것|걸|내용)?\s*(을|를)?\s*(다|전부|모두|싹|전체)\s*(지워|삭제해|없애|잊어)";
    UNDO = r"기억\s*(을|를)?\s*(되돌려|되살려|복구|돌려\s*놔)|(지운|잊은)\s*기억";
    NO = r"^(아니|아냐|됐어|괜찮아)[\s,.]*(기억\s*(하지\s*마|안\s*해도\s*돼|말아\s*줘))?[\s.!~요]*$";
    NUMBER = r"^(?P<n>\d{1,4})\s*번?$";
    // 글이 그 뜻 하나뿐인지 볼 때 걷어 내는 낱말
    ON_LIST = r"기억|나에\s*대해|나를";
    ON_LIST_DO = r"하고\s*있는|하고|있어|있니|해\s*둔|한|하는|뭘|뭐|무얼|무엇|어떤|거|것|게|걸|내용|목록|보여|알려|말해|얼마나|알고|알아|지금까지";
    ON_UNDO = r"기억";
    ON_UNDO_DO = r"지운|잊은|되돌려|되살려|복구|돌려\s*놔|놓은";
    ON_WIPE_DO = r"나에\s*대한|나에\s*대해|해\s*둔|하고\s*있는|한|하는|거|것|걸|내용|다|전부|모두|싹|전체|지워|삭제|없애|잊어";
    ASKING = r"줄\s*수\s*(?:있어|있니|있나|있을까)(?:요)?|고\s*싶(?:어|은데|네|다)(?:요)?";
    FILLER = r"(?i)^(?:(?:plop|플롭)(?:아|야|이|은|에서)?|야|좀|지금|바로|당장|얼른|빨리|다시|한번|한|번|이제|그냥|은|는|이|가|을|를|도|의|에|에서|에다|로|으로|랑|이랑|와|과|하고|(?:해|하|돼|되)?(?:줘|줘라|주세요|줄래|주라|줄게|봐|봐줘|자|기|지|라|나|면\s*돼)?(?:요)?)$";
}

/// 기억을 다루는 말.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Cmd {
    Add(String),
    /// 오래 둘 사정이 아니라 잊지 말아야 할 일("내일 3시 치과 기억해 줘")
    Todo(String),
    Forget(String),
    ForgetLast,
    ForgetAll,
    Undo,
    List,
    /// 물어 둔 것에 하는 답
    Keep,
    Drop,
}

impl Cmd {
    /// 화면과 폰에 알리는 이름(POST /capture 의 me).
    fn name(&self) -> &'static str {
        match self {
            Cmd::Add(_) => "add",
            Cmd::Todo(_) => "mine",
            Cmd::Forget(_) => "forget",
            Cmd::ForgetLast => "forget_last",
            Cmd::ForgetAll => "forget_all",
            Cmd::Undo => "undo",
            Cmd::List => "list",
            Cmd::Keep => "keep",
            Cmd::Drop => "drop",
        }
    }
}

/// 기억을 다루는 말이면 무엇을 할지. 확실할 때만.
pub(super) fn command(text: &str, asked: bool) -> Option<Cmd> {
    let t = one_line(text);
    if !(2..=260).contains(&t.chars().count()) {
        return None;
    }
    for (re, cmd, on) in
        [(&*YES, Cmd::Keep, asked), (&*NO, Cmd::Drop, asked), (&*UNDO, Cmd::Undo, true), (&*WIPE, Cmd::ForgetAll, true), (&*LIST, Cmd::List, true)]
    {
        if on && has(re, &t) {
            return Some(cmd);
        }
    }
    if let Some(x) = grab(&HEAD, &t, "x") {
        return Some(Cmd::Add(clean(&x)));
    }
    if let Some(x) = grab(&FORGET, &t, "x").map(|x| clean(&x)) {
        return Some(match () {
            _ if has(&ALL, &x) => Cmd::ForgetAll,
            _ if x.is_empty() || has(&LAST, &x) => Cmd::ForgetLast,
            _ => Cmd::Forget(x),
        });
    }
    if has(&ASKS, &t) {
        return None;
    }
    if let Some(x) = grab(&TAIL, &t, "x").map(|x| clean(&x)).filter(|x| x.chars().count() >= 2) {
        let due = has(&DATED, &x) || (has(&DATE, &x) && !has(&FACT, &x));
        return Some(if due { Cmd::Todo(x) } else { Cmd::Add(x) });
    }
    let rest = |re: &Regex| grab(re, &t, "x").filter(|x| !has(&PERIOD, x));
    if rest(&ALWAYS).is_some_and(|x| has(&DO, &t) || has(&HABIT, &x)) {
        return Some(Cmd::Add(t));
    }
    rest(&FROM_NOW).filter(|x| has(&HABIT, x)).map(|x| Cmd::Add(clean(&x)))
}

/// 그 뜻 하나뿐인 말인가. 다른 낱말이 섞였으면 대화 AI 가 앞뒤를 보고 읽는다("커피 얘기는 잊어 줘").
fn plainly(s: &Store, text: &str, cmd: &Cmd) -> bool {
    let last = || s.one("SELECT text FROM talk WHERE role='hub' ORDER BY id DESC LIMIT 1", []).map(|r| r.s("text").to_string()).unwrap_or_default();
    match cmd {
        Cmd::Add(_) | Cmd::Todo(_) => has(&HEAD, &one_line(text)),
        Cmd::List => only(text, &ON_LIST, &ON_LIST_DO),
        Cmd::Undo => only(text, &ON_UNDO, &ON_UNDO_DO),
        Cmd::ForgetAll => only(text, &ON_UNDO, &ON_WIPE_DO),
        // "아니", "방금 거", "3번"이 기억을 두고 한 말인지는 바로 앞에 한 plop 의 말이 알려 준다
        Cmd::Keep | Cmd::Drop => last().contains("기억해 둘까요:"),
        Cmd::ForgetLast => ["기억해 둘게요:", "기억을 바꿨어요:"].iter().any(|k| last().contains(k)),
        Cmd::Forget(x) => has(&NUMBER, x) && last().starts_with("기억하고 있는 것"),
    }
}

/// what 과 how 를 걷어 내면 조사와 말끝만 남나.
fn only(text: &str, what: &Regex, how: &Regex) -> bool {
    let t = one_line(text);
    let bare = [what, how, &*ASKING].iter().fold(t.clone(), |t, re| re.replace_all(&t, " ").into_owned());
    has(what, &t) && bare.split(|c: char| c.is_whitespace() || ".,!?~？！".contains(c)).filter(|w| !w.is_empty()).all(|w| has(&FILLER, w))
}

/// 기억을 다루는 말이면 바로 하고 (이름, 답)을 준다. by_ai 는 이 말을 대화 AI 가 읽을 수 있나.
pub fn at_once(app: &A, text: &str, by_ai: bool) -> Option<(&'static str, String)> {
    let cmd = command(text, !book::read(app).maybe.is_empty())?;
    if by_ai && !plainly(&app.store, text, &cmd) {
        return None;
    }
    Some((cmd.name(), run(app, &cmd)))
}

/// 맡긴 글에 섞인 "앞으로 …는 …해 줘"는 일로 돌리지 않고 기억해 둔다.
pub fn keep_line(app: &A, line: &str) -> Option<String> {
    let cmd = command(line, false).filter(|c| matches!(c, Cmd::Add(_)))?;
    Some(run(app, &cmd))
}

fn run(app: &A, cmd: &Cmd) -> String {
    let r = book::rules();
    if !r.on && matches!(cmd, Cmd::Add(_) | Cmd::Keep) {
        return "기억하기가 꺼져 있어요. 설정에서 켜면 기억해 둘게요.".into();
    }
    match cmd {
        Cmd::Todo(x) => hand::keep(app, x, None),
        Cmd::Add(x) => told(&book::change(app, |b| (b.put(x, "said", None, r.most), true))),
        Cmd::List => list(&book::read(app)),
        Cmd::Keep => match book::change(app, |b| (b.maybe.pop().map(|m| b.put(&m.text, "noticed", None, r.most)), true)) {
            Some(put) => told(&put),
            None => "기억해 둘 말을 알려 주세요. 예: 기억해 줘: 날씨는 서울 기준".into(),
        },
        Cmd::Drop => {
            book::change(app, |b| (b.maybe.pop(), true));
            "기억하지 않을게요.".into()
        }
        Cmd::Undo => match book::change(app, |b| (b.undo("forget"), true)) {
            back if back.is_empty() => "되돌릴 기억이 없어요.".into(),
            back => format!("되돌렸어요: {}", texts(&back)),
        },
        Cmd::ForgetAll => match book::change(app, |b| (b.forget(|_| true), true)).len() {
            0 => "지울 기억이 없어요.".into(),
            n => format!("기억해 둔 {n}가지를 모두 지웠어요. 7일 안에는 \"기억 되돌려 줘\"로 되살릴 수 있어요."),
        },
        Cmd::ForgetLast => match book::change(app, |b| (forget_last(b), true)) {
            gone if gone.is_empty() => "지울 기억이 없어요.".into(),
            gone => format!("잊었어요: {}", texts(&gone)),
        },
        Cmd::Forget(x) => match book::change(app, |b| (point(b, x).map(|id| b.forget(|i| i.id == id)).unwrap_or_default(), true)) {
            gone if gone.is_empty() => {
                format!("\"{}\"에 맞는 기억을 하나로 짚지 못했어요. \"뭘 기억하고 있어?\"로 번호를 보고 \"3번 잊어 줘\"처럼 말해 주세요.", head(x, 40))
            }
            gone => format!("잊었어요: {}", texts(&gone)),
        },
    }
}

fn texts(items: &[Item]) -> String {
    items.iter().map(|i| i.text.as_str()).collect::<Vec<_>>().join(", ")
}

/// 적은 결과를 한 줄로.
pub(super) fn told(put: &Put) -> String {
    match put {
        Put::No(why) => why.clone(),
        Put::Same(i) => format!("이미 기억하고 있어요: {}", i.text),
        Put::New(i) => format!("기억해 둘게요: {}", i.text),
        Put::Changed(new, old) => format!("기억을 바꿨어요: {}\n(앞의 \"{}\" 대신)", new.text, old.text),
    }
}

fn list(b: &Book) -> String {
    if b.items.is_empty() {
        return "아직 기억해 둔 것이 없어요. \"기억해 줘: 날씨는 서울 기준\"처럼 말해 주면 적어 둘게요.".into();
    }
    let mut items: Vec<&Item> = b.items.iter().collect();
    items.sort_by(|a, b| b.pin.cmp(&a.pin).then(b.at.total_cmp(&a.at)));
    let lines: Vec<String> = items.iter().map(|i| format!("{}. {}", i.id, i.text)).collect();
    format!("기억하고 있는 것 {}가지예요.\n{}\n지우려면 \"3번 잊어 줘\"처럼 말해 주세요.", lines.len(), lines.join("\n"))
}

fn forget_last(b: &mut Book) -> Vec<Item> {
    let last = b.items.iter().max_by(|x, y| x.at.total_cmp(&y.at)).map(|i| i.id);
    b.forget(|i| Some(i.id) == last)
}

/// 말로 짚은 기억: 번호, 그대로 든 말, 낱말이 가장 많이 겹치는 것. 여럿이 걸리면 엉뚱한 것을 지우지 않게 못 짚은 것으로 본다.
fn point(b: &Book, q: &str) -> Option<i64> {
    let one = |hit: Vec<i64>| if hit.len() == 1 { Some(hit[0]) } else { None };
    if let Some(n) = grab(&NUMBER, q, "n").and_then(|n| n.parse::<i64>().ok()).filter(|n| b.items.iter().any(|i| i.id == *n)) {
        return Some(n);
    }
    let nq = norm(q);
    if nq.chars().count() < 2 {
        return None;
    }
    let within: Vec<i64> = b.items.iter().filter(|i| norm(&i.text).contains(&nq)).map(|i| i.id).collect();
    if !within.is_empty() {
        return one(within);
    }
    let words: Vec<String> = words::tokens(q).into_iter().filter(|w| w.chars().count() >= 2).collect();
    let score = |i: &Item| words.iter().filter(|w| i.text.contains(w.as_str())).count();
    let best = b.items.iter().map(score).max().unwrap_or(0);
    if best == 0 || best < words.len().div_ceil(2) {
        return None;
    }
    one(b.items.iter().filter(|i| score(i) == best).map(|i| i.id).collect())
}
