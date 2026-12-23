//! 이 일을 맡길 AI 를 고른다: 일 한 줄을 route 의 주문(Want)으로 바꾸고, 고른 이름으로 엔진을 찾는다.
use super::rest;
use crate::app::A;
use crate::engines::{self, Role, E};
use crate::route::{self, Pick, Want};
use crate::store::Row;
use crate::util::*;
use serde_json::{json, Value};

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
    let mut want = want(app, j);
    want.skip = tried.iter().cloned().chain(rest::resting(&app.store)).collect();
    let talk = keeps_talk(j) && want.engine.is_some() && !j.b("want");
    match ask(app, &want) {
        Ok(mut c) => {
            if talk && c.pick.engine == j.s("engine") {
                c.pick.by = "resume".into();
                c.pick.why = format!("하던 대화를 이어서 {}{} 합니다.", c.pick.label, if jong(&c.pick.label) { "이" } else { "가" });
            }
            Ok(c)
        }
        Err(why) => {
            want.skip = tried.to_vec();
            let resting = ask(app, &want).is_ok();
            match rest::soonest(&app.store).filter(|_| resting) {
                Some((_, until)) => Err(NoAi::Resting(until)),
                None => Err(NoAi::None(why)),
            }
        }
    }
}

/// 하던 대화가 있어 그 AI 가 이어 하는 것이 맞나. 한도 때문에 넘겨받았던 대화는 다시 고른다.
pub fn keeps_talk(j: &Row) -> bool {
    j.b("followup") && j.b("session_id") && j.s("kind") != "review" && !truthy(&j.v("pick")["fell"])
}

fn want(app: &A, j: &Row) -> Want {
    let engine = j.os("want").map(String::from).or_else(|| {
        let model = j.os("model").map(|m| format!(":{m}")).unwrap_or_default();
        keeps_talk(j).then(|| j.os("engine").map(|e| format!("{e}{model}"))).flatten()
    });
    Want {
        cat: j.s("cat").into(),
        text: format!("{}\n{}", j.s("title"), j.s("raw")),
        size: j.s("size").into(),
        engine,
        effort: j.os("effort").map(String::from),
        need: match j.json("need") {
            Value::Null => json!(j.s("need")),
            v => v,
        },
        redo: app.store.n("SELECT COUNT(*) FROM marks WHERE job_id=? AND what IN ('redo','failed')", [j.i("id")]),
        skip: vec![],
    }
}

fn ask(app: &A, want: &Want) -> Result<Choice, String> {
    #[cfg(test)]
    if let Some(got) = super::fake::choose(app, want) {
        return got;
    }
    let pick = route::pick(app, Role::Work, want)?;
    match engines::get(&pick.engine) {
        Some(engine) => Ok(Choice { pick, engine }),
        None => Err("고른 AI 를 찾지 못했어요. 설정 > AI 에서 확인해 주세요.".into()),
    }
}
