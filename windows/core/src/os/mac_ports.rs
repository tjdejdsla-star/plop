//! 열린 연결과 그것을 쥔 프로그램(macOS). lsof 를 띄우지 않고 libproc 에 바로 묻는다.
use super::Holder;
use std::ffi::{c_int, OsStr};
use std::os::unix::ffi::OsStrExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

const LISTEN: i32 = 1;

/// 프로그램 하나가 쥔 TCP 연결.
struct Link {
    mine: u16,
    other: u16,
    state: i32,
}

fn everyone() -> Vec<u32> {
    // SAFETY: 먼저 수를 묻고, 그사이 늘어날 몫까지 마련한 자리와 그 크기를 준다
    unsafe {
        let n = libc::proc_listallpids(std::ptr::null_mut(), 0).max(0) as usize + 64;
        let mut all = vec![0i32; n];
        let got = libc::proc_listallpids(all.as_mut_ptr().cast(), size_of_val(&all[..]) as c_int);
        all.truncate(got.max(0) as usize);
        all.into_iter().filter(|p| *p > 0).map(|p| p as u32).collect()
    }
}

/// 자리를 되쓰며 여러 프로그램의 연결을 읽는다.
#[derive(Default)]
struct Reader {
    files: Vec<[i32; 2]>,
}

impl Reader {
    /// 다른 사용자의 프로그램은 볼 수 없어 빈 목록이다.
    fn links(&mut self, pid: u32) -> Vec<Link> {
        const FILES: c_int = 1; // PROC_PIDLISTFDS
        const SOCKET: i32 = 2; // PROX_FDTYPE_SOCKET
        let pid = pid as c_int;
        // SAFETY: 크기를 먼저 묻고 마련한 자리와 그 크기를 준다. 한 칸은 (번호, 종류) 두 수다
        let n = unsafe {
            let n = libc::proc_pidinfo(pid, FILES, 0, std::ptr::null_mut(), 0);
            if n <= 0 {
                return vec![];
            }
            self.files.resize(n as usize / 8 + 16, [0; 2]);
            libc::proc_pidinfo(pid, FILES, 0, self.files.as_mut_ptr().cast(), size_of_val(&self.files[..]) as c_int)
        };
        let open = &self.files[..(n.max(0) as usize / 8).min(self.files.len())];
        open.iter().filter(|f| f[1] == SOCKET).filter_map(|f| link(pid, f[0])).collect()
    }
}

/// 소켓 하나(socket_fdinfo, 792바이트)에서 쓰는 것의 자리.
fn link(pid: c_int, file: i32) -> Option<Link> {
    const SOCKET_INFO: c_int = 3; // PROC_PIDFDSOCKETINFO
    const KIND: usize = 256 / 4;
    const TCP: i32 = 2;
    const OTHER: usize = 264 / 4;
    const MINE: usize = 268 / 4;
    const STATE: usize = 344 / 4;
    let mut s = [0i32; 792 / 4];
    let room = size_of_val(&s) as c_int;
    // SAFETY: 구조체 크기만큼 마련한 자리와 그 크기를 준다
    let n = unsafe { libc::proc_pidfdinfo(pid, file, SOCKET_INFO, s.as_mut_ptr().cast(), room) };
    let port = |v: i32| u16::from_be(v as u16);
    (n == room && s[KIND] == TCP).then(|| Link { mine: port(s[MINE]), other: port(s[OTHER]), state: s[STATE] })
}

/// 화면은 같은 프로그램이 거듭 묻는다. 지난번에 찾은 것부터 본다.
static LAST: AtomicU32 = AtomicU32::new(0);

pub fn peer(port: u16, server: u16) -> Holder {
    let mut r = Reader::default();
    let mut holds = |pid: &u32| r.links(*pid).iter().any(|l| l.mine == port && l.other == server);
    let last = LAST.load(Relaxed);
    let found = Some(last).filter(|p| *p != 0 && holds(p)).or_else(|| everyone().into_iter().find(|p| holds(p)));
    if let Some(pid) = found {
        LAST.store(pid, Relaxed);
        return Holder::Program(pid);
    }
    unseen(port, server)
}

/// 이 사용자의 것 가운데 쥔 프로그램이 없을 때: 끊긴 연결인지, 다른 사용자(root 로 도는 터널)의 것인지 커널의 연결 표에서 가린다.
fn unseen(port: u16, server: u16) -> Holder {
    const SOCKET: u32 = 1;
    const PLACE: u32 = 0x10;
    let Some(all) = connections() else { return Holder::Unknown };
    let word = |r: &[u8], at: usize| r.get(at..at + 4).and_then(|b| b.try_into().ok()).map_or(0, u32::from_ne_bytes);
    let half = |r: &[u8], at: usize| r.get(at..at + 2).and_then(|b| b.try_into().ok()).map_or(0, u16::from_be_bytes);
    // 머리말 다음부터 연결마다 몇 도막이 이어진다: (길이, 종류, 속). 주소 도막 뒤에 그 소켓의 도막이 온다
    let (mut at, mut hit) = (word(&all, 0) as usize, false);
    while at + 8 <= all.len() {
        let (len, kind) = (word(&all, at) as usize, word(&all, at + 4));
        if len < 8 || at + len > all.len() {
            break;
        }
        let r = &all[at..at + len];
        match kind {
            PLACE => hit = half(r, 16) == server && half(r, 18) == port,
            // 닫혔지만 커널이 잠시 들고 있는 것(TIME_WAIT)은 쥔 프로그램이 없다
            SOCKET if hit && r.get(26).is_some_and(|state| state & 1 != 0) => return Holder::Gone,
            SOCKET if hit => return Some(word(r, 68)).filter(|p| *p > 0).map_or(Holder::Unknown, Holder::Program),
            _ => {}
        }
        at += len.next_multiple_of(8);
    }
    Holder::Gone
}

fn connections() -> Option<Vec<u8>> {
    let name = c"net.inet.tcp.pcblist_n";
    let mut n = 0;
    // SAFETY: 먼저 크기를 묻고, 그사이 늘어날 몫까지 마련한 자리와 그 크기를 준다
    unsafe {
        if libc::sysctlbyname(name.as_ptr(), std::ptr::null_mut(), &mut n, std::ptr::null_mut(), 0) != 0 {
            return None;
        }
        n += n / 4 + 4096;
        let mut buf = vec![0u8; n];
        let ok = libc::sysctlbyname(name.as_ptr(), buf.as_mut_ptr().cast(), &mut n, std::ptr::null_mut(), 0) == 0;
        buf.truncate(n);
        ok.then_some(buf)
    }
}

pub fn listening() -> Vec<(u16, u32)> {
    let mut r = Reader::default();
    let mut out = vec![];
    for pid in everyone() {
        out.extend(r.links(pid).iter().filter(|l| l.state == LISTEN && l.mine != 0).map(|l| (l.mine, pid)));
    }
    out
}

pub fn folder(pid: u32) -> Option<PathBuf> {
    const PLACES: c_int = 9; // PROC_PIDVNODEPATHINFO
    const SIZE: usize = 2352;
    const HERE: usize = 152; // 지금 폴더의 자리 이름
    let mut buf = [0u8; SIZE];
    // SAFETY: 구조체 크기만큼 마련한 자리와 그 크기를 준다
    let n = unsafe { libc::proc_pidinfo(pid as c_int, PLACES, 0, buf.as_mut_ptr().cast(), SIZE as c_int) };
    let raw = buf[HERE..HERE + 1024].split(|b| *b == 0).next()?;
    (n as usize == SIZE && !raw.is_empty()).then(|| PathBuf::from(OsStr::from_bytes(raw)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{TcpListener, TcpStream};

    #[test]
    fn the_holder_of_a_connection_and_a_listener_is_found() {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let server = l.local_addr().unwrap().port();
        let me = std::process::id();
        assert!(listening().contains(&(server, me)));
        let out = TcpStream::connect(("127.0.0.1", server)).unwrap();
        let port = out.local_addr().unwrap().port();
        // 함께 도는 시험이 막 갈라 띄운 것은 제 일을 시작하기 전까지 잠깐 같은 연결을 쥔다
        let found = |look: &dyn Fn() -> Holder| {
            (0..50).any(|_| {
                let hit = look() == Holder::Program(me);
                if !hit {
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
                hit
            })
        };
        assert!(found(&|| peer(port, server)));
        assert!(found(&|| peer(port, server)), "지난번에 찾은 것부터 봐도 같다");
        assert!(found(&|| unseen(port, server)), "커널의 표로도 같은 것을 찾는다");
        let (inside, _) = l.accept().unwrap();
        drop((out, inside));
        assert_eq!(peer(port, server), Holder::Gone);
    }

    #[test]
    fn a_connection_that_never_was_has_no_holder() {
        assert_eq!(peer(1, 2), Holder::Gone);
    }

    #[test]
    fn a_program_tells_where_it_runs() {
        assert_eq!(folder(std::process::id()), std::env::current_dir().ok());
        assert_eq!(folder(u32::MAX >> 2), None);
    }
}
