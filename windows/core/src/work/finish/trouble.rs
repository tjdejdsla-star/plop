//! 잘 끝나지 못한 부름의 까닭과, 제자리를 도는 AI(server/finish.py 의 trouble·Circle).
use crate::engines::{Event, Fail, Outcome};
use crate::store::tool_line;
use crate::threads::text::rx;
use serde_json::Value;
use std::collections::HashMap;

rx!(
    NET,
    r"(?i)overloaded|\b5(?:00|02|03|04|29)\b|ECONN|ETIMEDOUT|ENOTFOUND|EAI_AGAIN|socket hang up|fetch failed|(?:stream|connection) (?:closed|error|reset|refused|disconnected)"
);
rx!(FULL, r"(?i)ENOSPC|no space left on device|disk (?:is )?full|not enough space on the disk");
rx!(LOST, r"(?i)\bno (?:conversation|session|thread|rollout) found|\b(?:conversation|session|thread) not found");
rx!(WAIT, r"(?i)output|task|wait|sleep|watch|poll|status|monitor");

/// 끊긴 까닭. 모르는 것은 모두 crash(다시 해 보고, 다른 AI 로, 그래도면 멈춤), lost 는 이으려던 대화가 남아 있지 않은 것이다.
/// quiet 는 소식이 없거나 제자리를 돌아 plop 이 끊은 것. 그 글에서 까닭을 찾지 않는다.
pub fn trouble(out: &Outcome, quiet: bool) -> &'static str {
    let said = if out.text.chars().count() < 600 { &out.text } else { "" }; // 긴 글은 오류가 아니라 하던 말이다
    let all = format!("{said} {}", out.why);
    match out.fail {
        Some(Fail::Limit) => "limit",
        Some(Fail::Login) => "login",
        _ if FULL.is_match(&all) => "disk",
        _ if LOST.is_match(&all) => "lost",
        _ if out.is_cut() || !quiet && NET.is_match(&all) => "net",
        _ => "crash",
    }
}

/// 같은 명령을 같은 결과로 이만큼 되풀이하면 제자리다
const SAME: usize = 5;

/// 같은 명령을 같은 결과로 되풀이하는지 본다. 기다리며 지켜보는 것(진행 보기, 잠들기)은 세지 않는다.
#[derive(Default)]
pub struct Circle {
    asked: HashMap<String, (String, Value)>,
    last: Option<(String, Value, String)>,
    n: usize,
}

impl Circle {
    /// 소식 하나를 본다. 되풀이로 끊어야 하면 무엇을 되풀이했는지 준다.
    pub fn see(&mut self, ev: &Event) -> Option<String> {
        match ev {
            Event::Tool { id, name, input } => {
                self.asked.insert(id.clone(), (name.clone(), input.clone()));
                None
            }
            Event::ToolEnd { id, text, .. } => {
                let (name, input) = self.asked.remove(id)?;
                let seen = (name, input, text.clone());
                self.n = if self.last.as_ref() == Some(&seen) { self.n + 1 } else { 1 };
                let (name, input, got) = self.last.insert(seen);
                let waits = got.is_empty() || WAIT.is_match(name) || WAIT.is_match(&input.to_string());
                (self.n == SAME && !waits).then(|| Some(tool_line(input, 160)).filter(|l| !l.is_empty()).unwrap_or_else(|| name.clone()))
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn broke(fail: Fail, why: &str) -> &'static str {
        trouble(&Outcome::failed(fail, why), false)
    }

    #[test]
    fn each_kind_of_trouble_is_told_apart() {
        assert_eq!(broke(Fail::Limit, "ENOSPC"), "limit");
        assert_eq!(broke(Fail::Login, ""), "login");
        assert_eq!(broke(Fail::Other, "write failed: no space left on device"), "disk");
        assert_eq!(broke(Fail::Other, "No conversation found with session ID"), "lost");
        assert_eq!(broke(Fail::Other, "API Error: 529 overloaded_error"), "net");
        assert_eq!(broke(Fail::Other, "panic"), "crash");
        assert_eq!(trouble(&Outcome::failed(Fail::Down, "HTTP 503"), true), "crash", "plop 이 끊은 것");
        let long = Outcome { text: format!("{} connection reset", "하던 말 ".repeat(200)), ..Outcome::failed(Fail::Other, "") };
        assert_eq!(trouble(&long, false), "crash");
    }

    fn play(circle: &mut Circle, name: &str, what: &str, got: &str) -> Option<String> {
        circle.see(&Event::Tool { id: "1".into(), name: name.into(), input: json!({"command": what}) });
        circle.see(&Event::ToolEnd { id: "1".into(), ok: true, text: got.into() })
    }

    #[test]
    fn the_same_command_with_the_same_answer_is_a_circle() {
        let mut c = Circle::default();
        let hits: Vec<_> = (0..7).map(|_| play(&mut c, "Bash", "npm test", "1 failed")).collect();
        assert_eq!(hits.iter().flatten().collect::<Vec<_>>(), ["npm test"], "한 번만 알린다");
        assert_eq!(hits[4].as_deref(), Some("npm test"));
        let mut c = Circle::default();
        assert!((0..9).all(|n| play(&mut c, "Bash", "npm test", &format!("{n} failed")).is_none()), "결과가 달라진다");
        assert!((0..9).all(|_| play(&mut c, "Bash", "sleep 5; cat log", "아직").is_none()), "기다리는 것");
    }
}
