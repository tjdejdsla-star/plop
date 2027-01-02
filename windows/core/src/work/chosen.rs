//! 사람이 화면에서 고른 AI·모델·노력(server/worker.py 의 chosen·want_of). 보내면서 고른 것과 일의 설정 창에서 바꾼 것이 함께 쓴다.
use crate::prelude::*;
use crate::route::{cards::Ai, finishes, FINISH};
use crate::{engines, models};

/// 빈 글은 "알아서".
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Chosen {
    pub engine: String,
    pub model: String,
    pub effort: String,
}

impl Chosen {
    /// 화면이 보낸 {"engine", "model", "effort"}. AI 는 "claude:opus" 처럼 모델까지 적어 올 수도 있다. 고를 수 없는 것이면 까닭.
    pub fn read(app: &A, d: &Value) -> Result<Chosen, &'static str> {
        let word = |k: &str| st(&d[k]).trim().to_string();
        let effort = effort(d)?;
        let (engine, model) = (word("engine"), word("model"));
        if engine.is_empty() {
            return if model.is_empty() { Ok(Chosen { effort, ..Default::default() }) } else { Err("모델을 고르려면 AI도 함께 골라 주세요.") };
        }
        let (name, own) = engine.split_once(':').unwrap_or((&engine, ""));
        let e = engines::get(name).ok_or("없는 AI예요.")?;
        let model = if model.is_empty() { own.to_string() } else { model };
        let known = [e.models(), engines::own(app, name)].concat();
        let model = whole(&Ai::of(&e), &known, model, &effort);
        if !model.is_empty() && !known.is_empty() && !known.contains(&model) {
            return Err("그 모델은 지금 고를 수 없어요.");
        }
        if effort == FINISH && !(if model.is_empty() { Ai::of(&e).strong("").is_some() } else { finishes(&model) }) {
            return Err(if model.is_empty() {
                "이 AI에는 완주를 맡을 수 있는 고성능 모델이 없어요."
            } else {
                "완주는 고성능 모델만 맡을 수 있어요. 모델을 바꾸거나 노력을 낮춰 주세요."
            });
        }
        Ok(Chosen { engine: name.into(), model, effort })
    }

    /// 보내면서 고른 것. 없어진 AI 를 고른 옛 화면의 말은 돌려보내지 않고 알아서 맡긴다. 그래도 고른 노력은 남는다.
    pub fn sent(app: &A, d: &Value) -> Result<Chosen, Bad> {
        let known = engines::get(st(&d["engine"]).split(':').next().unwrap_or("").trim()).is_some();
        let got = if known { Chosen::read(app, d) } else { effort(d).map(|effort| Chosen { effort, ..Default::default() }) };
        got.map_err(|why| Bad::new(400, format!("{why} 다시 골라 주세요.")))
    }

    /// jobs.want 에 적는 글: "claude" 또는 "claude:opus". 알아서면 None.
    pub fn want(&self) -> Option<String> {
        match (self.engine.as_str(), self.model.as_str()) {
            ("", _) => None,
            (e, "") => Some(e.into()),
            (e, m) => Some(format!("{e}:{m}")),
        }
    }

    pub fn effort(&self) -> Option<String> {
        Some(self.effort.clone()).filter(|e| !e.is_empty())
    }
}

fn effort(d: &Value) -> Result<String, &'static str> {
    let effort = st(&d["effort"]).trim().to_lowercase();
    if !effort.is_empty() && models::effort_label(&effort).is_empty() {
        return Err("노력 정도가 올바르지 않아요.");
    }
    Ok(effort)
}

/// 화면은 "이름-노력" 이 모델 하나인 AI(Gemini)를 이름으로 묶어 보이고 노력을 따로 고르게 한다. 고른 것을 진짜 모델 이름으로 바꾼다.
fn whole(ai: &Ai, known: &[String], model: String, effort: &str) -> String {
    if model.is_empty() || (effort.is_empty() && known.contains(&model)) {
        return model;
    }
    // 노력을 고르지 않았으면 넉넉한 쪽부터
    let tries = if effort.is_empty() { vec!["high", "medium", "low"] } else { vec![effort] };
    let named = tries.iter().map(|e| ai.with_effort(&model, e)).find(|m| known.contains(m));
    named.unwrap_or(model)
}
