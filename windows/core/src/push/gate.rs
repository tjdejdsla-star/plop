//! 같은 알림을 되풀이하지 않게 거르는 곳(server/notifkey.py 의 Gate). 메모리에만 두고 다시 켜면 비운다.
//!
//! 알림마다 열쇠가 하나 있다. 스레드가 있으면 "t:번호", 없으면 "s:보낸 곳|제목 꼴|날짜"(제목 꼴은 숫자를 # 로 지운 첫 줄).
use crate::prelude::*;
use std::collections::HashMap;

/// 같은 열쇠의 알림은 이만큼에 한 번.
const REPEAT: f64 = 600.0;
/// plop 밖에서 도는 AI 가 보내는 글. 그 끝남은 끝난 일처럼 다룬다.
pub const OUTSIDE: [&str; 2] = ["claude-code", "codex"];

pub fn shape(text: &str) -> String {
    let first = text.trim().lines().next().unwrap_or("");
    let mut out = String::new();
    let mut inside = false;
    let mut all = first.chars().peekable();
    while let Some(c) = all.next() {
        let joins = inside && ".,:".contains(c) && all.peek().is_some_and(char::is_ascii_digit);
        if c.is_ascii_digit() || joins {
            if !inside {
                out.push('#');
            }
            inside = true;
        } else {
            inside = false;
            out.push(c);
        }
    }
    head(&one_line(&out), 50)
}

pub fn key(thread: Option<i64>, from: &str, text: &str, at: f64) -> String {
    match thread {
        Some(t) => format!("t:{t}"),
        None => format!("s:{}|{}|{}", if from.is_empty() { "-" } else { from }, shape(text), day(at)),
    }
}

/// 물어보는 알림의 형편.
pub struct Ask<'a> {
    pub kind: &'a str,
    pub level: i64,
    pub extra: &'a Value,
    pub text: &'a str,
    pub at: f64,
    /// 소식도 늘 울리기로 골랐나
    pub all_news: bool,
}

#[derive(Default)]
pub struct Gate {
    /// 열쇠 → (보낸 때, 내 차례였나)
    sent: HashMap<String, (f64, bool)>,
}

impl Gate {
    /// 보내도 되나. 안 되면 까닭. 내 차례(등급 1과 2)와, 앞 알림을 소리 없이 바꿔 쓰는 것은 거르지 않는다.
    pub fn check(&self, key: &str, a: &Ask) -> Result<(), &'static str> {
        if a.level <= 2 || matches!(a.kind, "ask" | "turn" | "test") || truthy(&a.extra["rewrite"]) {
            return Ok(());
        }
        let last = self.sent.get(key);
        let recent = last.filter(|(at, _)| a.at - at < REPEAT);
        match a.kind {
            "done" if truthy(&a.extra["after"]) => return Err("뒤처리 일"),
            "done" if recent.is_some_and(|(_, mine)| *mine) => return Err("내 차례 뒤 끝남"),
            "msg" => {
                let from = st(&a.extra["agent"]);
                if a.extra["kind"] == "alert" || a.level == 3 {
                    // 열쇠에 날짜가 있어 그날 처음 온 것만 지나간다
                    return if last.is_some() { Err("오늘 이미 같은 경고") } else { Ok(()) };
                }
                let finished = a.level == 4 && OUTSIDE.contains(&from);
                if !finished && !(a.all_news && a.level == 6) && !rings(from, a.text) {
                    return Err("소식은 울리지 않음");
                }
            }
            _ => {}
        }
        if recent.is_some() {
            Err("10분 안 되풀이")
        } else {
            Ok(())
        }
    }

    pub fn mark(&mut self, key: &str, kind: &str, level: i64, at: f64) {
        self.sent.insert(key.into(), (at, matches!(kind, "ask" | "turn") || kind == "msg" && level <= 2));
        if self.sent.len() > 2000 {
            self.sent.retain(|_, (was, _)| at - *was < 86400.0);
        }
    }
}

/// 소식 가운데 울리기로 적어 둔 것(설정 notify.ring: [{"agent": 보낸 곳, "re": 제목 꼴}]).
fn rings(from: &str, text: &str) -> bool {
    conf::get()["notify"]["ring"].as_array().into_iter().flatten().any(|r| {
        let who = st(&r["agent"]);
        (who.is_empty() || who == from) && r["re"].as_str().and_then(|re| regex::Regex::new(re).ok()).is_some_and(|re| re.is_match(text))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask<'a>(kind: &'a str, level: i64, extra: &'a Value, at: f64) -> Ask<'a> {
        Ask { kind, level, extra, text: "아침 소식", at, all_news: false }
    }

    #[test]
    fn numbers_do_not_make_a_new_alert() {
        assert_eq!(shape("디스크 91.5% 찼어요 (12:30)\n둘째 줄"), "디스크 #% 찼어요 (#)");
        assert_eq!(key(Some(3), "x", "y", 0.0), "t:3");
        assert_eq!(key(None, "monitor", "남은 곳 3개", 0.0), format!("s:monitor|남은 곳 #개|{}", day(0.0)));
    }

    #[test]
    fn a_result_right_after_my_turn_is_kept_quiet() {
        let (mut g, none) = (Gate::default(), json!({}));
        for mine in ["ask", "turn"] {
            g.mark("t:1", mine, 1, 1000.0);
            assert_eq!(g.check("t:1", &ask("done", 4, &none, 1100.0)), Err("내 차례 뒤 끝남"));
        }
        assert_eq!(g.check("t:1", &ask("done", 4, &none, 1700.0)), Ok(()));
        g.mark("t:1", "done", 4, 1700.0);
        assert_eq!(g.check("t:1", &ask("done", 4, &none, 1800.0)), Err("10분 안 되풀이"));
        assert_eq!(g.check("t:1", &ask("ask", 1, &none, 1800.0)), Ok(()));
        assert_eq!(g.check("t:2", &ask("done", 4, &json!({"after": true}), 1800.0)), Err("뒤처리 일"));
    }

    #[test]
    fn news_is_quiet_unless_chosen_and_a_warning_rings_once_a_day() {
        let mut g = Gate::default();
        let news = json!({"agent": "morning", "kind": "report"});
        assert_eq!(g.check("s:a", &ask("msg", 6, &news, 0.0)), Err("소식은 울리지 않음"));
        assert_eq!(g.check("s:a", &Ask { all_news: true, ..ask("msg", 6, &news, 0.0) }), Ok(()));
        assert_eq!(g.check("s:a", &ask("msg", 4, &json!({"agent": "codex"}), 0.0)), Ok(()));
        let warn = json!({"agent": "disk", "kind": "alert"});
        assert_eq!(g.check("s:b", &ask("msg", 3, &warn, 0.0)), Ok(()));
        g.mark("s:b", "msg", 3, 0.0);
        assert_eq!(g.check("s:b", &ask("msg", 3, &warn, 5000.0)), Err("오늘 이미 같은 경고"));
    }
}
