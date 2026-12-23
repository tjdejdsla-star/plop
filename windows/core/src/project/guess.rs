//! 폴더를 보고 준비 명령의 초안을 적는다(server/siteopts.py 의 guess). 사람이 보고 고른 뒤에야 규칙이 된다.
use super::rules;
use crate::prelude::*;
use regex::Regex;
use std::path::Path;
use std::sync::LazyLock;

/// 잠금 파일이 그 폴더가 쓰는 도구를 말해 준다. 앞의 것이 이긴다.
const NODE: [(&str, &str, &str); 5] = [
    ("pnpm-lock.yaml", "pnpm install --frozen-lockfile", "pnpm-lock.yaml"),
    ("yarn.lock", "yarn install --frozen-lockfile", "yarn.lock"),
    ("bun.lockb", "bun install", "bun.lock"),
    ("bun.lock", "bun install", "bun.lock"),
    ("package-lock.json", "npm ci", "package-lock.json"),
];
const VENV: (&str, &str) = if cfg!(windows) {
    (r"python -m venv .venv && .venv\Scripts\pip install", r".venv\Scripts\activate")
} else {
    ("python3 -m venv .venv && .venv/bin/pip install", "source .venv/bin/activate")
};
const OTHERS: [(&str, &str); 4] =
    [("Package.swift", "swift package resolve"), ("Gemfile", "bundle install"), ("go.mod", "go mod download"), ("Cargo.toml", "cargo fetch")];
static MAKE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^(setup|deps|bootstrap|install)\s*:").unwrap());

pub(super) fn guess(dir: &Path) -> Value {
    let has = |name: &str| dir.join(name).exists();
    let (mut setup, mut found, mut term): (Vec<String>, Vec<&str>, &str) = (vec![], vec![], "");
    if has("package.json") {
        found.push("package.json");
        let lock = NODE.iter().find(|(file, ..)| has(file));
        setup.push(lock.map_or("npm install", |l| l.1).into());
        found.extend(lock.map(|l| l.2));
    }
    if has(".nvmrc") {
        found.push(".nvmrc");
        term = "nvm use";
    }
    let python = [
        ("uv.lock", "uv sync".to_string()),
        ("poetry.lock", "poetry install".into()),
        ("requirements.txt", format!("{} -r requirements.txt", VENV.0)),
        ("pyproject.toml", format!("{} -e .", VENV.0)),
    ];
    if let Some((file, cmd)) = python.into_iter().find(|(file, _)| has(file)) {
        setup.push(cmd);
        found.push(file);
    }
    if has(".venv") && term.is_empty() {
        term = VENV.1;
    }
    for (file, cmd) in OTHERS.iter().filter(|(file, _)| has(file)) {
        setup.push((*cmd).into());
        found.push(file);
    }
    if has("Makefile") {
        found.push("Makefile");
        let text = std::fs::read_to_string(dir.join("Makefile")).unwrap_or_default();
        if let Some(c) = MAKE.captures(&text).filter(|_| setup.is_empty()) {
            setup.push(format!("make {}", &c[1]));
        }
    }
    let shared: Vec<&str> = ["node_modules"].into_iter().filter(|_| has("package.json") && has("node_modules")).collect();
    json!({"setup": setup, "shared": shared, "term": term, "found": found})
}

pub fn show(app: &A, rq: &Rq) -> Res {
    let dir = rules::must(&app.store, &rules::named(rq.s(0)))?;
    let mut out = guess(&rules::top(&dir));
    out["dir"] = json!(dir);
    Ok(out.into())
}
