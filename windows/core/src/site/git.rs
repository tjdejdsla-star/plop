//! git 한 번 부르기(server/worksite.py 의 git·_out).
//! 창 없이, 아무것도 묻지 않게 띄운다. 사용자의 git 설정은 고치지 않고, 이번 한 번만 쓸 값은 -c 로 준다.
use crate::os::proc::{self, Output};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

const SHORT: Duration = Duration::from_secs(60);
/// 큰 저장소의 자리를 내거나 합칠 때
const LONG: Duration = Duration::from_secs(300);

/// plop 이 부를 때만 덮어 쓰는 값.
const SET: &[&str] = &[
    "core.quotepath=false",
    "core.longpaths=true",  // 윈도우에서 260자가 넘는 길
    "core.safecrlf=false",  // 줄 끝이 섞인 파일도 담는다
    "core.fsmonitor=false", // 지켜보는 프로그램이 폴더를 붙잡으면 자리를 못 치운다
    "color.ui=false",
    "commit.gpgSign=false", // 서명 창이 뜨면 뒤에서 멈춘다
    "merge.autoStash=false",
    "rerere.enabled=false",
    "diff.noprefix=false",
    "diff.mnemonicPrefix=false",
];
/// 훅은 저장소에 든 파일이기도 해서, AI 가 고친 훅이 허용 없이 돌 수 있다.
const NO_HOOKS: &str = "core.hooksPath=/dev/null";

pub struct Git<'a> {
    dir: &'a Path,
    hooks: bool,
    index: Option<&'a Path>,
    /// 여기 있는 것만 본다
    home: bool,
}

/// 그 폴더에서 git 을 부른다. 훅은 돌리지 않는다.
pub fn git(dir: &Path) -> Git<'_> {
    Git { dir, hooks: false, index: None, home: false }
}

impl<'a> Git<'a> {
    /// 훅까지 돌린다. 올리기는 큰 파일(LFS)을 훅이 올려서 필요하다.
    pub fn with_hooks(mut self) -> Self {
        self.hooks = true;
        self
    }

    /// 그 저장소의 담은 것(index) 대신 이 파일에 담는다.
    pub fn with_index(mut self, file: &'a Path) -> Self {
        self.index = Some(file);
        self
    }

    /// 여기 없는 것을 받아 오느라 바깥에 닿거나 딴 프로그램을 띄우지 않는다.
    pub fn at_home(mut self) -> Self {
        self.home = true;
        self
    }

    pub fn call(&self, args: &[&str], limit: Duration) -> Output {
        let mut c = Command::new(program());
        c.arg("-C").arg(self.dir);
        for set in SET.iter().chain((!self.hooks).then_some(&NO_HOOKS)) {
            c.args(["-c", set]);
        }
        c.args(args)
            .env("LC_ALL", "C")
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GCM_INTERACTIVE", "never")
            .env("GIT_EDITOR", "true")
            .env("GIT_MERGE_AUTOEDIT", "no");
        // plop 이 git 훅 안에서 켜졌으면 엉뚱한 저장소를 가리킨다
        for k in ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE", "GIT_COMMON_DIR", "GIT_PREFIX"] {
            c.env_remove(k);
        }
        if let Some(file) = self.index {
            c.env("GIT_INDEX_FILE", file);
        }
        if self.home {
            c.env("GIT_NO_LAZY_FETCH", "1").env("GIT_ALLOW_PROTOCOL", "none");
        }
        proc::output(&mut c, None, limit).unwrap_or_else(|e| Output { code: -1, out: String::new(), err: e.to_string() })
    }

    pub fn run(&self, args: &[&str]) -> Output {
        self.call(args, SHORT)
    }

    /// 오래 걸릴 수 있는 것.
    pub fn long(&self, args: &[&str]) -> Output {
        self.call(args, LONG)
    }

    pub fn ok(&self, args: &[&str]) -> bool {
        self.run(args).ok()
    }

    /// 되면 낸 글(끝의 빈칸을 뗀다).
    pub fn text(&self, args: &[&str]) -> Option<String> {
        Some(self.run(args)).filter(Output::ok).map(|o| o.out.trim_end().to_string())
    }

    /// 빈 글이면 None.
    pub fn word(&self, args: &[&str]) -> Option<String> {
        self.text(args).filter(|s| !s.is_empty())
    }

    /// -z 로 받은 이름들.
    pub fn names(&self, args: &[&str]) -> Vec<String> {
        self.text(args).unwrap_or_default().split('\0').filter(|s| !s.is_empty()).map(String::from).collect()
    }
}

/// PATH 에 없어도 Git for Windows 가 까는 자리에서 찾는다.
fn program() -> PathBuf {
    let under = |var: &str, rest: &str| std::env::var_os(var).map(|d| PathBuf::from(d).join(rest));
    let more: Vec<PathBuf> =
        [under("ProgramFiles", r"Git\cmd"), under("LOCALAPPDATA", r"Programs\Git\cmd"), under("ProgramFiles(x86)", r"Git\cmd")].into_iter().flatten().collect();
    proc::find("git", &more).unwrap_or_else(|| "git".into())
}

/// 이름과 메일을 정해 두지 않은 사람의 저장소에 커밋할 때만 쓰는 이름.
pub fn name_tag(dir: &Path) -> Vec<&'static str> {
    if git(dir).word(&["config", "user.email"]).is_some() {
        vec![]
    } else {
        vec!["-c", "user.name=plop", "-c", "user.email=plop@localhost"]
    }
}

/// 사람에게 보일 만큼 짧은 마지막 줄.
pub fn last_line(o: &Output) -> String {
    let all = format!("{}\n{}", o.out, o.err);
    crate::util::head(all.lines().map(str::trim).rfind(|l| !l.is_empty()).unwrap_or("?"), 120)
}

/// 같은 자리인가. 적는 법(대소문자, 빗금, 링크)이 달라도 알아본다.
pub fn same(a: &Path, b: &Path) -> bool {
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}

/// a 가 b 안(또는 b)인가.
pub fn within(a: &Path, b: &Path) -> bool {
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(a), Ok(b)) => a.starts_with(b),
        _ => a.starts_with(b),
    }
}

/// git 이 준 길을 이 컴퓨터의 모양으로(윈도우의 git 도 / 로 적는다).
pub fn native(p: &str) -> PathBuf {
    if cfg!(windows) {
        p.replace('/', "\\").into()
    } else {
        p.into()
    }
}
