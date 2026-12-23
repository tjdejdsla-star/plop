//! 줄마다 JSON 을 주고받는 프로그램과 말하기(표준 입출력의 JSON-RPC). Codex 의 app-server 와 Gemini 의 acp 가 함께 쓴다.
//! 양쪽이 서로 부탁할 수 있다: plop 은 "이 일을 해", AI 는 "이걸 해도 돼?" 하고 묻는다.
use super::cli::{pump, tail};
use super::Stop;
use crate::os::proc::{self, Proc};
use crate::util::*;
use serde_json::{json, Value};
use std::io::{self, Write};
use std::process::{ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

pub struct Rpc {
    proc: Proc,
    to: Option<ChildStdin>,
    lines: Receiver<String>,
    err: Receiver<String>,
    turn: i64,
}

/// 저쪽에서 온 것 하나.
#[derive(Debug)]
pub enum In {
    /// 우리 부탁의 답: 번호와 결과(안 되면 까닭)
    Answer(i64, Result<Value, String>),
    /// 저쪽의 부탁. answer 나 refuse 로 답해야 한다
    Ask { id: Value, method: String, params: Value },
    /// 알림
    Tell { method: String, params: Value },
    /// 프로그램이 끝났다
    End,
}

impl Rpc {
    pub fn open(cmd: &mut Command, stop: &Stop) -> io::Result<Rpc> {
        let mut proc = proc::spawn(cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()))?;
        stop.watch(proc.killer());
        let (to, lines, err) = (proc.child.stdin.take(), pump(proc.child.stdout.take()), tail(proc.child.stderr.take()));
        Ok(Rpc { proc, to, lines, err, turn: 0 })
    }

    fn send(&mut self, mut m: Value) {
        m["jsonrpc"] = json!("2.0");
        if let Some(to) = &mut self.to {
            // 저쪽이 이미 끝났으면 실패한다. 그 사실은 next 가 End 로 알려 준다
            let _ = to.write_all(format!("{m}\n").as_bytes()).and_then(|_| to.flush());
        }
    }

    /// 부탁한다. 답은 이 번호로 온다.
    pub fn ask(&mut self, method: &str, params: Value) -> i64 {
        self.turn += 1;
        self.send(json!({"id": self.turn, "method": method, "params": params}));
        self.turn
    }

    pub fn tell(&mut self, method: &str) {
        self.send(json!({"method": method}));
    }

    pub fn answer(&mut self, id: &Value, result: Value) {
        self.send(json!({"id": id, "result": result}));
    }

    /// 우리가 모르는 부탁.
    pub fn refuse(&mut self, id: &Value) {
        self.send(json!({"id": id, "error": {"code": -32601, "message": "plop does not do this"}}));
    }

    /// 다음에 온 것. 그 시간 안에 오지 않으면 None.
    pub fn next(&mut self, wait: Duration) -> Option<In> {
        let line = match self.lines.recv_timeout(wait) {
            Ok(l) => l,
            Err(RecvTimeoutError::Timeout) => return None,
            Err(RecvTimeoutError::Disconnected) => return Some(In::End),
        };
        let mut m = parse(&line);
        let (id, method, params) = (m["id"].take(), st(&m["method"]).to_string(), m["params"].take());
        match (id.is_null(), method.is_empty()) {
            (true, true) => None, // 규약에 없는 줄(경고 글 따위)
            (true, false) => Some(In::Tell { method, params }),
            (false, false) => Some(In::Ask { id, method, params }),
            (false, true) => {
                let why = |e: &Value| head(e["message"].as_str().unwrap_or("까닭을 알려 주지 않았어요"), 600);
                Some(In::Answer(int(&id), if m["error"].is_null() { Ok(m["result"].take()) } else { Err(why(&m["error"])) }))
            }
        }
    }

    /// 부탁하고 답까지 기다린다. 그사이 온 알림은 흘려보낸다.
    pub fn call(&mut self, method: &str, params: Value, limit: Duration) -> Result<Value, String> {
        let mine = self.ask(method, params);
        let end = Instant::now() + limit;
        while Instant::now() < end {
            match self.next(Duration::from_millis(200)) {
                Some(In::Answer(id, r)) if id == mine => return r,
                Some(In::Ask { id, .. }) => self.refuse(&id),
                Some(In::End) => return Err(self.last_words().unwrap_or_else(|| "프로그램이 답하기 전에 끝났어요.".into())),
                _ => {}
            }
        }
        Err(format!("{}초 안에 답이 없어요({method}).", limit.as_secs()))
    }

    /// 끝난 프로그램이 오류 통로에 남긴 말.
    pub fn last_words(&self) -> Option<String> {
        self.err.recv_timeout(Duration::from_millis(500)).ok().filter(|e| !e.is_empty())
    }

    /// 할 말이 끝났다. 스스로 끝나기를 잠깐 기다리고, 남아 있으면 자식까지 끝낸다.
    pub fn close(mut self) {
        self.to = None;
        self.proc.wait(Duration::from_millis(1500));
    }
}
