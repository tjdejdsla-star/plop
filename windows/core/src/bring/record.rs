//! 다른 AI 앱의 대화 기록 파일 하나를 읽는다: 앞에서는 무슨 대화인지, 뒤에서는 마지막에 오간 말.
use crate::util::*;
use serde_json::Value;
use std::fs::File;
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::Path;

/// 앞에서 볼 줄과 크기. 첫 말은 붙인 그림 때문에 한 줄이 몇 MB 이기도 하다.
const LINES: usize = 400;
const FRONT: u64 = 12 << 20;
/// 뒤에서 볼 크기. 도구 결과가 길어 말이 안 보이면 한 번 더 크게 읽는다.
const BACK: [u64; 2] = [128 << 10, 8 << 20];

/// 한 번 한 말.
#[derive(Clone, Debug, PartialEq)]
pub struct Said {
    pub me: bool,
    pub text: String,
}

/// 읽어 모은 것.
#[derive(Default)]
pub struct Record {
    pub id: String,
    pub folder: String,
    pub title: String,
    /// 사람이 아니라 프로그램이 부른 대화
    pub machine: bool,
    pub said: Vec<Said>,
}

impl Record {
    /// 무슨 대화인지 알 만큼만 앞에서 읽는다.
    pub fn front(ai: &str, path: &Path) -> Record {
        let mut r = Record { folder: if ai == "gemini" { root_of(path) } else { String::new() }, ..Default::default() };
        let Ok(f) = File::open(path) else { return r };
        if whole(path) {
            r.add_whole(f);
            return r;
        }
        let (mut from, mut line) = (BufReader::new(f.take(FRONT)), vec![]);
        for _ in 0..LINES {
            line.clear();
            if !matches!(from.read_until(b'\n', &mut line), Ok(1..)) || r.machine || r.known() {
                break;
            }
            r.add(ai, &parse(&String::from_utf8_lossy(&line)));
        }
        r
    }

    /// 마지막에 오간 말 n 개.
    pub fn back(ai: &str, path: &Path, n: usize) -> Vec<Said> {
        let mut r = Record::default();
        for size in BACK {
            r = Record::default();
            let Ok(mut f) = File::open(path) else { break };
            if whole(path) {
                r.add_whole(f);
                break;
            }
            let from = f.metadata().map_or(0, |m| m.len()).saturating_sub(size);
            let mut raw = vec![];
            if f.seek(SeekFrom::Start(from)).is_err() || f.take(size).read_to_end(&mut raw).is_err() {
                break;
            }
            // 가운데서 자른 첫 줄은 온전하지 않다
            raw.split(|b| *b == b'\n').skip((from > 0) as usize).for_each(|l| r.add(ai, &parse(&String::from_utf8_lossy(l))));
            if from == 0 || r.said.len() >= n {
                break;
            }
        }
        r.said.split_off(r.said.len().saturating_sub(n))
    }

    fn known(&self) -> bool {
        let mut mine = self.said.iter().filter(|s| s.me);
        let first = mine.next().is_some_and(|s| s.text.chars().count() > 3);
        !self.id.is_empty() && !self.folder.is_empty() && (first || mine.next().is_some())
    }

    fn add(&mut self, ai: &str, m: &Value) {
        match ai {
            "claude" => self.claude(m),
            "codex" => self.codex(m),
            _ => self.gemini(m),
        }
    }

    fn set(slot: &mut String, v: &Value) {
        if slot.is_empty() {
            *slot = st(v).into();
        }
    }

    fn say(&mut self, me: bool, content: &Value) {
        let text = words(content);
        if human(&text) {
            self.said.push(Said { me, text });
        }
    }

    fn claude(&mut self, m: &Value) {
        Record::set(&mut self.folder, &m["cwd"]);
        Record::set(&mut self.id, &m["sessionId"]);
        self.machine |= st(&m["entrypoint"]).starts_with("sdk");
        match st(&m["type"]) {
            "summary" => Record::set(&mut self.title, &m["summary"]),
            kind @ ("user" | "assistant") if m["isSidechain"] != true && m["isMeta"] != true => self.say(kind == "user", &m["message"]["content"]),
            _ => {}
        }
    }

    fn codex(&mut self, m: &Value) {
        let p = &m["payload"];
        if m["type"] == "session_meta" {
            Record::set(&mut self.folder, &p["cwd"]);
            Record::set(&mut self.id, &p["id"]);
            // 다른 프로그램이 부른 것과 Codex 가 스스로 나눠 맡긴 것
            self.machine |= ["codex_exec", "plop"].contains(&st(&p["originator"])) || ["exec", "mcp"].contains(&st(&p["source"])) || p["source"].is_object();
        } else if p["type"] == "message" && ["user", "assistant"].contains(&st(&p["role"])) {
            self.say(p["role"] == "user", &p["content"]);
        }
    }

    fn gemini(&mut self, m: &Value) {
        Record::set(&mut self.id, &m["sessionId"]);
        self.machine |= m["kind"] == "subagent";
        if let kind @ ("user" | "gemini") = st(&m["type"]) {
            self.say(kind == "user", &m["content"]);
        }
    }

    /// 파일 하나가 통째로 JSON 하나인 것(Gemini CLI).
    fn add_whole(&mut self, f: File) {
        let mut raw = vec![];
        let _ = f.take(FRONT).read_to_end(&mut raw);
        let all = parse(&String::from_utf8_lossy(&raw));
        self.gemini(&all);
        all["messages"].as_array().into_iter().flatten().for_each(|m| self.gemini(m));
    }
}

fn whole(path: &Path) -> bool {
    path.extension().is_some_and(|e| e == "json")
}

/// Gemini CLI 가 프로젝트마다 적어 두는 폴더.
fn root_of(path: &Path) -> String {
    let mark = path.parent().and_then(Path::parent).map(|p| p.join(".project_root"));
    mark.and_then(|p| std::fs::read_to_string(p).ok()).map(|t| t.trim().to_string()).unwrap_or_default()
}

/// 글만 모은다. 도구를 부르고 받은 것은 뺀다.
fn words(content: &Value) -> String {
    let part = |c: &Value| match c {
        Value::String(s) => Some(s.clone()),
        c if ["", "text", "input_text", "output_text"].contains(&st(&c["type"])) => c["text"].as_str().map(String::from),
        _ => None,
    };
    match content {
        Value::Array(all) => all.iter().filter_map(part).filter(|t| human(t)).collect::<Vec<_>>().join("\n"),
        one => part(one).unwrap_or_default(),
    }
}

/// 앱이 끼워 넣은 글(명령, 환경, 안내 파일)이 아니라 사람이나 AI 가 한 말인가.
fn human(text: &str) -> bool {
    let t = text.trim_start();
    !t.is_empty() && !["<", "Caveat:", "# AGENTS.md instructions"].iter().any(|h| t.starts_with(h)) && !t.contains("[Request interrupted")
}
