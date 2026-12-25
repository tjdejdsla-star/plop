//! 바깥 도구(MCP)가 받은 것 읽기. 명령으로 적은 것은 껍질로, 코드로 적은 것은 코드로 읽는다.
use super::super::runs;
use super::super::shell::Shell;
use super::{code, Reader};
use serde_json::Value;
use std::path::PathBuf;

const COMMANDS: &[&str] = &["command", "commands", "cmd", "cmds", "commandline", "command_line", "shell", "bash", "lines"];
const CODES: &[&str] = &["code", "script", "scripts", "input", "source", "program", "applescript", "javascript", "steps", "actions"];
const HEADS: &[&str] = &["command", "cmd", "program", "executable", "file", "path"];
const ARGS: &[&str] = &["args", "arguments", "argv"];
/// 껍질이 떠 있는 곳에 치는 글
const TYPED: &[&str] = &["text", "keys", "data", "content", "contents"];
const HOSTS: &[&str] = &["terminal", "iterm", "shell", "process", "console", "tmux", "pty"];
const APPLE: &[&str] = &["osascript", "applescript", "apple_script", "apple-script", "jxa"];

/// 낱말들을 껍질의 한 줄로.
pub fn line(words: &[String]) -> String {
    words.iter().map(|w| format!("'{}'", w.replace('\'', r"'\''"))).collect::<Vec<_>>().join(" ")
}

fn words(v: &Value) -> Option<Vec<String>> {
    v.as_array()?.iter().map(|x| x.as_str().map(str::to_string)).collect()
}

/// 프로그램에 줄 인자들. 한 줄로도, {"0": "click"} 처럼도 적는다.
fn told(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Array(a) => a.iter().map(told).collect::<Vec<_>>().join(" "),
        Value::Object(o) => o.values().map(told).collect::<Vec<_>>().join(" "),
        _ => String::new(),
    }
}

impl Reader<'_> {
    /// tool 과 key 는 소문자다. sh 는 곁에 껍질의 글이라고 적혀 있는가.
    pub(super) fn linked(&mut self, tool: &str, key: &str, v: &Value, sh: bool) {
        let apple = APPLE.iter().any(|w| tool.contains(w)) || key == "applescript";
        match v {
            Value::Object(o) => {
                let named = o.get("language").and_then(Value::as_str).map(str::to_lowercase);
                let sh = named.map_or(sh, |l| matches!(l.as_str(), "shell" | "sh" | "bash" | "zsh"));
                // {"command": "sh", "args": ["a.sh"]}
                for args in ARGS.iter().filter_map(|k| o.get(*k)) {
                    let args = words(args).map_or_else(|| told(args), |w| line(&w));
                    for head in HEADS.iter().filter_map(|k| o.get(*k)) {
                        self.shell(Shell::Bash, &format!("{} {args}", told(head)), &self.at.clone(), &[], 0);
                    }
                }
                o.iter().for_each(|(k, v)| self.linked(tool, &k.to_lowercase(), v, sh));
            }
            Value::Array(a) => {
                if let Some(all) = words(v).filter(|_| COMMANDS.contains(&key) || key == "argv") {
                    self.shell(Shell::Bash, &line(&all), &self.at.clone(), &[], 0);
                    // ["sh", "a.sh"]
                }
                a.iter().for_each(|x| self.linked(tool, key, x, sh));
            }
            // 돌릴 스크립트의 자리
            Value::String(t) if apple && matches!(key, "path" | "file" | "file_path" | "filename") => {
                let at = self.at.clone();
                match self.g.spot(Some(&at), t).map(|s| PathBuf::from(s.show)).filter(|p| runs::there(p) && runs::body_of(p).is_some()) {
                    Some(p) => self.look(&p, &at, true),
                    None => self.unknown(),
                }
            }
            Value::String(t) if apple => self.apple(t),
            Value::String(t) if COMMANDS.contains(&key) || CODES.contains(&key) || TYPED.contains(&key) && HOSTS.iter().any(|w| tool.contains(w)) => {
                let at = self.at.clone();
                if code::scripted(t) {
                    self.apple(t);
                }
                if sh || COMMANDS.contains(&key) {
                    self.shell(Shell::Bash, t, &at, &[], 0);
                } else {
                    self.either(t, &at);
                }
            }
            _ => {}
        }
    }
}
