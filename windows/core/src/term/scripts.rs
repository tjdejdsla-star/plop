//! 폴더에 적혀 있는 명령(server/ports.py 의 scripts): package.json, plop.json, Makefile, 그리고 언어마다 늘 같은 시험 명령.
use crate::os::proc;
use crate::util::*;
use regex::Regex;
use serde_json::Value;
use std::path::Path;
use std::sync::LazyLock;

/// 한 파일에서 고르는 최대. 목록이 화면을 넘지 않게.
const EACH: usize = 30;
const PYTHON: &str = if cfg!(windows) { "python" } else { "python3" };

static TARGET: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^([A-Za-z0-9][A-Za-z0-9_.-]*)\s*:(?:[^=]|$)").unwrap());

#[derive(Debug, PartialEq)]
pub struct Script {
    pub name: String,
    pub cmd: String,
    /// 적혀 있는 파일
    pub from: &'static str,
}

pub fn list(dir: &Path) -> Vec<Script> {
    let has = |name: &str| dir.join(name).exists();
    let mut out = package(dir);
    out.extend(own(dir));
    if has("Makefile") && proc::find("make", &[]).is_some() {
        out.extend(targets(&std::fs::read_to_string(dir.join("Makefile")).unwrap_or_default()));
    }
    let python = has("tests") && ["pyproject.toml", "requirements.txt", "pytest.ini"].iter().any(|f| has(f));
    let usual = [
        (has("Cargo.toml"), "cargo test", "cargo test".to_string(), "Cargo.toml"),
        (has("go.mod"), "go test", "go test ./...".into(), "go.mod"),
        (python, "pytest", format!("{PYTHON} -m pytest"), "tests"),
    ];
    out.extend(usual.into_iter().filter(|(there, ..)| *there).map(|(_, name, cmd, from)| Script { name: name.into(), cmd, from }));
    out
}

/// package.json 의 scripts. 폴더에 남은 잠금 파일로 어떤 도구를 쓰는지 안다.
fn package(dir: &Path) -> Vec<Script> {
    let runner = [("pnpm-lock.yaml", "pnpm"), ("yarn.lock", "yarn"), ("bun.lockb", "bun"), ("bun.lock", "bun")];
    let runner = runner.iter().find(|(lock, _)| dir.join(lock).exists()).map_or("npm", |(_, r)| r);
    // 이름에 띄어쓰기나 기호가 있으면 껍데기마다 읽는 법이 달라 뺀다
    let plain = |k: &&String| k.chars().all(|c| c.is_alphanumeric() || "-_:.".contains(c));
    let named = scripts(&dir.join("package.json"));
    named
        .as_object()
        .into_iter()
        .flatten()
        .map(|(k, _)| k)
        .filter(plain)
        .take(EACH)
        .map(|k| Script { name: k.clone(), cmd: format!("{runner} run {k}"), from: "package.json" })
        .collect()
}

/// 사람이나 AI 가 plop 에게 적어 둔 것: {"scripts": {"이름": "명령"}}
fn own(dir: &Path) -> Vec<Script> {
    let listed = scripts(&dir.join("plop.json"));
    let one = |(k, v): (&String, &Value)| Some(Script { name: head(k, 40), cmd: one_line(v.as_str()?), from: "plop.json" }).filter(|s| !s.cmd.is_empty());
    listed.as_object().into_iter().flatten().filter_map(one).take(EACH).collect()
}

fn scripts(file: &Path) -> Value {
    std::fs::read_to_string(file).map(|text| parse(&text)["scripts"].clone()).unwrap_or_default()
}

fn targets(makefile: &str) -> Vec<Script> {
    TARGET.captures_iter(makefile).take(EACH).map(|c| Script { name: c[1].into(), cmd: format!("make {}", &c[1]), from: "Makefile" }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_tells_the_commands_written_in_it() {
        let dir = std::env::temp_dir().join(format!("plop-scripts-{}", token(8)));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(list(&dir), []);
        std::fs::write(dir.join("package.json"), r#"{"scripts":{"dev":"vite","bad name; rm":"x"}}"#).unwrap();
        std::fs::write(dir.join("pnpm-lock.yaml"), "").unwrap();
        std::fs::write(dir.join("plop.json"), r#"{"scripts":{"화면 켜기":"node server.js","빈 것":" "}}"#).unwrap();
        std::fs::write(dir.join("Cargo.toml"), "").unwrap();
        let found: Vec<(String, String)> = list(&dir).into_iter().map(|s| (s.name, s.cmd)).collect();
        let want = [("dev", "pnpm run dev"), ("화면 켜기", "node server.js"), ("cargo test", "cargo test")].map(|(a, b)| (a.to_string(), b.to_string()));
        assert_eq!(found, want);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_makefile_gives_its_targets_and_not_its_settings() {
        let names: Vec<String> = targets("CC := gcc\nOUT = x\n.PHONY: all\nall: build\nbuild:\n\tcc\n").into_iter().map(|s| s.name).collect();
        assert_eq!(names, ["all", "build"]);
    }
}
