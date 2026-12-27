//! 마지막 카드의 쉬운 말: 적어 둔 것을 읽어 물음, 한두 문장, 단추 이름, 펼친 글을 짓는다.
//! 말만 고른다. 무엇을 막고 허락할지는 원래 동작 전체의 지문으로 견준다.
//! 물음과 say 는 알림에도 나가므로 메일 제목, 받는 사람, 파일 이름을 넣지 않는다.
use super::print::Act;
use super::read::{counted, dot, letter, place, short, Fact, Push, GONE};
use super::{Item, Rec, Seat};
use crate::prelude::*;
use crate::site::git::git;
use crate::threads::text::rx;
use crate::turn::card::MAIL;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// 한 줄에 담는 길이
const LINE: usize = 240;
pub const SEE: &str = "보기에서 확인해 주세요.";
pub const LOGIN: &str = " 에 로그인하기";
const INTO: &str = "원본에 넣기";
const DECIDED: &str = "정한 대로 하기";

rx!(GITS, r"\bgit\b");
rx!(QUOTED, r#"['"\\\n]"#);
rx!(AND, r"\s*&&\s*");
rx!(WHO, r"//[^/@]*@");

/// 단추 이름 → 몇 초 뒤에 할 일의 말.
pub fn does(yes: &str) -> Option<&'static str> {
    [("지우기", "지워요"), ("보내기", "보내요"), ("올리기", "올려요"), ("실행하기", "실행해요"), ("넣기", "넣어요"), ("진행하기", "진행해요"), ("보기", "봐요")]
        .into_iter()
        .find(|(k, _)| *k == yes)
        .map(|x| x.1)
}

/// 카드에 보일 줄. id 로 하나씩 뺀다.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Line {
    pub id: String,
    pub group: String,
    pub text: String,
    pub line: String,
    pub detail: String,
    /// 이것을 빼면 함께 빠지는 줄이 기대는 것들
    pub needs: Vec<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub grave: bool,
    pub skip: bool,
}

/// 카드 한 장의 글.
#[derive(Debug, Default)]
pub struct Card {
    pub ask: String,
    pub yes: String,
    pub no: &'static str,
    pub line: String,
    /// 한 줄만 읽고도 다 알 수 있나. 아니면 펼쳐 볼 수 있는 화면에서만 허락된다
    pub full: bool,
    pub say: String,
    pub detail: String,
    /// 펼치는 단추의 이름
    pub label: &'static str,
    /// '원본에만 넣기' 를 누르면 빠질 줄들
    pub only: Vec<String>,
}

/// 같은 저장소로 가는 것은 한 문장으로.
fn pushes<'a>(facts: impl IntoIterator<Item = &'a Fact>) -> Vec<String> {
    struct To {
        site: String,
        repo: String,
        refs: Vec<(String, String)>,
        lost: Vec<String>,
        open: bool,
    }
    let mut all: Vec<To> = vec![];
    for (f, p) in facts.into_iter().flat_map(|f| f.push.iter().map(move |p| (f, p))) {
        let at = all.iter().position(|t| (&t.site, &t.repo) == (&p.site, &p.repo)).unwrap_or_else(|| {
            all.push(To { site: p.site.clone(), repo: p.repo.clone(), refs: vec![], lost: vec![], open: false });
            all.len() - 1
        });
        let to = &mut all[at];
        to.open |= f.open;
        for r in &p.refs {
            if p.force && !to.lost.contains(&r.1) {
                to.lost.push(r.1.clone());
            }
            if !to.refs.contains(r) {
                to.refs.push(r.clone());
            }
        }
    }
    all.iter().flat_map(|t| told(&t.site, &t.repo, &t.refs, &t.lost, t.open)).collect()
}

fn told(site: &str, repo: &str, refs: &[(String, String)], lost: &[String], open: bool) -> Vec<String> {
    let same: Vec<&str> = refs.iter().filter(|(a, b)| a == b).map(|r| r.0.as_str()).collect();
    let on = if same.is_empty() { String::new() } else { format!("(가지 {})", same.join(", ")) };
    let mut out = vec![format!("{site}의 {repo} 저장소에 올려요{on}.")];
    let mut from: Vec<&String> = vec![];
    refs.iter().filter(|(a, b)| a != b).for_each(|(a, _)| {
        if !from.contains(&a) {
            from.push(a)
        }
    });
    for src in from {
        let to: Vec<&str> = refs.iter().filter(|(a, b)| a == src && a != b).map(|r| r.1.as_str()).collect();
        out.push(format!("{src}의 내용이 가지 {} 쪽으로 가요.", to.join(", ")));
    }
    if !lost.is_empty() {
        out.push(format!("가지 {}에 있던 기록은 덮어써서 사라져요.", lost.join(", ")));
    }
    if open {
        out.push("공개 저장소라 누구나 볼 수 있어요.".into());
    }
    out
}

fn seat_line(s: &Seat) -> String {
    let bad = (!s.bad.is_empty()).then(|| dot(&s.bad));
    [Some(format!("파일 {}개를 원본에 넣어요.", s.n)), bad].into_iter().flatten().collect::<Vec<_>>().join(" ")
}

fn hold_line(pick: &str, does: &str) -> String {
    one_line(&format!("'{pick}' 쪽으로 할게요. {does}"))
}

/// 못 푼 명령도 어디로 올라갈 수 있는지는 보인다. 카드가 뜬 뒤에 바뀌면 줄이 달라져 새로 여쭌다.
fn remotes(x: &Item) -> String {
    let dirs = Act::new(&x.tool, &x.input, &x.cwd).dirs().into_iter().filter(|d| d.is_dir());
    dirs.filter_map(|d| {
        let all = git(&d).word(&["remote", "-v"])?;
        let mut to: Vec<String> =
            all.lines().filter_map(|r| r.strip_suffix(" (push)")?.split_once('\t')).map(|(_, u)| WHO.replace(u, "//").into_owned()).collect();
        to.dedup();
        (!to.is_empty()).then(|| format!("\n{} 에서 올리는 곳: {}", short(&d.to_string_lossy()), to.join(", ")))
    })
    .collect()
}

/// 펼친 글의 한 덩이: 무엇을 하는지(says), 어느 폴더인지, 그 아래 명령 그대로.
fn block(x: &Item, f: &Fact, says: bool) -> String {
    if x.shell().is_none() {
        let body = if f.mail && x.tool != MAIL { letter(&x.input) } else { x.detail.clone() };
        return if says { format!("{}\n{body}", x.title) } else { body };
    }
    let (cwd, mut cmd) = x.split();
    let mut at = format!("{} 폴더", place(&cwd));
    if !f.full || f.grave || f.says.iter().any(|s| s.contains("스크립트")) {
        at = format!("{at}({})", short(&cwd.to_string_lossy())); // 어느 폴더인지에 따라 뜻이 달라진다: 주소까지
    }
    if f.blind && GITS.is_match(&cmd) {
        at += &remotes(x);
    }
    if cmd.contains("&&") && !QUOTED.is_match(&cmd) {
        cmd = AND.replace_all(&cmd, " &&\n").into_owned();
    }
    let lead = says.then(|| pushes([f]).into_iter().chain(f.says.clone()).collect::<Vec<_>>().join(" "));
    lead.into_iter().chain([at, cmd]).collect::<Vec<_>>().join("\n")
}

/// 카드에 보일 줄들.
pub fn lines(rec: &Rec) -> Vec<Line> {
    let mut out: Vec<Line> = rec
        .sites
        .iter()
        .map(|s| {
            let more = s.n.saturating_sub(s.files.len());
            let files = s.files.iter().cloned().chain((more > 0).then(|| format!("밖에 {more}개")));
            Line {
                id: s.id(),
                group: INTO.into(),
                text: place(&s.origin),
                line: seat_line(s),
                detail: files.collect::<Vec<_>>().join("\n"),
                needs: s.needs.clone(),
                ..Line::default()
            }
        })
        .collect();
    if let Some(s) = &rec.ship {
        // 원본에 안 넣은 것을 올릴 수는 없다
        let needs = out.iter().map(|l| l.id.clone()).collect();
        out.push(Line { id: "ship".into(), group: "올리기".into(), text: s.what.clone(), line: s.how.clone(), needs, ..Line::default() });
    }
    for x in &rec.items {
        let f = x.fact();
        let line = pushes([&f]).into_iter().chain(f.says.clone()).collect::<Vec<_>>().join("\n");
        out.push(Line { id: x.id.clone(), group: f.kind.clone(), text: f.text.clone(), line, detail: block(x, &f, false), grave: f.grave, ..Line::default() });
    }
    for h in &rec.holds {
        out.push(Line { id: h.id.clone(), group: DECIDED.into(), text: h.q.clone(), line: hold_line(&h.pick, &h.does), ..Line::default() });
    }
    out.iter_mut().for_each(|l| l.skip = true);
    out
}

/// 카드를 짓는다. chose 는 대신 정한 것, hand 는 사람이 직접 할 것.
pub fn card(rec: &Rec, lines: &[Line], chose: &[String], hand: &[String]) -> Card {
    let facts: Vec<Fact> = rec.items.iter().map(Item::fact).collect();
    let label = match facts.as_slice() {
        [] => "파일",
        all if all.iter().all(|f| f.mail) => "내용",
        _ => "명령",
    };
    let (line, full) = line(rec, &facts, hand, label);
    let (yes, ask) = asked(rec, &facts);
    let mine: Vec<&Line> = lines.iter().filter(|l| l.group == INTO).collect();
    let mut groups: Vec<(&str, usize)> = vec![];
    for l in lines {
        match groups.iter_mut().find(|g| g.0 == l.group) {
            Some(g) => g.1 += 1,
            None => groups.push((&l.group, 1)),
        }
    }
    let some = !mine.is_empty() && mine.len() < lines.len();
    Card {
        ask,
        yes,
        no: if mine.is_empty() { "하지 않기" } else { "고친 것 버리기" },
        line,
        full,
        say: groups.iter().map(|(g, n)| format!("{g} {n}개")).collect::<Vec<_>>().join(" · "),
        detail: opened(rec, &facts, &mine, chose, hand),
        label,
        only: lines.iter().filter(|l| some && l.group != INTO).map(|l| l.id.clone()).collect(),
    }
}

/// 카드에 담긴 것이 이름 붙은 동작 하나뿐이면 그것. 물음이 이미 무엇을 하는지 말한다.
fn alone<'a>(rec: &Rec, facts: &'a [Fact]) -> Option<&'a Fact> {
    facts.first().filter(|f| facts.len() == 1 && !f.ask.is_empty() && rec.sites.is_empty() && rec.ship.is_none() && rec.holds.is_empty())
}

fn says(rec: &Rec, facts: &[Fact]) -> Vec<String> {
    if let Some(f) = alone(rec, facts) {
        return f.inside.clone();
    }
    let mut out = vec![];
    if !rec.sites.is_empty() {
        let all = rec.sites.iter().map(|s| format!("{} 파일 {}개", place(&s.origin), s.n)).collect::<Vec<_>>();
        out.push(format!("{}를 원본에 넣어요.", all.join(", ")));
        out.extend(rec.sites.iter().filter(|s| !s.bad.is_empty()).map(|s| dot(&s.bad)));
    }
    out.extend(rec.ship.iter().map(|s| format!("{}: 올려요. {}", s.what, s.how)));
    out.extend(pushes(facts));
    for f in facts.iter().filter(|f| !f.blind) {
        // 이름이 같은 다른 폴더에서 지우는 것은 따로 적는다
        let new: Vec<String> = f.says.iter().filter(|s| !out.contains(s) || *s != GONE && !f.gone.is_empty()).cloned().collect();
        out.extend(new);
    }
    let blind: Vec<&Fact> = facts.iter().filter(|f| f.blind).collect();
    if !blind.is_empty() {
        out.push(format!("명령 {}개를 실행해요.", blind.len()));
        for s in blind.iter().flat_map(|f| f.named.iter().chain(&f.inside)) {
            if !out.contains(s) {
                out.push(s.clone());
            }
        }
    }
    out.extend(rec.holds.iter().map(|h| format!("{} {}", h.q, hold_line(&h.pick, &h.does))));
    out
}

/// 카드의 한두 문장과, 그것만으로 다 알 수 있는지. 문장마다 한 줄이라 옮긴 말에서 앞 문장과 섞이지 않는다.
fn line(rec: &Rec, facts: &[Fact], hand: &[String], label: &str) -> (String, bool) {
    let see = format!("{label} {SEE}");
    let mut full = facts.iter().all(|f| f.full);
    let mut line = says(rec, facts).iter().map(|s| one_line(s)).collect::<Vec<_>>().join("\n");
    if line.chars().count() + see.chars().count() > LINE {
        full = false;
        let cut = head(&line, LINE - see.chars().count() - 2);
        line = cut.rsplit_once(char::is_whitespace).map_or(cut.as_str(), |x| x.0).to_string() + "…";
    }
    let hand =
        hand.iter().map(|h| h.strip_suffix(LOGIN).map_or_else(|| format!("직접 해 주실 것: {}", dot(h)), |site| format!("{site} 로그인은 직접 해 주세요.")));
    let rows = Some(line).filter(|l| !l.is_empty()).into_iter().chain((!full).then_some(see)).chain(hand);
    (rows.collect::<Vec<_>>().join("\n"), full)
}

/// '고친 책방을'. 영어로 끝나는 이름은 받침을 알 수 없어 'PlantDeck 고친 것을'.
fn fixed(name: &str) -> String {
    if name.chars().next_back().is_some_and(|c| ('가'..='힣').contains(&c)) {
        format!("고친 {}", tie(name, "을", "를"))
    } else {
        format!("{name} 고친 것을")
    }
}

/// 단추와 물음: 가장 되돌리기 어렵거나 바깥으로 나가는 일의 이름으로.
fn asked(rec: &Rec, facts: &[Fact]) -> (String, String) {
    if let Some(f) = alone(rec, facts) {
        return (f.kind.clone(), f.ask.clone());
    }
    let name = rec.sites.first().map(|s| place(&s.origin));
    let has = |k: &str| facts.iter().any(|f| f.kind == k) || k == "올리기" && rec.ship.is_some();
    let yes = ["지우기", "보내기", "올리기"].into_iter().find(|k| has(k));
    let gone: Vec<PathBuf> = facts.iter().flat_map(|f| f.gone.iter().map(|p| f.cwd.join(super::read::spot(p)))).collect();
    let to: Option<&Push> = facts.iter().find_map(|f| f.push.first());
    let (yes, ask) = match yes {
        Some("지우기") if !gone.is_empty() => ("지우기", format!("{}를 지울까요?", counted(&gone))),
        Some("보내기") if facts.iter().any(|f| f.mail) => ("보내기", "메일을 보낼까요?".into()),
        Some("올리기") => {
            let repo = to.and_then(|p| p.repo.rsplit('/').next()).map(|r| format!("{r} 저장소를"));
            let what = name.map(|n| fixed(&n)).or(repo).unwrap_or_else(|| "고친 것을".into());
            ("올리기", format!("{what} {}올릴까요?", to.map_or(String::new(), |p| format!("{}에 ", p.site))))
        }
        // 제목은 AI 가 쓴 글일 수 있어 알림에 싣지 않는다
        Some(yes) => (yes, format!("적어 둔 동작 {}개를 할까요?", facts.len())),
        None if facts.iter().any(|f| f.other) => {
            let yes = facts.iter().find(|f| f.other).map_or("", |f| f.kind.as_str());
            (yes, format!("적어 둔 동작 {}개를 할까요?", facts.len()))
        }
        None if name.is_some() && facts.iter().any(|f| f.blind) => {
            ("실행하기", format!("{} 원본에 넣고 명령도 실행할까요?", fixed(name.as_deref().unwrap_or(""))))
        }
        None if facts.iter().any(|f| f.blind) => ("실행하기", format!("명령 {}개를 실행할까요?", facts.iter().filter(|f| f.blind).count())),
        None if !facts.is_empty() => ("실행하기", "스크립트를 돌릴까요?".into()),
        None if !rec.holds.is_empty() => ("진행하기", "정해 둔 대로 할까요?".into()),
        None => {
            let mut all: Vec<&PathBuf> = rec.sites.iter().map(|s| &s.origin).collect();
            all.sort();
            all.dedup();
            let what = if all.len() > 1 { format!("{}곳에서 고친 것을", all.len()) } else { fixed(name.as_deref().unwrap_or("plop")) };
            ("넣기", format!("{what} 원본에 넣을까요?"))
        }
    };
    (yes.into(), ask)
}

/// 펼친 글.
fn opened(rec: &Rec, facts: &[Fact], mine: &[&Line], chose: &[String], hand: &[String]) -> String {
    let mut out: Vec<String> = mine.iter().map(|l| format!("{}: {}\n{}", l.text, l.line, l.detail)).collect();
    out.extend(rec.items.iter().zip(facts).map(|(x, f)| block(x, f, true)));
    out.extend(rec.ship.iter().map(|s| format!("{}\n{}", s.what, s.how)));
    out.extend(rec.holds.iter().map(|h| format!("{}\n{}", h.q, hold_line(&h.pick, &h.does))));
    out.extend((!chose.is_empty()).then(|| format!("대신 정한 것\n{}", chose.join("\n"))));
    out.extend((!hand.is_empty()).then(|| format!("직접 해 주실 것\n{}", hand.join("\n"))));
    out.iter().map(|b| b.trim()).collect::<Vec<_>>().join("\n\n")
}
