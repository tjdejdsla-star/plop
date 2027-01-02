//! 가짜 AI 도구. 같은 실행 파일이 claude, codex, agy, gh 라는 이름으로 불리면 그 도구의 말로 답한다.
//! 무엇을 답할지는 sort(나누기), chat(대화), work(맡은 일), forms(그 밖의 JSON 물음)가 정하고, 도구마다의 파일은 그것을 제 꼴로 내보낸다.
mod act;
mod agy;
mod chat;
mod claude;
mod codex;
mod forms;
mod gh;
mod plop;
mod sort;
mod verdict;
mod work;

use crate::place::MARK;
use plop_core::prelude::*;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// curl 은 "설치" 단추가 부르는 것: 인터넷에서 받는 대신 이 실행 파일을 그 도구의 이름으로 놓는다.
pub const NAMES: [&str; 5] = ["claude", "codex", "agy", "gh", "curl"];
/// 사람이 따로 띄워 둔 개발 서버. 포트 화면에 보이고 정말 꺼 볼 수 있다. 진짜 node 를 가리지 않게 도구 폴더에는 두지 않는다
pub const SERVER: &str = "node";
const SIGNED: &str = ".demo-signed";

/// 불린 도구 하나.
pub struct Tool {
    pub root: PathBuf,
    pub args: Vec<String>,
    pub ko: bool,
    name: &'static str,
    /// 0 이면 맡은 일을 시작한 채 멈춰 있는다
    speed: f64,
}

/// 도구 이름으로 불렸으면 그 도구 노릇을 하고 끝난 값을 준다.
pub fn played(args: &[String]) -> Option<i32> {
    let me = Path::new(args.first()?);
    let name = me.file_stem()?.to_str()?;
    let name = NAMES.into_iter().chain([SERVER]).find(|n| *n == name)?;
    let root = std::env::var_os("PLOP_DATA").map(PathBuf::from).or_else(|| Some(me.parent()?.to_path_buf()))?.parent()?.to_path_buf();
    let mark = parse(&std::fs::read_to_string(root.join(MARK)).ok()?);
    let tool = Tool { name, ko: mark["lang"] != "en", speed: num(&mark["speed"]), root, args: args[1..].to_vec() };
    Some(match name {
        "claude" => claude::main(&tool),
        "codex" => codex::main(&tool),
        "agy" => agy::main(&tool),
        "gh" => gh::main(&tool),
        SERVER => crate::web::stand(tool.ko),
        _ => tool.install(),
    })
}

/// 그 폴더의 계정에 로그인한 것으로 적는다.
pub fn sign(dir: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    std::fs::write(dir.join(SIGNED), "")
}

impl Tool {
    pub fn t(&self, ko: &str, en: &str) -> String {
        if self.ko { ko } else { en }.into()
    }

    pub fn has(&self, word: &str) -> bool {
        self.args.iter().any(|a| a == word)
    }

    pub fn value(&self, name: &str) -> Option<&str> {
        let at = self.args.iter().position(|a| a == name)?;
        self.args.get(at + 1).map(String::as_str)
    }

    /// 사람이 읽을 만한 사이. 빠르기로 줄이고 늘린다.
    pub fn nap(&self, sec: f64) {
        if self.speed > 0.0 {
            std::thread::sleep(Duration::from_secs_f64((sec / self.speed).min(600.0)));
        }
    }

    /// 빠르기 0: 맡은 일은 첫 단계에서 멈춰 있는다. 사진을 찍는 동안 화면이 그대로이게.
    /// 부른 plop 이 먼저 꺼지면 따라 끝난다. 두면 멈춘 채로 컴퓨터에 남는다.
    pub fn hold(&self) {
        if self.speed > 0.0 {
            return;
        }
        let boss = parent();
        while parent() == boss {
            std::thread::sleep(Duration::from_secs(1));
        }
        std::process::exit(1);
    }

    /// 답을 조금씩 흘려보낸다. 빠르기 0 이면 반쯤에서 멈춰 있는다. 글이 자라는 모습을 찍을 수 있게. 일로 넘기는 말은 멈추지 않는다.
    pub fn flow(&self, text: &str, out: impl Fn(&str)) {
        let words: Vec<&str> = text.split_inclusive([' ', '\n']).collect();
        let half = words.len().div_ceil(6);
        for (i, piece) in words.chunks(3).enumerate() {
            if i == half && !text.starts_with(chat::HAND) {
                self.hold();
            }
            out(&piece.concat());
            self.nap(0.12);
        }
    }

    /// 이 도구가 이 일에서 처음인가. 두 번째부터는 아니라고 한다.
    pub fn first(&self, job: i64) -> bool {
        let seen = self.root.join("home").join(".demo-seen");
        let mine = seen.join(format!("{job}-{}", self.name));
        std::fs::create_dir_all(&seen).is_ok() && std::fs::File::create_new(mine).is_ok()
    }

    /// 계정 폴더. 계정을 여럿 두면 plop 이 환경 변수로 바꿔 준다.
    fn home(&self, var: &str, usual: &str) -> PathBuf {
        match std::env::var_os(var).filter(|_| !var.is_empty()) {
            Some(d) => d.into(),
            None => conf::home().join(usual),
        }
    }

    pub fn signed(&self, dir: &Path) -> bool {
        dir.join(SIGNED).exists()
    }

    /// 브라우저 창 대신 몇 초 기다렸다가 로그인한 것으로 한다.
    pub fn login(&self, dir: &Path) -> i32 {
        self.nap(4.0);
        i32::from(sign(dir).is_err())
    }

    fn install(&self) -> i32 {
        let url = self.args.last().cloned().unwrap_or_default();
        let name = match () {
            _ if url.contains("claude") => "claude",
            _ if url.contains("antigravity") => "agy",
            _ => "codex",
        };
        self.nap(3.0);
        let (me, to) = (std::env::current_exe().unwrap_or_default(), self.root.join("bin").join(name));
        println!("ln -sf '{}' '{}'", me.display(), to.display());
        0
    }
}

/// 이 도구를 부른 것의 번호. 윈도우에서는 부른 것이 꺼질 때 함께 끝나게 되어 있어 보지 않는다(core/src/os/proc.rs).
fn parent() -> u32 {
    #[cfg(unix)]
    return std::os::unix::process::parent_id();
    #[cfg(not(unix))]
    0
}

/// 글 하나로 물은 것.
pub enum Asked {
    /// 맡은 일(도구를 쓰며 여러 박자로 한다)
    Work(work::Play),
    /// 흘려보낼 말
    Talk(String),
    /// JSON 하나
    Form(Value),
}

/// 무엇을 묻는 글인지 가려 답을 정한다. schema 를 글로 부탁하는 도구는 글에서 꺼낸다.
pub fn asked(t: &Tool, system: &str, prompt: &str, schema: Option<Value>) -> Asked {
    let schema = schema.or_else(|| prompt.split_once("JSON Schema").and_then(|(_, r)| Some(parse(r.get(r.find('{')?..=r.rfind('}')?)?))));
    let of = |mark: &str| prompt.contains(mark);
    match () {
        _ if of("[검토 맡은 일]") => Asked::Work(work::review(t)),
        _ if of("[맡은 일]") || of("[이어서 시키는 말]") => Asked::Work(work::play(t, prompt)),
        _ if of("[받은 말]\n") => Asked::Talk(verdict::of(prompt, chat::heard(prompt)).unwrap_or_else(|| chat::answer(t, chat::heard(prompt)))),
        _ if of("첫 대꾸를 쓴다") => Asked::Form(verdict::greet(prompt)),
        _ if of("<<<") && of(">>>") && !of("<<<REPORT") && !of("<<<PLAN") => Asked::Form(sort::answer(t, prompt)),
        _ => Asked::Form(forms::answer(t, system, prompt, schema.as_ref())),
    }
}

/// 한 줄 내보낸다. 받는 쪽이 사라졌으면 끝낸다.
pub fn line(v: &Value) {
    let mut out = std::io::stdout().lock();
    if writeln!(out, "{v}").and_then(|_| out.flush()).is_err() {
        std::process::exit(0);
    }
}
