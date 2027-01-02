//! 사용 한도가 모자랄 때(server/limitwatch.py).
//!
//!   state.limit  한 줄 알림: 모두 한도에 닿아 멈췄는지, 누가 쉬고 누가 대신 하는지, 거의 다 썼는지
//!   state.redo   한도 때문에 다른 AI 가 대신 한 일(redo.rs). 풀리면 알리고, 다시 할지는 사람이 고른다
mod redo;

use crate::engines::{self, Auth, Role, E};
use crate::prelude::*;
use crate::route::cards::Ai;
use crate::route::words::{ga_apart, neun_apart};
use crate::{models, usage};

pub const PIECE: Piece = Piece {
    name: "limitwatch",
    routes: |r| r.post("/redo/{n}", redo::answer),
    state: |app, out| {
        if let Some(line) = line(app) {
            out.insert("limit".into(), line);
        }
        out.insert("redo".into(), redo::listing(app).into());
    },
    every: 60,
    tick: redo::tick,
    finished: redo::finished,
    ..Piece::NONE
};

/// 이만큼 썼고 남은 일이 있으면 알린다.
const NEAR: [(&str, &str, f64); 2] = [("five", "5시간", 85.0), ("week", "이번 주", 95.0)];
/// 이만큼 쓴 Claude 는 다른 AI 에게 양보한다(route 의 pressure 가 깎기 시작하는 곳).
const PRESSED: f64 = 80.0;

/// 화면에 보일 이름: "Claude Opus"
fn name(e: &E, model: &str) -> String {
    format!("{} {}", e.label(), models::short(model)).trim().into()
}

/// 오늘이면 시각만, 아니면 날짜까지.
fn clock(at: f64) -> String {
    if day(at) == today() {
        clock12(at)
    } else {
        format!("{} {}", fmt("%-m월 %-d일", at), clock12(at))
    }
}

/// 구독 Claude 의 그 창을 쓴 비율과 새로 시작하는 때. 모르거나 지난 것이면 None.
fn used(app: &A, e: &E, kind: &str) -> Option<(f64, f64)> {
    let subscribed = e.kind() == "claude_code" && e.auth() != Auth::Key;
    let r = subscribed.then(|| usage::limit(app, kind, e.name()))?;
    let (pct, reset) = (r["pct"].as_f64()?, num(&r["reset"]));
    (reset > now()).then_some((pct, reset))
}

/// 이 AI 의 이 모델을 한도 때문에 지금 제대로 못 쓰면 풀리는 때.
fn held(app: &A, e: &E, model: &str) -> Option<f64> {
    let own = engines::resting_models(app, e.name()).into_iter().filter(|(m, _)| model.to_lowercase().contains(m.as_str())).map(|(_, until)| until);
    let pressed = NEAR.iter().filter_map(|(kind, ..)| used(app, e, kind)).filter(|(pct, _)| *pct >= PRESSED).map(|(_, reset)| reset);
    engines::resting(app, e.name()).into_iter().chain(own).chain(pressed).reduce(f64::max)
}

struct Rest {
    e: E,
    /// 이 모델만 쉬면 그 이름, AI 가 통째로 쉬면 빈 글
    model: String,
    until: f64,
}

fn resting(app: &A) -> Vec<Rest> {
    if engines::waits(app).is_empty() {
        return vec![];
    }
    let of = |e: E| {
        let whole = engines::resting(app, e.name()).map(|until| (String::new(), until));
        let all: Vec<_> = whole.into_iter().chain(engines::resting_models(app, e.name())).collect();
        all.into_iter().map(move |(model, until)| Rest { e: e.clone(), model, until })
    };
    engines::all().into_iter().filter(|e| e.available()).flat_map(of).collect()
}

/// 그동안 대신 할 (화면이 아는 이름, 보일 이름).
fn stand_in(app: &A, r: &Rest, work: &[(E, String)]) -> Option<(String, String)> {
    let tired = engines::resting_models(app, r.e.name());
    let ai = Ai::of(&r.e);
    let down = std::iter::successors(ai.next_down(&r.model), |m| ai.next_down(m)).find(|m| !tired.iter().any(|(t, _)| m.contains(t.as_str())));
    if let Some(m) = down.filter(|_| !r.model.is_empty()) {
        let label = Some(models::short(&m)).filter(|l| !l.is_empty()).unwrap_or_else(|| r.e.label());
        return Some((format!("{}:{m}", r.e.name()), label));
    }
    work.iter().find(|(e, _)| e.name() != r.e.name()).map(|(e, _)| (e.name().to_string(), e.label()))
}

/// 화면 위에 보일 한 줄. 알릴 것이 없으면 None.
fn line(app: &A) -> Option<Value> {
    let rest = resting(app);
    let slot = |until: f64| (until / 900.0) as i64;
    if let Some(r) = rest.iter().min_by(|a, b| a.until.total_cmp(&b.until)) {
        let work = engines::chain(app, Role::Work, None);
        if work.is_empty() {
            let text = format!("사용 한도에 도달해 {}쯤까지 대기해요 · 풀리면 자동으로 이어서 해요", clock(r.until));
            return Some(
                json!({"key": format!("stop:{}", slot(r.until)), "level": "stop", "text": text, "short": "사용 한도에 도달해 작업을 멈췄어요", "until": r.until as i64}),
            );
        }
        let who = name(&r.e, &r.model);
        let mut d = json!({"key": format!("cool:{}:{}:{}", r.e.name(), r.model, slot(r.until)), "level": "warn", "until": r.until as i64});
        let (tail, short) = match stand_in(app, r, &work) {
            Some((by, label)) => {
                (d["by"], d["by_label"]) = (json!(by), json!(label));
                (format!("{} 대신 해요", ga_apart(&label)), format!("{} 한도에 도달해 {} 대신 해요", ga_apart(&who), ga_apart(&label)))
            }
            None => ("풀리면 자동으로 이어서 해요".into(), format!("{} 한도에 도달했어요", ga_apart(&who))),
        };
        d["text"] = json!(format!("{} {}쯤까지 대기해요 · {tail}", neun_apart(&who), clock(r.until)));
        d["short"] = json!(short);
        return Some(d);
    }
    let near = |e: E| {
        NEAR.iter()
            .find_map(|(kind, label, from)| used(app, &e, kind).filter(|(pct, _)| pct >= from).map(|(pct, reset)| (e.label(), *kind, *label, pct, reset)))
    };
    let (who, kind, label, pct, reset) = engines::all().into_iter().filter(|e| e.kind() == "claude_code").find_map(near)?;
    let left = app.store.n("SELECT COUNT(*) FROM jobs WHERE status IN ('planning','queued','running') AND IFNULL(kind,'')!='project'", []);
    let said = format!("{who} {label} 한도를 {pct:.0}% 썼어요");
    (left > 0).then(|| {
        json!({"key": format!("near:{kind}:{}", reset as i64), "level": "warn", "text": format!("{said} · 남은 일 {left}개는 한도가 부족하면 다른 AI가 이어서 해요"),
            "short": said, "until": reset as i64})
    })
}

#[cfg(test)]
mod tests;
