//! 바깥 서비스(GitHub, 키를 쓰는 곳)에 묻는 한 길.
//! 믿을 인증서는 윈도우에 있는 것을 쓴다. 회사나 백신이 끼어드는 PC 에서도 되게.
use crate::proxy;
use std::time::Duration;
use ureq::tls::{RootCerts, TlsConfig};

/// 다른 데로 넘기는 답을 몇 번까지 따라갈지(hops)와, 말 한마디를 기다리는 시간(quiet)을 정한다.
/// 열쇠를 붙여 보내는 부름은 넘기는 답을 따라가지 않는다(hops 0).
pub fn agent(hops: u32, quiet: Duration) -> ureq::Agent {
    let tls = TlsConfig::builder().root_certs(RootCerts::PlatformVerifier).build();
    let c = ureq::Agent::config_builder()
        .tls_config(tls)
        .proxy(proxy::way())
        .max_redirects(hops)
        .http_status_as_error(false)
        .allow_non_standard_methods(true)
        .user_agent("plop");
    c.timeout_connect(Some(Duration::from_secs(20))).timeout_recv_response(Some(quiet)).timeout_per_read(Some(quiet)).build().into()
}

/// 닿지 못한 까닭을 짧게. 주소나 보낸 글은 섞지 않는다.
pub fn why(e: &ureq::Error) -> &'static str {
    match e {
        ureq::Error::Timeout(_) => "시간 넘김",
        ureq::Error::HostNotFound => "주소를 찾지 못함",
        ureq::Error::ConnectionFailed | ureq::Error::Io(_) => "연결 안 됨",
        _ => "연결 오류",
    }
}
