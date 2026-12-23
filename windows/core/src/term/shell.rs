//! 터미널에서 띄울 껍데기(셸)를 찾고, 한글이 깨지지 않게 띄운다.
//! 윈도우의 콘솔은 그 나라 글자표(CP949)로 시작하므로 켜자마자 UTF-8 로 바꾼다. git, node, python 이 UTF-8 로 말한다.
use crate::os::proc;
use portable_pty::CommandBuilder;
use std::path::{Path, PathBuf};

const UTF8: &str = "[Console]::InputEncoding=[Console]::OutputEncoding=$OutputEncoding=[Text.UTF8Encoding]::new($false)";
/// Windows PowerShell 의 처음 설정은 npm 같은 스크립트를 모두 막는다. 사용자가 따로 정하지 않았을 때만 PowerShell 7 의 처음 설정과 같게 한다.
/// 명령(Get-ExecutionPolicy)으로 물으면 깔린 모듈을 모두 뒤지느라 처음 한 번은 1분까지 걸려서, 환경 변수로 건넨다.
const POLICY: (&str, &str) = ("PSExecutionPolicyPreference", "RemoteSigned");

/// 이 PC 에 있는 껍데기 하나.
#[derive(Clone, Debug)]
pub struct Shell {
    /// 화면과 주고받는 이름
    pub id: &'static str,
    pub name: String,
    exe: PathBuf,
    args: Vec<String>,
}

/// 쓸 수 있는 껍데기. 맨 앞이 기본이다.
pub fn all() -> Vec<Shell> {
    let mut out = vec![];
    let mut add = |id, name: &str, exe: Option<PathBuf>, args: &[&str]| {
        out.extend(exe.map(|exe| Shell { id, name: name.into(), exe, args: args.iter().map(|a| a.to_string()).collect() }));
    };
    let system = under("SystemRoot", "System32");
    add("pwsh", "PowerShell", pwsh(), &["-NoLogo", "-NoExit", "-Command", UTF8]);
    if let Some(dir) = system {
        let old = Some(dir.join(r"WindowsPowerShell\v1.0\powershell.exe")).filter(|p| there(p));
        add("powershell", "Windows PowerShell", old, &["-NoLogo", "-NoExit", "-Command", UTF8]);
        add("cmd", "명령 프롬프트", Some(dir.join("cmd.exe")).filter(|p| there(p)), &["/k", "chcp 65001>nul"]);
        add("bash", "Git Bash", git_bash(), &["--login", "-i"]);
    } else {
        let own = std::env::var_os("SHELL").map(PathBuf::from).filter(|p| there(p)).or_else(|| proc::find("bash", &[])).or_else(|| proc::find("sh", &[]));
        let name = own.as_ref().and_then(|p| p.file_name()).unwrap_or_default().to_string_lossy().into_owned();
        add("sh", &name, own, &["-l"]);
    }
    out
}

/// 고른 껍데기. 비었거나 이 PC 에 없는 것이면 기본.
pub fn pick(id: &str) -> Option<Shell> {
    let mut all = all();
    let at = all.iter().position(|s| s.id == id).unwrap_or(0);
    (at < all.len()).then(|| all.swap_remove(at))
}

impl Shell {
    pub fn command(&self, cwd: &Path) -> CommandBuilder {
        let mut c = CommandBuilder::new(&self.exe);
        c.args(&self.args);
        c.cwd(cwd);
        c.env("TERM", "xterm-256color");
        c.env("COLORTERM", "truecolor");
        c.env("CHERE_INVOKING", "1"); // Git Bash 가 홈으로 옮겨 가지 않고 연 폴더에 머물게
        if self.id == "powershell" && !crate::os::script_policy() {
            c.env(POLICY.0, POLICY.1);
        }
        if c.get_env("LANG").is_none() {
            c.env("LANG", "ko_KR.UTF-8");
        }
        c
    }
}

fn under(var: &str, rest: &str) -> Option<PathBuf> {
    std::env::var_os(var).map(|dir| PathBuf::from(dir).join(rest))
}

/// 스토어에서 받은 프로그램은 속이 빈 연결 파일이라 보통의 물음(is_file)에는 없다고 나온다.
fn there(p: &Path) -> bool {
    p.is_file() || p.symlink_metadata().is_ok_and(|m| !m.is_dir())
}

fn pwsh() -> Option<PathBuf> {
    proc::find("pwsh", &[]).or_else(|| {
        let spots = [under("ProgramFiles", r"PowerShell\7\pwsh.exe"), under("LOCALAPPDATA", r"Microsoft\WindowsApps\pwsh.exe")];
        spots.into_iter().flatten().find(|p| there(p))
    })
}

/// System32 의 bash.exe 는 리눅스(WSL)를 여는 것이라, 깔린 git 의 곁에서만 찾는다.
fn git_bash() -> Option<PathBuf> {
    let beside = proc::find("git", &[]).and_then(|g| Some(g.parent()?.parent()?.to_path_buf()));
    let homes = [beside, under("ProgramFiles", "Git"), under("LOCALAPPDATA", r"Programs\Git")];
    homes.into_iter().flatten().map(|d| d.join("bin").join("bash.exe")).find(|p| there(p))
}
