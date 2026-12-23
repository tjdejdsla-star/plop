//! 이 일을 맡길 AI 를 고른다: 일 한 줄을 route 의 주문(Want)으로 바꾸고, 고른 이름으로 엔진을 찾는다.
use super::missions;
use crate::app::A;
use crate::connectors;
use crate::engines::{self, Role, E};
use crate::route::{self, Pick, Want};
use crate::store::Row;
use crate::util::*;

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
    let first = |or: Option<f64>| soonest(app).map(|(_, until)| until).or(or);
    match ask(app, j, &Want { skip: tried.to_vec(), ..want(app, j) }) {
        // 모두 쉬면 route 는 쉬는 것 가운데서 골라 준다
        Ok(c) => match engines::resting(app, c.engine.name()) {
            Some(until) => Err(NoAi::Resting(first(Some(until)).unwrap_or(until))),
            None => Ok(c),
        },
        Err(why) => Err(first(None).map_or(NoAi::None(why), NoAi::Resting)),
    }
}

/// 한도로 쉬는 AI 가운데 가장 먼저 풀리는 것의 이름과 때. 그사이 끄거나 지운 AI 는 기다리지 않는다.
pub fn soonest(app: &A) -> Option<(String, f64)> {
    engines::waits(app).into_iter().filter(|(name, _)| usable(app, name)).min_by(|a, b| a.1.total_cmp(&b.1))
}

#[cfg(not(test))]
fn usable(_: &A, name: &str) -> bool {
    engines::get(name).is_some_and(|e| e.available())
}

#[cfg(test)]
fn usable(app: &A, name: &str) -> bool {
    super::fake::has(app, name)
}

/// 정한 AI → 하던 대화를 가진 AI → 알아서 고르기. 한도 때문에 넘겨받았던 대화는 다시 고른다.
fn want(app: &A, j: &Row) -> Want {
    let mut w = Want { stuck: missions::is_fix(j.s("followup")), ..Want::of_job(app, j) };
    let mine = j.os("engine").filter(|_| j.b("followup") && j.b("session_id") && j.s("kind") != "review");
    let Some(mine) = mine else { return w };
    let same = |e: &String| e.split(':').next() == Some(mine);
    if w.engine.is_none() && !truthy(&j.v("pick")["fell"]) {
        w.engine = Some(j.os("model").map_or(mine.into(), |m| format!("{mine}:{m}")));
    }
    if w.engine.as_ref().is_some_and(same) {
        w.how = "resume".into();
    }
    w
}

fn ask(app: &A, j: &Row, want: &Want) -> Result<Choice, String> {
    #[cfg(test)]
    if let Some(got) = super::fake::choose(app, want) {
        return got;
    }
    let pick = connectors::first(app, j, route::order(app, Role::Work, want), want.engine.is_some()).ok_or(route::NO_AI)?;
    match engines::get(&pick.engine) {
        Some(engine) => Ok(Choice { pick, engine }),
        None => Err("고른 AI 를 찾지 못했어요. 설정 > AI 에서 확인해 주세요.".into()),
    }
}
