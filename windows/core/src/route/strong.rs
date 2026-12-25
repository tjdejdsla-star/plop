//! 완주를 맡길 센 모델 고르기(server/finish.py 의 strong·only_strong·asleep)와, 모델마다 덧붙일 말(prompts/models.md).
use super::cards::{finishes, split_effort, Ai};
use super::*;
use crate::prompts;

/// 노력의 맨 끝. AI 에게 주는 노력이 아니라, 다 될 때까지 확인하고 고치는 방식이다.
pub const FINISH: &str = "finish";
/// 사람이 고를 수 있는 노력의 칸 수
pub const PICKS: usize = EFFORTS.len() + 1;
/// 완주하는 AI 는 적어도 이만큼 생각한다
const LEAST: &str = "high";

impl Ai {
    /// 이 AI 에서 완주를 맡을 모델: 고른 것이 맡을 만하면 그대로, 아니면 분배표와 사다리에서 가장 가까운 센 것. 없으면 None.
    pub fn strong(&self, model: &str) -> Option<String> {
        let known = |m: &str| match &self.models {
            Some(have) => have.iter().find(|h| *h == m).or_else(|| have.iter().find(|h| h.to_lowercase().contains(&m.to_lowercase()))).cloned(),
            None => Some(m.into()),
        };
        // Claude Code 는 긴 이름(claude-opus-…)으로도 부른다
        let awake = |m: &str| self.models.as_ref().is_none_or(|have| have.iter().any(|h| h.contains(m) || m.contains(h.as_str())));
        if finishes(model) && awake(model) {
            return Some(if ["xhigh", "max"].contains(&split_effort(model).1) { model.into() } else { self.with_effort(model, LEAST) });
        }
        let steps = self.table().and_then(|t| t["steps"].as_array()).into_iter().flatten().map(|s| st(&s["model"]).to_string());
        let mut line = steps.chain(self.ladder().into_iter().rev()).chain(self.models.iter().flatten().cloned());
        line.find_map(|m| known(&m).filter(|m| finishes(m))).map(|m| self.with_effort(&m, LEAST))
    }

    /// 완주할 때 실제로 줄 노력. 낮은 노력으로는 맡기지 않는다.
    pub(super) fn deep(&self, usual: &str, model: &str) -> String {
        if !["", "low", "medium"].contains(&usual) {
            return usual.into();
        }
        match self.efforts.get(model) {
            Some(have) if !have.iter().any(|h| h == LEAST) => have.last().cloned().unwrap_or_default(),
            _ => LEAST.into(),
        }
    }

    /// 이 모델에게 덧붙일 말.
    pub fn notes(&self, model: &str) -> String {
        let model = if model.is_empty() { st(&self.conf["model"]) } else { model }.to_lowercase();
        let help = ["", "some", "more"][self.help(&model).min(2) as usize];
        let words = model.split(|c: char| !c.is_ascii_alphabetic());
        let parts = std::iter::once(help).chain(words).filter(|w| !w.is_empty()).map(|w| prompts::part("models.md", w));
        parts.filter(|p| !p.is_empty()).collect::<Vec<_>>().join("\n")
    }
}

/// 이 모델에게 덧붙일 말. 없으면 빈 글.
pub fn notes(e: &E, model: &str) -> String {
    Ai::of(e).notes(model)
}

/// 이 AI 의 더 센 모델. 이미 가장 세거나 사다리에 없으면 None.
pub fn stronger(e: &E, model: &str) -> Option<String> {
    let line: Vec<String> = Ai::of(e).ladder().into_iter().filter(|m| finishes(m)).collect();
    let at = line.iter().position(|m| m.eq_ignore_ascii_case(model))?;
    line.get(at.checked_sub(1)?).cloned()
}

/// 그 노력으로 부를 모델의 이름. 이름에 노력을 적지 않는 AI 면 그대로다.
pub fn with_effort(e: &E, model: &str, effort: &str) -> String {
    Ai::of(e).with_effort(model, effort)
}

/// 이 AI 에 지금 깨어 있는 센 모델이 있나.
pub fn able(app: &A, e: &E) -> bool {
    engines::resting(app, e.name()).is_none() && Ai::awake(app, e).strong("").is_some()
}

/// 확인을 맡길 때의 (모델, 노력). 지금 쉬는 AI 면 None.
/// 이름에 노력을 적는 AI 는 가운데로 낮춘다: 일부러 넣은 잘못을 잡는 수가 높음과 같고 시간은 절반이다.
pub fn eased(app: &A, e: &E, model: &str) -> Option<(String, String)> {
    let ai = Ai::awake(app, e);
    let model = ai.strong(model).filter(|_| engines::resting(app, e.name()).is_none())?;
    let easy = if split_effort(&model).1 == LEAST { ai.with_effort(&model, "medium") } else { String::new() };
    let model = if split_effort(&easy).1 == "medium" { easy } else { model };
    let effort = ai.deep("", &model);
    Some((model, effort))
}

/// 노력을 한 칸 올린 것: (모델, 노력). 이미 가장 높으면 그대로다.
pub fn harder(e: &E, model: &str, effort: &str) -> (String, String) {
    let ai = Ai::of(e);
    let next = |have: &[String]| have.iter().position(|h| h == effort).and_then(|i| have.get(i + 1)).cloned();
    let all: Vec<String> = EFFORTS.iter().map(|e| e.to_string()).collect();
    let effort = next(ai.efforts.get(model).unwrap_or(&all)).unwrap_or_else(|| effort.into());
    (ai.with_effort(model, &effort), effort)
}

impl Chooser<'_> {
    /// 완주를 맡길 수 있는 자리만, 센 모델로. 쉬는 것까지 하나도 없으면 None(보통 일로 한다).
    pub(super) fn strong_only(&self, ready: &[(Ai, String)]) -> Option<[Vec<(Ai, String)>; 2]> {
        let row = |(a, m): &(Ai, String)| {
            let (ai, model) = self.with_model(a.clone(), m.clone(), &self.need);
            ai.strong(&model).map(|m| (ai, m))
        };
        let [ready, away] = [ready, &self.away].map(|list| list.iter().filter_map(row).collect::<Vec<_>>());
        (!ready.is_empty() || !away.is_empty()).then_some([ready, away])
    }
}

/// 완주를 맡을 만한 AI 가 모두 쉬는 중이면 가장 먼저 깨는 때. 쉬는 동안 가벼운 모델에 대신 맡기지 않는다.
pub fn asleep(app: &A, want: &Want) -> Option<f64> {
    let named = want.engine.as_deref().filter(|w| !w.is_empty());
    let ours = |e: &E| !want.skip.iter().any(|s| s == e.name()) && may(want, e.kind());
    let ready: Vec<(E, String)> = engines::chain(app, Role::Work, named).into_iter().filter(|(e, _)| ours(e)).collect();
    if ready.iter().any(|(e, m)| Ai::awake(app, e).strong(m).is_some()) {
        return None;
    }
    let cooled = resting(app, Role::Work, named, want, &ready).into_iter().filter(|(e, m)| ours(e) && Ai::of(e).strong(m).is_some());
    let engines = cooled.filter_map(|(e, _)| engines::resting(app, e.name()));
    let models = ready.iter().flat_map(|(e, _)| engines::resting_models(app, e.name())).filter(|(m, _)| finishes(m)).map(|x| x.1);
    engines.chain(models).min_by(f64::total_cmp)
}
