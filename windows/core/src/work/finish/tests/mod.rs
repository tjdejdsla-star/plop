//! 완주를 처음부터 끝까지 돌려 본다. 가짜 AI 셋의 답만 지어내고 나머지는 모두 진짜 길이다.
mod ends;
mod halts;
mod runs;
mod sites;

use super::super::desk::desk;
use super::super::fake::{self, done, Fakes};
use super::super::hold::Hold;
use super::super::tests::{open, Desk};
use super::super::{running, trial};
use crate::conf;
use crate::engines::{Event, Fail, Outcome, Req, Stop};
use crate::store::Row;
use crate::util::*;
use parking_lot::Mutex;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

const END: &str = "\n요약: 다 했어요\n파일: 없음";
const NAMES: [&str; 3] = ["claude", "codex", "gemini"];

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Make,
    Look,
    /// 빠진 기준 찾기
    More,
}

/// AI 를 한 번 부른 것.
#[derive(Clone)]
struct Said {
    kind: Kind,
    /// 같은 갈래에서 몇 번째
    n: usize,
    engine: &'static str,
    model: String,
    effort: String,
    prompt: String,
    system: String,
    tools: crate::engines::Tools,
    resume: Option<String>,
    cwd: PathBuf,
    stop: Stop,
}

impl Said {
    /// 마지막 답을 묻는 말인가.
    fn closing(&self) -> bool {
        self.prompt.contains("이제 더 고치지 않는다")
    }

    /// 이 확인에 준 기준 {번호: 글}.
    fn crits(&self) -> BTreeMap<usize, String> {
        let part = self.prompt.split("[끝났다고 볼 기준]").nth(1).and_then(|p| p.split("\n- 기준마다").next()).unwrap_or("");
        part.lines().filter_map(|l| l.split_once(". ").and_then(|(n, t)| Some((n.parse().ok()?, t.to_string())))).collect()
    }
}

/// 확인하는 AI 의 판정. 적지 않은 기준은 통과다.
#[derive(Clone, Copy, Default)]
struct Eye<'a> {
    bad: &'a [(usize, &'a str)],
    unsure: &'a [usize],
    wrong: &'a [usize],
    better: &'a [&'a str],
}

/// 부른 자리에서 AI 가 하는 것.
struct Turn<'a> {
    said: Said,
    on: &'a mut dyn FnMut(Event),
    tools: usize,
}

impl Turn<'_> {
    fn uses(&mut self, name: &str, input: Value) {
        self.tools += 1;
        let id = format!("t{}", self.tools);
        (self.on)(Event::Tool { id: id.clone(), name: name.into(), input });
        (self.on)(Event::ToolEnd { id, ok: true, text: "보임".into() });
    }

    fn write(&mut self, name: &str, body: &str) {
        write(name, body);
        self.uses("Write", json!({"file_path": page(name), "content": body}));
    }

    /// 하나씩 해 보고 판정한다.
    fn judge(&mut self, eye: Eye<'_>) -> Outcome {
        self.uses("Bash", json!({"command": "open 결과"}));
        done(&rows(&self.said, eye))
    }

    /// 멈추라고 할 때까지 끝나지 않는다.
    fn hang(&self) -> Outcome {
        fake::hold(&self.said.stop, 10.0, "")
    }
}

fn rows(said: &Said, eye: Eye<'_>) -> String {
    let row = |(n, text): (&usize, &String)| {
        let bad = eye.bad.iter().find(|b| b.0 == *n);
        let (mark, how) = match bad {
            Some((_, how)) => ("안 됨", *how),
            None if eye.unsure.contains(n) => ("확인 못 함", "볼 길이 없어요"),
            None if eye.wrong.contains(n) => ("확인 못 함", "기준이 틀림: 말씀과 달라요"),
            None => ("통과", "직접 눌러 보니 돼요"),
        };
        format!("확인: {mark} | {n}. {} | {how}\n", head(text, 30))
    };
    let better: String = eye.better.iter().map(|b| format!("더 좋게: {b}\n")).collect();
    let end = if eye.bad.is_empty() { "통과" } else { "고칠 것 있음" };
    format!("{}{better}판정: {end}\n요약: 봤어요\n파일: 없음", said.crits().iter().map(row).collect::<String>())
}

fn page(name: &str) -> PathBuf {
    conf::drafts_dir().join(format!("{name}.html"))
}

fn write(name: &str, body: &str) {
    write_file(&page(name), body.as_bytes()).unwrap();
}

fn read(name: &str) -> String {
    std::fs::read_to_string(page(name)).unwrap_or_default()
}

fn failed(fail: Fail, why: &str) -> Outcome {
    Outcome::failed(fail, why)
}

fn found(add: &[&str], until: Option<&str>) -> Outcome {
    let add: Vec<Value> = add.iter().map(|t| json!({"text": t, "kind": "eye"})).collect();
    Outcome { data: Some(json!({"add": add, "until": until})), ..done("") }
}

type Act = Box<dyn Fn(&mut Turn<'_>) -> Outcome + Send + Sync>;

/// 만드는 AI, 확인하는 AI, 기준 찾는 AI 가 할 말과 그 AI 들의 모델.
struct Cast {
    make: Act,
    look: Act,
    more: Act,
    models: [&'static [&'static str]; 3],
}

impl Default for Cast {
    fn default() -> Cast {
        let models: [&[&str]; 3] = [&["opus", "sonnet"], &["gpt-6.2-sol", "gpt-6.1-terra"], &["gemini-4-neon-high", "gemini-4-neon-medium"]];
        Cast { make: Box::new(|_| done("만들었어요.")), look: Box::new(|t| t.judge(Eye::default())), more: Box::new(|_| found(&[], None)), models }
    }
}

/// 장면 하나. 부른 것을 모두 적는다.
struct Stage {
    d: Desk,
    cast: Arc<Cast>,
    said: Arc<Mutex<Vec<Said>>>,
}

/// 한 파일을 만들고, 고치라 하면 다음 판을 쓰고, 마지막에 답하는 AI. 몇 판까지 쓰나.
fn maker(name: &'static str) -> Act {
    Box::new(move |t| {
        if t.said.closing() {
            return done(&format!("다 됐어요.{END}"));
        }
        let body = format!("{}판", t.said.n);
        t.write(name, &body);
        done(&format!("{body}이에요."))
    })
}

impl Stage {
    fn new(cast: Cast) -> Stage {
        Stage::with(json!({}), cast)
    }

    fn with(mut cfg: Value, cast: Cast) -> Stage {
        (cfg["parallel"], cfg["report_gate"], cfg["next_actions"]) = (json!(4), json!({"rewrite": false}), json!({"off": true}));
        let mut s = Stage { d: open(cfg), cast: Arc::new(cast), said: Arc::default() };
        s.seat();
        s
    }

    /// 가짜 AI 들을 앉힌다.
    fn seat(&mut self) {
        let fakes: Arc<Fakes> = self.d.app.of();
        for (i, name) in NAMES.into_iter().enumerate() {
            let (cast, all) = (self.cast.clone(), self.said.clone());
            fakes.add_with(name, self.cast.models[i], move |req, on, stop| {
                let kind = if req.only.is_some() {
                    Kind::Look
                } else if req.prompt.starts_with("너는 일을 맡기 전에") {
                    Kind::More
                } else {
                    Kind::Make
                };
                let said = note(&all, kind, name, req, stop);
                let mut turn = Turn { said, on, tools: 0 };
                match kind {
                    Kind::Make => (cast.make)(&mut turn),
                    Kind::Look => (cast.look)(&mut turn),
                    Kind::More => (cast.more)(&mut turn),
                }
            });
        }
        self.d.fakes = fakes;
    }

    fn add(&self, raw: &str, checks: &[&str]) -> i64 {
        let id = self.d.add(raw);
        self.d.app.store.update_job(id, json!({"effort": "finish", "need": "code", "plan": [{"t": "만들기", "s": "w"}]}));
        trial::plan(&self.d.app.store, id, &json!({"checks": checks}));
        id
    }

    /// 일 하나를 끝까지, 또는 눌러야 하는 데까지.
    fn run(&self, raw: &str, checks: &[&str]) -> Row {
        let id = self.add(raw, checks);
        self.d.start();
        self.end(id)
    }

    fn job(&self, id: i64) -> Row {
        self.d.app.store.job(id).unwrap()
    }

    /// 더 돌지 않을 때까지: 끝났거나, 까닭이 있어 줄에 서 있거나.
    fn end(&self, id: i64) -> Row {
        let still = |j: &Row| running(&self.d.app).contains(&id) || j.s("status") == "running" || j.s("status") == "queued" && Hold::of(j).is_none();
        until(20.0, || !still(&self.job(id)));
        let j = self.job(id);
        assert!(!still(&j), "일이 끝나지 않는다: {} {:?} {}", j.s("status"), self.did(id), j.v("notes"));
        j
    }

    /// 기다리던 까닭이 풀렸다.
    fn free(&self, id: i64) {
        self.d.app.store.update_job(id, json!({"hold": null}));
        desk(&self.d.app).ring();
    }

    fn post(&self, id: i64, what: &str, body: Value) -> (u16, Value) {
        self.d.ask("POST", &format!("/jobs/{id}/{what}"), body)
    }

    /// 화면이 읽는 완주 한 장.
    fn card(&self, id: i64) -> Value {
        self.d.ask("GET", &format!("/jobs/{id}/finish"), Value::Null).1
    }

    fn state(&self, id: i64) -> String {
        st(&self.card(id)["state"]).to_string()
    }

    fn of(&self, kind: Kind) -> Vec<Said> {
        self.said.lock().iter().filter(|s| s.kind == kind).cloned().collect()
    }

    fn makes(&self) -> Vec<Said> {
        self.of(Kind::Make)
    }

    fn looks(&self) -> Vec<Said> {
        self.of(Kind::Look)
    }

    fn log(&self, id: i64) -> Vec<Value> {
        self.d.app.store.q("SELECT data FROM finish_log WHERE job_id=? ORDER BY n", [id]).iter().map(|r| r.json("data")).collect()
    }

    /// 한 단계들. 기준 정하기는 언제 끝나느냐에 따라 빠지기도 해서 뺀다.
    fn did(&self, id: i64) -> Vec<String> {
        self.log(id).iter().filter(|e| e["t"] == "begin" && e["do"] != "plan").map(|e| st(&e["do"]).to_string()).collect()
    }

    /// 단계 줄의 갈래들.
    fn plan(&self, id: i64) -> Vec<String> {
        self.job(id).v("plan").as_array().unwrap().iter().map(|p| st(&p["fin"]).to_string()).collect()
    }

    /// plop 을 껐다 켠다.
    fn reboot(self) -> Stage {
        let Stage { d, cast, said } = self;
        let mut s = Stage { d: d.reopen(), cast, said };
        s.seat();
        s
    }
}

fn note(all: &Mutex<Vec<Said>>, kind: Kind, engine: &'static str, req: &Req, stop: &Stop) -> Said {
    let mut all = all.lock();
    let n = all.iter().filter(|s| s.kind == kind).count() + 1;
    let said = Said {
        kind,
        n,
        engine,
        model: req.model.clone(),
        effort: req.effort.clone(),
        prompt: req.prompt.clone(),
        system: req.system.clone(),
        tools: req.tools,
        resume: req.resume.clone(),
        cwd: req.cwd.clone(),
        stop: stop.clone(),
    };
    all.push(said.clone());
    said
}

/// 그렇게 될 때까지 기다린다. 됐으면 true.
fn until(sec: f64, ok: impl Fn() -> bool) -> bool {
    let end = Instant::now() + Duration::from_secs_f64(sec);
    while !ok() {
        if Instant::now() > end {
            return false;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    true
}
