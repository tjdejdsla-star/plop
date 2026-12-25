//! 인터넷이 끊겨 그 AI 의 서버에 닿을 수 없는가(server/engines/base.py offline).
//! AI 프로그램들은 끊겨도 말없이 몇 분씩 다시 해 본다. 그래서 조용하거나 실패했으면 plop 이 따로 살핀다.
use super::set::{extra_env, via};
use super::{Engine, Fail, Outcome};
use crate::app::App;
use crate::proxy;
use serde_json::Value;
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::mpsc::channel;
use std::time::Duration;

/// 주소 찾기와 잇기를 모두 합쳐 기다려 줄 시간. 끊긴 망에서는 주소를 묻는 데서 오래 멈추기도 한다.
const WAIT: Duration = Duration::from_secs(5);
/// 잠깐 막힌 것을 끊긴 것으로 보면 잘 찾아보던 답을 멈추게 되니, 이만큼 뒤에 한 번 더 본다.
const AGAIN: Duration = Duration::from_millis(500);
/// 살펴보고 적는 까닭. 글로 짐작한 것과 달리 끊긴 것이 확실하다.
const WHY: &str = "network is unreachable: no internet connection";

/// 프록시나 다른 주소를 거치면 여기서는 알 수 없으니 아니라고 본다.
pub fn cut(host: &'static str, conf: &Value) -> bool {
    let elsewhere = |name: String| ["_BASE_URL", "_PROXY"].iter().any(|end| name.to_uppercase().ends_with(end));
    let set = std::env::vars_os().filter_map(|(k, _)| k.into_string().ok()).chain(extra_env(conf).into_iter().map(|(k, _)| k)).any(elsewhere);
    !set && via(conf).is_none_or(|v| v.base.is_none()) && proxy::way().is_none() && !touches(host, 443) && {
        std::thread::sleep(AGAIN);
        !touches(host, 443)
    }
}

fn touches(host: &'static str, port: u16) -> bool {
    let (tx, rx) = channel();
    App::thread("닿는지 보기", move || {
        let mut found = (host, port).to_socket_addrs().into_iter().flatten();
        let _ = tx.send(found.any(|at| TcpStream::connect_timeout(&at, WAIT).is_ok()));
    });
    rx.recv_timeout(WAIT).unwrap_or(false)
}

impl Outcome {
    /// 끊긴 것을 살펴보고 안 끝.
    pub fn cut() -> Outcome {
        Outcome::failed(Fail::Down, WHY)
    }

    pub fn is_cut(&self) -> bool {
        self.fail == Some(Fail::Down) && self.why == WHY
    }

    /// 까닭을 모르고 실패했으면 끊긴 탓인지 살펴 적는다. 한도와 로그인, 사람이 멈춘 것은 닿았거나 상관없는 것이다.
    pub fn check(mut self, e: &dyn Engine) -> Outcome {
        if matches!(self.fail, Some(Fail::Down | Fail::Other | Fail::Timeout)) && e.cut_off() {
            (self.fail, self.why) = (Some(Fail::Down), WHY.into());
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_name_that_leads_nowhere_is_not_reached() {
        let door = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = door.local_addr().unwrap().port();
        assert!(touches("127.0.0.1", port));
        drop(door);
        assert!(!touches("127.0.0.1", port));
        assert!(!touches("nowhere.invalid", 443));
    }

    #[test]
    fn behind_another_address_nothing_is_said() {
        assert!(!cut("nowhere.invalid", &json!({"env": {"ANTHROPIC_BASE_URL": "https://gate.example.com"}})));
    }

    #[test]
    fn the_reason_reads_as_a_lost_connection() {
        assert!(Outcome::cut().offline() && Outcome::cut().is_cut());
        assert!(!Outcome::failed(Fail::Down, "ECONNREFUSED").is_cut());
    }
}
