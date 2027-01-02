//! 마지막 카드의 쉬운 말: 적어 둔 것을 읽어 물음, 한두 문장, 단추 이름, 펼친 글을 짓는다.
//! 말만 고른다. 무엇을 막고 허락할지는 원래 동작 전체의 지문으로 견준다.
//! 물음과 say 는 알림에도 나가므로 메일 제목, 받는 사람, 파일 이름을 넣지 않는다.
use super::asked::{alone, asked};
use super::print::Act;
use super::read::{dot, letter, place, short, Fact, GONE};
use super::{Item, Rec, Seat};
use crate::permissions::plain;
use crate::prelude::*;
use crate::site::git::git;
use crate::threads::text::rx;
use crate::turn::card::MAIL;
use serde::{Deserialize, Serialize};

/// 한 줄에 담는 길이
const LINE: usize = 240;
pub const SEE: &str = "보기에서 확인해 주세요.";
pub const LOGIN: &str = " 에 로그인하기";
const INTO: &str = "원본에 합치기";
pub const DECIDED: &str = "추천대로 하기";
pub const BOOK: &str = "예약 만들기";

rx!(GITS, r"\bgit\b");
rx!(QUOTED, r#"['"\\\n]"#);
rx!(AND, r"\s*&&\s*");
rx!(WHO, r"//[^/@]*@");

/// 단추 이름 → 몇 초 뒤에 할 일의 말.
pub fn does(yes: &str) -> Option<&'static str> {
    const WORDS: [(&str, &str); 9] = [
        ("지우기", "지워요"),
        ("보내기", "보내요"),
        ("올리기", "올려요"),
        ("합치기", "합쳐요"),
        ("실행하기", "실행해요"),
        ("진행하기", "진행해요"),
        ("보기", "봐요"),
        ("넣기", "넣어요"), // 앞 판이 낸 카드
        (BOOK, "만들어요"),
    ];
    WORDS.iter().find(|(k, _)| *k == yes).map(|x| x.1)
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
    /// 화면이 나눠 그릴 조각(plain::parts). 비었으면 line 이 한 문단이다
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<Value>,
    /// 말만으로는 다 알 수 없는 줄. 원문을 펼친 채로 보인다
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub open: bool,
    /// 원문을 펼치는 단추의 이름
    #[serde(skip_serializing_if = "String::is_empty")]
    pub label: String,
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
    /// 할 것이 하나뿐일 때 물음 바로 아래에 펴는 조각
    pub parts: Vec<Value>,
    /// 펼치는 단추의 이름
    pub label: &'static str,
    /// '합치기만 하기' 를 누르면 빠질 줄들
    pub only: Vec<String>,
}

/// 같은 저장소로 가는 것을 모은 것.
struct To {
    site: String,
    repo: String,
    refs: Vec<(String, String)>,
    lost: Vec<String>,
    open: bool,
}

fn gather<'a>(facts: impl IntoIterator<Item = &'a Fact>) -> Vec<To> {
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
    all
}

impl To {
    /// 이쪽과 저쪽의 이름이 같은 코드 버전
    fn same(&self) -> String {
        self.refs.iter().filter(|(a, b)| a == b).map(|r| r.0.as_str()).collect::<Vec<_>>().join(", ")
    }

    /// 이름이 다른 코드 버전으로 가는 것은 한 문장씩
    fn other(&self) -> Vec<String> {
        let mut from: Vec<&String> = vec![];
        self.refs.iter().filter(|(a, b)| a != b).for_each(|(a, _)| {
            if !from.contains(&a) {
                from.push(a)
            }
        });
        let said = |src: &String| {
            let to: Vec<&str> = self.refs.iter().filter(|(a, b)| a == src && a != b).map(|r| r.1.as_str()).collect();
            let name = if src == "HEAD" { "현재" } else { src.as_str() };
            format!("{name} 코드 버전 내용을 {} 코드 버전에 올려요.", to.join(", "))
        };
        from.into_iter().map(said).collect()
    }

    fn erased(&self) -> Option<String> {
        (!self.lost.is_empty()).then(|| format!("{} 코드 버전의 기존 기록은 덮어써서 사라져요.", self.lost.join(", ")))
    }

    fn public(&self) -> Option<String> {
        self.open.then(|| "공개 저장소라 누구나 볼 수 있어요.".into())
    }

    fn told(&self) -> Vec<String> {
        let same = self.same();
        let at = if same.is_empty() { String::new() } else { format!(" {same} 코드 버전") };
        let first = format!("{}의 {} 저장소{at}에 올려요.", self.site, self.repo);
        std::iter::once(first).chain(self.other()).chain(self.erased()).chain(self.public()).collect()
    }
}

/// 같은 저장소로 가는 것은 한 문장으로.
fn pushes<'a>(facts: impl IntoIterator<Item = &'a Fact>) -> Vec<String> {
    gather(facts).iter().flat_map(To::told).collect()
}

fn seat_line(s: &Seat) -> String {
    let bad = (!s.bad.is_empty()).then(|| dot(&s.bad));
    [Some(format!("파일 {}개를 원본에 합쳐요.", s.n)), bad].into_iter().flatten().collect::<Vec<_>>().join(" ")
}

fn hold_line(pick: &str, does: &str) -> String {
    one_line(&format!("추천: {} {does}", dot(pick)))
}

fn book_line(when: &str) -> String {
    format!("{when}, 이 스레드에서 이어서 해요.")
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

/// 동작 하나를 줄줄이: 왜 하는지, 무엇이 어디로 가는지.
fn said(f: &Fact) -> Vec<String> {
    f.why.iter().cloned().chain(pushes([f])).chain(f.says.iter().cloned()).map(|l| one_line(&l)).collect()
}

/// 목록에서 굵은 이름 아래에 적을 글. 이름이 이미 말한 첫 문장은 뺀다.
fn rest(f: &Fact) -> String {
    let named = f.other || f.blind && f.ask.is_empty();
    let first = f.says.first().filter(|_| named).map(|l| one_line(l));
    said(f).into_iter().filter(|l| first.as_ref() != Some(l)).collect::<Vec<_>>().join("\n")
}

/// 동작 하나를 조각으로. 이유도 받는 곳도 없이 한마디뿐이면 나누지 않는다.
fn pieces(f: &Fact) -> Vec<Value> {
    let all = if !f.parts.is_empty() {
        f.parts.clone()
    } else if f.push.is_empty() && f.tiles.is_empty() {
        plain::parts(&rest(f))
    } else {
        tiles(f)
    };
    if all.iter().all(|p| p["as"] == "note") {
        vec![]
    } else {
        all
    }
}

/// 다 읽어 낸 명령의 조각: 어디로 무엇이 가는지. 조심할 말은 맨 끝에 온다.
fn tiles(f: &Fact) -> Vec<Value> {
    let note = |t: String| json!({"as": "note", "text": t});
    let to = gather([f]);
    let mut out: Vec<Value> = f.why.iter().flat_map(|w| plain::parts(&one_line(w))).collect();
    for t in &to {
        // 이 컴퓨터에 있는 저장소는 폴더만 적는다. 폴더가 이미 어디인지 말한다
        let at = if t.site == pc!("이 PC") { t.repo.clone() } else { format!("{} {}", t.site, t.repo) };
        out.extend(plain::parts(&plain::rows(&[("받는 곳", &at), ("코드 버전", &t.same())], "")));
        out.extend(t.other().into_iter().map(note));
    }
    out.extend(f.tiles.iter().cloned());
    let gone = (!f.gone.is_empty()).then(|| GONE.to_string());
    out.extend(to.iter().filter_map(To::public).chain(to.iter().filter_map(To::erased)).chain(gone).map(note));
    out
}

/// 원문을 펼치는 단추의 이름. 보내는 글은 조각에 이미 보이니, 도구에 넣은 값 그대로는 원문이라 부른다.
fn fold_name(x: &Item, f: &Fact) -> &'static str {
    match x.shell() {
        Some(_) => "명령",
        None if f.other => "원문",
        None => "내용",
    }
}

/// 적은 말만으로는 다 알 수 없나. 그러면 원문을 펼친 채로 보인다. 메일은 조각을 모르는 화면에서도 글이 바로 보이게 늘 펼친다.
fn bare(x: &Item, f: &Fact, parts: &[Value]) -> bool {
    let cut = parts.iter().any(|p| p["as"] != "why" && st(&p["text"]).ends_with('…'));
    f.mail || cut || !(f.full || f.other && covered(&x.input, parts))
}

/// 도구에 넣은 값이 모두 조각에 그대로 적혀 있나. 글이 아닌 값은 아니라고 본다.
fn covered(v: &Value, parts: &[Value]) -> bool {
    let told = |t: &str| parts.iter().any(|p| std::iter::once(&p["text"]).chain(p["tags"].as_array().into_iter().flatten()).any(|s| st(s) == t));
    match v {
        Value::Null => true,
        Value::String(t) => t.trim().is_empty() || told(t) || told(&one_line(t)),
        Value::Array(l) => l.iter().all(|v| covered(v, parts)),
        Value::Object(o) => o.values().all(|v| covered(v, parts)),
        _ => false,
    }
}

/// 사람이 직접 할 것을 한 줄씩.
pub fn yours(hand: &[String]) -> Vec<String> {
    hand.iter()
        .map(|h| h.strip_suffix(LOGIN).map_or_else(|| format!("직접 해 주실 것: {}", dot(h)), |site| format!("{site} 로그인은 직접 해 주세요.")))
        .collect()
}

/// 여럿을 함께 적을 때는 이름표 줄을 한 줄로 잇는다. 같은 곳으로 보내는 둘의 내용이 섞이지 않는다.
fn tight(rows: &[String]) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for r in rows {
        match out.last_mut().filter(|l| !l.ends_with('.') && !r.ends_with('.')) {
            Some(l) => *l += &format!(" · {r}"),
            None => out.push(r.clone()),
        }
    }
    out
}

/// 펼친 글의 한 덩이: 무엇을 하는지(says), 어느 폴더인지, 그 아래 명령 그대로.
fn block(x: &Item, f: &Fact, says: bool) -> String {
    if x.shell().is_none() {
        let body = if f.mail && x.tool != MAIL { letter(&x.input) } else { x.detail.clone() };
        return if says { format!("{}\n{body}", x.title) } else { body };
    }
    let (cwd, mut cmd) = x.split();
    let mut at = format!("{} 폴더", place(&cwd));
    if !f.full || f.grave || f.says.iter().any(|s| s.contains("코드 파일") || s.contains("스크립트")) {
        at = format!("{at}({})", short(&cwd.to_string_lossy())); // 어느 폴더인지에 따라 뜻이 달라진다: 주소까지
    }
    if f.blind && GITS.is_match(&cmd) {
        at += &remotes(x);
    }
    if cmd.contains("&&") && !QUOTED.is_match(&cmd) {
        cmd = AND.replace_all(&cmd, " &&\n").into_owned();
    }
    let lead = says.then(|| said(f).join("\n")).filter(|l| !l.is_empty());
    lead.into_iter().chain([at, cmd]).collect::<Vec<_>>().join("\n")
}

/// 카드에 보일 줄들.
pub fn lines(rec: &Rec) -> Vec<Line> {
    let mut out: Vec<Line> = rec
        .sites
        .iter()
        .map(|s| {
            let more = s.n.saturating_sub(s.files.len());
            let files = s.files.iter().cloned().chain((more > 0).then(|| format!("외 {more}개")));
            Line {
                id: s.id(),
                group: INTO.into(),
                text: format!("{} 변경 내용 합치기", place(&s.origin)),
                line: seat_line(s),
                detail: files.collect::<Vec<_>>().join("\n"),
                needs: s.needs.clone(),
                label: "파일".into(),
                ..Line::default()
            }
        })
        .collect();
    if let Some(s) = &rec.ship {
        // 원본에 합치지 않은 것을 올릴 수는 없다
        let needs = out.iter().map(|l| l.id.clone()).collect();
        out.push(Line { id: "ship".into(), group: "올리기".into(), text: s.what.clone(), line: s.how.clone(), needs, ..Line::default() });
    }
    for x in &rec.items {
        let f = x.fact();
        let parts = pieces(&f);
        out.push(Line {
            id: x.id.clone(),
            group: f.kind.clone(),
            text: f.text.clone(),
            line: rest(&f),
            detail: block(x, &f, false),
            grave: f.grave,
            open: bare(x, &f, &parts),
            label: fold_name(x, &f).into(),
            parts,
            ..Line::default()
        });
    }
    for h in &rec.holds {
        out.push(Line { id: h.id.clone(), group: DECIDED.into(), text: h.q.clone(), line: hold_line(&h.pick, &h.does), ..Line::default() });
    }
    for b in &rec.books {
        out.push(Line { id: b.id.clone(), group: BOOK.into(), text: b.text.clone(), line: book_line(&b.when), ..Line::default() });
    }
    out.iter_mut().for_each(|l| l.skip = true);
    out
}

/// 카드를 짓는다. chose 는 대신 정한 것, hand 는 사람이 직접 할 것.
pub fn card(rec: &Rec, lines: &[Line], chose: &[String], hand: &[String]) -> Card {
    let facts: Vec<Fact> = rec.items.iter().map(Item::fact).collect();
    let lone = rec.ship.is_none() && rec.holds.is_empty() && rec.books.is_empty();
    let label = match facts.as_slice() {
        [] if lone => "파일",
        [f] if lone && rec.sites.is_empty() && f.other => "원문",
        [_, ..] if lone && rec.sites.is_empty() && facts.iter().all(|f| !f.mail && !f.other) => "명령",
        _ => "내용",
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
    let parts = match lines {
        [one] => one.parts.clone(),
        _ => vec![],
    };
    Card {
        ask,
        yes,
        no: if mine.is_empty() { "하지 않기" } else { "변경 내용 버리기" },
        line,
        full,
        say: groups.iter().map(|(g, n)| format!("{g} {n}개")).collect::<Vec<_>>().join(" · "),
        detail: opened(rec, &facts, &mine, chose, hand),
        parts,
        label,
        only: lines.iter().filter(|l| some && l.group != INTO).map(|l| l.id.clone()).collect(),
    }
}

fn says(rec: &Rec, facts: &[Fact]) -> Vec<String> {
    if let Some(f) = alone(rec, facts) {
        return f.why.iter().chain(&f.inside).cloned().collect();
    }
    let one = facts.len() == 1 && rec.sites.is_empty() && rec.ship.is_none();
    let mut out = vec![];
    if !rec.sites.is_empty() {
        let all = rec.sites.iter().map(|s| format!("{} 파일 {}개", place(&s.origin), s.n)).collect::<Vec<_>>();
        out.push(format!("{}를 원본에 합쳐요.", all.join(", ")));
        out.extend(rec.sites.iter().filter(|s| !s.bad.is_empty()).map(|s| dot(&s.bad)));
    }
    out.extend(rec.ship.iter().flat_map(|s| [format!("올릴 내용: {}", s.what), s.how.clone()]).filter(|l| !l.is_empty()));
    if one {
        out.extend(facts[0].why.clone());
    }
    out.extend(pushes(facts));
    for f in facts.iter().filter(|f| !f.blind) {
        let (name, rest) = f.says.split_at(usize::from(f.other).min(f.says.len()));
        // 이름이 같은 다른 폴더에서 지우는 것은 따로 적는다
        let twin = |s: &String| s != GONE && !f.gone.is_empty() && f.why.as_ref() != Some(s);
        let all = name.iter().cloned().chain(f.why.clone()).chain(tight(rest));
        let new: Vec<String> = all.filter(|s| !out.contains(s) || twin(s)).collect();
        out.extend(new);
    }
    let blind: Vec<&Fact> = facts.iter().filter(|f| f.blind).collect();
    if !blind.is_empty() {
        out.push(format!("명령 {}개를 실행해요.", blind.len()));
        for s in blind.iter().flat_map(|f| f.named.iter().chain(&f.why).cloned().chain(tight(&f.inside))) {
            if !out.contains(&s) {
                out.push(s);
            }
        }
    }
    out.extend(rec.holds.iter().map(|h| format!("{} {}", h.q, hold_line(&h.pick, &h.does))));
    out.extend(rec.books.iter().map(|b| format!("'{}' 예약을 만들어요. {}", b.text, book_line(&b.when))));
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
    let rows = Some(line).filter(|l| !l.is_empty()).into_iter().chain((!full).then_some(see)).chain(yours(hand));
    (rows.collect::<Vec<_>>().join("\n"), full)
}

/// 펼친 글.
fn opened(rec: &Rec, facts: &[Fact], mine: &[&Line], chose: &[String], hand: &[String]) -> String {
    let mut out: Vec<String> = mine.iter().map(|l| format!("{}: {}\n{}", l.text, l.line, l.detail)).collect();
    out.extend(rec.items.iter().zip(facts).map(|(x, f)| block(x, f, true)));
    out.extend(rec.ship.iter().map(|s| format!("{}\n{}", s.what, s.how)));
    out.extend(rec.holds.iter().map(|h| format!("{}\n{}", h.q, hold_line(&h.pick, &h.does))));
    out.extend(rec.books.iter().map(|b| format!("{}\n{}", b.text, book_line(&b.when))));
    out.extend((!chose.is_empty()).then(|| format!("이렇게 정했어요\n{}", chose.join("\n"))));
    out.extend((!hand.is_empty()).then(|| format!("직접 해 주실 것\n{}", hand.join("\n"))));
    out.iter().map(|b| b.trim()).collect::<Vec<_>>().join("\n\n")
}
