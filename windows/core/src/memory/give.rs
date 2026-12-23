//! 기억을 AI 에게 건네고, 답에서 새 기억을 받는다(server/aboutme.py pick·context·learn).
use super::book::{self, Item, Rules};
use super::say::told;
use super::sheet;
use super::words::{clean, has, refuse, rx, words};
use crate::prelude::*;

/// 한 번에 건네는 줄 수와 글자 수.
const LINES: usize = 14;
const CHARS: usize = 1000;

const HEADER: &str = "[기억해 둔 것] {owner}이(가) 전에 알려 준 기준과 사정이다. 받은 말에 다르게 적혀 있으면 받은 말이 먼저다. 이번 말과 관계없는 줄은 무시하고, 기억하고 있다고 굳이 말하지 않는다.";
const LEARN: &str = "[기억 남기기] 받은 말에서 {owner}이(가) 앞으로도 계속 쓰일 자기 사정·취향·기준을 새로 알려 줬거나 기억해 달라고 했을 때만(예: \"나는 ○○야\", \"○○는 늘 ○○ 기준이야\", \"앞으로 ○○는 ○○하게 해 줘\"), \
    답을 다 쓴 뒤 맨 끝에 따로 한 줄로 `[기억] 한 문장` 을 적는다. 위 [기억해 둔 것]의 어느 줄을 바꾸는 말이면 그 번호를 넣어 `[기억 3] 새 문장`, 잊어 달라는 말이면 `[기억 3] 지우기` 로 적는다. \
    기억하거나 잊어 달라는 말뿐이면 다른 말 없이 그 줄만 쓴다. \
    한 번에 많아야 두 줄. 이번 한 번만 해당하는 말, 때가 정해진 할 일, 물음, 이미 기억해 둔 것, 네가 짐작한 것, 남의 이름·개인정보·비밀번호는 적지 않는다. 대부분의 말에는 적을 것이 없다.";
/// 알아챈 것은 적지 않기로 했을 때(me.learn 이 off).
const LEARN_ASKED: &str = "[기억 남기기] {owner}이(가) 기억해 달라고 했거나 앞으로 늘 그렇게 해 달라고 한 것만 맨 끝에 따로 한 줄로 `[기억] 한 문장`, 잊어 달라고 한 것은 위 [기억해 둔 것]의 번호로 `[기억 3] 지우기` 로 적는다. \
    그런 말뿐이면 다른 말 없이 그 줄만 쓴다. 스스로 알게 된 것은 적지 않는다.";
const LEARN_PROJECT: &str =
    "[프로젝트 기억 남기기] 이번 말은 '{name}' 프로젝트에서 왔다. 그 프로젝트에서만 계속 쓰일 정한 것·지킬 것·이름을 새로 알려 줬을 때만 \
    `[기억] ` 대신 `[기억 프로젝트] 한 문장` 으로 적는다. 사람 자신에 대한 것은 그대로 `[기억]`. 이미 프로젝트 기억에 있는 것은 적지 않는다.";
const OFF: &str = "[기억하기 꺼짐] 앞으로도 기억해 달라는 말에는 설정에서 기억하기를 켜면 된다고 알려 준다.";

rx! {
    MARK = r"^\[기억(?:\s*(?P<at>\d{1,4}|프로젝트))?\]\s*(?P<x>.*)$";
    GONE = r"^(?:지우기|지움|지워\s*(?:줘)?|삭제|잊기|없애기)[\s.]*$";
    // 직접 부탁한 말에 드는 낱말. 하나도 없으면 AI 가 스스로 알아챈 것이다
    ASKED = r"기억|잊|앞으로|(?:이제|지금|다음)부터|항상|(?<![가-힣])늘\s|언제나|매번";
}

/// 대화에 건넬 덩어리와, 거기 든 기억의 번호.
#[derive(Default)]
pub struct Given {
    pub text: String,
    pub ids: Vec<i64>,
}

/// 대화 AI 에게: 기억해 둔 것, 이 프로젝트의 한 장, 새로 알게 된 것을 남기는 법.
pub fn for_talk(app: &A, text: &str, project: Option<&str>) -> Given {
    let r = book::rules();
    if !r.on {
        return Given { text: OFF.into(), ids: vec![] };
    }
    let (mut parts, ids) = known(app, text, false, project);
    let learn = if r.learn == "off" { LEARN_ASKED } else { LEARN };
    parts.push(learn.replace("{owner}", &conf::owner_name()));
    if let Some(name) = project.filter(|_| r.learn != "off") {
        parts.push(LEARN_PROJECT.replace("{name}", name));
    }
    Given { text: parts.join("\n\n"), ids }
}

/// 일을 맡은 AI 에게: 기억해 둔 것과 이 프로젝트의 한 장. 없으면 빈 글.
pub fn for_work(app: &A, text: &str, project: Option<&str>) -> String {
    if !book::rules().on {
        return String::new();
    }
    let (parts, _) = known(app, text, true, project);
    parts.iter().map(|p| format!("\n\n{p}")).collect()
}

/// 사람 자신에 대해 알려 준 것(제안이 관심사로 본다). 답하는 방식과 자리, 지킬 기준은 관심사가 아니라 뺀다.
pub fn interests(app: &A) -> Vec<String> {
    if !book::rules().on {
        return vec![];
    }
    let own = |i: &&Item| !["tone", "place", "base"].contains(&i.kind.as_str());
    book::read(app).items.iter().filter(own).map(|i| head(&i.text, 100)).collect()
}

fn known(app: &A, text: &str, work: bool, project: Option<&str>) -> (Vec<String>, Vec<i64>) {
    let items = pick(app, text, work);
    let ids: Vec<i64> = items.iter().map(|i| i.id).collect();
    let mut parts = vec![];
    if !items.is_empty() {
        let lines: Vec<String> = items.iter().map(|i| format!("- ({}) {}", i.id, i.text)).collect();
        parts.push(format!("{}\n{}", HEADER.replace("{owner}", &conf::owner_name()), lines.join("\n")));
        book::touch(app, &ids);
    }
    parts.extend(project.map(|p| sheet::note(&app.store, p)).filter(|n| !n.is_empty()));
    (parts, ids)
}

/// 이번 말에 건넬 것: 고정한 것, 낱말이 겹치는 것, 늘 쓰이는 칸, 새것 차례로 정해진 양까지.
fn pick(app: &A, text: &str, work: bool) -> Vec<Item> {
    let mut items = book::read(app).items;
    let want = words(&head(text, 2000));
    let often = |i: &Item| ["base", "tone", "me"].contains(&i.kind.as_str()) || (work && i.kind == "place");
    items.sort_by_cached_key(|i| {
        let near = words(&i.text).intersection(&want).count();
        (!i.pin, std::cmp::Reverse(near), !often(i), std::cmp::Reverse((i.at * 1000.0) as i64))
    });
    let mut used = 0;
    let fits = |i: &Item| {
        used += i.text.chars().count();
        used <= CHARS
    };
    items.into_iter().take(LINES).take_while(fits).collect()
}

/// 건넨 기억이 모두 아직 있나. 잊어 달라고 한 것이나 꺼 둔 기억을 하던 대화가 계속 들고 있지 않게, 하나라도 없으면 새 대화로 연다.
pub fn still(app: &A, ids: &[i64]) -> bool {
    ids.is_empty()
        || (book::rules().on && {
            let b = book::read(app);
            ids.iter().all(|id| b.items.iter().any(|i| i.id == *id))
        })
}

/// 답에 적힌 `[기억 …]` 줄들대로 적거나 지우고, 답 끝에 붙일 알림 줄들을 준다. said 는 사용자가 한 말.
pub fn learn(app: &A, marks: &[String], said: &str, project: Option<&str>) -> Vec<String> {
    let r = book::rules();
    if !r.on {
        return vec![];
    }
    let (mut mine, mut theirs) = (vec![], vec![]);
    for c in marks.iter().filter_map(|m| MARK.captures(m).ok().flatten()) {
        let at = c.name("at").map(|m| m.as_str());
        let fact = clean(c.name("x").map_or("", |m| m.as_str()));
        match at {
            Some("프로젝트") => theirs.push(fact),
            n => mine.push((n.and_then(|n| n.parse::<i64>().ok()), fact)),
        }
    }
    let mut notes = vec![];
    // 먼저 묻기로 했으면 프로젝트 기억은 스스로 적지 않는다
    if let Some(name) = project.filter(|_| r.learn == "auto") {
        let new = theirs.iter().take(2).filter(|f| sheet::add(app, name, f));
        notes.extend(new.map(|f| format!("'{name}' 기억에 적어 둘게요: {f}")));
    }
    let (gone, kept): (Vec<_>, Vec<_>) = mine.into_iter().partition(|(at, f)| at.is_some() && has(&GONE, f));
    let gone: Vec<i64> = gone.into_iter().take(20).filter_map(|(at, _)| at).collect();
    let asked = has(&ASKED, said);
    if !gone.is_empty() {
        let out = book::change(app, |b| (b.forget(|i| gone.contains(&i.id)), true));
        notes.extend(out.iter().map(|i| format!("잊었어요: {}", i.text)));
        if out.is_empty() && asked {
            notes.push("지울 기억이 없어요.".into()); // 없는 번호를 짚었으면 답이 비지 않게
        }
    }
    notes.extend(kept.iter().filter(|(_, f)| !has(&GONE, f)).take(2).filter_map(|(at, f)| note(app, &r, *at, f, asked)));
    notes
}

/// 알아챈 말 하나를 설정대로 적거나 묻는다 → 알릴 말. asked 는 기억해 달라고 직접 말했나.
fn note(app: &A, r: &Rules, at: Option<i64>, fact: &str, asked: bool) -> Option<String> {
    if let Some(why) = refuse(fact) {
        return Some(why).filter(|_| asked && fact.chars().count() >= 2);
    }
    if !asked && r.learn == "off" {
        return None;
    }
    if !asked && r.learn == "ask" {
        let new = book::change(app, |b| {
            let new = b.wonder(fact);
            (new, new)
        });
        return new.then(|| format!("기억해 둘까요: {fact}\n(\"응 기억해 줘\" 또는 \"아니\")"));
    }
    let put = book::change(app, |b| (b.put(fact, if asked { "said" } else { "noticed" }, at, r.most), true));
    match put {
        _ if asked => Some(told(&put)),
        book::Put::New(_) => Some(told(&put) + "\n(아니면 \"방금 거 잊어 줘\")"),
        book::Put::Changed(..) => Some(told(&put)),
        _ => None,
    }
}
