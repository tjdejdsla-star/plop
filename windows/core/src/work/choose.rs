//! 이 일을 맡길 AI 를 고른다: 일 한 줄을 route 의 주문(Want)으로 바꾸고, 고른 이름으로 엔진을 찾는다.
use super::missions;
use crate::app::A;
use crate::connectors;
use crate::engines::{self, Role, E};
use crate::project::rules;
use crate::route::{self, words::ga, Pick, Want};
use crate::store::Row;
use crate::util::*;

#[derive(Clone)]
pub struct Choice {
    pub pick: Pick,
    pub engine: E,
}

/// 맡길 AI 가 없는 까닭.
#[derive(Debug, PartialEq)]
pub enum NoAi {
    /// 모두 한도에 닿아 쉰다. 가장 먼저 풀리는 때
    Resting(f64),
    /// 쓸 수 있는 AI 가 없다. 화면에 보일 말
    None(String),
}

/// 이 일을 맡길 AI. tried 는 이번에 이미 안 된 AI.
pub fn choose(app: &A, j: &Row, tried: &[String]) -> Result<Choice, NoAi> {
    let want = Want { skip: tried.to_vec(), ..want(app, j) };
    let first = |or: Option<f64>| soonest(app, &want).map(|(_, until)| until).or(or);
    match ask(app, j, &want) {
        // 모두 쉬면 route 는 쉬는 것 가운데서 골라 준다
        Ok(c) => match engines::resting(app, c.engine.name()) {
            Some(until) => Err(NoAi::Resting(first(Some(until)).unwrap_or(until))),
            None => Ok(c),
        },
        Err(why) => Err(first(None).map_or(NoAi::None(why), NoAi::Resting)),
    }
}

/// 한도로 쉬는 AI 가운데 가장 먼저 풀리는 것의 이름과 때. 그사이 끄거나 지운 AI 와 이 일을 못 맡는 AI 는 기다리지 않는다.
pub fn soonest(app: &A, want: &Want) -> Option<(String, f64)> {
    engines::waits(app).into_iter().filter(|(name, _)| usable(app, name, want)).min_by(|a, b| a.1.total_cmp(&b.1))
}

#[cfg(not(test))]
fn usable(_: &A, name: &str, want: &Want) -> bool {
    engines::get(name).is_some_and(|e| e.available() && route::may(want, e.kind()))
}

#[cfg(test)]
fn usable(app: &A, name: &str, _: &Want) -> bool {
    super::fake::has(app, name)
}

/// want.how: 사용자가 이 일에 고른 것이 아니라 프로젝트의 바탕값이다.
const BASE: &str = "base";

/// 정한 AI → 하던 대화를 가진 AI → 프로젝트의 바탕값 → 알아서 고르기. 한도 때문에 넘겨받았던 대화는 다시 고른다.
fn want(app: &A, j: &Row) -> Want {
    let mut w = Want { stuck: missions::is_fix(j.s("followup")), ..Want::of_job(app, j) };
    let mine = j.os("engine").filter(|_| j.b("followup") && j.b("session_id") && j.s("kind") != "review");
    let Some(mine) = mine else { return based(app, j, w) };
    let same = |e: &String| e.split(':').next() == Some(mine);
    if w.engine.is_none() && !truthy(&j.v("pick")["fell"]) {
        w.engine = Some(j.os("model").map_or(mine.into(), |m| format!("{mine}:{m}")));
    }
    if w.engine.as_ref().is_some_and(same) {
        w.how = "resume".into();
    }
    w
}

/// AI 를 고르지 않은 일이면 프로젝트의 바탕값을 쓴다. 검토는 만든 AI 와 다른 AI 가 해야 하니 묶지 않는다.
pub fn based(app: &A, j: &Row, mut w: Want) -> Want {
    if let Some(engine) = rules::engine(app, j).filter(|_| w.engine.is_none() && j.s("kind") != "review") {
        (w.engine, w.how) = (Some(engine), BASE.into());
    }
    w
}

/// 차례의 맨 앞. 연결이 꼭 필요한 일이면 그 연결을 가진 AI 가 바탕값보다 먼저다.
pub fn front(app: &A, j: &Row, want: &Want) -> Option<Pick> {
    let base = want.how == BASE;
    let mut order = route::order(app, Role::Work, want);
    if let Some(p) = order.first_mut().filter(|p| base && p.by == BASE) {
        p.why = format!("이 프로젝트의 일은 {} 먼저 맡기로 해 두셨어요.", ga(&p.label));
    }
    connectors::first(app, j, order, want.engine.is_some() && !base)
}

/// 다른 AI 의 계획을 봐 줄 만한 모델의 등급.
pub const BIG: i64 = 4;

/// 이 일의 계획을 함께 볼 AI: 계획을 세운 planner 가 아닌, 쉬지 않는 센 것.
pub fn second(app: &A, j: &Row, planner: &str, asked: bool) -> Option<Choice> {
    let level = if asked { "hard" } else { "normal" }.into();
    let want = Want { review: true, need: "think".into(), level, engine: None, effort: None, skip: vec![planner.into()], ..Want::of_job(app, j) };
    #[cfg(test)]
    if let Some(got) = super::fake::choose(app, &want) {
        return got.ok();
    }
    let fit = |pick: &Pick, engine: &E| engines::resting(app, engine.name()).is_none() && route::level(engine, &pick.model) >= BIG;
    let seat = |pick: Pick| engines::get(&pick.engine).filter(|engine| fit(&pick, engine)).map(|engine| Choice { pick, engine });
    route::order(app, Role::Work, &want).into_iter().find_map(seat)
}

fn ask(app: &A, j: &Row, want: &Want) -> Result<Choice, String> {
    #[cfg(test)]
    if let Some(got) = super::fake::choose(app, want) {
        return got;
    }
    if let Some(why) = route::beyond(want).filter(|_| want.engine.is_none()) {
        return Err(why);
    }
    let pick = front(app, j, want).ok_or_else(|| route::nobody(want))?;
    match engines::get(&pick.engine) {
        Some(engine) => Ok(Choice { pick, engine }),
        None => Err("고른 AI 를 찾지 못했어요. 설정 > AI 에서 확인해 주세요.".into()),
    }
}
