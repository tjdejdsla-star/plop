//! 사람이 터미널에서 보는 PATH. launchd 가 켠 프로그램은 /usr/bin 같은 네 자리만 물려받아 brew, node, claude 를 찾지 못한다.
//! 사람의 셸을 한 번 켜서 묻고 적어 둔다. 켜는 데 몇 초 걸리기도 해서, 그동안은 지난번에 적어 둔 것이나 흔한 자리로 돈다.
use parking_lot::RwLock;
use std::ffi::{CStr, OsStr, OsString};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::LazyLock;
use std::time::Duration;

/// 셸의 인사말과 섞이지 않게 앞뒤에 두는 표시.
const EDGE: &str = "__plop_path__";
/// 처음 설정이 무거운 셸(플러그인, 판 관리 도구)도 이만큼이면 끝난다.
const PATIENCE: Duration = Duration::from_secs(12);

/// 지금 쓰는 PATH. 자식에게 주고, 프로그램을 찾을 때도 쓴다.
static PATH: LazyLock<RwLock<OsString>> = LazyLock::new(|| RwLock::new(joined(&[std::env::var_os("PATH").unwrap_or_default(), usual()])));

pub fn path() -> OsString {
    PATH.read().clone()
}

/// 셸에 물을 수 없을 때도 있어야 하는 자리. 있는 것만.
fn usual() -> OsString {
    let home = crate::conf::home();
    let own = [".local/bin", ".bun/bin", ".volta/bin", ".cargo/bin"].map(|d| home.join(d));
    let shared = ["/opt/homebrew/bin", "/opt/homebrew/sbin", "/usr/local/bin", "/usr/bin", "/bin", "/usr/sbin", "/sbin"].map(PathBuf::from);
    std::env::join_paths(own.into_iter().chain(shared).filter(|p| p.is_dir())).unwrap_or_default()
}

/// 앞의 것 먼저, 겹치지 않게 잇는다. 온전한 길이 아닌 것(.)은 지금 폴더의 것을 돌리게 되어 뺀다.
fn joined(all: &[OsString]) -> OsString {
    let mut out: Vec<PathBuf> = vec![];
    for dir in all.iter().flat_map(std::env::split_paths) {
        if dir.is_absolute() && !out.contains(&dir) {
            out.push(dir);
        }
    }
    std::env::join_paths(out).unwrap_or_default()
}

/// 이 사용자의 셸. launchd 가 켰으면 SHELL 이 없을 수 있어 사용자 정보에서도 찾는다.
pub fn shell() -> PathBuf {
    let set = std::env::var_os("SHELL").map(PathBuf::from).filter(|p| p.is_absolute() && p.is_file());
    set.or_else(account).unwrap_or_else(|| "/bin/zsh".into())
}

fn account() -> Option<PathBuf> {
    user(|who| who.pw_shell).filter(|p| p.is_file())
}

/// 이 사용자의 진짜 집. HOME 은 띄운 쪽이 바꿀 수 있다.
#[cfg_attr(any(test, feature = "practice"), allow(dead_code))]
pub fn house() -> Option<PathBuf> {
    user(|who| who.pw_dir)
}

/// 사용자 정보에 적힌 길 하나.
fn user(which: fn(&libc::passwd) -> *mut libc::c_char) -> Option<PathBuf> {
    let mut buf = vec![0; 4096];
    // SAFETY: 답이 적힐 자리와 그 속의 글이 놓일 자리를 준다. 글은 buf 가 살아 있는 동안 베낀다
    unsafe {
        let mut who: libc::passwd = std::mem::zeroed();
        let mut found = std::ptr::null_mut();
        libc::getpwuid_r(libc::getuid(), &mut who, buf.as_mut_ptr(), buf.len(), &mut found);
        if found.is_null() || which(&who).is_null() {
            return None;
        }
        Some(PathBuf::from(OsStr::from_bytes(CStr::from_ptr(which(&who)).to_bytes())))
    }
}

/// 지난번에 적어 둔 것을 바로 쓰고, 뒤에서 다시 묻는다. 켤 때 한 번 부른다.
pub fn learn(note: PathBuf) {
    if let Ok(raw) = std::fs::read(&note) {
        take(OsString::from_vec(raw));
    }
    let ask = move || {
        if let Some(found) = ask(&shell()) {
            let _ = crate::util::write_file(&note, found.as_bytes());
            take(found);
        }
    };
    let _ = std::thread::Builder::new().name("PATH 묻기".into()).stack_size(256 << 10).spawn(ask);
}

fn take(found: OsString) {
    *PATH.write() = joined(&[found, std::env::var_os("PATH").unwrap_or_default(), usual()]);
}

/// 터미널을 열 때처럼 로그인 셸로 켜서 PATH 만 듣는다. 다른 값(열쇠가 들었을 수 있다)은 읽지 않는다.
fn ask(shell: &Path) -> Option<OsString> {
    let line = if shell.file_name() == Some(OsStr::new("fish")) {
        format!("printf '{EDGE}%s{EDGE}' (string join : $PATH)")
    } else {
        format!("printf '{EDGE}%s{EDGE}' \"$PATH\"")
    };
    let mut cmd = Command::new(shell);
    cmd.args(["-l", "-i", "-c", &line]).current_dir(crate::conf::home()).env("PATH", "/usr/bin:/bin:/usr/sbin:/sbin").env("TERM", "dumb");
    apart(&mut cmd);
    let o = super::proc::output(cmd.stdin(Stdio::null()), None, PATIENCE).ok()?;
    let found = o.out.split(EDGE).nth(1)?.trim();
    found.contains('/').then(|| found.into())
}

/// 개발할 때 plop 을 켠 터미널을 셸이 가로채려다 멎지 않게, 그 터미널과의 끈을 떼고 돌린다.
fn apart(cmd: &mut Command) {
    use std::os::unix::process::CommandExt;
    // SAFETY: 갈라진 뒤 도는 것은 열고 떼고 닫는 부름뿐이다(자물쇠도 메모리도 쓰지 않는다)
    unsafe {
        cmd.pre_exec(|| {
            let tty = libc::open(c"/dev/tty".as_ptr(), libc::O_RDWR);
            if tty >= 0 {
                libc::ioctl(tty, libc::c_ulong::from(libc::TIOCNOTTY));
                libc::close(tty);
            }
            Ok(())
        })
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shell_tells_its_path_and_nothing_else() {
        // 시험의 홈에는 셸 설정이 없어 macOS 의 처음 PATH 가 나온다
        let found = ask(Path::new("/bin/zsh")).unwrap().into_string().unwrap();
        assert!(found.split(':').any(|d| d == "/usr/bin") && !found.contains(EDGE), "{found}");
        assert_eq!(ask(Path::new("/usr/bin/false")), None);
    }

    #[test]
    fn folders_are_joined_once_and_only_whole_ones() {
        assert_eq!(joined(&["/b:.:/a:".into(), "/a:/c".into()]), OsString::from("/b:/a:/c"));
        assert!(path().to_string_lossy().contains("/usr/bin"));
    }

    #[test]
    fn a_person_has_a_shell() {
        assert!(account().is_some_and(|p| p.is_absolute()) && shell().is_file());
    }
}
