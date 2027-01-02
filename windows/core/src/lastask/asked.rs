//! 마지막 카드의 물음과 단추. 한두 가지면 그 일을 그대로 묻고, 더 많으면 가장 되돌리기 어려운 일을 앞세워 몇 가지인지 묻는다.
//! 알림에도 나가므로 AI 가 지은 제목은 넣지 않는다.
use super::read::{counted, place, spot, Fact};
use super::words::{BOOK, DECIDED};
use super::Rec;
use crate::ship;
use std::path::PathBuf;

const MERGE: &str = "합치기";
const GO: &str = "진행하기";
/// 되돌리기 어렵거나 외부로 나가는 것부터
const HEAVY: [&str; 3] = ["지우기", "보내기", ship::KIND];
/// 이보다 긴 물음은 합치기 뒤에 이어 묻지 않는다
const LONG: usize = 24;

/// 원본에 합치는 것 말고 할 일 한 갈래.
struct Work {
    yes: String,
    /// 이것뿐일 때의 물음
    ask: String,
    /// '원본에 합치고' 뒤에 이을 물음
    also: String,
    /// 여럿을 대표해 부를 이름
    name: String,
}

fn work(yes: &str, ask: impl Into<String>, name: impl Into<String>) -> Work {
    let ask = ask.into();
    Work { yes: yes.into(), also: ask.clone(), ask, name: name.into() }
}

/// 카드에 담긴 것이 이름 붙은 동작 하나뿐이면 그것. 물음이 이미 무엇을 하는지 말한다.
pub fn alone<'a>(rec: &Rec, facts: &'a [Fact]) -> Option<&'a Fact> {
    facts
        .first()
        .filter(|f| facts.len() == 1 && !f.ask.is_empty() && rec.sites.is_empty() && rec.ship.is_none() && rec.holds.is_empty() && rec.books.is_empty())
}

/// 원본에 합칠 것: '책방 변경 내용'.
fn mine(rec: &Rec) -> Option<String> {
    let mut all: Vec<&PathBuf> = rec.sites.iter().map(|s| &s.origin).collect();
    all.sort();
    all.dedup();
    match all.as_slice() {
        [] => None,
        [one] => Some(format!("{} 변경 내용", place(one))),
        many => Some(format!("프로젝트 {}개의 변경 내용", many.len())),
    }
}

/// 저장소나 서비스에 올리는 것. 곳이 여럿이면 하나만 적지 않는다.
fn upload(rec: &Rec, facts: &[Fact]) -> Option<Work> {
    let mut to: Vec<_> = facts.iter().flat_map(|f| &f.push).map(|p| (p.site.as_str(), p.repo.as_str())).collect();
    to.sort_unstable();
    to.dedup();
    if to.is_empty() && rec.ship.is_none() {
        return None;
    }
    let one = to.first().filter(|t| rec.ship.is_none() && to.iter().all(|x| x.0 == t.0));
    let at = one.map_or(String::new(), |t| format!("{}에 ", t.0));
    let what = match to.as_slice() {
        [(_, repo)] if one.is_some() => format!("{} 저장소를", repo.rsplit('/').next().unwrap_or(repo)),
        many if rec.ship.is_none() => format!("저장소 {}개를", many.len()),
        _ => "변경 내용을".into(),
    };
    let new = work(ship::KIND, format!("{what} {at}올릴까요?"), if at.is_empty() { "변경 내용 올리기".into() } else { format!("{at}올리기") });
    // 방금 합친 그 원본에서 올리는 것이면 무엇을 올리는지는 앞에서 말했다
    let own = |f: &Fact| rec.sites.iter().any(|s| f.cwd.starts_with(&s.origin));
    let same = facts.iter().filter(|f| !f.push.is_empty()).all(own);
    Some(if same { Work { also: format!("{at}올릴까요?"), ..new } } else { new })
}

/// 다 읽어 낸 것: 지우기, 메일 보내기, 올리기.
fn known(rec: &Rec, facts: &[Fact]) -> Vec<Work> {
    let mut out = vec![];
    let gone: Vec<PathBuf> = facts.iter().flat_map(|f| f.gone.iter().map(|p| f.cwd.join(spot(p)))).collect();
    if !gone.is_empty() {
        let what = counted(&gone);
        out.push(work("지우기", format!("{what}를 지울까요?"), format!("{what} 지우기")));
    }
    match facts.iter().filter(|f| f.mail).count() {
        0 => {}
        1 => out.push(work("보내기", "메일을 보낼까요?", "메일 보내기")),
        n => out.push(work("보내기", format!("메일 {n}통을 보낼까요?"), "메일 보내기")),
    }
    out.extend(upload(rec, facts));
    out
}

/// plop 이 이름을 아는 동작. 결과 글에 적힌 올리기는 AI 의 글일 수 있어, 아는 곳의 이름으로만 부른다.
fn named(f: &Fact) -> Work {
    if !f.ships {
        return work(&f.kind, &f.ask, &f.text);
    }
    let to = ship::where_to(&f.text);
    Work { also: "올릴까요?".into(), ..work(ship::KIND, &f.ask, if to == ship::KIND { "변경 내용 올리기" } else { to }) }
}

/// 할 일의 갈래들. 되돌리기 어려운 것부터.
fn works(rec: &Rec, facts: &[Fact]) -> Vec<Work> {
    let mut out = known(rec, facts);
    for f in facts.iter().filter(|f| !f.mail && !f.ask.is_empty()) {
        if !out.iter().any(|w| w.ask == f.ask) {
            out.push(named(f));
        }
    }
    let bare: Vec<&Fact> = facts.iter().filter(|f| !f.mail && f.ask.is_empty()).collect();
    match bare.iter().filter(|f| f.blind).count() {
        0 => {}
        n => out.push(work("실행하기", format!("명령 {n}개를 실행할까요?"), "명령 실행하기")),
    }
    if bare.iter().any(|f| !f.blind && !f.other && f.push.is_empty() && f.gone.is_empty()) {
        out.push(work("실행하기", "코드를 실행할까요?", "코드 실행하기"));
    }
    if !rec.holds.is_empty() {
        out.push(work(GO, "추천대로 진행할까요?", DECIDED));
    }
    match rec.books.len() {
        0 => {}
        1 => out.push(work(BOOK, "예약을 만들까요?", BOOK)),
        n => out.push(work(BOOK, format!("예약 {n}개를 만들까요?"), BOOK)),
    }
    let tools: Vec<&&Fact> = bare.iter().filter(|f| f.other).collect();
    if let Some(f) = tools.first() {
        out.push(work(&f.kind, format!("작업 {}개를 진행할까요?", tools.len()), &f.kind));
    }
    out.sort_by_key(|w| HEAVY.iter().position(|k| *k == w.yes).unwrap_or(HEAVY.len()));
    out
}

/// 단추와 물음.
pub fn asked(rec: &Rec, facts: &[Fact]) -> (String, String) {
    if let Some(f) = alone(rec, facts) {
        return (f.kind.clone(), f.ask.clone());
    }
    let (mine, all) = (mine(rec), works(rec, facts));
    let heavy = all.first().filter(|w| HEAVY.contains(&w.yes.as_str()));
    match (&mine, all.as_slice()) {
        (None, [one]) => (one.yes.clone(), one.ask.clone()),
        (Some(m), []) => (MERGE.into(), format!("{m}을 원본에 합칠까요?")),
        (Some(m), [one]) if one.also.chars().count() <= LONG => (heavy.map_or(GO, |w| w.yes.as_str()).into(), format!("{m}을 원본에 합치고 {}", one.also)),
        _ => {
            let lines = rec.sites.len() + facts.len() + usize::from(rec.ship.is_some()) + rec.holds.len() + rec.books.len();
            let n = lines.max(all.len() + usize::from(mine.is_some()));
            let name = heavy.map(|w| w.name.clone()).or(mine.as_ref().map(|m| format!("{m} 합치기"))).or(all.first().map(|w| w.name.clone()));
            (GO.into(), format!("{} 등 {n}가지 작업을 진행할까요?", name.unwrap_or_default()))
        }
    }
}
