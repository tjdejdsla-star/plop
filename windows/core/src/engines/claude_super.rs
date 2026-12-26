//! Super 로 맡긴 Claude 일이 읽는 설정과 안내.
//!
//! 단계는 plop 이 정한다. 폴더의 .claude/settings.json 에 적힌 막기 규칙(rm, sudo 따위)이 Super 에도 걸리지 않게 그 파일을 읽지 않고,
//! 그러면 함께 빠지는 프로젝트 안내(CLAUDE.md)는 글로 붙인다.
use crate::app::A;
use crate::conf;
use crate::permissions::levels;
use crate::util::head;
use serde_json::Value;
use std::io::{Error, ErrorKind, Result};
use std::path::{Path, PathBuf};

/// 붙이는 안내의 길이(글자)
const MOST: usize = 12_000;

/// 이 일이 Super 로 도나.
pub fn is(app: &A, job: Option<i64>) -> bool {
    job.and_then(|n| app.store.job(n)).is_some_and(|j| levels::is_super(&app.store, &j))
}

/// Claude Code 가 읽을 설정 파일. 사용자의 Chrome 을 붙인 일은 폴더의 것을 하나도 읽지 않는다:
/// 거기 적힌 환경 변수나 훅이 Chrome 앞의 문을 끄거나 누를 것을 바꿔칠 수 있다.
pub fn sources(free: bool, chrome: bool) -> &'static str {
    match (chrome, free) {
        (true, _) => "",
        (_, true) => "local",
        _ => "project,local",
    }
}

/// 작업 폴더의 settings.local.json 에 허용 말고 다른 것(막기, 훅, 환경 변수)이 적혀 있나. 읽지 못하면 그렇다고 본다.
/// Chrome 을 붙인 일은 그 파일을 읽지 않으므로, 이런 폴더에서는 Chrome 을 붙이지 않고 거기 적힌 대로 돈다.
pub fn held(cwd: &Path) -> bool {
    let binds = |d: &PathBuf| binds(&d.join(".claude/settings.local.json")).unwrap_or(true);
    places(cwd).map_or(true, |dirs| dirs.iter().any(binds))
}

/// Claude Code 가 그 파일을 찾는 곳: 작업 폴더, 저장소의 맨 위, 딸린 작업 자리(worktree)면 본 저장소.
fn places(cwd: &Path) -> Result<Vec<PathBuf>> {
    let here = std::fs::canonicalize(cwd)?;
    let top = here.ancestors().find(|d| d.join(".git").exists()).or(here.ancestors().last()).unwrap_or(&here).to_path_buf();
    let mut out = vec![here, top.clone()];
    if top.join(".git").is_file() {
        let text = std::fs::read_to_string(top.join(".git"))?;
        let git = top.join(text.split_once("gitdir:").ok_or(ErrorKind::InvalidData)?.1.trim());
        if let Some(shared) = plain(&git.join("commondir"))? {
            out.extend(std::fs::canonicalize(git.join(shared.trim()))?.parent().map(Path::to_path_buf));
        }
    }
    Ok(out)
}

/// 없으면 None. 있는데 보통 파일이 아니면(파이프는 열면 멈춘다) 오류.
fn plain(p: &Path) -> Result<Option<String>> {
    match std::fs::symlink_metadata(p) {
        Err(e) if [ErrorKind::NotFound, ErrorKind::NotADirectory].contains(&e.kind()) => Ok(None),
        Err(e) => Err(e),
        Ok(_) if !std::fs::metadata(p)?.is_file() => Err(ErrorKind::InvalidData.into()),
        Ok(_) => std::fs::read_to_string(p).map(Some),
    }
}

fn binds(file: &Path) -> Result<bool> {
    let Some(text) = plain(file)? else { return Ok(false) };
    let own: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(Error::other)?;
    let empty = |v: &Value| v.is_null() || v.as_array().is_some_and(Vec::is_empty) || v.as_object().is_some_and(|m| m.is_empty());
    let own = own.as_object().ok_or(ErrorKind::InvalidData)?;
    Ok(own.iter().any(|(k, v)| match v.as_object().filter(|_| k == "permissions") {
        Some(rules) => rules.iter().any(|(k, v)| !["allow", "additionalDirectories"].contains(&k.as_str()) && !empty(v)),
        None => !empty(v),
    }))
}

/// 일이 도는 폴더에서 홈까지 올라가며 찾은 안내. 가까운 것부터.
pub fn guides(cwd: &Path) -> String {
    let home = conf::ai_home();
    let up = cwd.ancestors().take_while(|d| d.starts_with(&home));
    let files = up.flat_map(|d| [d.join("CLAUDE.md"), d.join(".claude").join("CLAUDE.md")]);
    let said: Vec<String> = files.filter_map(|p| Some(format!("({})\n{}", p.display(), std::fs::read_to_string(&p).ok()?.trim()))).collect();
    match said.is_empty() {
        true => String::new(),
        false => format!("\n\n[프로젝트 안내 (CLAUDE.md)]\n{}", head(&said.join("\n\n"), MOST)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_super_job_reads_the_guide_but_not_the_rules_of_its_folder() {
        assert_eq!(sources(false, false), "project,local");
        assert_eq!(sources(true, false), "local");
        assert_eq!((sources(true, true), sources(false, true)), ("", ""));
        let home = crate::temp::data("super-guides").join("home");
        let at = home.join("Work/shop");
        std::fs::create_dir_all(at.join(".claude")).unwrap();
        std::fs::write(at.join("CLAUDE.md"), "가게 안내\n").unwrap();
        std::fs::write(home.join("Work/CLAUDE.md"), "작업실 안내\n").unwrap();
        let said = guides(&at);
        assert!(said.starts_with("\n\n[프로젝트 안내 (CLAUDE.md)]\n("));
        assert!(said.find("가게 안내") < said.find("작업실 안내") && said.contains("작업실 안내"));
        assert_eq!(guides(Path::new("/nowhere")), "");
    }

    /// 저장소와 딸린 작업 자리 하나. at 의 settings.local.json 에 text 를 적고, 그 뒤 from 에서 일할 때.
    fn from(text: &str, at: &str, from: &str) -> bool {
        let top = crate::temp::folder("super-held");
        let put = |p: &str, text: &str| {
            std::fs::create_dir_all(top.join(p).parent().unwrap()).unwrap();
            std::fs::write(top.join(p), text).unwrap();
        };
        put("repo/a/b/x", "");
        put("repo/.git/worktrees/wt/commondir", "../..\n");
        put("wt/.git", &format!("gitdir: {}\n", top.join("repo/.git/worktrees/wt").display()));
        put(&format!("{at}/.claude/settings.local.json"), text);
        held(&top.join(from))
    }

    #[test]
    fn a_folder_with_its_own_rules_gets_no_chrome() {
        const DENY: &str = r#"{"permissions": {"deny": ["Read(/x)"]}}"#;
        for free in ["{}", r#"{"permissions": {"allow": ["Bash(ls)"], "deny": [], "additionalDirectories": ["/a"]}, "env": {}}"#] {
            assert!(!from(free, "repo", "repo"), "{free}");
        }
        let bound =
            [r#"{"permissions": {"ask": ["Bash"]}}"#, r#"{"permissions": {"defaultMode": "plan"}}"#, r#"{"disableAllHooks": true}"#, r#"{"env": {"A": "b"}}"#];
        let odd = [r#"{"enableAllProjectMcpServers": false}"#, "{", "[1]", "", &format!("\u{feff}{DENY}")];
        for text in bound.into_iter().chain(odd) {
            assert!(from(text, "repo", "repo"), "{text}");
        }
        for (at, here, want) in [
            ("repo", "repo/a/b", true),
            ("repo/a/b", "repo/a/b", true),
            ("repo", "wt", true),
            ("wt", "wt", true),
            (".", "repo", false),
            ("repo/a", "repo/a/b", false),
        ] {
            assert_eq!(from(DENY, at, here), want, "{at} 에 두고 {here} 에서");
        }
        assert!(held(Path::new("/nowhere/at/all")), "모르면 막아 둔 것으로 본다");
    }

    #[cfg(unix)]
    #[test]
    fn a_rule_file_that_cannot_be_read_counts_as_a_rule() {
        let at = crate::temp::folder("super-odd");
        let file = at.join(".claude/settings.local.json");
        std::fs::create_dir_all(&file).unwrap();
        assert!(held(&at), "폴더");
        std::fs::remove_dir(&file).unwrap();
        std::os::unix::fs::symlink(at.join("none"), &file).unwrap();
        assert!(held(&at), "끊긴 링크");
        std::fs::remove_file(&file).unwrap();
        assert!(!held(&at));
        std::fs::write(at.join(".git"), "gitdir: git").unwrap();
        std::fs::create_dir_all(at.join("git/commondir")).unwrap();
        assert!(held(&at), "본 저장소를 알 수 없다");
    }
}
