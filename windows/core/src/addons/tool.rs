//! 켜 둔 도구를 일하는 AI 에게 알리기. plop 은 도구를 스스로 돌리지 않는다. 일하는 AI 가 제 권한 안에서 쓴다.
use super::book::{self, Addon};
use crate::prelude::*;
use crate::{toolkit, web};
use std::collections::HashSet;

const MOST: usize = 8;
const HEAD: &str =
    "\n\n[붙여 둔 도구] 이 plop 에 붙어 있는 도구다. 일에 맞으면 새로 만들지 말고 이것으로 끝까지 한다(쓰는 법 파일을 먼저 읽는다). 맞지 않으면 무시한다.\n";

fn words(text: &str) -> HashSet<String> {
    head(text, 3000).split(|c: char| !c.is_alphanumeric()).filter(|w| w.chars().count() >= 2).map(String::from).collect()
}

fn line(a: &Addon) -> String {
    let (u, shape) = (&a.conf["use"], a.shape());
    let when = Some(st(&u["when"])).filter(|w| !w.is_empty()).unwrap_or(st(&a.conf["about"]));
    let mut parts = vec![format!("- {}: {}", a.name, a.fill(when))];
    if truthy(&u["cmd"]) {
        parts.push(format!("명령 `{}`", a.fill(st(&u["cmd"]))));
    }
    if truthy(&u["doc"]) {
        let doc = a.fill(st(&u["doc"]));
        parts.push(format!("쓰는 법 {}", a.dir.join(doc).to_string_lossy()));
    }
    for (name, k) in [("받는 것", "input"), ("내놓는 것", "output")] {
        if truthy(&shape[k]) {
            parts.push(format!("{name}: {}", st(&shape[k])));
        }
    }
    parts.join(" · ")
}

/// plop 에 딸린 도구(새 앱 만들기). 고치거나 지울 것이 아니라 내 기능 목록에는 보이지 않는다.
fn built_in() -> Option<Addon> {
    let dir = toolkit::root();
    let conf = parse(&web::text("newapp.json").filter(|_| toolkit::placed())?.replace("{plop}", &dir.to_string_lossy()));
    Some(Addon { id: "newapp".into(), dir, name: st(&conf["name"]).into(), prompt: String::new(), error: None, conf })
}

fn on(s: &Store) -> impl Iterator<Item = Addon> + '_ {
    book::load(s).into_iter().chain(built_in()).filter(|a| a.tool() && a.on(s))
}

/// 켜 둔 도구의 (이름, 언제 쓰는지).
pub fn list(s: &Store) -> Vec<(String, String)> {
    let say = |a: &Addon| [&a.conf["use"]["when"], &a.conf["about"]].into_iter().map(st).find(|t| !t.is_empty()).map(|t| a.fill(t)).unwrap_or_default();
    on(s).map(|a| (a.name.clone(), say(&a))).collect()
}

/// 일 지시문에 더할 덩이. 켜 둔 도구가 없으면 빈 글. text 는 맡은 일의 글.
/// rules 는 그 프로젝트에 정해 둔 것: tools 는 늘 앞에, tools_off 는 뺀다.
pub fn note(s: &Store, text: &str, rules: &Value) -> String {
    let want = words(text);
    let picked = |k: &str, a: &Addon| rules[k].as_array().is_some_and(|l| l.iter().any(|n| *n == a.name));
    let mut tools: Vec<Addon> = on(s).filter(|a| !picked("tools_off", a)).collect();
    let near = |a: &Addon| words(&[&a.name, st(&a.conf["about"]), st(&a.conf["use"]["when"])].join(" ")).intersection(&want).count();
    tools.sort_by_cached_key(|a| std::cmp::Reverse((picked("tools", a), near(a))));
    if tools.is_empty() {
        return String::new();
    }
    HEAD.to_string() + &tools.iter().take(MOST).map(line).collect::<Vec<_>>().join("\n")
}
