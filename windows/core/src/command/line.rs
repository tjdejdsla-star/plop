//! 켜져 있는 plop 과 말하는 줄. 터미널의 plop 명령이 쓴다.
use crate::conf;
use crate::util::*;
use serde_json::Value;
use std::time::Duration;

/// 하지 못한 까닭. code 는 끝 번호.
#[derive(Debug)]
pub struct Fail {
    pub msg: String,
    /// plop 이 준 답의 번호. 닿지 못했으면 0
    pub status: u16,
}

pub fn fail<T>(msg: impl Into<String>) -> Result<T, Fail> {
    Err(Fail { msg: msg.into(), status: 0 })
}

pub struct Plop {
    pub url: String,
    agent: ureq::Agent,
}

impl Plop {
    /// plop 터미널 안이면 PLOP_URL, 밖이면 자료 폴더에 적힌 포트.
    pub fn find() -> Plop {
        Self::at(&std::env::var("PLOP_URL").ok().filter(|u| !u.is_empty()).unwrap_or_else(Self::noted))
    }

    /// 자료 폴더에 적힌 포트의 plop. 띄운 쪽이 준 PLOP_URL 은 따르지 않는다.
    pub fn own() -> Plop {
        Self::at(&Self::noted())
    }

    fn noted() -> String {
        let port = std::fs::read_to_string(conf::data().join("port")).ok().and_then(|p| p.trim().parse::<u16>().ok()).unwrap_or(8787);
        format!("http://127.0.0.1:{port}")
    }

    fn at(url: &str) -> Plop {
        // 이 PC 안의 plop 에만 말하므로 회사 프록시를 거치지 않는다
        let agent = ureq::Agent::config_builder().http_status_as_error(false).proxy(None).timeout_connect(Some(Duration::from_secs(5))).build().into();
        Plop { url: url.trim_end_matches('/').into(), agent }
    }

    pub fn port(&self) -> Option<u16> {
        self.url.rsplit(':').next()?.parse().ok()
    }

    pub fn get(&self, path: &str) -> Result<Value, Fail> {
        self.call(path, None, 30)
    }

    /// 답이 올 때까지 서버가 seconds 만큼 붙잡고 있는 물음.
    pub fn wait(&self, path: &str, seconds: u64) -> Result<Value, Fail> {
        self.call(path, None, seconds + 30)
    }

    pub fn post(&self, path: &str, body: &Value) -> Result<Value, Fail> {
        self.post_for(path, body, 60)
    }

    /// 오래 걸리는 부탁. 답을 seconds 만큼 기다린다.
    pub fn post_for(&self, path: &str, body: &Value, seconds: u64) -> Result<Value, Fail> {
        self.call(path, Some(body), seconds)
    }

    pub fn call(&self, path: &str, body: Option<&Value>, seconds: u64) -> Result<Value, Fail> {
        let url = format!("{}{path}", self.url);
        let limit = Some(Duration::from_secs(seconds));
        let sent = match body {
            Some(b) => self.agent.post(&url).config().timeout_global(limit).build().header("Content-Type", "application/json").send(b.to_string().as_bytes()),
            None => self.agent.get(&url).config().timeout_global(limit).build().call(),
        };
        let Ok(mut r) = sent else { return fail(format!("plop 이 꺼져 있어요({}). {}", self.url, pc!("시작 메뉴에서 plop 을 켜 주세요."))) };
        let status = r.status().as_u16();
        let said = parse(&r.body_mut().read_to_string().unwrap_or_default());
        match st(&said["error"]) {
            _ if (200..300).contains(&status) => Ok(said),
            "" => Err(Fail { msg: format!("plop 이 {status} 로 답했어요."), status }),
            why => Err(Fail { msg: why.into(), status }),
        }
    }
}
