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
            if self.halted() || self.b.lock().t.end.is_none() {
                return None;
            }
            self.add(json!({"t": "final", "final": last}));
        }
        Some(self.result())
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
                self.ask_only(shots::ASK, &made);
            }
            let raw = self.ask_only(&self.closing_text(end, plain), &made).unwrap_or_default();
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

    /// 답만 받는다. 그사이 파일을 바꿨으면 확인한 판으로 되돌린다.
    fn ask_only(&mut self, text: &str, made: &Made) -> Option<String> {
        if self.halted() {
            return None;
        }
        let took = self.ask(text, false);
        let now = snap::take(self.app, self.jid, "");
        if !made.snap.same(&now) && !self.halted() {
            snap::put_back(self.app, self.jid, &made.snap, &now, None);
        }
        took.out.ok().then_some(took.out.text)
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
        let left: Vec<String> = b.rows().iter().filter(|r| wants(r.key, r.crit.claim)).map(row).collect();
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
        let (v, who, fixed, end, mut text) = {
            let b = self.b.lock();
            let names: BTreeSet<&str> = b.why.values().flat_map(|w| w.who.iter().map(String::as_str)).collect();
            let who = if names.is_empty() { "사용자".to_string() } else { names.into_iter().collect::<Vec<_>>().join(" · ") };
            (Verdict::of_checks(checks(&b)), who, b.t.rounds > 0, b.t.end.clone().unwrap_or_default(), b.last_words.clone())
        };
        trial::unmark(s, jid);
        let stamp = match v.ok {
            Some(true) => {
                s.mark_job(jid, "pass", None);
                if fixed {
                    " · 직접 돌려 본 검토를 반영했어요"
                } else {
                    " · 직접 돌려 본 검토 통과"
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

/// AI 가 볼 수 있던 기준마다의 판정.
fn checks(b: &super::book::Book) -> Vec<Check> {
    let seen = b.rows().into_iter().filter(|r| r.crit.claim != Some(Claim::Human));
    let check = |r: super::book::Line<'_>| Check {
        found: match r.crit.claim {
            Some(Claim::Pass) => Found::Pass,
            Some(Claim::Fail) => Found::Bad,
            _ => Found::Unsure,
        },
        what: if r.key == "0" { "하신 말씀 그대로".into() } else { head(&one_line(r.text), 200) },
        how: b.why.get(r.key).map(|w| one_line(&w.how)).filter(|h| !h.is_empty()).unwrap_or_else(|| "-".into()),
    };
    seen.map(check).collect()
}
