//! Super 일에서 화면을 누르는 것은 Codex 에 맡기지 않는다: 그 화면 도구는 스크립트로 와서 무엇을 누르는지 알 수 없어, 결제·제출을 막는 문(permissions/chrome)이 지킬 수 없다.
//! 화면을 누르지 않는 검토와 완주의 확인은 그대로 맡는다.
use super::cards::Ai;
use super::*;

/// 맡길 AI 가 하나도 없는 까닭.
pub fn nobody(want: &Want) -> String {
    let left_out = |(name, _): &(String, String)| engines::get(name).is_some_and(|e| e.available());
    if need::read(want).no_codex && engines::listed(Role::Work, want.engine.as_deref()).iter().any(left_out) {
        return "화면을 직접 누르는 일은 Claude 가 맡아야 해요. 설정 > AI 에서 Claude 를 연결한 뒤 다시 시켜 주세요.".into();
    }
    NO_AI.into()
}

/// 이 일을 맡을 수 있는 종류의 AI 인가.
pub fn may(want: &Want, kind: &str) -> bool {
    kind != "codex" || !need::read(want).no_codex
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
