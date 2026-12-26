//! 맡은 일을 하다가 plop 에 묻는 것: 허용과 고르기. 진짜 도구는 gate 를 거쳐 같은 주소를 부른다.
use plop_core::prelude::*;
use std::time::Duration;

pub struct Plop {
    url: String,
    agent: ureq::Agent,
}

impl Plop {
    /// 켜져 있는 plop. 자료 폴더에 적어 둔 포트로 찾는다.
    pub fn here() -> Plop {
        let port = std::fs::read_to_string(conf::data().join("port")).unwrap_or_default();
        let agent = ureq::Agent::config_builder().http_status_as_error(false).proxy(None).build().into();
        Plop { url: format!("http://127.0.0.1:{}", port.trim()), agent }
    }

    fn call(&self, path: &str, body: Option<Value>) -> Value {
        let url = format!("{}{path}", self.url);
        let wait = Some(Duration::from_secs(40));
        let sent = match body {
            Some(b) => self.agent.post(&url).config().timeout_global(wait).build().header("Content-Type", "application/json").send(b.to_string().as_bytes()),
            None => self.agent.get(&url).config().timeout_global(wait).build().call(),
        };
        sent.ok().and_then(|mut r| r.body_mut().read_to_string().ok()).map(|t| parse(&t)).unwrap_or_default()
    }

    /// 해도 되는지 묻고 답을 기다린다.
    pub fn may(&self, job: i64, tool: &str, input: &Value) -> bool {
        let cwd = std::env::current_dir().map(|d| d.to_string_lossy().into_owned()).unwrap_or_default();
        let mut a = self.call("/internal/asks", Some(json!({"job_id": job, "tool_name": tool, "tool_input": input, "cwd": cwd})));
        let id = int(&a["id"]);
        loop {
            match st(&a["status"]) {
                "allowed" => return true,
                "denied" | "expired" | "" => return false,
                _ => a = self.call(&format!("/internal/asks/{id}?wait=20"), None),
            }
        }
    }

    /// 고르는 카드를 내고 번호를 받는다. 답은 나중에 본다.
    pub fn ask_choice(&self, job: i64, card: &Value) -> i64 {
        let mut body = card.clone();
        body["job_id"] = json!(job);
        int(&self.call("/internal/choice", Some(body))["id"])
    }

    pub fn choice(&self, id: i64) -> Value {
        self.call(&format!("/internal/choice/{id}"), None)
    }
}
