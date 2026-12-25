//! AI 프로그램의 새 판(server/diag.py 의 check_updates): 하루 한 번 배포처의 판과 견주고, 새것이 있으면 문제 줄에 '업데이트'를 보인다.
//! 회사 앱 안에 든 것은 그 앱이 스스로 바꾸므로 보지 않는다.
use super::doctor::version;
use super::link::{self, Maker};
use super::{find, warm};
use crate::app::App;
use crate::diag::{self, Fix, Problem};
use crate::os::proc;
use crate::outside;
use crate::prelude::*;
use parking_lot::Mutex;
use std::time::{Duration, Instant};

const DAY: Duration = Duration::from_secs(86400);
/// 새로 받아 바꾸는 데 주는 시간
const LONG: Duration = Duration::from_secs(900);
/// AI, 배포 이름, 단추
const KNOWN: [(&str, &str, Fix); 2] =
    [("claude", "@anthropic-ai/claude-code", ("업데이트", |app| update(app, "claude"))), ("codex", "@openai/codex", ("업데이트", |app| update(app, "codex")))];

#[derive(Default)]
struct Looked(Mutex<Option<Instant>>);

/// 1분마다 불리고, 켰을 때와 하루가 지났을 때만 본다.
pub fn tick(app: &A) {
    let looked = app.of::<Looked>();
    let mut last = looked.0.lock();
    if cfg!(test) || last.is_some_and(|at| at.elapsed() < DAY) {
        return;
    }
    *last = Some(Instant::now());
    let app = app.clone();
    App::thread("AI 새 판", move || look(&app));
}

fn look(app: &A) {
    for (id, package, fix) in KNOWN {
        let Some(m) = link::maker(id) else { continue };
        match behind(m, package) {
            true => tell(app, m, "새 판이 있어요.", Some(fix)),
            false => diag::clear(app, &row(m)),
        }
    }
}

fn row(m: &Maker) -> String {
    format!("update:{}", m.id)
}

fn tell(app: &A, m: &Maker, say: &str, fix: Option<Fix>) {
    diag::raise(app, Problem { id: row(m), kind: "update", name: m.name.into(), say: format!("{} {say}", m.name), fix });
}

/// 깔린 것이 배포처의 것보다 옛것인가. 둘 가운데 하나라도 모르면 아니다.
fn behind(m: &Maker, package: &str) -> bool {
    let Some(p) = m.program().filter(|p| !m.bundled(p)) else { return false };
    let latest = || {
        let url = format!("https://registry.npmjs.org/{package}/latest");
        let text = outside::agent(2, Duration::from_secs(10)).get(url).call().ok()?.body_mut().read_to_string().ok()?;
        numbers(st(&parse(&text)["version"]))
    };
    let Some(have) = version(&p.place.to_string_lossy()).as_deref().and_then(numbers) else { return false };
    latest().is_some_and(|new| new > have)
}

/// "2.1.355 (Claude Code)", "codex-cli 0.180.0" 에서 판의 세 수.
fn numbers(said: &str) -> Option<[u32; 3]> {
    let word = said.split_whitespace().find(|w| w.starts_with(|c: char| c.is_ascii_digit()))?;
    let mut n = word.split(['.', '-', '+']).map(|n| n.parse().ok());
    Some([n.next()??, n.next()??, n.next()??])
}

/// 두 프로그램 모두 깐 방법에 맞춰 스스로 바꾼다. 하던 일은 앞의 판으로 끝까지 간다.
fn update(app: &A, id: &'static str) -> Res {
    let Some((m, p)) = link::maker(id).and_then(|m| Some((m, m.program()?))) else { return bad(404, "그 AI 를 찾지 못했어요.") };
    tell(app, m, "새 판으로 바꾸는 중이에요.", None);
    let app = app.clone();
    App::thread("AI 새 판", move || {
        match proc::output(p.command().arg("update").current_dir(conf::home()), None, LONG) {
            Ok(o) if o.code == 0 => {}
            Ok(o) => note!("{id} 새 판으로 바꾸지 못했어요(끝난 값 {}): {}", o.code, tail(&one_line(&o.err), 300)),
            Err(e) => note!("{id} 새 판으로 바꾸지 못했어요: {e}"),
        }
        find::forget();
        warm::close(&app); // 앞의 판으로 켜 둔 것
        look(&app);
    });
    Ok(json!({"ok": true}).into())
}

#[cfg(test)]
mod tests {
    use super::numbers;

    #[test]
    fn versions_are_read_from_what_the_programs_say() {
        assert_eq!(numbers("2.1.355 (Claude Code)"), Some([2, 1, 355]));
        assert_eq!(numbers("codex-cli 0.180.0-alpha.5.1"), Some([0, 180, 0]));
        assert_eq!(numbers("알 수 없음"), None);
        assert!(numbers("0.99.0") < numbers("0.180.0"));
    }
}
