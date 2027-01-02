//! 완주의 끝: 가장 좋은 판에 마지막 답을 받고, 기준마다의 판정을 붙여 보통 일과 같은 길로 넘긴다(server/finish.py 의 close·last_words·result).
use super::book::Made;
use super::run::{Run, Way};
use super::table::{Claim, Do};
use super::{snap, words};
use crate::drafts;
use crate::engines;
use crate::prelude::*;
use crate::prompts;
use crate::result::files;
use crate::result::lines;
use crate::threads::text::rx;
use crate::work::trial::{self, Check, Found, Verdict};
use crate::work::{fit, lean, shots};
use std::collections::BTreeSet;

rx!(ASKED, r"(?m)^[ \t]*확인할 것[ \t]*[:：].*$\n?");

impl Run<'_> {
    pub fn close(&mut self, job: Do, again: bool) -> Option<Way> {
        if !again {
            self.begin(job, json!({}));
        }
        let at = self.at();
        let last = self.last_words(job.name());
        if self.gone(at) {
            return None;
        }
        self.done(at, "done", json!({"final": last}));
        let over = self.b.lock().t.end.is_some();
        over.then(|| self.result())
    }

    /// 이미 끝맺은 일. 지금 결과로 마치기로 했으면 마지막 답만 남았다.
    pub fn over(&mut self, end: &str) -> Option<Way> {
        if self.b.lock().last_words.is_empty() {
            self.show(Do::Finish);
            let last = self.last_words(end);
            if self.halted() {
                return None;
            }
            let line = self.final_line(end, last);
            // 대조하는 사이 들어온 새 부탁에 옛 답을 붙이지 않는다.
            let _guard = self.app.store.lock();
            if self.b.lock().t.end.as_deref() != Some(end) {
                return None;
            }
            self.add(line);
        }
        Some(self.result())
    }

    /// '지금 결과로 마치기'는 이미 단계를 비웠다. 새 파일을 옛 판으로 덮지도,
    /// 멈추라고 한 검토를 다시 시작하지도 않고, 새 판에는 통과 근거를 물려주지 않는다.
    fn final_line(&self, end: &str, last: String) -> Value {
        let unchanged = || json!({"t":"final","final":last});
        if end != "enough" {
            return unchanged();
        }
        let (made, ver) = {
            let b = self.b.lock();
            (b.now().cloned().unwrap_or_default(), b.made.keys().next_back().copied().unwrap_or(0) + 1)
        };
        if made.snap.bare() {
            return unchanged();
        }
        let now = snap::take(self.app, self.jid, &made.said);
        if made.snap == now {
            return unchanged();
        }
        let file = now.files.keys().next().map_or("없음".into(), |p| files::relative(p));
        let said = format!("마치는 동안 파일이 바뀌어 최신 결과는 확인하지 못했어요.\n\n요약: 최신 파일 확인이 남았어요\n파일: {file}");
        json!({"t":"final","final":said,"said":said,"ver":ver,"snap":now})
    }

    /// 마지막 답: 답의 꼴을 이제야 주고, 만든 대화에 한 번 묻는다. 물을 수 없으면 있는 글로 맺는다.
    fn last_words(&mut self, end: &str) -> String {
        let (ver, theirs, since) = {
            let b = self.b.lock();
            (b.t.ver, b.maker.is_empty(), b.since)
        };
        self.restore(ver);
        let made = self.b.lock().now().cloned().unwrap_or_default();
        if theirs && ["finish", "left"].contains(&end) {
            return made.said; // 이미 있던 결과를 확인만 했다: 답도 이미 있다
        }
        let plain = made.snap.bare(); // 결과가 글 그 자체면 확인한 그 글을 그대로 쓴다
        let (mut said, mut told) = (String::new(), false);
        if engines::resting(self.app, self.c.engine.name()).is_none() {
            if shots::missing(&self.app.store, self.jid, since) {
                self.ask_only(shots::ASK, &made, false);
            }
            let raw = self.ask_only(&self.closing_text(end, plain), &made, true).unwrap_or_default();
            said = words::plain(lines::reported(&raw));
            told = lines::is_said(&raw);
        }
        let (mut body, mut ends) = words::split(&said);
        if plain || said.is_empty() {
            let (own, tail) = words::split(&made.said);
            (body, ends, told) = (own, if ends.is_empty() { tail } else { ends }, made.told);
        }
        let picks = self.picks();
        if !picks.is_empty() && lines::raw(&body, "시안").len() < 2 {
            body += &format!("\n\n{picks}");
        }
        if ends.is_empty() {
            let file = made.snap.files.keys().next().map_or("없음".into(), |p| files::relative(p));
            ends = format!("요약: {}\n파일: {file}", words::first(&made.said));
        }
        words::marked(format!("{body}\n\n{ends}").trim(), told)
    }

    /// 답을 쓰는 사이에 다른 곳에서 고친 파일을 옛 판으로 덮지 않는다.
    /// 새로 바뀐 판은 먼저 확인하고, 그사이 이미 한 외부 동작을 반복하지 않는다.
    fn ask_only(&mut self, text: &str, made: &Made, report: bool) -> Option<String> {
        if self.halted() {
            return None;
        }
        let prior;
        let prompt = if report && self.sid.is_none() && !made.said.is_empty() {
            prior = format!("[확인한 결과 원문]\n{}\n\n{text}", head(&made.said, 4000));
            &prior
        } else {
            text
        };
        let at = self.at();
        let took = self.request(prompt, false, report);
        if report && !self.gone(at) && !made.snap.bare() {
            let now = snap::take(self.app, self.jid, &made.said);
            if made.snap != now && !self.gone(at) {
                self.changed(at, now);
                return None;
            }
        }
        took.out.ok().then_some(took.out.text)
    }

    /// 바뀐 시점에 판을 올린다. 그래야 다시 확인할 때와 답을 쓸 때 같은 판을 본다.
    pub(super) fn changed(&self, at: Option<(i64, i64)>, now: snap::Snap) {
        let ver = self.b.lock().made.keys().next_back().copied().unwrap_or(0) + 1;
        let file = now.files.keys().next().map_or("없음".into(), |p| files::relative(p));
        let said = format!("파일이 바뀌어 새 판을 다시 확인했어요.\n요약: 최신 파일로 다시 확인했어요\n파일: {file}");
        self.done(at, "changed", json!({"ver":ver,"snap":now,"said":said}));
        self.app.store.note_quiet(self.jid, "확인하던 파일이 바뀌어서 최신 판을 확인해요.");
    }

    fn closing_text(&self, end: &str, plain: bool) -> String {
        let b = self.b.lock();
        let (yours, done) = (b.yours(), ["finish", "left"].contains(&end));
        let wants = |k: &str, claim: Option<Claim>| match done {
            true => yours.iter().any(|y| y == k),
            false => claim == Some(Claim::Fail) || end == "enough" && claim != Some(Claim::Pass),
        };
        let row = |r: &super::book::Line<'_>| {
            let what = if r.key == "0" { "하신 말씀 가운데".into() } else { head(&one_line(r.text), 200) };
            let how = b.why.get(r.key).map(|w| w.how.as_str()).filter(|h| !h.is_empty()).unwrap_or("직접 보셔야 알아요");
            format!("{}. {what}: {how}", r.no)
        };
        let left: Vec<String> = b.rows().iter().filter(|r| wants(r.key, b.claim(r))).map(row).collect();
        let part = if left.is_empty() && end == "left" { "finish" } else { end };
        let rows = if left.is_empty() { "- 없음".into() } else { left.join("\n") };
        let keep = if plain { format!(" {}", words::say("keep", &[])) } else { String::new() };
        let form = lean::answer(&fit::text(&prompts::read("work.md")));
        words::say("close", &[("state", &words::say(part, &[("rows", &rows)])), ("keep", &keep), ("form", &form)])
    }

    /// 여러 안을 만든 일이면 안마다 적은 줄. 고르는 화면이 이 줄을 읽는다. 이미 고르셨으면 빈 글.
    fn picks(&self) -> String {
        if drafts::is_picked(&self.app.store, self.jid) {
            return String::new();
        }
        let b = self.b.lock();
        let rows = b.made.range(..=b.t.ver).rev().map(|(_, m)| lines::raw(&m.said, "시안")).find(|r| r.len() > 1);
        rows.unwrap_or_default().iter().map(|r| format!("시안: {r}")).collect::<Vec<_>>().join("\n")
    }

    /// 결과 글과 판정. 뒤는 보통 일과 같은 길로 간다(보고, 원본에 합치기, 끝맺기).
    pub fn result(&self) -> Way {
        let (s, jid) = (&self.app.store, self.jid);
        let (v, who, fixed, end, mut text, human) = {
            let b = self.b.lock();
            let names: BTreeSet<&str> = b.why.values().flat_map(|w| w.who.iter().map(String::as_str)).collect();
            let who = if names.is_empty() { "사용자".to_string() } else { names.into_iter().collect::<Vec<_>>().join(" · ") };
            let human: Vec<_> = b.rows().into_iter().filter(|r| r.crit.claim == Some(Claim::Human)).map(|r| r.text.to_string()).collect();
            (Verdict::of_checks(checks(&b)), who, b.t.rounds > 0, b.t.end.clone().unwrap_or_default(), b.last_words.clone(), human)
        };
        trial::unmark(s, jid);
        trial::record(s, jid, &v, &who, &human);
        let stamp = match v.ok {
            Some(true) if !human.is_empty() => " · 직접 확인 필요",
            Some(true) if v.checks.is_empty() => " · 미확인",
            Some(true) => {
                s.mark_job(jid, "pass", None);
                if fixed {
                    " · 실행 검토 결과를 반영했어요"
                } else {
                    " · 실행 검토 통과"
                }
            }
            Some(false) => {
                trial::mark(s, jid, &v);
                ""
            }
            None => "",
        };
        if end == "finish" {
            // 다른 AI 들이 모두 해 봤으면 사용자에게 또 봐 달라고 하지 않는다. 앞서 부탁해 둔 것도 거둔다
            text = ASKED.replace_all(&text, "").trim_end().into();
            s.x("UPDATE mine SET status='dropped', done_at=? WHERE status='open' AND kind='check' AND job_id=?", (now(), jid));
        }
        let told = !lines::raw(&text, "못 한 것").is_empty();
        text += &if told { v.rows(&who, fixed) } else { v.tail(&who, fixed) };
        let mut took = self.call.kept(text, self.call.began);
        took.stamp = stamp;
        Way::Took(Box::new(took))
    }
}

/// 직접 확인한 항목도 일반 검토와 같은 기록에 반영한다. 원본 반영이나 외부 전송에 대한 허가는 아니다.
pub(super) fn checked(s: &crate::store::Store, b: &super::book::Book) -> bool {
    let human = b.rows().into_iter().filter(|r| r.crit.claim == Some(Claim::Human)).map(|r| r.text.to_owned()).collect::<Vec<_>>();
    trial::record(s, b.jid, &Verdict::of_checks(checks(b)), "사용자", &human)
}

/// AI 가 볼 수 있던 기준마다의 판정.
fn checks(b: &super::book::Book) -> Vec<Check> {
    let seen = b.rows().into_iter().filter(|r| r.crit.claim != Some(Claim::Human));
    let check = |r: super::book::Line<'_>| Check {
        found: match b.claim(&r) {
            Some(Claim::Pass) => Found::Pass,
            Some(Claim::Fail) => Found::Bad,
            _ => Found::Unsure,
        },
        what: if r.key == "0" { "하신 말씀 그대로".into() } else { head(&one_line(r.text), 200) },
        how: b.why.get(r.key).map(|w| one_line(&w.how)).filter(|h| !h.is_empty()).unwrap_or_else(|| "-".into()),
    };
    seen.map(check).collect()
}
