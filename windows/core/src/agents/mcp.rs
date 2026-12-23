//! plop 의 도구를 AI 프로그램에 내는 MCP 서버(표준 입출력). 받은 것을 plop 에 그대로 넘기고, 한도와 키는 plop 이 본다(server/tools/plop_mcp.py).
//!
//!   plop tools             맡긴 일에 붙는다. 환경 변수 PLOP_URL, PLOP_JOB_ID, PLOP_TICKET, PLOP_SENDS
//!   plop tools --outside   Claude Desktop 같은 바깥 AI 에 사용자가 붙인다. 환경 변수 PLOP_URL, PLOP_KEY(좁은 키)
use crate::gate::{serve, Fail, Plop};
use serde_json::{json, Value};

const JOB: &str = include_str!("tools.json");
const OUTSIDE: &str = include_str!("outside.json");
/// 카드의 답이나 다른 스레드의 답을 기다리는 도구가 있다
const LIMIT: u64 = 240;
const NO_KEY: &str = "PLOP_KEY 가 비어 있어요. plop 설정 > 좁은 키에서 만든 키(plp_…)를 이 MCP 설정의 env 에 넣어 주세요.";

struct Server {
    plop: Plop,
    /// 도구를 부를 주소의 앞부분
    at: &'static str,
    tools: Vec<Value>,
    /// 부르기 전에 이미 안 되는 까닭
    broken: Option<&'static str>,
}

impl Server {
    fn new(outside: bool, env: impl Fn(&str) -> String) -> Server {
        let mut plop = Plop::from_env();
        let all: Vec<Value> = serde_json::from_str(if outside { OUTSIDE } else { JOB }).expect("고정된 글");
        let key = env("PLOP_KEY");
        let broken = (outside && !key.starts_with("plp_")).then_some(NO_KEY);
        plop.heads = match outside {
            true => vec![("X-Plop-Key", key)],
            false => vec![("X-Plop-Job", env("PLOP_JOB_ID")), ("X-Plop-Token", env("PLOP_TICKET"))],
        };
        let sends = env("PLOP_SENDS");
        let has = |t: &Value| t["needs"].as_str().is_none_or(|n| sends.split(',').any(|s| s == n));
        let tools = all.into_iter().filter(has).map(|mut t| {
            t.as_object_mut().map(|m| m.shift_remove("needs"));
            t
        });
        Server { plop, at: if outside { "/plop/outside/" } else { "/internal/plop/" }, tools: tools.collect(), broken }
    }

    /// 도구 하나를 부른다 → (잘 됐나, 답)
    fn call(&self, name: &str, args: &Value) -> (bool, Value) {
        if let Some(why) = self.broken {
            return (false, json!({"error": why}));
        }
        let args = if args.is_object() { args.clone() } else { json!({}) };
        match self.plop.call(&format!("{}{name}", self.at), Some(&args), LIMIT) {
            Ok(out) => (true, out),
            Err(Fail::Refused(code, why)) => (false, json!({"error": why.unwrap_or_else(|| format!("plop 이 거절했어요({code})"))})),
            Err(Fail::Away(why)) => (false, json!({"error": format!("plop 에 닿지 못했어요({why})")})),
        }
    }

    /// 요청 하나의 답. 알림(id 없음)이면 None.
    fn reply(&self, m: &Value) -> Option<Value> {
        let id = m.get("id").filter(|i| !i.is_null())?;
        let wrong = |code: i64, say: String| Some(json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": say}}));
        let p = &m["params"];
        let result = match m["method"].as_str().unwrap_or("") {
            "initialize" => json!({"protocolVersion": p["protocolVersion"].as_str().unwrap_or("2025-06-18"), "capabilities": {"tools": {}},
                "serverInfo": {"name": "plop", "version": crate::app::VERSION}}),
            "tools/list" => json!({"tools": self.tools}),
            "tools/call" => {
                let name = p["name"].as_str().unwrap_or("");
                if !self.tools.iter().any(|t| t["name"] == name) {
                    return wrong(-32602, format!("모르는 도구예요: {name}"));
                }
                let (ok, out) = self.call(name, &p["arguments"]);
                json!({"content": [{"type": "text", "text": out.to_string()}], "isError": !ok})
            }
            "ping" => json!({}),
            other => return wrong(-32601, format!("모르는 요청이에요: {other}")),
        };
        Some(json!({"jsonrpc": "2.0", "id": id, "result": result}))
    }
}

pub fn main(args: &[String]) -> i32 {
    let server = Server::new(args.iter().any(|a| a == "--outside"), |k| std::env::var(k).unwrap_or_default());
    serve(|m| server.reply(m))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn server(outside: bool, env: &'static [(&str, &str)]) -> Server {
        Server::new(outside, |k| env.iter().find(|(n, _)| *n == k).map_or(String::new(), |(_, v)| v.to_string()))
    }

    fn names(s: &Server) -> Vec<String> {
        let got = s.reply(&json!({"id": 1, "method": "tools/list"})).unwrap();
        got["result"]["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap().to_string()).collect()
    }

    #[test]
    fn sending_tools_are_shown_only_when_an_account_is_connected() {
        let plain = names(&server(false, &[]));
        assert!(plain.contains(&"plop_delegate".to_string()) && !plain.iter().any(|n| n.contains("gmail") || n.contains("drive")));
        assert!(names(&server(false, &[("PLOP_SENDS", "mail")])).contains(&"plop_gmail_send".to_string()));
        assert_eq!(names(&server(true, &[])), ["plop_capture", "plop_status", "plop_result", "plop_ask"]);
    }

    #[test]
    fn it_speaks_the_protocol_and_explains_a_missing_key() {
        let s = server(true, &[]);
        assert!(s.reply(&json!({"method": "notifications/initialized"})).is_none());
        let hi = s.reply(&json!({"id": 1, "method": "initialize", "params": {"protocolVersion": "2025-03-26"}})).unwrap();
        assert_eq!((&hi["result"]["protocolVersion"], &hi["result"]["serverInfo"]["name"]), (&json!("2025-03-26"), &json!("plop")));
        let got = s.reply(&json!({"id": 2, "method": "tools/call", "params": {"name": "plop_status", "arguments": {"n": 1}}})).unwrap();
        assert!(got["result"]["isError"] == true && got["result"]["content"][0]["text"].as_str().unwrap().contains("PLOP_KEY 가 비어 있어요"));
        assert_eq!(s.reply(&json!({"id": 3, "method": "tools/call", "params": {"name": "plop_mac"}})).unwrap()["error"]["code"], -32602);
        assert_eq!(s.reply(&json!({"id": 4, "method": "resources/list"})).unwrap()["error"]["code"], -32601);
    }
}
