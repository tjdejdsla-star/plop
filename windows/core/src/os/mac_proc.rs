//! 띄운 것과 거기서 나온 것을 한 무리로 안다(macOS). 윈도우의 Job Object 같은 것이 없어 네 가지로 알아본다:
//! 띄울 때 만든 프로세스 묶음, 터미널의 껍데기가 이끄는 세션, 물려받은 표시(PLOP_KIN), 그리고 macOS 가 매기는 "책임 프로그램".
use std::collections::BTreeSet;
use std::ffi::{c_int, OsStr};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Child, Command};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::OnceLock;

pub const ENDS: [&str; 1] = [""];
/// 띄운 것마다 다른 표시(자료 폴더-plop 의 번호-차례). 자식이 물려받아, 부모가 먼저 끝나 줄이 끊겨도 누구의 것인지 안다.
const MARK: &str = "PLOP_KIN";

/// 이 자료 폴더의 plop 이 띄운 것의 표시가 시작하는 글.
fn family_name() -> String {
    crate::util::sha256_hex(crate::conf::data().to_string_lossy().as_bytes())[..8].to_string()
}

pub fn runnable(p: &Path) -> bool {
    p.metadata().is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0) && !hollow(p)
}

/// /usr/bin 의 git, python3 따위는 개발 도구가 없으면 "설치할까요" 창만 띄우는 껍데기다. 그때는 없는 것으로 친다.
fn hollow(p: &Path) -> bool {
    const SHIMS: [&str; 9] = ["git", "python3", "pip3", "make", "swift", "clang", "cc", "gcc", "xcrun"];
    let shim = p.parent() == Some(Path::new("/usr/bin")) && p.file_name().is_some_and(|n| SHIMS.iter().any(|s| n == *s));
    shim && !["/Library/Developer/CommandLineTools/usr/bin/git", "/var/db/xcode_select_link", "/Applications/Xcode.app"].iter().any(|t| Path::new(t).exists())
}

/// 제 묶음에서, 사람이 터미널에서 보는 PATH 로 돌게 한다(launchd 가 켠 plop 의 PATH 는 짧다).
pub fn quiet(cmd: &mut Command) {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    cmd.process_group(0);
    cmd.env(MARK, format!("{}-{}-{}", family_name(), std::process::id(), NEXT.fetch_add(1, Relaxed)));
    if !cmd.get_envs().any(|(k, _)| k == "PATH") {
        cmd.env("PATH", super::path());
    }
    // launchd 는 글자표도 정해 주지 않는다. 그대로 두면 python 같은 것이 한글을 못 읽는다
    if std::env::var_os("LANG").is_none() && std::env::var_os("LC_ALL").is_none() {
        cmd.env("LANG", "en_US.UTF-8");
    }
}

/// plop 이 꺼져도 남을 것에는 표시를 두지 않는다.
pub fn unmark(cmd: &mut Command) {
    cmd.env_remove(MARK);
}

/// 신호 하나를 보낸다. pid 가 음수면 그 묶음 모두에게. 안 되면 errno.
pub fn signal(pid: i32, what: c_int) -> Result<(), c_int> {
    // SAFETY: 값만 주는 부름이다. 0 과 -1(모두에게)은 부르는 쪽이 쓰지 않는다
    if pid != 0 && pid != -1 && unsafe { libc::kill(pid, what) } == 0 {
        return Ok(());
    }
    Err(std::io::Error::last_os_error().raw_os_error().unwrap_or(0))
}

fn group(pid: u32) -> Option<u32> {
    // SAFETY: 값만 주고받는다
    u32::try_from(unsafe { libc::getpgid(pid as c_int) }).ok()
}

fn session(pid: u32) -> Option<u32> {
    // SAFETY: 값만 주고받는다
    u32::try_from(unsafe { libc::getsid(pid as c_int) }).ok()
}

#[derive(Clone)]
pub struct Tree {
    leader: u32,
    /// 환경에 적힌 그대로의 표시(앞뒤의 0 까지). 터미널은 표시 없이 세션으로 안다
    mark: Vec<u8>,
}

impl Tree {
    pub fn of(child: &Child, _opener: bool) -> Tree {
        Tree::of_pid(child.id())
    }

    pub fn marked_as(self, cmd: &Command) -> Tree {
        let v = cmd.get_envs().find(|(k, _)| *k == OsStr::new(MARK)).and_then(|(_, v)| v).unwrap_or_default();
        Tree { mark: format!("\0{MARK}={}\0", v.to_string_lossy()).into_bytes(), ..self }
    }

    pub fn of_pid(pid: u32) -> Tree {
        Tree { leader: pid, mark: vec![] }
    }

    pub fn release(&self) {}

    pub fn same(&self, other: &Tree) -> bool {
        self.leader == other.leader && self.mark == other.mark
    }

    /// 묶음이나 세션에 들었거나 표시를 물려받았나. macOS 의 명령(curl, sleep)은 제 환경을 보여 주지 않아 부모까지 본다.
    pub fn holds(&self, pid: u32) -> bool {
        self.led(pid) || self.marked(pid) || super::super::parent(pid).is_some_and(|up| up > 1 && (self.led(up) || self.marked(up)))
    }

    fn led(&self, pid: u32) -> bool {
        pid == self.leader || group(pid) == Some(self.leader) || session(pid) == Some(self.leader)
    }

    fn marked(&self, pid: u32) -> bool {
        !self.mark.is_empty() && environment(pid).is_some_and(|e| e.windows(self.mark.len()).any(|w| w == self.mark))
    }

    /// 무리에 든 것 모두. 제 묶음을 따로 만들어 나간 자식(Claude 의 셸이 그렇다)과 그 아래까지.
    pub fn pids(&self) -> Vec<u32> {
        let all = super::super::imp::pairs();
        // 부모가 살아 있는 것은 부모를 따라 찾으므로, 표시는 부모를 잃은 것(launchd 아래)에서만 읽는다
        let mut out: Vec<u32> = all.iter().filter(|(p, up)| self.led(*p) || *up == 1 && self.marked(*p)).map(|(p, _)| *p).collect();
        let mut at = 0;
        while let Some(&up) = out.get(at) {
            let more: Vec<u32> = all.iter().filter(|(pid, parent)| *parent == up && !out.contains(pid)).map(|(pid, _)| *pid).collect();
            out.extend(more);
            at += 1;
        }
        out
    }

    fn all(&self, what: c_int) -> bool {
        let family = self.pids();
        // 그사이 갈라져 나온 것도 놓치지 않게 묶음에 먼저 보낸다. 남의 묶음은 건드리지 않는다
        let groups: BTreeSet<u32> = family.iter().filter_map(|p| group(*p)).filter(|g| family.contains(g) || *g == self.leader).collect();
        let mut hit = false;
        for to in groups.iter().map(|g| -(*g as i32)).chain(family.iter().map(|p| *p as i32)) {
            hit |= signal(to, what).is_ok();
        }
        hit
    }

    pub fn kill(&self) {
        self.all(libc::SIGKILL);
    }

    pub fn hang_up(&self) -> bool {
        self.all(libc::SIGHUP)
    }
}

/// 갑자기 꺼진 지난번 plop 이 돌리던 것을 끝낸다. 두면 같은 일을 새로 켠 plop 과 둘이 하게 된다. 자료 폴더의 자물쇠를 쥔 뒤에 부른다.
/// 그 일이 일부러 남겨 둔 것(제 세션에서 도는 개발 서버)은 그대로 둔다.
pub fn sweep() {
    let (old, mine) = (format!("\0{MARK}={}-", family_name()).into_bytes(), format!("-{}-", std::process::id()));
    for (pid, _) in super::super::imp::pairs().into_iter().filter(|(pid, up)| *up == 1 && group(*pid) == Some(*pid) && session(*pid) != Some(*pid)) {
        let Some(e) = environment(pid) else { continue };
        let Some(at) = e.windows(old.len()).position(|w| w == old) else { continue };
        let mark: Vec<u8> = std::iter::once(0).chain(e[at + 1..].iter().copied().take_while(|b| *b != 0)).chain([0]).collect();
        if !String::from_utf8_lossy(&mark).contains(&mine) {
            Tree { leader: pid, mark }.kill();
        }
    }
}

/// 그 프로그램이 받은 인자와 환경 그대로. 다른 사용자의 것은 볼 수 없다.
fn environment(pid: u32) -> Option<Vec<u8>> {
    const MOST: usize = 1 << 20; // 커널이 받는 가장 긴 것(ARG_MAX)
    let mut ask = [libc::CTL_KERN, libc::KERN_PROCARGS2, pid as c_int];
    let (mut buf, mut n) = (vec![0u8; MOST], MOST);
    // SAFETY: 자리와 그 크기를 주고, 돌아온 길이만큼만 남긴다
    let code = unsafe { libc::sysctl(ask.as_mut_ptr(), 3, buf.as_mut_ptr().cast(), &mut n, std::ptr::null_mut(), 0) };
    buf.truncate(n);
    (code == 0).then_some(buf)
}

/// plop 이 책임지는 프로그램인가. macOS 는 처음 띄운 앱을 책임 프로그램으로 적어 두고, 떼어 내거나(nohup, setsid) 환경을 비워도 바뀌지 않는다.
/// 책임이 plop 을 바로 띄운 것에 있을 때도(launchd 가 부른 문이 plop 을 아이로 켠다) 그 문을 뺀 나머지는 plop 의 것이다.
/// 개발할 때처럼 다른 앱(터미널)의 셸이 plop 을 띄웠으면 그 앱이 책임지므로 이것으로는 가리지 못한다.
pub fn answers_to_us(pid: u32) -> bool {
    type Ask = unsafe extern "C" fn(c_int) -> c_int;
    static ASK: OnceLock<Option<Ask>> = OnceLock::new();
    // SAFETY: 이름으로 찾은 자리를 그 모양(번호를 받아 번호를 준다)의 함수로 본다. 없으면 부르지 않는다
    let ask = ASK.get_or_init(|| unsafe {
        let p = libc::dlsym(libc::RTLD_DEFAULT, c"responsibility_get_pid_responsible_for_pid".as_ptr());
        (!p.is_null()).then(|| std::mem::transmute::<*mut std::ffi::c_void, Ask>(p))
    });
    let (me, door) = (std::process::id() as c_int, std::os::unix::process::parent_id() as c_int);
    let pid = pid as c_int;
    // SAFETY: 값만 주고받는다
    ask.is_some_and(|ask| unsafe {
        let holder = ask(me);
        (holder == me || holder == door && door > 1 && pid != door) && ask(pid) == holder
    })
}

pub fn decode(_: &[u8]) -> Option<String> {
    None
}
