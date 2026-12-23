//! 이 PC 앞에서만 여는 설정(server/direct.py). Mac 판은 여기서 화면·손쉬운 사용 권한과 Google 계정을 다룬다.
//! 윈도우에는 켜 줄 권한이 따로 없고 Google 계정 잇기는 아직 없어, 그 장은 그렇다고만 말한다(build/fit.rs).
use crate::http::Peer;
use crate::prelude::*;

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
        r.get("/internal/direct", |_, rq| here(rq, false).and_then(|()| crate::web::page(rq, "direct.html")));
        // 처음 안내는 이 답이 오는지로 이 PC 앞인지를 안다. 윈도우에는 켜 줄 권한이 없어 알릴 것은 없다
        r.get("/internal/direct/access", |_, rq| here(rq, false).map(|()| json!({}).into()));
    },
    ..Piece::NONE
};

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Bytes;
    use axum::http::{header::HOST, HeaderMap, HeaderValue};

    #[test]
    fn the_first_guide_learns_whether_it_is_on_this_pc() {
        const ASK: &str = "/internal/direct/access";
        let from = |who: Peer| here(&Rq::new("GET", ASK, HeaderMap::from_iter([(HOST, HeaderValue::from_static("127.0.0.1:8080"))]), Bytes::new(), who), false);
        assert!(from(Peer::Local("127.0.0.1:5000".parse().unwrap())).is_ok());
        assert_eq!(from(Peer::Phone("폰".into())).unwrap_err().code, 403);
        assert!(crate::pieces::router().list().iter().any(|(m, p)| *m == "GET" && p == ASK));
    }
}
