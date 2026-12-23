//! 다른 프로그램을 띄우는 한 길. AI, git, PowerShell 모두 여기를 거친다.
//!
//! - 윈도우에서 검은 창이 뜨지 않는다.
//! - 끝낼 때는 그 프로그램이 띄운 것까지 함께 끝낸다(윈도우 Job Object, 리눅스 프로세스 묶음). 스스로 끝났으면 사람에게 열어 준 창은 남긴다.
//! - plop 이 꺼지면 띄운 것도 함께 꺼진다.
use parking_lot::Mutex;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// 띄운 프로그램 하나와 그 자식들.
pub struct Proc {
    pub child: Child,
    tree: Tree,
}

/// 지금 돌고 있는, plop 이 띄운 것들.
static LIVE: Mutex<Vec<Tree>> = Mutex::new(vec![]);

/// plop 이 띄운 것이거나 그것이 띄운 것인가. 중간의 부모가 먼저 끝난 손자도 안다.
pub fn ours(pid: u32) -> bool {
    LIVE.lock().iter().any(|t| t.holds(pid))
}

/// 밖에서 끝낼 때 쓰는 손잡이. 복사해 다른 스레드에 줄 수 있다.
#[derive(Clone)]
pub struct Killer(Tree);

impl Killer {
    pub fn kill(&self) {
        self.0.kill()
    }

    /// 이 프로그램이 띄운 것 가운데 하나인가.
    pub fn holds(&self, pid: u32) -> bool {
        self.0.holds(pid)
    }

    /// 자식까지 그 자리에 세우거나(true) 다시 돌린다(false). 끝난 프로그램이면 false.
    pub fn freeze(&self, on: bool) -> bool {
        self.0.freeze(on)
    }

    /// 터미널이 닫혔다고 알린다. 윈도우에는 그런 신호가 없어 false.
    pub fn hang_up(&self) -> bool {
        self.0.hang_up()
    }

    /// 그 프로그램과 거기서 나온 것의 번호(윈도우에서만 안다).
    pub fn pids(&self) -> Vec<u32> {
        self.0.pids()
    }
}

/// 다른 길(터미널)로 띄운 프로그램의 무리를 안다. 띄운 것(spawn)과 달리 plop 이 꺼져도 함께 끝나지 않는다.
pub fn follow(pid: u32) -> Killer {
    Killer(Tree::of_pid(pid))
}

impl Proc {
    pub fn killer(&self) -> Killer {
        Killer(self.tree.clone())
    }

    pub fn pid(&self) -> u32 {
        self.child.id()
    }

    /// 끝날 때까지 기다린다. 시간이 넘으면 모두 끝내고 None.
    pub fn wait(&mut self, limit: Duration) -> Option<i32> {
        let end = Instant::now() + limit;
        let mut nap = 5;
        loop {
            match self.child.try_wait() {
                Ok(Some(s)) => return Some(s.code().unwrap_or(-1)),
                Ok(None) if Instant::now() < end => std::thread::sleep(Duration::from_millis(nap)),
                _ => {
                    self.tree.kill();
                    let _ = self.child.wait();
                    return None;
                }
            }
            nap = (nap * 2).min(100);
        }
    }
}

impl Drop for Proc {
    fn drop(&mut self) {
        if matches!(self.child.try_wait(), Ok(None)) {
            self.tree.kill();
            let _ = self.child.wait();
        } else {
            self.tree.release();
        }
        LIVE.lock().retain(|t| !t.same(&self.tree));
    }
}

/// 띄운다. 입출력(stdin, stdout, stderr)은 부르는 쪽이 정한다.
pub fn spawn(cmd: &mut Command) -> io::Result<Proc> {
    start(cmd, false)
}

/// 사람이 이어 쓸 창(로그인할 브라우저)을 여는 프로그램을 띄운다. 이 프로그램을 끝내도 그 창은 닫지 않는다.
pub fn spawn_opener(cmd: &mut Command) -> io::Result<Proc> {
    start(cmd, true)
}

fn start(cmd: &mut Command, opener: bool) -> io::Result<Proc> {
    quiet(cmd);
    let child = cmd.spawn()?;
    let tree = Tree::of(&child, opener);
    LIVE.lock().push(tree.clone());
    Ok(Proc { child, tree })
}

/// plop 이 꺼져도 남아야 하는 것(새 판으로 바꾸기, 지우기)만 이렇게 띄운다. 입출력은 잇지 않는다.
pub fn leave(cmd: &mut Command) -> io::Result<Child> {
    quiet(cmd);
    cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn()
}

pub struct Output {
    pub code: i32,
    pub out: String,
    pub err: String,
}

impl Output {
    pub fn ok(&self) -> bool {
        self.code == 0
    }
}

/// 짧은 명령 하나를 돌려 결과를 받는다. input 이 있으면 표준 입력으로 준다. 시간이 넘으면 끝내고 오류.
pub fn output(cmd: &mut Command, input: Option<&[u8]>, limit: Duration) -> io::Result<Output> {
    cmd.stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() }).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut p = spawn(cmd)?;
    let (out, err) = (gather(p.child.stdout.take()), gather(p.child.stderr.take()));
    if let (Some(data), Some(mut to)) = (input, p.child.stdin.take()) {
        let data = data.to_vec();
        std::thread::spawn(move || to.write_all(&data)); // 상대가 읽지 않아도 여기서 멈추지 않게
    }
    let code = p.wait(limit).ok_or_else(|| io::Error::new(io::ErrorKind::TimedOut, "시간 안에 끝나지 않았어요"))?;
    let end = Instant::now() + LEFT;
    Ok(Output { code, out: out.text(end), err: err.text(end) })
}

/// 본체가 끝난 뒤 남은 글을 마저 기다리는 시간.
const LEFT: Duration = Duration::from_secs(3);

/// 나오는 글을 모은다.
struct Gather {
    all: Arc<Mutex<Vec<u8>>>,
    end: Receiver<()>,
}

fn gather(from: Option<impl Read + Send + 'static>) -> Gather {
    let (all, (tx, end)) = (Arc::<Mutex<Vec<u8>>>::default(), channel::<()>());
    let to = all.clone();
    std::thread::spawn(move || {
        let _tx = tx; // 놓이면 다 읽은 것이다
        let (mut from, mut buf) = (from, [0u8; 8192]);
        while let Some(Ok(n @ 1..)) = from.as_mut().map(|r| r.read(&mut buf)) {
            to.lock().extend_from_slice(&buf[..n]);
        }
    });
    Gather { all, end }
}

impl Gather {
    /// 본체가 끝난 뒤의 글. 그것이 남긴 자식이 통로를 쥐고 있으면 end 까지만 기다린다.
    fn text(self, end: Instant) -> String {
        let _ = self.end.recv_timeout(end.saturating_duration_since(Instant::now()));
        let all = self.all.lock();
        decode(&all)
    }
}

/// 프로그램이 낸 글. 윈도우의 옛 프로그램은 그 나라 글자표(명령 창의 것)로 말하기도 한다.
pub fn decode(b: &[u8]) -> String {
    match std::str::from_utf8(b) {
        Ok(s) => s.to_string(),
        Err(_) => sys::decode(b).unwrap_or_else(|| String::from_utf8_lossy(b).into_owned()),
    }
}

/// 실행 파일을 찾는다: 온전한 길이면 그대로, 이름이면 PATH 와 more 폴더에서. 윈도우에서는 .exe 를 .cmd 보다 먼저.
pub fn find(name: &str, more: &[PathBuf]) -> Option<PathBuf> {
    let p = Path::new(name);
    if p.is_absolute() {
        return p.is_file().then(|| p.to_path_buf());
    }
    let path = std::env::var_os("PATH").unwrap_or_default();
    let dirs: Vec<PathBuf> = std::env::split_paths(&path).filter(|d| d.is_absolute()).chain(more.iter().cloned()).collect();
    sys::ENDS.iter().flat_map(|e| dirs.iter().map(move |d| d.join(format!("{name}{e}")))).find(|f| sys::runnable(f))
}

fn quiet(cmd: &mut Command) {
    sys::quiet(cmd)
}

use sys::Tree;

#[cfg(test)]
mod tests;

#[cfg(windows)]
mod sys {
    use std::os::windows::io::AsRawHandle;
    use std::os::windows::process::CommandExt;
    use std::path::Path;
    use std::process::{Child, Command};
    use std::sync::Arc;
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::Globalization::{MultiByteToWideChar, CP_OEMCP};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, Thread32First, Thread32Next, TH32CS_SNAPTHREAD, THREADENTRY32};
    use windows_sys::Win32::System::JobObjects::*;
    use windows_sys::Win32::System::Threading::{
        OpenProcess, OpenThread, ResumeThread, SuspendThread, CREATE_NO_WINDOW, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_QUOTA, PROCESS_TERMINATE,
        THREAD_SUSPEND_RESUME,
    };

    pub const ENDS: [&str; 4] = [".exe", ".cmd", ".bat", ""];
    /// 띄운 것들을 잡에 묶을 때의 조건. 여는 프로그램의 자식(브라우저)은 잡에 들지 않는다.
    const TOGETHER: u32 = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
    const OPENER: u32 = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE | JOB_OBJECT_LIMIT_SILENT_BREAKAWAY_OK;

    pub fn runnable(p: &Path) -> bool {
        p.is_file() && p.extension().is_some()
    }

    pub fn quiet(cmd: &mut Command) {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    struct Job(HANDLE);
    // SAFETY: 손잡이는 어느 스레드에서 써도 된다
    unsafe impl Send for Job {}
    unsafe impl Sync for Job {}
    impl Drop for Job {
        fn drop(&mut self) {
            // SAFETY: 우리가 만든 손잡이. 닫히면 KILL_ON_JOB_CLOSE 로 남은 자식도 끝난다
            unsafe { CloseHandle(self.0) };
        }
    }

    impl Job {
        fn limit(&self, flags: u32) {
            // SAFETY: 살아 있는 손잡이에 크기를 맞춘 값을 준다
            unsafe {
                let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
                info.BasicLimitInformation.LimitFlags = flags;
                SetInformationJobObject(self.0, JobObjectExtendedLimitInformation, std::ptr::from_ref(&info).cast(), size_of_val(&info) as u32);
            }
        }
    }

    #[derive(Clone)]
    pub struct Tree(Option<Arc<Job>>);

    impl Tree {
        pub fn of(child: &Child, opener: bool) -> Tree {
            Tree::holding(child.as_raw_handle() as HANDLE, if opener { OPENER } else { TOGETHER })
        }

        pub fn of_pid(pid: u32) -> Tree {
            // SAFETY: 막 띄운 프로그램의 손잡이를 열어 잡에 넣고 닫는다. 부르는 쪽이 자식을 쥐고 있어 번호가 바뀌지 않는다
            unsafe {
                let h = OpenProcess(PROCESS_SET_QUOTA | PROCESS_TERMINATE, 0, pid);
                if h.is_null() {
                    return Tree(None);
                }
                let tree = Tree::holding(h, 0);
                CloseHandle(h);
                tree
            }
        }

        fn holding(process: HANDLE, limits: u32) -> Tree {
            // SAFETY: 만든 손잡이를 Job 이 들고 있다가 닫는다
            unsafe {
                let h = CreateJobObjectW(std::ptr::null(), std::ptr::null());
                if h.is_null() {
                    return Tree(None);
                }
                let job = Job(h);
                job.limit(limits);
                AssignProcessToJobObject(h, process);
                Tree(Some(Arc::new(job)))
            }
        }

        /// 남은 자식을 놓아준다. 손잡이가 닫혀도 끝나지 않는다.
        pub fn release(&self) {
            if let Some(j) = &self.0 {
                j.limit(0);
            }
        }

        pub fn kill(&self) {
            if let Some(j) = &self.0 {
                // SAFETY: 살아 있는 손잡이
                unsafe { TerminateJobObject(j.0, 1) };
            }
        }

        pub fn same(&self, other: &Tree) -> bool {
            matches!((&self.0, &other.0), (Some(a), Some(b)) if Arc::ptr_eq(a, b))
        }

        pub fn holds(&self, pid: u32) -> bool {
            let Some(j) = &self.0 else { return false };
            let mut inside = 0;
            // SAFETY: 보기만 하는 손잡이를 여기서 열고 닫는다. 잡의 손잡이는 살아 있다
            unsafe {
                let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
                if p.is_null() {
                    return false;
                }
                let asked = IsProcessInJob(p, j.0, &mut inside);
                CloseHandle(p);
                asked != 0 && inside != 0
            }
        }

        pub fn hang_up(&self) -> bool {
            false
        }

        /// 잡에 든 프로그램의 스레드를 모두 세우거나 다시 돌린다.
        pub fn freeze(&self, on: bool) -> bool {
            let pids = self.pids();
            let mut hit = false;
            // SAFETY: 스냅숏과 스레드 손잡이는 여기서 열고 여기서 닫는다
            unsafe {
                let snap = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0);
                if snap == INVALID_HANDLE_VALUE {
                    return false;
                }
                let mut t: THREADENTRY32 = std::mem::zeroed();
                t.dwSize = size_of::<THREADENTRY32>() as u32;
                let mut more = Thread32First(snap, &mut t);
                while more != 0 {
                    if pids.contains(&t.th32OwnerProcessID) {
                        let h = OpenThread(THREAD_SUSPEND_RESUME, 0, t.th32ThreadID);
                        if !h.is_null() {
                            hit |= if on { SuspendThread(h) } else { ResumeThread(h) } != u32::MAX;
                            CloseHandle(h);
                        }
                    }
                    more = Thread32Next(snap, &mut t);
                }
                CloseHandle(snap);
            }
            hit
        }

        pub fn pids(&self) -> Vec<u32> {
            /// 한 일이 이만큼 많은 프로그램을 띄우지는 않는다
            const MOST: usize = 256;
            #[repr(C)]
            struct List {
                head: JOBOBJECT_BASIC_PROCESS_ID_LIST,
                more: [usize; MOST],
            }
            let Some(j) = &self.0 else { return vec![] };
            // SAFETY: 뒤에 번호가 이어 들어올 자리까지 마련해 길이와 함께 준다
            unsafe {
                let mut l: List = std::mem::zeroed();
                let got = QueryInformationJobObject(
                    j.0,
                    JobObjectBasicProcessIdList,
                    std::ptr::from_mut(&mut l).cast(),
                    size_of::<List>() as u32,
                    std::ptr::null_mut(),
                );
                if got == 0 {
                    return vec![];
                }
                let n = (l.head.NumberOfProcessIdsInList as usize).min(MOST);
                std::slice::from_raw_parts(std::ptr::addr_of!(l.head.ProcessIdList).cast::<usize>(), n).iter().map(|p| *p as u32).collect()
            }
        }
    }

    pub fn decode(b: &[u8]) -> Option<String> {
        // SAFETY: 먼저 길이를 묻고 그만큼 마련해 받는다
        unsafe {
            let n = MultiByteToWideChar(CP_OEMCP, 0, b.as_ptr(), b.len() as i32, std::ptr::null_mut(), 0);
            if n <= 0 {
                return None;
            }
            let mut w = vec![0u16; n as usize];
            MultiByteToWideChar(CP_OEMCP, 0, b.as_ptr(), b.len() as i32, w.as_mut_ptr(), n);
            Some(String::from_utf16_lossy(&w))
        }
    }
}

#[cfg(not(windows))]
mod sys {
    use std::os::unix::fs::PermissionsExt;
    use std::os::unix::process::CommandExt;
    use std::path::Path;
    use std::process::{Child, Command};

    pub const ENDS: [&str; 1] = [""];

    pub fn runnable(p: &Path) -> bool {
        p.metadata().is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    }

    pub fn quiet(cmd: &mut Command) {
        cmd.process_group(0);
    }

    #[derive(Clone)]
    pub struct Tree(u32);

    impl Tree {
        pub fn of(child: &Child, _opener: bool) -> Tree {
            Tree(child.id())
        }

        pub fn of_pid(pid: u32) -> Tree {
            Tree(pid)
        }

        pub fn release(&self) {}

        /// 제 묶음을 따로 만들어 나간 자식(Claude 의 셸이 그렇다)까지 끝낸다. 본체가 끝나면 누구의 자식인지 알 수 없어 먼저 모은다.
        pub fn kill(&self) {
            let all = crate::os::processes();
            let mut family = vec![self.0];
            let mut at = 0;
            while let Some(&parent) = family.get(at) {
                family.extend(all.iter().filter(|p| p.parent == parent).map(|p| p.pid));
                at += 1;
            }
            self.signal("-KILL");
            if family.len() > 1 {
                send("-KILL", &family[1..].iter().map(u32::to_string).collect::<Vec<_>>());
            }
        }

        pub fn same(&self, other: &Tree) -> bool {
            self.0 == other.0
        }

        /// 띄울 때 만든 묶음(process group)에 들었나.
        pub fn holds(&self, pid: u32) -> bool {
            let group = |stat: String| stat.rsplit(')').next()?.split_whitespace().nth(2)?.parse::<u32>().ok();
            std::fs::read_to_string(format!("/proc/{pid}/stat")).ok().and_then(group) == Some(self.0)
        }

        pub fn hang_up(&self) -> bool {
            self.signal("-HUP")
        }

        pub fn pids(&self) -> Vec<u32> {
            vec![]
        }

        pub fn freeze(&self, on: bool) -> bool {
            self.signal(if on { "-STOP" } else { "-CONT" })
        }

        fn signal(&self, name: &str) -> bool {
            send(name, &[format!("-{}", self.0)])
        }
    }

    fn send(signal: &str, to: &[String]) -> bool {
        Command::new("kill").args([signal, "--"]).args(to).stderr(std::process::Stdio::null()).status().is_ok_and(|s| s.success())
    }

    pub fn decode(_: &[u8]) -> Option<String> {
        None
    }
}

#[cfg(all(test, not(windows)))]
mod tests {
    use super::*;

    #[test]
    fn a_command_gives_its_words() {
        let o = output(Command::new("sh").args(["-c", "cat; echo err >&2; exit 3"]), Some("안녕".as_bytes()), Duration::from_secs(5)).unwrap();
        assert_eq!((o.code, o.out.as_str(), o.err.trim()), (3, "안녕", "err"));
    }

    #[test]
    fn children_go_with_it() {
        let t = Instant::now();
        let r = output(Command::new("sh").args(["-c", "sleep 30 & sleep 30"]), None, Duration::from_millis(200));
        assert!(r.is_err() && t.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn a_grandchild_is_known_even_when_its_parent_is_gone() {
        let mut p = spawn(Command::new("sh").args(["-c", "(sleep 20 & echo $!) ; sleep 20"]).stdout(Stdio::piped())).unwrap();
        let mut line = String::new();
        io::BufRead::read_line(&mut io::BufReader::new(p.child.stdout.take().unwrap()), &mut line).unwrap();
        let lost: u32 = line.trim().parse().unwrap();
        assert_ne!(crate::os::parent(lost), Some(p.pid()));
        assert!(ours(lost) && ours(p.pid()) && !ours(std::process::id()));
        drop(p);
        assert!(!ours(lost));
    }

    #[test]
    fn a_child_left_behind_does_not_hold_us() {
        let t = Instant::now();
        let o = output(Command::new("sh").args(["-c", "echo done; sleep 8 &"]), None, Duration::from_secs(20)).unwrap();
        assert!(o.ok() && o.out.trim() == "done" && t.elapsed() < Duration::from_secs(6));
    }

    #[test]
    fn a_child_that_left_the_group_goes_too() {
        let mut p = spawn(Command::new("sh").args(["-c", "setsid sleep 30 & echo $!; wait"]).stdout(Stdio::piped())).unwrap();
        let mut said = [0u8; 16];
        let n = p.child.stdout.take().unwrap().read(&mut said).unwrap();
        let child = String::from_utf8_lossy(&said[..n]).trim().to_string();
        // 끝났지만 아직 거두어지지 않은 것은 명령줄이 비어 있다
        let runs = || std::fs::read(format!("/proc/{child}/cmdline")).is_ok_and(|c| !c.is_empty());
        std::thread::sleep(Duration::from_millis(200)); // 묶음을 나갈 틈
        assert!(runs());
        p.killer().kill();
        std::thread::sleep(Duration::from_millis(200));
        assert!(!runs());
    }

    #[test]
    fn a_frozen_program_stands_still_until_let_go() {
        let file = crate::temp::folder("freeze").join("grows.txt");
        let script = format!("while :; do echo x >> '{}'; sleep 0.02; done", file.display());
        let p = spawn(Command::new("sh").args(["-c", &script])).unwrap();
        let size = || std::fs::metadata(&file).map(|m| m.len()).unwrap_or(0);
        let grows = |ms: u64| {
            let was = size();
            std::thread::sleep(Duration::from_millis(ms));
            size() > was
        };
        assert!(grows(500));
        assert!(p.killer().freeze(true));
        std::thread::sleep(Duration::from_millis(100)); // 막 쓰던 것이 끝나게
        assert!(!grows(300));
        assert!(p.killer().freeze(false) && grows(500));
        p.killer().kill();
    }

    #[test]
    fn programs_are_found_on_the_path() {
        assert!(find("sh", &[]).is_some());
        assert!(find("no-such-program-here", &[]).is_none());
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn a_command_gives_its_words() {
        let o = output(Command::new("cmd").args(["/c", "findstr . & echo err>&2 & exit 3"]), Some("안녕\r\n".as_bytes()), Duration::from_secs(20)).unwrap();
        assert_eq!((o.code, o.out.trim(), o.err.trim()), (3, "안녕", "err"));
    }

    #[test]
    fn children_go_with_it() {
        let t = Instant::now();
        // 자식이 출력 통로를 쥐고 있어, 함께 끝나지 않으면 30초를 기다리게 된다
        let r = output(Command::new("cmd").args(["/c", "start /b ping -n 30 127.0.0.1 & ping -n 30 127.0.0.1"]), None, Duration::from_millis(700));
        assert!(r.is_err() && t.elapsed() < Duration::from_secs(10));
    }

    /// cmd 가 ping 을 띄우고 먼저 끝난다. 그래도 ping 은 plop 이 띄운 것으로 안다.
    #[test]
    fn a_grandchild_is_known_even_when_its_parent_is_gone() {
        let hold =
            spawn(Command::new("cmd").args(["/c", "start /b cmd /c start /b ping -n 20 127.0.0.1 & ping -n 20 127.0.0.1"]).stdout(Stdio::null())).unwrap();
        let pings = || crate::os::processes().into_iter().filter(|x| x.name.eq_ignore_ascii_case("ping.exe") && ours(x.pid)).count();
        let seen = (0..50).any(|_| {
            std::thread::sleep(Duration::from_millis(100));
            pings() == 2
        });
        assert!(seen && !ours(std::process::id()));
        drop(hold);
    }

    /// 켜 놓고 끝난 프로그램의 자식. 이름을 달리해 다른 시험의 것과 섞이지 않게 한다.
    fn left_behind(open: fn(&mut Command) -> io::Result<Proc>, name: &str, kill: bool) -> bool {
        let copy = std::env::temp_dir().join(format!("plop-{name}.exe"));
        std::fs::copy(find("ping", &[]).unwrap(), &copy).unwrap();
        let line = format!("start /b {} -n 20 127.0.0.1 >nul {}", copy.display(), if kill { "& ping -n 20 127.0.0.1 >nul" } else { "" });
        let mut p = open(Command::new("cmd").args(["/c", &line]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null())).unwrap();
        let runs = || crate::os::processes().into_iter().find(|p| p.name.eq_ignore_ascii_case(&format!("plop-{name}.exe")));
        let end = Instant::now() + Duration::from_secs(10);
        while runs().is_none() && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(50));
        }
        if !kill {
            assert_eq!(p.wait(Duration::from_secs(10)), Some(0));
        }
        drop(p);
        std::thread::sleep(Duration::from_millis(500));
        let left = runs();
        if let Some(l) = &left {
            let _ = Command::new("taskkill").args(["/f", "/pid", &l.pid.to_string()]).output();
        }
        left.is_some()
    }

    #[test]
    fn what_it_opened_stays_when_it_ends_by_itself() {
        assert!(left_behind(spawn, "stays", false));
        assert!(!left_behind(spawn, "goes", true));
        assert!(left_behind(spawn_opener, "browser", true));
    }

    #[test]
    fn programs_are_found_on_the_path() {
        assert!(find("cmd", &[]).is_some_and(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe"))));
        assert!(find("no-such-program-here", &[]).is_none());
    }
}
