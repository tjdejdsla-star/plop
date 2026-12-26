//! 파일 이름을 적지 않고 돌리는 것: 폴더에서 찾아 돌리는 시험(node --test, pytest)과 package.json 에 적어 둔 명령(npm test).
use super::super::place::Spot;
use super::super::runs;
use super::super::shell::progs::plain;
use super::super::shell::{base, Prog, Scan, Shell};
use super::super::touch::Walk;
use super::Reader;
use crate::prelude::*;
use crate::util::ext;
use std::path::{Path, PathBuf};

/// 폴더에서 시험 파일을 찾아 돌리는 것들
const SUITES: [&str; 8] = ["--test", "pytest", "py.test", "unittest", "jest", "vitest", "mocha", "playwright"];
const CODE: [&str; 8] = ["js", "mjs", "cjs", "jsx", "ts", "mts", "cts", "tsx"];
/// 까는 것이 이어서 돌리는 것들
const INSTALLS: [&str; 5] = ["preinstall", "install", "postinstall", "prepublish", "prepare"];
/// conftest.py 를 찾아 올라갈 폴더의 수
const UP: usize = 8;
/// 한 번에 둘러볼 이름의 수
const LOOK: usize = 20_000;

/// 시험을 돌리는가.
pub fn tries(p: &Prog) -> bool {
    [&p.head].into_iter().chain(&p.args).any(|a| SUITES.contains(&base(a).as_str()))
        || matches!(p.name.as_str(), "bun" | "deno") && p.args.iter().any(|a| a == "test")
}

impl Reader<'_> {
    /// 곧 돌 시험 파일들 가운데 하루 안에 적힌 것. package.json 에 적어 둔 명령은 여기서 바로 읽는다.
    pub(super) fn suites(&mut self, res: &Scan, cwd: &Spot) -> Vec<PathBuf> {
        let mut walk = Walk::new(self.g, res, cwd);
        let mut out = vec![];
        for p in &res.progs {
            walk.go(p);
            if super::calm(p) {
                continue;
            }
            let at: Vec<Spot> = walk.here().map_or_else(|| walk.been().cloned().collect(), |s| vec![s.clone()]);
            for at in at {
                for (dir, line) in kept(p, &at) {
                    // 서로 부르는 명령이 흔해(build → build:web → …) 겹으로 세지 않고, 한 번 읽은 것만 거른다
                    if self.fresh(&Path::new(&dir).join("package.json"), std::slice::from_ref(&line)) {
                        self.shell(Shell::Bash, &line, &self.g.make(dir), &[], self.deep);
                    }
                }
                if tries(p) {
                    out.extend(tests(p, Path::new(&at.show)));
                }
            }
        }
        out
    }
}

/// npm test · yarn build 가 돌리는, package.json 에 적어 둔 글과 그 폴더.
fn kept(p: &Prog, at: &Spot) -> Vec<(String, String)> {
    // node --run test 도 package.json 의 명령을 돌린다
    let node = p.name == "node" && p.args.iter().any(|a| a == "--run" || a.starts_with("--run="));
    if !node && !matches!(p.name.as_str(), "npm" | "pnpm" | "yarn" | "bun") {
        return vec![];
    }
    // --prefix=sub 처럼 붙여 적은 값도 폴더나 이름이다
    let said: Vec<&str> = plain(&p.args).into_iter().chain(p.args.iter().filter_map(|a| a.strip_prefix("--")?.split_once('=').map(|x| x.1))).collect();
    let full: Vec<&str> = said.iter().map(|a| if *a == "t" { "test" } else { a }).collect();
    let puts = p.name == "yarn" && said.is_empty() || full.iter().any(|a| ["i", "ci", "add", "install"].contains(a));
    let around = |k: &str, a: &str| k == a || ["pre", "post"].iter().any(|w| k.strip_prefix(w) == Some(a));
    let called = |k: &str| puts && INSTALLS.contains(&k) || full.iter().any(|a| around(k, a));
    let mut out = vec![];
    for dir in said.iter().map(|a| Path::new(&at.show).join(a)).chain([PathBuf::from(&at.show)]) {
        let file: Value = runs::body_of(&dir.join("package.json")).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        let lines = file["scripts"].as_object().into_iter().flatten().filter(|(k, _)| called(k)).filter_map(|(_, v)| v.as_str());
        out.extend(lines.map(|l| (dir.to_string_lossy().into_owned(), l.to_string())));
    }
    out
}

/// 적어 준 자리나 지금 폴더의 시험 파일들.
fn tests(p: &Prog, at: &Path) -> Vec<PathBuf> {
    let said = p.args.iter().filter(|a| !a.starts_with('-')).flat_map(|a| [a.split("::").next().unwrap_or(a).to_string(), a.replace('.', "/") + ".py"]);
    let mut roots: Vec<PathBuf> = said.map(|a| at.join(a)).filter(|d| d.exists()).collect();
    if roots.is_empty() {
        roots.push(at.into());
    }
    let py = p.name.starts_with("py") || p.args.iter().any(|a| base(a) == "pytest");
    let (mut out, mut left) = (vec![], LOOK);
    if py {
        // pytest 는 시험 파일 위쪽 폴더들의 conftest.py 도 돌린다
        let up = roots.iter().flat_map(|r| r.ancestors().take(UP));
        out.extend(up.map(|d| d.join("conftest.py")).collect::<std::collections::BTreeSet<_>>());
    } else {
        let set = |n: &str| (n.contains(".config.") || n.starts_with(".mocharc.")) && CODE.contains(&ext(n).as_str());
        let here = std::fs::read_dir(at).into_iter().flatten().flatten().take(LOOK);
        out.extend(here.filter(|e| set(&e.file_name().to_string_lossy().to_lowercase())).map(|e| e.path()));
    }
    while let Some(d) = roots.pop() {
        if d.is_file() {
            out.push(d);
            continue;
        }
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let name = e.file_name().to_string_lossy().to_lowercase();
            if left == 0 || name.starts_with('.') || name == "node_modules" {
                continue;
            }
            left -= 1;
            let path = e.path();
            let near = path.strip_prefix(at).unwrap_or(&path).to_string_lossy().to_lowercase();
            let code = if py { ext(&name) == "py" } else { CODE.contains(&ext(&name).as_str()) };
            if e.file_type().is_ok_and(|t| t.is_dir()) || code && ["test", "spec"].iter().any(|w| near.contains(w)) {
                roots.push(path);
            }
        }
    }
    out.retain(|f| runs::there(f) && runs::recent(f, now()));
    out
}
