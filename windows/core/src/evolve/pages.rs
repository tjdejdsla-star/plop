//! 화면과 정기 점검이 부르는 주소.
use super::record::{facts, seen};
use super::{change, next, on, read, unused, Goal, Lever, State, Trial, RISK};
use crate::http::{Blob, Peer};
use crate::prelude::*;
use crate::route::need::KINDS;
use crate::route::words::trait_name;

/// 한 번에 받는 제안 / 한 줄의 길이
const MOST: usize = 6;
const LINE: usize = 200;

pub fn routes(r: &mut Router) {
    r.get("/tidyweek", |app, rq| {
        inside(rq)?;
        let work = json!({"facts": facts(&app.store), "trials": listing(&app.store)});
        Ok(json!({"v": 1, "items": unused::items(app), "facts": {}, "work": work}).into())
    });
    r.get("/evolve", |app, _| open(|| Ok(json!({"on": true, "items": listing(&app.store), "about": "같은 종류 일의 절반에만 해 보고, 나아진 것만 남겨요.", "none": "아직 해 보는 것이 없어요. 정기 점검에서 바꿔 볼 것을 골라요."}).into())));
    r.get("/evolve/page", |_, _| open(|| Ok(page())));
    r.post("/evolve", |app, rq| {
        inside(rq)?;
        open(|| Ok(take(&app.store, rq.body()?.get("items").unwrap_or(&Value::Null)).into()))
    });
    r.post("/evolve/{n}/{drop|try}", |app, rq| open(|| pick(&app.store, rq.n(0), rq.s(1))));
}

/// 켜 두지 않은 plop 에는 없는 주소다.
fn open(f: impl FnOnce() -> Res) -> Res {
    if on() {
        f()
    } else {
        bad(404, "그런 주소는 없어요.")
    }
}

fn inside(rq: &Rq) -> Result<(), Bad> {
    match &rq.from {
        Peer::Local(peer) if peer.ip().is_loopback() => Ok(()),
        _ => Err(Bad::new(403, pc!("이 PC 안에서만 쓸 수 있어요."))),
    }
}

fn page() -> Reply {
    const RULES: &str = "default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; connect-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'self'";
    let headers = vec![("cache-control", "no-store".into()), ("content-security-policy", RULES.into())];
    let html = include_str!("page.html").replace("{title}", &crate::i18n::note("자동 개선"));
    Reply::Bytes(Blob { ctype: "text/html; charset=utf-8".into(), body: html.into_bytes().into(), headers })
}

/// 정기 점검이 고른 것을 받는다 → 받은 것과, 안 받은 까닭.
pub(super) fn take(s: &Store, items: &Value) -> Value {
    change(s, |book| {
        let (mut got, mut no) = (vec![], vec![]);
        for it in items.as_array().into_iter().flatten().take(MOST) {
            match read_one(s, it, &book.trials) {
                Ok(mut t) => {
                    book.seq += 1;
                    t.id = book.seq;
                    got.push(t.id);
                    book.trials.push(t);
                }
                Err(why) => no.push(format!("{why}: {}", head(&one_line(st(&it["text"])), 40))),
            }
        }
        next(s, book);
        let got: Vec<Value> = book.trials.iter().filter(|t| got.contains(&t.id)).map(|t| json!({"id": t.id, "state": t.state})).collect();
        json!({"ok": true, "got": got, "no": no})
    })
}

fn read_one(s: &Store, it: &Value, had: &[Trial]) -> Result<Trial, &'static str> {
    let line = |k: &str, n: usize| head(&one_line(st(&it[k])), n);
    let (lever, goal) = (serde_json::from_value::<Lever>(it["lever"].clone()), serde_json::from_value::<Goal>(it["goal"].clone()));
    let (Ok(lever), Ok(goal), true) = (lever, goal, KINDS.contains(&st(&it["need"]))) else { return Err("형식이 맞지 않음") };
    let (need, text, why) = (st(&it["need"]).to_string(), line("text", 600), line("why", 200));
    let long = text.chars().count();
    if long < 12 || (lever == Lever::Note && long > LINE) {
        return Err("너무 짧거나 김");
    }
    let sign = if goal == Goal::Fail { head(st(&it["match"]).trim(), 80) } else { String::new() };
    if !sign.is_empty() && seen(s, &need, &sign) < 3 {
        return Err("기록에 세 번도 없는 오류");
    }
    let bare = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase();
    if had.iter().any(|t| bare(&t.text) == bare(&text)) {
        return Err("이미 해 본 것");
    }
    let risky = RISK.is_match(&text) || (lever == Lever::Code && RISK.is_match(&why));
    let say = Some(line("say", 60)).filter(|s| !s.is_empty()).unwrap_or_else(|| head(&text, 60));
    Ok(Trial { lever, need, goal, text, why, say, sign, state: if risky { State::Idea } else { State::Queued }, born: now(), ..Default::default() })
}

/// 사람이 붙은 한 줄을 빼거나(drop), 제안만 해 둔 것을 읽고 해 본다(try).
fn pick(s: &Store, id: i64, act: &str) -> Res {
    let done = change(s, |book| {
        let t = book.trials.iter_mut().find(|t| t.id == id && if act == "try" { t.state == State::Idea } else { t.can_drop() })?;
        if act == "try" {
            t.state = State::Queued;
        } else {
            t.end(State::Out, "직접 뺌");
        }
        next(s, book);
        Some(if act == "try" { "적용해 볼게요. 결과는 비교한 뒤 알려 드려요." } else { "뺐어요. 다음 일부터 붙지 않아요." })
    });
    match done {
        Some(say) => Ok(json!({"ok": true, "say": say}).into()),
        None => bad(404, "지금은 바꿀 수 없어요."),
    }
}

impl Trial {
    fn can_drop(&self) -> bool {
        self.lever == Lever::Note && matches!(self.state, State::Queued | State::Trial | State::In)
    }

    /// 화면의 차례와 이름.
    fn label(&self) -> (u8, &'static str) {
        match self.state {
            State::Trial => (0, "테스트 중"),
            State::Ask => (1, "답 기다림"),
            State::Making => (1, "고치는 중"),
            State::In => (2, "적용 중"),
            State::Idea => (3, "제안만"),
            State::Queued => (4, "대기 중"),
            State::Kept => (9, "적용함"),
            State::Out => (9, "제외함"),
            State::Stuck => (9, "되돌리지 못함"),
        }
    }

    fn line(&self) -> String {
        let aim = match self.goal {
            _ if !self.sign.is_empty() => "같은 오류 줄이기",
            Goal::Unmet => "못 한 것 줄이기",
            Goal::Redo => "다시 하는 일 줄이기",
            Goal::Fail => "실패한 명령 줄이기",
            Goal::Use => "사용량 줄이기",
        };
        let so_far = match &self.now {
            Some(n) => format!(" · 변경 전 {}({}개), 변경 후 {}({}개)", self.count(n.v[1]), n.n[1], self.count(n.v[0]), n.n[0]),
            None if self.state == State::Trial => " · 완료된 작업이 모이면 비교해요".into(),
            None => String::new(),
        };
        format!("{} 일에서 {aim}{so_far}", trait_name(&self.need))
    }
}

pub(super) fn listing(s: &Store) -> Vec<Value> {
    let mut all = read(s).trials;
    all.sort_by_key(|t| (t.label().0, -t.id));
    let one = |t: &Trial| {
        let (note, can_try) = (t.lever == Lever::Note, t.state == State::Idea);
        json!({"id": t.id, "lever": t.lever, "state": t.state, "label": t.label().1, "say": t.say, "text": t.text, "why": t.why, "line": t.line(), "end": t.end_why,
            "can_try": can_try, "can_drop": t.can_drop(), "about": if note { "AI에게 전달되는 지시" } else { "요청할 내용" }, "button": if can_try { "해 보기" } else { "제외하기" }})
    };
    all.iter().take(30).map(one).collect()
}
