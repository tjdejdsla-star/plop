//! AI 프로그램이 깔린 자리를 찾는다(server/detect.py). 깐 방법마다 자리가 달라 PATH 말고도 흔한 자리와 회사 앱 안까지 본다.
//! 방금 깔린 것은 켜져 있는 plop 의 PATH 에 아직 없어서, 흔한 자리를 따로 보는 것이 꼭 필요하다.
use crate::conf;
use crate::os::proc;
use parking_lot::Mutex;
use std::collections::HashMap;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::LazyLock;
use std::time::{Duration, Instant};

/// 띄울 프로그램. npm 이 깐 .cmd 는 그 안의 진짜 것으로 풀어 둔다: cmd.exe 를 거치면 긴 글과 따옴표, 줄바꿈이 깨진다.
#[derive(Clone, Debug, PartialEq)]
pub struct Program {
    /// 찾은 자리(화면에 보일 것)
    pub place: PathBuf,
    run: PathBuf,
    first: Option<PathBuf>,
}

impl Program {
    fn at(place: PathBuf) -> Program {
        let (run, first) = unwrap_shim(&place).unwrap_or((place.clone(), None));
        Program { place, run, first }
    }

    pub fn command(&self) -> Command {
        let mut c = Command::new(&self.run);
        // 사용자가 그 AI 에 건 plop 의 훅(terminal_ai)이 plop 의 일에는 나서지 않게 하는 표지
        c.args(&self.first).env("PLOP_INSIDE", "1");
        c
    }

    /// cmd.exe 를 거쳐야 하는 것인가(풀지 못한 .cmd, .bat). 여러 줄 글을 명령줄로 줄 수 없다.
    pub fn batch(&self) -> bool {
        self.run.extension().is_some_and(|e| e.eq_ignore_ascii_case("cmd") || e.eq_ignore_ascii_case("bat"))
    }
}

/// npm 의 .cmd 가 부르는 것: (실행 파일, 그 첫 인자).
fn unwrap_shim(place: &Path) -> Option<(PathBuf, Option<PathBuf>)> {
    if !place.extension()?.eq_ignore_ascii_case("cmd") {
        return None;
    }
    let dir = place.parent()?;
    let real = shim_target(&std::fs::read_to_string(place).ok()?, dir).filter(|p| p.is_file())?;
    match real.extension().and_then(OsStr::to_str)? {
        "exe" => Some((real, None)),
        "js" | "mjs" | "cjs" => {
            let near = dir.join("node.exe");
            let node = if near.is_file() { near } else { proc::find("node", &usual()).filter(|n| n.extension().is_some_and(|e| e == "exe"))? };
            Some((node, Some(real)))
        }
        _ => None,
    }
}

/// .cmd 글에서 마지막에 부르는 파일: `"%dp0%\node_modules\…\claude.exe" %*`
fn shim_target(text: &str, dir: &Path) -> Option<PathBuf> {
    let call = text.lines().rev().find(|l| l.contains("%*"))?;
    let rest = call.split('"').filter_map(|p| p.strip_prefix("%dp0%\\").or(p.strip_prefix("%~dp0\\"))).next_back()?;
    Some(rest.split('\\').fold(dir.to_path_buf(), |d, part| d.join(part)))
}

fn env_dir(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).map(PathBuf::from).filter(|p| p.is_absolute())
}

/// PATH 에 없어도 AI 도구가 흔히 깔리는 폴더.
pub fn usual() -> Vec<PathBuf> {
    let home = conf::home();
    let mut dirs: Vec<PathBuf> = [".local/bin", ".claude/local", ".npm-global/bin", ".bun/bin", ".volta/bin", ".lmstudio/bin", "scoop/shims"]
        .iter()
        .map(|d| d.split('/').fold(home.clone(), |p, x| p.join(x)))
        .collect();
    if let Some(roaming) = env_dir("APPDATA") {
        dirs.push(roaming.join("npm"));
    }
    if let Some(local) = env_dir("LOCALAPPDATA") {
        dirs.push(local.join("Microsoft").join("WinGet").join("Links"));
        dirs.push(local.join("pnpm"));
        dirs.push(local.join("Volta").join("bin"));
    }
    if cfg!(target_os = "macos") {
        let own = ["Library/pnpm", ".local/share/mise/shims", ".asdf/shims", ".nodenv/shims", ".local/share/fnm/aliases/default/bin"];
        dirs.extend(own.map(|d| home.join(d)));
        dirs.extend(newest(&home.join(".nvm/versions/node")).into_iter().take(1).map(|d| d.join("bin")));
        dirs.extend(["/opt/homebrew/bin", "/opt/local/bin"].map(PathBuf::from));
    }
    if cfg!(not(windows)) {
        dirs.push("/usr/local/bin".into());
    }
    dirs
}

/// macOS 의 앱 묶음 가운데 깔린 것. 앱을 두는 두 자리만 본다(홈을 뒤지면 문서 폴더를 봐도 되느냐는 창이 뜬다).
pub fn bundles(names: &[&str]) -> Vec<PathBuf> {
    if cfg!(not(target_os = "macos")) {
        return vec![];
    }
    let shelves = [PathBuf::from("/Applications"), conf::home().join("Applications")];
    names.iter().flat_map(|n| shelves.iter().map(move |s| s.join(format!("{n}.app")))).filter(|p| p.is_dir()).collect()
}

/// 한 AI 를 찾는 법.
#[derive(Clone, Copy)]
pub struct Look {
    pub name: &'static str,
    /// 시험이나 사용자가 자리를 정해 주는 환경 변수
    pub env: &'static str,
    /// 이 AI 만의 자리(폴더)
    pub dirs: fn() -> Vec<PathBuf>,
    /// 회사 앱 안에 든 것. 따로 깐 것이 없을 때만 쓴다
    pub inside: fn() -> Vec<PathBuf>,
}

/// 찾은 것은 잠깐 기억한다. 상태를 만들 때마다 디스크를 뒤지지 않게.
type Found = HashMap<String, (Instant, Option<Program>)>;
static SEEN: LazyLock<Mutex<Found>> = LazyLock::new(Mutex::default);
const KEEP: Duration = Duration::from_secs(60);

/// 차례: 설정에 적은 자리, 환경 변수, PATH 와 흔한 자리, 회사 앱 안.
pub fn program(look: &Look, set: &str) -> Option<Program> {
    let fixed = if set.is_empty() { std::env::var(look.env).unwrap_or_default() } else { set.to_string() };
    let key = format!("{}\n{fixed}", look.name);
    if let Some((at, p)) = SEEN.lock().get(&key) {
        if at.elapsed() < KEEP {
            return p.clone();
        }
    }
    let found = match fixed.as_str() {
        "" => search(look),
        f => proc::find(f, &[]),
    };
    let found = found.map(Program::at);
    SEEN.lock().insert(key, (Instant::now(), found.clone()));
    found
}

fn search(look: &Look) -> Option<PathBuf> {
    // Mac 의 시험은 그 Mac 에 깔린 진짜 AI 를 보지도 켜지도 않는다. 맡을 AI 가 있어야 일이 서서, Claude 자리에만 아무 일도 하지 않는 프로그램을 둔다
    if cfg!(all(test, target_os = "macos")) && ["claude", "codex", "agy", "lms", "ollama"].contains(&look.name) {
        return (look.name == "claude").then(|| "/usr/bin/true".into());
    }
    let dirs: Vec<PathBuf> = (look.dirs)().into_iter().chain(usual()).collect();
    proc::find(look.name, &dirs).or_else(|| (look.inside)().into_iter().next())
}

/// 방금 깔았거나 지웠을 때: 다음에는 새로 찾는다.
pub fn forget() {
    SEEN.lock().clear();
}

/// base/<판>/tail 들을 새 판부터. 회사 앱은 판마다 폴더를 따로 둔다.
pub fn versions(base: &Path, tail: &str) -> Vec<PathBuf> {
    newest(base).into_iter().map(|d| d.join(tail)).filter(|p| p.is_file()).collect()
}

/// base 아래의 판 폴더들을 새 판부터.
pub fn newest(base: &Path) -> Vec<PathBuf> {
    let number = |p: &Path| -> Vec<u64> {
        p.file_name().and_then(OsStr::to_str).unwrap_or("").trim_start_matches('v').split(['.', '-']).map(|x| x.parse().unwrap_or(0)).collect()
    };
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(base).into_iter().flatten().flatten().map(|e| e.path()).collect();
    dirs.sort_by_key(|d| std::cmp::Reverse(number(d)));
    dirs
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_npm_shim_is_opened_up() {
        let text = "@ECHO off\r\nSETLOCAL\r\nIF EXIST \"%dp0%\\node.exe\" (\r\n  SET \"_prog=%dp0%\\node.exe\"\r\n)\r\n\
                    endLocal & goto #_undefined_# 2>NUL || title %COMSPEC% & \"%_prog%\"  \"%dp0%\\node_modules\\@openai\\codex\\bin\\codex.js\" %*\r\n";
        assert_eq!(shim_target(text, Path::new("/npm")), Some(PathBuf::from("/npm/node_modules/@openai/codex/bin/codex.js")));
        let exe = "\"%dp0%\\node_modules\\@anthropic-ai\\claude-code\\bin\\claude.exe\"   %*\r\n";
        assert_eq!(shim_target(exe, Path::new("/npm")), Some(PathBuf::from("/npm/node_modules/@anthropic-ai/claude-code/bin/claude.exe")));
        assert_eq!(shim_target("echo hi", Path::new("/npm")), None);
    }

    #[test]
    fn the_newest_version_comes_first() {
        let base = crate::temp::folder("versions");
        for v in ["2.1.9", "2.1.10", "1.9.0"] {
            std::fs::create_dir_all(base.join(v)).unwrap();
            std::fs::write(base.join(v).join("claude.exe"), "").unwrap();
        }
        assert_eq!(versions(&base, "claude.exe").first(), Some(&base.join("2.1.10").join("claude.exe")));
    }
}
