//! 이 PC 앞에서만 여는 설정(server/direct.py). Mac 판은 여기서 화면·손쉬운 사용 권한과 Google 계정을 다룬다.
//! 윈도우에는 켜 줄 권한이 따로 없고 Google 계정 잇기는 아직 없어, 그 자리에서 그렇다고 말한다.
use crate::http::Peer;
use crate::prelude::*;

const NO_GOOGLE: &str = "Google 계정 연결은 윈도우용 plop 에 아직 없어요.";
const NO_ACCESS: &str = "윈도우에는 plop 에 따로 켜 줄 권한이 없어요.";

/// 이 PC 의 화면에서 온 요청만. change 면 plop 의 설정 화면이 스스로 보낸 것인지까지 본다.
pub fn here(rq: &Rq, change: bool) -> Result<(), Bad> {
    let host = rq.header("host").unwrap_or("").to_lowercase();
    let named = host.rsplit_once(':').is_some_and(|(h, port)| ["127.0.0.1", "localhost", "[::1]"].contains(&h) && port.parse::<u16>().is_ok());
    let straight = ["forwarded", "x-forwarded-host", "x-real-ip", "via"].iter().all(|k| rq.header(k).is_none());
    if !(named && straight && matches!(rq.from, Peer::Local(p) if p.ip().is_loopback())) {
        return bad(403, "plop 이 실행되는 PC에서만 설정할 수 있어요.");
    }
    let ours = rq.header("origin").is_some_and(|o| o == format!("http://{host}"))
        && rq.header("x-plop-settings") == Some("direct")
        && rq.header("sec-fetch-site").unwrap_or("same-origin") == "same-origin";
    if change && !ours {
        return bad(403, "plop 의 PC 연결 화면을 다시 열어 주세요.");
    }
    Ok(())
}

pub const PIECE: Piece = Piece {
    name: "direct",
    routes: |r| {
        // 처음 안내는 이 답이 오는지로 이 PC 앞인지를 안다
        r.get("/internal/direct/access", |_, rq| here(rq, false).map(|()| json!({"say": NO_ACCESS, "pid": std::process::id()}).into()));
        r.get("/internal/direct/google", |_, rq| here(rq, false).map(|()| json!({"error": NO_GOOGLE}).into()));
        r.get("/internal/direct/state", |_, rq| {
            here(rq, false).map(|()| json!({"mac": {"error": NO_ACCESS}, "google": {"error": NO_GOOGLE}, "paused": []}).into())
        });
    },
    ..Piece::NONE
};
