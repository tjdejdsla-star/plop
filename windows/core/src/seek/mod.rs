//! 조사 도구(server/seek.py). 여러 곳을 한꺼번에 뒤져 겹침을 뺀 목록 하나로 주고, 고른 것을 열어 본문과 그림을 가져온다.
//! 일하는 AI 가 `<plop> seek find|read|pics …` 로 부르면 켜져 있는 plop 이 대신 찾아 글로 답한다(POST /internal/seek).
//! 어디를 뒤질지는 server/seek.json. 연결된 AI 만 쓰고, 없거나 한도로 쉬는 AI 는 건너뛴다.
//! 사이트가 자동으로 읽는 것을 막아 두었으면(약관, robots.txt) 열지 않고 주소와 눌러 볼 검색 링크만 남긴다.
//!
//! 설정 seek: {off, kinds: {갈래}, youtube_key, seconds, claude_model, gemini_model}
mod ais;
mod find;
mod hand;
mod open;
mod pics;
pub mod places;
mod rank;
mod robots;
mod sheet;
#[cfg(test)]
mod tests;

use crate::prelude::*;
use crate::reading::{link, net::Web};
use crate::{command, conf, web};
use hand::Hand;
use regex::Regex;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::LazyLock;
use std::time::{Duration, Instant};

pub const PIECE: Piece = Piece { name: "seek", routes, ..Piece::NONE };

const HOW: &str = "쓰는 법:
  seek find --kind design|ai|edu|general \"검색어\" \"search words\" … [--days 90] [--max 40]
  seek read 주소 주소 … [--chars 5000]
  seek pics 주소 주소 … --save 폴더 [--max 12] [--each 1]";

fn routes(r: &mut Router) {
    r.post("/internal/seek", asked);
}

fn asked(app: &A, rq: &Rq) -> Res {
    command::only_here(rq)?;
    let d = rq.json()?;
    let args: Vec<String> = d["args"].as_array().into_iter().flatten().map(|a| st(a).to_string()).collect();
    let (text, code) = said(app, &Web::default(), &args, Path::new(st(&d["cwd"])));
    Ok(json!({"text": text, "code": code}).into())
}

/// 부탁 하나 → (보여 줄 글, 끝 번호).
fn said(app: &A, web: &Web, args: &[String], cwd: &Path) -> (String, i32) {
    if truthy(&set()["off"]) {
        return ("조사 도구가 꺼져 있다. 가진 웹 검색 도구로 찾는다.".into(), 1);
    }
    let Some(a) = Args::of(args).filter(|a| !a.words.is_empty()) else { return (HOW.into(), 2) };
    match args[0].as_str() {
        "find" => (find::find(app, web, Hand::new(), &a.word("kind", "general"), &a.words, a.number("days", 0), a.number("max", 40) as usize).show(), 0),
        "read" => (open::told(web, Hand::new().as_ref(), &a.words, a.number("chars", 5000) as usize), 0),
        "pics" if !a.word("save", "").is_empty() => {
            let folder = cwd.join(conf::expand(&a.word("save", "")));
            match pics::take(web, Hand::new().as_ref(), &a.words, &folder, a.number("max", 12) as usize, a.number("each", 1) as usize) {
                Ok(text) => (text, 0),
                Err(why) => (why, 2),
            }
        }
        _ => (HOW.into(), 2),
    }
}

/// 명령에 붙은 말: 하는 일 뒤의 낱말들과 `--이름 값`.
struct Args {
    words: Vec<String>,
    named: Vec<(String, String)>,
}

impl Args {
    fn of(args: &[String]) -> Option<Args> {
        const NAMES: [&str; 6] = ["kind", "days", "max", "chars", "save", "each"];
        let mut a = Args { words: vec![], named: vec![] };
        let mut rest = args.iter().skip(1);
        while let Some(word) = rest.next() {
            let Some(name) = word.strip_prefix("--") else {
                a.words.push(word.clone());
                continue;
            };
            let (name, value) = match name.split_once('=') {
                Some((n, v)) => (n, v.to_string()),
                None => (name, rest.next()?.clone()),
            };
            NAMES.contains(&name).then(|| a.named.push((name.into(), value)))?;
        }
        Some(a)
    }

    fn word(&self, name: &str, other: &str) -> String {
        self.named.iter().find(|(n, _)| n == name).map_or(other, |(_, v)| v).into()
    }

    fn number(&self, name: &str, other: i64) -> i64 {
        self.word(name, "").parse::<i64>().map_or(other, |n| n.max(1))
    }
}

/// 이 도구의 설정.
fn set() -> Value {
    conf::get()["seek"].clone()
}

/// 어디를 뒤질지 적은 표. 설정에 적은 갈래가 앞선다.
fn table() -> Value {
    let mut t = parse(&web::text("seek.json").unwrap_or_default());
    for (name, kind) in set()["kinds"].as_object().into_iter().flatten().filter(|(_, k)| k.is_object()) {
        t["kinds"][name] = kind.clone();
    }
    t
}

/// 자동으로 읽는 것을 막아 둔 사이트면 그 까닭.
fn closed(url: &str) -> Option<String> {
    let host = host(url);
    let t = table();
    t["closed"].as_object()?.iter().find(|(site, _)| within(&host, site)).map(|(_, why)| st(why).into())
}

fn host(url: &str) -> String {
    link::parse(url).and_then(|u| u.host_str().map(str::to_lowercase)).unwrap_or_default()
}

/// 그 사이트이거나 거기 딸린 이름인가.
fn within(host: &str, site: &str) -> bool {
    host.strip_suffix(site).is_some_and(|rest| rest.is_empty() || rest.ends_with('.'))
}

/// 남은 시간. 아주 조금은 남긴다.
fn left(end: Instant) -> Duration {
    end.saturating_duration_since(Instant::now()).max(Duration::from_secs(1))
}

/// AI 가 부를 프로그램. 윈도우는 곁에 둔 터미널용 실행 파일, 없으면 본체.
pub fn program() -> String {
    let at = command::program().filter(|p| p.is_file()).or_else(|| std::env::current_exe().ok()).unwrap_or_default();
    // 거꾸로 선 빗금은 Bash 가 지운다. 바로 선 빗금은 PowerShell 도 읽는다
    let at = at.to_string_lossy().replace(std::path::MAIN_SEPARATOR, "/");
    if at.contains(' ') {
        format!("\"{at}\"")
    } else {
        at
    }
}

/// 명령에서 이 도구를 부르는 자리를 `true` 로 바꾼 글. 부르지 않으면 None.
/// 인터넷에서 찾고 읽기만 하고 그림은 정한 자리에만 두므로(pics.rs), 검색어나 주소의 낱말을 위험으로 읽지 않게 한다.
pub fn without(command: &str) -> Option<String> {
    // 속에서 다른 명령을 돌릴 수 없는 인자. 굽은 따옴표는 PowerShell 에서 곧은 따옴표와 같다
    const WORD: &str = r#"(?:'[^'‘’‚‛]*'|"[^"“”„$`\\]*"|[\w./~:=@%+,-]+)"#;
    // 앞에 붙은 환경 변수는 다른 plop 이나 다른 코드를 부르게 할 수 있다
    static CHANGED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\b(?:PLOP|LD|DYLD)_\w*\s*=").unwrap());
    let name = regex::escape(program().trim_matches('"')).replace('/', r"[/\\]");
    let call = format!(r#"(?m)(^|[;&|(])(\s*)(?:"{name}"|'{name}'|{name})\s+seek\s+(?:find|read|pics)(?:[ \t]+{WORD})*[ \t]*($|[;&|)<>]|\d>)"#);
    let rx = Regex::new(&call).ok().filter(|rx| rx.is_match(command) && !CHANGED.is_match(command))?;
    Some(rx.replace_all(command, "${1}${2}true ${3}").into_owned())
}

/// 여럿을 한 번에 many 개씩 하고 차례대로 모은다.
fn all<T: Sync, R: Send>(many: usize, list: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let next = AtomicUsize::new(0);
    let mut got: Vec<(usize, R)> = std::thread::scope(|on| {
        let hand = || {
            let mut mine = vec![];
            while let Some((i, x)) = Some(next.fetch_add(1, Ordering::Relaxed)).and_then(|i| Some((i, list.get(i)?))) {
                mine.push((i, f(x)));
            }
            mine
        };
        let hands: Vec<_> = (0..many.min(list.len())).map(|_| on.spawn(hand)).collect();
        hands.into_iter().flat_map(|h| h.join().unwrap_or_default()).collect()
    });
    got.sort_by_key(|(i, _)| *i);
    got.into_iter().map(|(_, r)| r).collect()
}
