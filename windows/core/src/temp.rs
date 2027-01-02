//! 시험이 쓰는 빈 자리. 임시 폴더는 여기서만 만들고, 쓰던 시험(스레드)이 끝나면 저절로 지워진다.
//!
//! 자료 폴더(conf::data)는 프로그램에 하나뿐이라 묶음마다 차례로 쓴다. 같은 묶음의 시험은 함께 돌고, 다른 묶음은 앞 묶음이 다 나갈 때까지 기다린다.
use crate::conf;
use crate::util::token;
use parking_lot::{Condvar, Mutex};
use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::LazyLock;

/// 지금 자료 폴더를 쓰는 묶음.
struct Turn {
    group: String,
    at: PathBuf,
    inside: usize,
    /// 앞 묶음들의 자리. 끝난 시험이 남긴 스레드가 뒤늦게 적어 되살아나기도 해서, 묶음이 끝날 때마다 다시 지운다
    gone: Vec<PathBuf>,
}

static TURN: Mutex<Turn> = Mutex::new(Turn { group: String::new(), at: PathBuf::new(), inside: 0, gone: Vec::new() });
static EMPTY: Condvar = Condvar::new();

/// 스레드 하나가 쥐고 있는 것.
#[derive(Default)]
struct Held {
    folders: Vec<PathBuf>,
    group: Option<String>,
}

thread_local!(static HELD: RefCell<Held> = RefCell::default());

impl Held {
    fn enter(&mut self, group: &str) -> PathBuf {
        self.leave();
        let mut t = TURN.lock();
        EMPTY.wait_while(&mut t, |t| t.inside > 0 && t.group != group);
        if t.inside == 0 {
            (t.group, t.at) = (group.into(), make(group));
            conf::use_data(&t.at);
        }
        t.inside += 1;
        self.group = Some(group.into());
        t.at.clone()
    }

    fn leave(&mut self) {
        if self.group.take().is_none() {
            return;
        }
        let mut t = TURN.lock();
        t.inside -= 1;
        if t.inside == 0 {
            conf::use_data(&late());
            let at = std::mem::take(&mut t.at);
            t.gone.push(at);
            for d in t.gone.iter().chain([&late()]) {
                let _ = std::fs::remove_dir_all(d);
            }
            EMPTY.notify_all();
        }
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        self.leave();
        for f in &self.folders {
            let _ = std::fs::remove_dir_all(f);
        }
    }
}

/// 시험 하나보다 오래 사는 것(나눠 쓰는 plop, 끝난 시험이 남긴 스레드)이 적는 자리. 묶음이 끝날 때마다 지운다.
pub fn late() -> PathBuf {
    std::env::temp_dir().join(format!("plop-late-{}", std::process::id()))
}

// 사용자 폴더는 자료 묶음 밖에서 돌아가는 시험도 쓴다. 묶음이 바뀔 때 지우면
// Windows에서 다른 스레드의 create_dir_all 도중에 폴더가 사라질 수 있다.
static HOME_USERS: Mutex<usize> = Mutex::new(0);
static HOME: LazyLock<PathBuf> = LazyLock::new(|| {
    let top = std::env::temp_dir();
    crate::result::files::real(&top).unwrap_or(top).join(format!("plop-home-{}", std::process::id()))
});

struct HomeUser;

impl Drop for HomeUser {
    fn drop(&mut self) {
        let mut users = HOME_USERS.lock();
        *users -= 1;
        if *users == 0 {
            let _ = std::fs::remove_dir(&*HOME); // 비었을 때만 지워진다
        }
    }
}

/// 시험이 아는 사용자 폴더. 마지막으로 쓰는 스레드가 끝날 때까지 둔다.
pub fn home() -> PathBuf {
    thread_local!(static USER: HomeUser = {
        let mut users = HOME_USERS.lock();
        if *users == 0 {
            std::fs::create_dir_all(&*HOME).unwrap();
        }
        *users += 1;
        HomeUser
    });
    USER.with(|_| HOME.clone())
}

fn make(name: &str) -> PathBuf {
    let at = std::env::temp_dir().join(format!("plop-{name}-{}", token(8)));
    std::fs::create_dir_all(&at).unwrap();
    at
}

/// 빈 폴더 하나.
pub fn folder(name: &str) -> PathBuf {
    let at = make(name);
    HELD.with_borrow_mut(|h| h.folders.push(at.clone()));
    at
}

/// 이 시험이 끝날 때까지 혼자 쓰는 빈 자료 폴더.
pub fn data(name: &str) -> PathBuf {
    HELD.with_borrow_mut(|h| h.enter(&format!("{name}-{}", token(4))))
}

/// plop 하나를 나눠 쓰는 묶음의 자료 폴더. 시험이 띄운 스레드에서 불러도 된다.
pub fn shared_data(group: &str) {
    HELD.with_borrow_mut(|h| {
        if h.group.as_deref() != Some(group) {
            h.enter(group);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn another_data_group_finishing_keeps_a_live_home() {
        let kept = home();
        let peer = std::thread::spawn(|| {
            data("temp-peer");
            home()
        });
        assert_eq!(peer.join().unwrap(), kept);
        assert!(kept.is_dir());
    }

    #[test]
    fn a_folder_goes_away_with_its_test() {
        let (at, other) = std::thread::spawn(|| {
            let (at, other) = (data("temp"), folder("temp"));
            assert!(at.is_dir() && other.is_dir() && conf::data() == at);
            (at, other)
        })
        .join()
        .unwrap();
        assert!(!at.exists() && !other.exists());
    }

    #[test]
    fn a_group_shares_one_place_and_others_wait() {
        shared_data("temp-group");
        let mine = conf::data();
        let seen = std::thread::spawn(|| {
            shared_data("temp-group");
            conf::data()
        });
        assert_eq!(seen.join().unwrap(), mine);
        let next = std::thread::spawn(|| data("temp-next"));
        std::thread::sleep(std::time::Duration::from_millis(50));
        assert!(!next.is_finished() && mine.is_dir() && conf::data() == mine);
        HELD.with_borrow_mut(Held::leave);
        assert_ne!(next.join().unwrap(), mine);
        assert!(!mine.exists());
    }
}
