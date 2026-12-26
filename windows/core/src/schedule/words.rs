//! 예약을 두고 하는 말(server/schedule.py _made_text, _line, brief, list_text).
use super::event;
use super::row::{live, Booked, DAILY, REMIND};
use super::when::say;
use crate::i18n;
use crate::prelude::*;

/// 낱말에 을·를을 붙인다. 뒤의 따옴표와 괄호는 건너뛰고 받침을 본다.
pub fn object(word: &str) -> String {
    let core = word.trim_end_matches(['"', '\'', ')', ']', ' ', '.', '!', '?', '~']);
    format!("{word}{}", if jong(core) { "을" } else { "를" })
}

/// "8시" → "8시예요", "30분" → "30분이에요".
pub fn is(word: &str) -> String {
    format!("{word}{}", if jong(word) { "이에요" } else { "예요" })
}

/// 새로 적은 예약을 알리는 말. 때를 가운데 끼운 문장이라 사전으로 옮기지 않고 언어마다 따로 짓는다.
pub fn made(b: &Booked) -> String {
    if i18n::is_ko() {
        made_ko(b, now())
    } else {
        made_en(b, now())
    }
}

fn made_ko(b: &Booked, at: f64) -> String {
    let what = if b.kind == REMIND { format!("알림 \"{}\"", b.text) } else { format!("\"{}\"", b.text) };
    let act = if b.kind == REMIND { "보낼게요" } else { "시작할게요" };
    let next = b.next.map(|t| say::time(t, at)).unwrap_or_default();
    let base = if b.rule.repeats() {
        let when = b.say(at) + if b.rule.kind == super::when::rule::Kind::Every { "" } else { "에" };
        format!("예약했어요({}번). {when} {} {act}. 첫 차례는 {}.", b.id, object(&what), is(&next))
    } else {
        format!("예약했어요({}번). {next}에 {} {act}.", b.id, object(&what))
    };
    let off = if b.status == "paused" { " 새로 받은 예약이라 꺼 둔 채로 두었어요." } else { "" };
    base + &extra(b, at) + off
}

fn extra(b: &Booked, at: f64) -> String {
    let mut bits = vec![];
    if let Some(t) = b.more.until {
        bits.push(say::until(t, at));
    }
    if let Some(n) = b.more.max_runs {
        bits.push(format!("{n}번만"));
    }
    if b.checks.file.is_some() || b.checks.url.is_some() {
        bits.push(if b.checks.file.is_some() { "파일이 바뀌었을 때만".into() } else { "페이지가 바뀌었을 때만".into() });
    }
    if b.checks.mail {
        bits.push("새 메일이 있을 때만".into());
    }
    if b.quiet {
        bits.push("달라진 게 없으면 알리지 않고 같은 스레드에 이어서".into());
    }
    if let Some(p) = &b.project {
        bits.push(format!("{p} 프로젝트에서"));
    }
    if bits.is_empty() {
        String::new()
    } else {
        format!(" {} 할게요.", bits.join(", "))
    }
}

fn made_en(b: &Booked, at: f64) -> String {
    let next = b.next.map(|t| say::time(t, at)).unwrap_or_default();
    let head = if b.kind == REMIND { "Reminder set" } else { "Scheduled" };
    let mut out = vec![format!("{head} (no. {}): \"{}\" {}.", b.id, b.text, if b.rule.repeats() { b.say(at) } else { next.clone() })];
    if b.rule.repeats() {
        out.push(format!("First time: {next}."));
    }
    if let Some(n) = b.more.max_runs {
        out.push(if n == 1 { "Only once.".into() } else { format!("Only {n} times.") });
    }
    if let Some(t) = b.more.until {
        out.push(format!("Runs {}.", say::until(t, at)));
    }
    if b.checks.file.is_some() || b.checks.url.is_some() {
        out.push(format!("Only when the {} has changed.", if b.checks.file.is_some() { "file" } else { "page" }));
    }
    if b.checks.mail {
        out.push("Only when there is new mail.".into());
    }
    if b.quiet {
        out.push("No notification when nothing has changed.".into());
    }
    if let Some(p) = &b.project {
        out.push(format!("In the {p} project."));
    }
    if b.status == "paused" {
        out.push("It came from outside, so it starts turned off.".into());
    }
    out.join(" ")
}

/// 한 줄: "3번. 매일 오전 8시: 날씨 알려 줘". tell 은 알리기만 하는 예약 앞에 붙일 말.
pub fn line(b: &Booked, tell: &str) -> String {
    let at = now();
    let (when, what) = match b.event() {
        Some(e) => (event::say(e, at), e.title.clone()),
        None if b.kind == DAILY => (b.say(at), "하루 정리".into()),
        None => (b.say(at), format!("{}{}", if b.kind == REMIND { tell } else { "" }, b.text)),
    };
    format!("{}번. {when}: {what}", b.id)
}

/// 대화 AI 의 현황에 넣을 예약과 일정. 번호를 알아야 "아침 날씨는 그만 보내 줘"를 그 예약으로 알아듣는다.
pub fn brief(s: &Store) -> Vec<String> {
    let one = |b: &Booked| {
        let name = if b.event().is_some() { "일정" } else { "예약" };
        format!("- {name} {}{}", head(&line(b, "알림: "), 160), if b.status == "paused" { " (멈춰 둠)" } else { "" })
    };
    live(s).iter().take(10).map(one).collect()
}

/// "예약 목록"의 답.
pub fn list(s: &Store) -> String {
    let (rows, at) = (live(s), now());
    if rows.is_empty() {
        return "예약해 둔 것이 없어요. \"내일 아침 8시에 …\", \"매주 월요일 8시에 …\"처럼 때를 붙여 말하면 예약해요.".into();
    }
    let mut out = vec![format!("예약 {}개", rows.len())];
    for b in &rows {
        let tail = match b.next {
            _ if b.status == "paused" => " (멈춰 둠)".into(),
            Some(t) if b.rule.repeats() => format!(" (다음 {})", say::time(t, at)),
            _ => String::new(),
        };
        out.push(line(b, "") + &tail);
    }
    out.join("\n")
}
