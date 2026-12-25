//! 시험에서 끼우는 가짜 AI. 정해 둔 대로 말하고, 멈추라고 하면 멈춘다.
use super::choose::Choice;
use crate::app::A;
use crate::engines::{self, Auth, Engine, Event, Fail, Outcome, Req, Stop};
use crate::route::{Pick, Want, FINISH};
use crate::util::*;
use parking_lot::Mutex;
use serde_json::json;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// 부른 것 하나.
#[derive(Clone, Debug)]
pub struct Call {
    pub engine: String,
    pub model: String,
    pub job: i64,
    pub prompt: String,
    pub resume: Option<String>,
}

type Act = Arc<dyn Fn(&Req, &mut dyn FnMut(Event), &Stop) -> Outcome + Send + Sync>;

pub struct Fake {
    name: &'static str,
    /// 앞에서부터 고른다. 쉬는 모델은 건너뛴다
    models: Vec<String>,
    act: Act,
    calls: Arc<Mutex<Vec<Call>>>,
    cut: Arc<Mutex<bool>>,
}

/// 이 App 에 끼운 가짜 AI 들. 앞에서부터 고른다.
#[derive(Default)]
pub struct Fakes {
    list: Mutex<Vec<Arc<Fake>>>,
    pub calls: Arc<Mutex<Vec<Call>>>,
    /// 인터넷이 끊겼다
    pub cut: Arc<Mutex<bool>>,
}

impl Fakes {
    pub fn add(&self, name: &'static str, act: impl Fn(&Req, &mut dyn FnMut(Event), &Stop) -> Outcome + Send + Sync + 'static) {
        self.add_with(name, &[], act);
    }

    pub fn add_with(&self, name: &'static str, models: &[&str], act: impl Fn(&Req, &mut dyn FnMut(Event), &Stop) -> Outcome + Send + Sync + 'static) {
        let models = models.iter().map(|m| m.to_string()).collect();
        self.list.lock().push(Arc::new(Fake { name, models, act: Arc::new(act), calls: self.calls.clone(), cut: self.cut.clone() }));
    }

    pub fn calls(&self) -> Vec<Call> {
        self.calls.lock().clone()
    }
}

impl Engine for Fake {
    fn name(&self) -> &str {
        self.name
    }
    fn kind(&self) -> &str {
        match self.name {
            "claude" => "claude_code",
            "gemini" => "agy",
            _ => "codex",
        }
    }
    fn label(&self) -> String {
        match self.name {
            "claude" => "Claude",
            "gemini" => "Gemini",
            _ => "Codex",
        }
        .into()
    }
    fn auth(&self) -> Auth {
        Auth::Subscription
    }
    fn available(&self) -> bool {
        true
    }
    fn place(&self) -> Option<String> {
        None
    }
    fn cut_off(&self) -> bool {
        *self.cut.lock()
    }
    fn models(&self) -> Vec<String> {
        self.models.clone()
    }
    fn run(&self, _: &A, req: &Req, on: &mut dyn FnMut(Event), stop: &Stop) -> Outcome {
        self.calls.lock().push(Call {
            engine: self.name.into(),
            model: req.model.clone(),
            job: req.job.unwrap_or(0),
            prompt: req.prompt.clone(),
            resume: req.resume.clone(),
        });
        on(Event::Session(req.resume.clone().unwrap_or_else(|| format!("{}-{}", self.name, token(6)))));
        (self.act)(req, on, stop)
    }
}

/// 끼운 가짜가 없으면 None(진짜로 고른다).
pub fn choose(app: &A, want: &Want) -> Option<Result<Choice, String>> {
    let fakes = app.of::<Fakes>();
    let list = fakes.list.lock();
    if list.is_empty() {
        return None;
    }
    let name = want.engine.as_deref().map(|e| e.split(':').next().unwrap_or(e).to_string());
    let free = |f: &&Arc<Fake>| !want.skip.iter().any(|s| s == f.name) && engines::resting(app, f.name).is_none();
    let hit = list.iter().filter(free).find(|f| Some(f.name.to_string()) == name).or_else(|| list.iter().find(free));
    Some(match hit {
        Some(f) => {
            let tired = engines::resting_models(app, f.name);
            let asked = want.engine.as_deref().and_then(|e| e.split_once(':')).filter(|(e, _)| *e == f.name).map(|(_, m)| m.to_string());
            let model = asked.into_iter().chain(f.models.iter().cloned()).find(|m| !tired.iter().any(|(t, _)| m.contains(t.as_str()))).unwrap_or_default();
            let (effort, real) = if want.effort.as_deref() == Some(FINISH) { (FINISH, "high") } else { ("", "") };
            let pick =
                Pick { engine: f.name.into(), label: f.label(), model, effort: effort.into(), real: real.into(), by: "card".into(), ..Default::default() };
            Ok(Choice { pick, engine: f.clone() })
        }
        None => Err("쓸 수 있는 AI 가 없어요.".into()),
    })
}

pub fn has(app: &A, name: &str) -> bool {
    app.of::<Fakes>().list.lock().iter().any(|f| f.name == name)
}

/// 끝맺는 글로 끝낸다.
pub fn done(text: &str) -> Outcome {
    Outcome { text: text.into(), usage: json!({"input_tokens": 1, "output_tokens": 1}), ..Default::default() }
}

/// 멈추라고 할 때까지, 또는 sec 초 동안 기다린다. 멈췄으면 Stopped.
pub fn hold(stop: &Stop, sec: f64, text: &str) -> Outcome {
    let end = Instant::now() + Duration::from_secs_f64(sec);
    while Instant::now() < end {
        if stop.is() {
            return Outcome::failed(Fail::Stopped, "");
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    done(text)
}
