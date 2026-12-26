//! 이 일을 맡을 수 있는 AI 인가, 없으면 무엇이라 말하나.
use super::cards::Ai;
use super::*;
use crate::chrome;

/// 찾아보거나 그림을 봐야 하는 일인데 그럴 수 있는 AI 를 하나도 잇지 않았으면 사용자에게 보일 말. 그대로 맡기면 지어낸 결과가 온다.
pub fn beyond(want: &Want) -> Option<String> {
    let seats = engines::listed(Role::Work, None).into_iter().filter_map(|(name, model)| Some((engines::get(&name).filter(|e| e.available())?, model)));
    beyond_all(&need::read(want), &seats.map(|(e, m)| (Ai::of(&e), m)).collect::<Vec<_>>())
}

pub(super) fn beyond_all(need: &Need, seats: &[(Ai, String)]) -> Option<String> {
    let blind = |can: fn(&cards::Card) -> Option<bool>| {
        let every = |(a, m): &(Ai, String)| a.models.iter().flatten().chain([m]).all(|m| can(&a.card(m)) == Some(false));
        !seats.is_empty() && seats.iter().all(every)
    };
    let what = match need {
        n if n.web && blind(|c| c.web) => "web",
        n if n.see && blind(|c| c.see) => "see",
        _ => return None,
    };
    let who = rank::needed(what).1;
    Some(format!("{who} AI 가 없어서 하지 못했어요. 설정 > AI 에서 Claude 나 Gemini 를 연결한 뒤 다시 시켜 주세요."))
}

const NO_CLAUDE: &str = "화면을 직접 누르는 일은 Claude 가 맡아야 해요. 설정 > AI 에서 Claude 를 연결한 뒤 다시 시켜 주세요.";
const NO_HANDS: &str =
    "화면을 직접 누를 수 있는 AI 가 없어요. 설정 > AI 에서 Claude 를 연결해 주세요. 웹사이트에서 할 일이면 설정 > Mac 에서 Chrome 을 연결해도 돼요.";

/// 맡길 AI 가 하나도 없는 까닭.
pub fn nobody(want: &Want) -> String {
    let seats = engines::listed(Role::Work, want.engine.as_deref()).into_iter().filter_map(|(name, _)| engines::get(&name));
    let have: Vec<E> = seats.filter(|e| e.available()).collect();
    if !have.is_empty() && have.iter().all(|e| !may(want, e.kind())) {
        return if chrome::possible() { NO_HANDS } else { NO_CLAUDE }.into();
    }
    NO_AI.into()
}

/// 이 일을 맡을 수 있는 종류의 AI 인가. Super 일에서 plop 의 Chrome 확장 없이 화면을 누르는 것은 Codex 에 맡기지 않는다: 그 화면 도구는 스크립트로 와서 무엇을 누르는지
/// 알 수 없어, 결제·제출을 막는 문(permissions/chrome)이 지킬 수 없다. 화면을 누르지 않는 검토와 완주의 확인은 그대로 맡는다.
pub fn may(want: &Want, kind: &str) -> bool {
    kind != "codex" || !need::read(want).no_codex
}

/// 지금 인터넷에서 찾아 달라고 시키는 말인데, 이 AI 가 찾을 수 있나.
pub fn told_to_look(e: &E, model: &str, text: &str) -> bool {
    static LOOK: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?:찾아|검색|조사|알아)\s*(?:서\s*)?(?:좀\s*)?(?:봐|보[라고세]|볼래|해|줘|달라|주[세라])").unwrap());
    LOOK.is_match(text) && need::read(&Want { text: text.into(), ..Default::default() }).web && Ai::of(e).card(model).web != Some(false)
}

/// 이 말에 답하려면 해야 하는데 이 AI 가 못 하는 것("인터넷에서 찾아보는 것 또는 사진을 보는 것"). 없으면 None.
pub fn unable(e: &E, model: &str, text: &str) -> Option<String> {
    let need = need::read(&Want { text: text.into(), ..Default::default() });
    let card = Ai::of(e).card(model);
    let list = [("인터넷에서 찾아보는 것", need.web, card.web), ("사진을 보는 것", need.see, card.see)];
    let no: Vec<&str> = list.into_iter().filter(|(_, want, has)| *want && *has == Some(false)).map(|x| x.0).collect();
    (!no.is_empty()).then(|| no.join(" 또는 "))
}

impl Chooser<'_> {
    /// Codex 를 빼고 고른다. 사용자가 고른 것이 Codex 였으면 왜 다른 AI 가 하는지 말한다.
    pub(super) fn without_codex(&self, ready: Vec<(Ai, String)>, named: Option<&str>) -> Vec<Pick> {
        let (codex, ready): (Vec<_>, Vec<_>) = ready.into_iter().partition(|(a, _)| a.kind == "codex");
        let (resting, away): (Vec<_>, Vec<_>) = self.away.iter().cloned().partition(|(a, _)| a.kind == "codex");
        let refused = named.is_some_and(|n| codex.iter().chain(&resting).any(|(a, _)| a.name == n));
        let need = Need { no_codex: false, ..self.need.clone() };
        let mut out = Chooser { away, need, ..self.clone() }.line_up(ready, named.filter(|_| !refused));
        if let Some(p) = out.first_mut().filter(|_| refused) {
            (p.why, p.by) = (format!("{} {}", words::fixed("hands", &p.label, ""), p.how).trim().into(), "hands".into());
        }
        out
    }
}
