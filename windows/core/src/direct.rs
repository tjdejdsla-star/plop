//! 이 PC 앞에서만 여는 설정(server/direct.py). Google 계정을 잇는 장(google)의 문을 여기서 지킨다.
//! Mac 에서는 화면·손쉬운 사용·폴더 권한도 여기서 다룬다(direct_mac.rs). 윈도우에는 켜 줄 권한이 따로 없다.
#[cfg(target_os = "macos")]
#[path = "direct_mac.rs"]
mod mac;
#[cfg(target_os = "macos")]
pub use mac::control_name;

use crate::http::{Blob, Peer};
use crate::prelude::*;
use crate::{google, web};

/// 이 PC 의 화면에서 온 요청만. change 면 plop 의 설정 화면이 스스로 보낸 것인지까지 본다.
pub fn here(rq: &Rq, change: bool) -> Result<(), Bad> {
    let host = rq.header("host").unwrap_or("").to_lowercase();
    let named = host.rsplit_once(':').is_some_and(|(h, port)| ["127.0.0.1", "localhost", "[::1]"].contains(&h) && port.parse::<u16>().is_ok());
    let straight = ["forwarded", "x-forwarded-host", "x-real-ip", "via"].iter().all(|k| rq.header(k).is_none());
    if !(named && straight && matches!(rq.from, Peer::Local(p) if p.ip().is_loopback())) {
        return bad(403, pc!("plop 이 실행되는 PC에서만 설정할 수 있어요."));
    }
    let ours = rq.header("origin").is_some_and(|o| o == format!("http://{host}"))
        && rq.header("x-plop-settings") == Some("direct")
        && rq.header("sec-fetch-site").unwrap_or("same-origin") == "same-origin";
    if change && !ours {
        return bad(403, pc!("plop 의 PC 연결 화면을 다시 열어 주세요."));
    }
    Ok(())
}

/// 계정을 잇는 장. 이 파일에 적힌 것 말고는 아무 스크립트도 돌지 못하고, 다른 화면에 끼워 넣지 못한다.
pub fn sheet(rq: &Rq, name: &str) -> Res {
    here(rq, false)?;
    let text = web::text(name).ok_or_else(|| Bad::new(404, "그 화면을 찾지 못했어요."))?;
    let once = token(32);
    let only = format!("style-src 'nonce-{once}'; script-src 'nonce-{once}' 'strict-dynamic'; connect-src 'self'; font-src 'self'");
    let headers = vec![
        ("content-security-policy", format!("default-src 'none'; {only}; frame-ancestors 'none'; base-uri 'none'; form-action 'none'")),
        ("cross-origin-resource-policy", "same-origin".into()),
        ("referrer-policy", "no-referrer".into()),
        ("cache-control", "no-store".into()),
    ];
    Ok(Reply::Bytes(Blob { ctype: web::ctype(name).into(), body: text.replace("__NONCE__", &once).into(), headers }))
}

/// 이 PC 가 plop 에 열어 둔 권한. 윈도우에는 켜 줄 권한이 없어 알릴 것이 없다.
pub fn access(_app: &A) -> Value {
    #[cfg(target_os = "macos")]
    return mac::status(_app);
    #[cfg(not(target_os = "macos"))]
    json!({})
}

/// 권한을 켜는 자리를 여는 것 말고는 Google 계정의 일이다.
fn act(app: &A, rq: &Rq) -> Res {
    here(rq, true)?;
    let v = rq.json()?;
    #[cfg(target_os = "macos")]
    match st(&v["action"]) {
        "settings" => return mac::open(app, &v),
        "mac_all" => return mac::ask_all(app),
        _ => {}
    }
    google::told(app, &v)
}

pub const PIECE: Piece = Piece {
    name: "direct",
    routes: |r| {
        r.get("/internal/direct", |_, rq| sheet(rq, "direct.html"));
        // 처음 안내는 이 답이 오는지로 이 PC 앞인지를 안다
        r.get("/internal/direct/access", |app, rq| here(rq, false).map(|()| access(app).into()));
        r.post("/internal/direct", act);
    },
    ..Piece::NONE
};

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::{header::HOST, HeaderMap, HeaderValue};

    /// 이 PC 의 화면이 부른 답.
    fn ask(from: Peer, path: &str) -> Result<Reply, u16> {
        let app = crate::engines::test_app();
        let head = HeaderMap::from_iter([(HOST, HeaderValue::from_static("127.0.0.1:8080"))]);
        let (answer, _) = app.router.find("GET", path).unwrap();
        answer(app, &Rq::new("GET", path, head, Default::default(), from)).map_err(|b| b.code)
    }

    fn me() -> Peer {
        Peer::Local("127.0.0.1:5000".parse().unwrap())
    }

    #[test]
    fn the_first_guide_learns_whether_it_is_on_this_pc() {
        assert!(ask(me(), "/internal/direct/access").is_ok());
        assert_eq!(ask(Peer::Phone("폰".into()), "/internal/direct/access").err(), Some(403));
    }

    #[test]
    fn only_what_the_page_itself_holds_may_run() {
        let open = || match ask(me(), "/internal/direct") {
            Ok(Reply::Bytes(b)) => (b.headers[0].1.clone(), String::from_utf8(b.body.to_vec()).unwrap()),
            _ => panic!("화면이 오지 않았다"),
        };
        let (rule, page) = open();
        let once = rule.split("script-src 'nonce-").nth(1).unwrap().split('\'').next().unwrap();
        assert_eq!(page.matches("<script").count() + page.matches("<style").count(), page.matches(&format!("nonce=\"{once}\"")).count());
        assert!(once.len() == 32 && !page.contains("__NONCE__") && open().0 != rule);
    }
}
