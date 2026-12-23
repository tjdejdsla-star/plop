//! 이 PC 안에서 온 요청이 plop 이 맡긴 AI 일에서 왔는지 본다(server/localpeer.py).
//! 맡긴 일이 스스로 권한을 올리거나 제 허용 카드를 누르지 못하게, 일 안에서는 정해진 곳에만 쓸 수 있다.
//!
//! 연결한 프로그램에서 부모를 따라 올라가 plop 에 닿으면 plop 이 띄운 일이다.
//! 사용자가 연 plop 터미널의 셸(Humans)에 먼저 닿으면 사람이 친 것이다.
use crate::app::A;
use crate::http::{bad, Bad, Rq};
use parking_lot::RwLock;
use std::collections::HashSet;
use std::net::SocketAddr;

/// 사람이 앞에 앉아 있는 프로그램 번호. 터미널을 맡은 조각이 셸을 띄울 때 넣고 닫을 때 뺀다.
/// `app.of::<guard::Humans>().add(pid)`
#[derive(Default)]
pub struct Humans(RwLock<HashSet<u32>>);

impl Humans {
    pub fn add(&self, pid: u32) {
        self.0.write().insert(pid);
    }
    pub fn remove(&self, pid: u32) {
        self.0.write().remove(&pid);
    }
    fn has(&self, pid: u32) -> bool {
        self.0.read().contains(&pid)
    }
}

/// 이만큼 올라가도 plop 이 나오지 않으면 plop 밖의 프로그램이다.
const DEPTH: usize = 40;

/// 맡긴 일이 바꾸기 요청을 보내도 되는 곳: 제 통로, AI 대리, 새 부탁.
fn open_to_jobs(path: &str) -> bool {
    path == "/capture" || path == "/workfolders" || ["/internal/", "/plop/outside/", "/agent/", "/v1/", "/keybox/use/"].iter().any(|p| path.starts_with(p))
}

/// 보기만 하는 요청인가. 터미널 연결은 GET 이지만 글쇠를 보낼 수 있으므로 바꾸기로 친다.
fn only_looks(rq: &Rq) -> bool {
    let terminal = rq.path.starts_with("/term/") && rq.path.ends_with("/ws");
    matches!(rq.method.as_str(), "GET" | "HEAD") && !terminal
}

pub fn from_job(app: &A, rq: &Rq, peer: SocketAddr) -> Result<(), Bad> {
    if only_looks(rq) || open_to_jobs(&rq.path) {
        return Ok(());
    }
    if crate::os::peer(peer.port(), app.port()).is_some_and(|pid| is_job(app, pid)) {
        return bad(403, "plop 이 맡긴 일 안에서는 plop 설정·권한·키·터미널을 바꿀 수 없어요(쓸 수 있는 것: plop 도구, 새 부탁). plop 화면에서 해 주세요.");
    }
    Ok(())
}

/// 이 프로그램이 plop 이 맡긴 일인가. HTTP 가 아닌 길(윈도우 알림의 단추)로 온 답도 이것으로 가린다.
pub fn is_job(app: &A, pid: u32) -> bool {
    let humans = app.of::<Humans>();
    inside(pid, std::process::id(), |p| humans.has(p), crate::os::parent)
}

/// `pid` 가 `plop` 이 띄운 일(그 자식 포함)인가. plop 자신은 아니다.
fn inside(pid: u32, plop: u32, human: impl Fn(u32) -> bool, parent: impl Fn(u32) -> Option<u32>) -> bool {
    if pid == plop {
        return false;
    }
    let mut at = pid;
    for _ in 0..DEPTH {
        if human(at) {
            return false;
        }
        match parent(at) {
            Some(up) if up == plop => return true,
            Some(up) if up > 1 && up != at => at = up,
            _ => return false,
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 1 ← 10(plop) ← 20(claude) ← 30(node) ← 40(curl), 10 ← 50(터미널 셸) ← 60(curl), 1 ← 70(다른 프로그램)
    fn up(pid: u32) -> Option<u32> {
        [(10, 1), (20, 10), (30, 20), (40, 30), (50, 10), (60, 50), (70, 1)].iter().find(|p| p.0 == pid).map(|p| p.1)
    }

    #[test]
    fn a_grandchild_of_plop_is_a_job() {
        let job = |pid| inside(pid, 10, |p| p == 50, up);
        assert!(job(20) && job(40));
        assert!(!job(60), "사용자가 연 터미널은 사람이다");
        assert!(!job(10) && !job(70) && !job(99));
    }

    #[test]
    fn a_loop_of_parents_ends() {
        assert!(!inside(5, 10, |_| false, |p| Some(if p == 5 { 6 } else { 5 })));
    }

    #[test]
    fn jobs_may_use_only_their_own_doors() {
        assert!(open_to_jobs("/internal/asks") && open_to_jobs("/capture"));
        assert!(!open_to_jobs("/ask/3") && !open_to_jobs("/permissions") && !open_to_jobs("/capture/undo"));
    }
}
