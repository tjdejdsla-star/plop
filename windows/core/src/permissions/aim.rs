//! 끄려는 것의 번호 알아내기. kill $(cat server.pid) 나 lsof -ti :3000 | xargs kill 은 글만 보면 무엇을 끄는지 알 수 없다.
//! 번호 파일을 읽고, 찾기만 하는 lsof 와 pgrep 은 먼저 돌려 보아 그 번호를 글에 넣는다. 끝까지 모르는 것은 그대로 두어 묻게 한다.
use super::place::{sink, Ground, Spot};
use super::shell::progs::plain;
use super::shell::{literal, scan, Prog, Shell};
use super::words::{KILL_WORD, LIFE};
use crate::os::proc;
use regex::{Captures, Regex};
use std::process::Command;
use std::sync::LazyLock;
use std::time::Duration;

/// 아무 프로그램도 가질 수 없는 번호. 찾은 것이 없을 때 그 자리에 넣는다
const NOBODY: &str = "999999999";
/// 이 셸이 방금 뒤에서 띄운 것
const MINE: &str = "$!";

/// $( ) 나 ` ` 속의 명령 하나
static ASKS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\$\(([^()`]*)\)|`([^`()]*)`").unwrap());
/// 찾은 번호를 xargs 로 넘겨 끄는 줄
static PIPED: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\b((?:lsof|pgrep)\s[^|;&\n()`]*?(?:2>\s*/dev/null)?)\s*\|\s*xargs\s+(?:-(?:r|t|0|n\s*\d+)\s+)*(kill(?:\s+-\w+)*)").unwrap());
static CHILDREN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\bpkill\s+(?:-(?:\d+|[A-Z]+)\s+)?-P\s*\$\$").unwrap());

/// 끄는 번호를 알아낸 만큼 채워 넣은 글. 끄는 말이 없거나 채울 것이 없으면 None.
pub fn known(g: &Ground, cwd: &Spot, text: &str) -> Option<String> {
    if !g.guard || !KILL_WORD.is_match(text) {
        return None;
    }
    let out = CHILDREN.replace_all(text, format!("kill {MINE}").replace('$', "$$"));
    let out = PIPED.replace_all(&out, |c: &Captures| numbers(g, cwd, text, &c[1], 0).map_or_else(|| c[0].to_string(), |n| format!("{} {n}", &c[2])));
    let mid = out.into_owned();
    let out = ASKS.replace_all(&mid, |c: &Captures| {
        let (inner, at) = (c.get(1).or(c.get(2)).map_or("", |m| m.as_str()), c.get(0).map_or(0, |m| m.start()));
        numbers(g, cwd, &mid, inner, at).unwrap_or_else(|| c[0].to_string())
    });
    (out != text).then(|| out.into_owned())
}

/// 이 명령이 내놓을 번호들. 알 수 없으면 None.
fn numbers(g: &Ground, cwd: &Spot, text: &str, inner: &str, at: usize) -> Option<String> {
    if let Some(file) = inner.trim().strip_prefix('<') {
        return from_files(g, cwd, text, &[file.trim()], at);
    }
    let res = scan(Shell::Bash, inner)?;
    let [p] = &res.progs[..] else { return None };
    if !res.writes.iter().all(|w| sink(&w.path)) || !p.args.iter().all(|a| literal(a)) {
        return None;
    }
    match p.name.as_str() {
        "cat" => from_files(g, cwd, text, &plain(&p.args), at),
        "jobs" if p.args == ["-p"] => Some(MINE.into()),
        // 이름이나 문 번호만으로도 끄면 안 되는 것이면 찾아볼 것도 없이 묻는다
        "lsof" | "pgrep" if !LIFE.is_match(inner) && !g.self_hit(inner) => found(p),
        _ => None,
    }
}

/// 찾기만 하는 명령을 돌려 본다.
fn found(p: &Prog) -> Option<String> {
    let only = if p.name == "lsof" { p.args.iter().any(|a| a.starts_with('-') && !a.starts_with("--") && a.contains('t')) } else { true };
    if !only || p.head.contains('/') && !p.head.starts_with("/usr/") {
        return None;
    }
    // plop 이 물려받은 PATH 에는 lsof 가 있는 /usr/sbin 이 없을 때가 있다
    let sys = format!("/usr/sbin/{}", p.head);
    let head = if std::path::Path::new(&sys).is_file() { &sys } else { &p.head };
    let out = proc::output(Command::new(head).args(&p.args), None, Duration::from_secs(4)).ok()?;
    let got: Option<Vec<&str>> = out.out.split_whitespace().map(|n| n.parse::<u32>().ok().map(|_| n)).collect();
    got.filter(|_| out.err.trim().is_empty() || !out.out.is_empty()).map(|n| said(&n))
}

fn said(numbers: &[&str]) -> String {
    if numbers.is_empty() {
        NOBODY.into()
    } else {
        numbers.join(" ")
    }
}

/// 번호 파일들에 적힌 번호. 이 명령이 echo $! 로 적는 파일이면 방금 띄운 것이고, 다른 것을 적으면 모른다.
fn from_files(g: &Ground, cwd: &Spot, text: &str, files: &[&str], at: usize) -> Option<String> {
    let mut here = cwd.clone();
    static CD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"(?:^|[\s;&|(])(?:cd|pushd)\s+["']?([^\s"';&|)]+)"#).unwrap());
    for c in CD.captures_iter(text.get(..at).unwrap_or(text)) {
        here = g.spot(Some(&here), &c[1])?;
    }
    let mut out: Vec<String> = vec![];
    for f in files {
        let f = f.trim_matches(['"', '\'']);
        let puts = |by: &str| Regex::new(&format!(r#"{by}>\s*["']?{}(?:\W|$)"#, regex::escape(f))).map(|r| r.find_iter(text).count());
        let all = puts("").ok()?;
        if all > 0 {
            if puts(r#"\becho\s+["']?\$!["']?\s*>?"#).ok()? < all {
                return None;
            }
            out.push(MINE.into());
            continue;
        }
        let spot = g.spot(Some(&here), f)?;
        match std::fs::read_to_string(&spot.show) {
            Ok(t) if t.len() < 4000 => {
                let got: Option<Vec<String>> = t.split_whitespace().map(|n| n.parse::<u32>().ok().map(|n| n.to_string())).collect();
                out.extend(got?);
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            _ => return None,
        }
    }
    Some(said(&out.iter().map(String::as_str).collect::<Vec<_>>()))
}
