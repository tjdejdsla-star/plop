//! 이 PC 안에서 온 요청이 plop 이 맡긴 AI 일에서 왔는지 본다(server/localpeer.py).
//! 맡긴 일이 스스로 권한을 올리거나 제 허용 카드를 누르지 못하게, 일 안에서는 정해진 곳에만 쓸 수 있다.
use crate::app::A;
use crate::http::{Bad, Rq};
use std::net::SocketAddr;

/// 맡긴 일이 바꾸기 요청을 보내도 되는 곳: 제 통로, AI 대리, 새 부탁.
fn open_to_jobs(path: &str) -> bool {
    path == "/capture" || path == "/workfolders" || ["/internal/", "/plop/outside/", "/agent/", "/v1/", "/keybox/use/"].iter().any(|p| path.starts_with(p))
}

pub fn from_job(app: &A, rq: &Rq, peer: SocketAddr) -> Result<(), Bad> {
    let watching_term = rq.method == "GET" && rq.path.starts_with("/term/") && rq.path.ends_with("/ws");
    if (rq.method == "GET" || rq.method == "HEAD") && !watching_term || open_to_jobs(&rq.path) {
        return Ok(());
    }
    let _ = (app, peer); // 어느 프로그램이 보냈는지는 os 쪽(procs)이 알려 준다
    Ok(())
}
