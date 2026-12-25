//! 스스로 도구를 갖지 못한 모델에게 쥐여 주는 도구(server/engines/toolbox.py): 폴더 보기, 읽기, 찾기, 쓰기, 명령.
//! 작업 폴더 안을 읽는 것 말고는 모두 plop 의 허용 규칙(permissions::ask)을 거친다. 이름은 Claude 의 도구 이름으로 묻는다.
use super::{cage, cli, Req, Stop, Tools};
use crate::app::A;
use crate::paths;
use crate::permissions::{self, Call};
use crate::util::*;
use regex::Regex;
use serde_json::{json, Value};
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use std::sync::LazyLock;
use std::time::Duration;

const MAX_READ: usize = 60_000;
const MAX_OUT: usize = 12_000;
const MAX_HITS: usize = 80;
const COMMAND: Duration = Duration::from_secs(600);
/// 열쇠가 들었을 파일. 작업 폴더 안에 있어도 읽지 않는다.
static SECRET: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\.env|secret|credential|\.key\b|\.pem\b|oauth|token|id_rsa|id_ed25519|\.ssh|keychain|password|passwd|\.netrc|\.aws|\.gnupg|\.gemini")
        .unwrap()
});

pub struct Toolbox<'a> {
    app: &'a A,
    req: &'a Req,
    stop: &'a Stop,
    root: PathBuf,
}

/// 도구가 한 일의 결과. 안 됐으면 AI 가 읽을 까닭.
type Done = Result<String, String>;

/// .. 을 풀어 온전한 자리로. 없는 파일도 풀 수 있게 글로만 센다.
fn tidy(p: &Path) -> PathBuf {
    p.components().fold(PathBuf::new(), |mut out, c| {
        match c {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            c => out.push(c),
        }
        out
    })
}

/// 바로가기를 푼 진짜 자리. 아직 없는 파일이면 있는 데까지만 푼다.
fn real(p: &Path) -> PathBuf {
    match (p.canonicalize(), p.parent(), p.file_name()) {
        (Ok(r), ..) => r,
        (_, Some(dir), Some(name)) => real(dir).join(name),
        _ => p.to_path_buf(),
    }
}

impl<'a> Toolbox<'a> {
    pub fn new(app: &'a A, req: &'a Req, stop: &'a Stop) -> Toolbox<'a> {
        Toolbox { app, req, stop, root: tidy(&req.cwd) }
    }

    /// 모델에게 알려 줄 도구 목록(OpenAI 함수 꼴).
    pub fn specs(&self) -> Value {
        let tool = |name: &str, about: &str, props: Value, need: &[&str]| json!({"type": "function", "function": {"name": name, "description": about, "parameters": {"type": "object", "properties": props, "required": need}}});
        let text = json!({"type": "string"});
        let mut out = vec![
            tool(
                "list_dir",
                "폴더 안의 파일과 폴더 이름을 본다.",
                json!({"path": {"type": "string", "description": "작업 폴더 기준 경로. 비우면 작업 폴더"}}),
                &[],
            ),
            tool(
                "read_file",
                "글 파일을 읽는다.",
                json!({"path": text, "offset": {"type": "integer", "description": "시작 줄(0부터)"}, "limit": {"type": "integer", "description": "읽을 줄 수"}}),
                &["path"],
            ),
            tool("search_text", "폴더 안의 글 파일에서 낱말(정규식)을 찾는다.", json!({"pattern": text, "path": text}), &["pattern"]),
        ];
        if self.req.tools == Tools::All {
            let shell = if cfg!(windows) {
                "PowerShell 명령을 실행한다. 지우는 명령은 쓸 수 없다."
            } else {
                "터미널 명령을 실행한다. 지우는 명령은 쓸 수 없다."
            };
            out.push(tool("write_file", "파일을 새로 쓰거나 덮어쓴다. 폴더가 없으면 만든다.", json!({"path": text, "content": text}), &["path", "content"]));
            out.push(tool(
                "run_command",
                shell,
                json!({"command": text, "description": {"type": "string", "description": "무엇을 하는 명령인지 쉬운 말로"}}),
                &["command"],
            ));
        }
        json!(out)
    }

    pub fn call(&self, name: &str, args: &Value) -> Done {
        let all = self.req.tools == Tools::All;
        match name {
            "list_dir" => self.list(&args["path"]),
            "read_file" => self.read(args),
            "search_text" => self.search(st(&args["pattern"]), &args["path"]),
            "write_file" if all => self.write(&args["path"], st(&args["content"])),
            "run_command" if all => self.command(st(&args["command"]).trim(), &args["description"]),
            _ => Err(format!("그런 도구는 없습니다: {name}")),
        }
    }

    fn place(&self, p: &Value) -> PathBuf {
        let given = match st(p) {
            "" => PathBuf::from("."),
            p => p.strip_prefix("~/").map(|rest| crate::conf::home().join(rest)).unwrap_or_else(|| PathBuf::from(p)),
        };
        tidy(&self.root.join(given))
    }

    fn may(&self, tool: &str, input: Value) -> Result<(), String> {
        permissions::ask(self.app, &Call { job: self.req.job, tool, input: &input, id: "" })
    }

    fn may_read(&self, path: &Path) -> Result<(), String> {
        let ask = || self.may("Read", json!({"file_path": path}));
        let open = |p: &Path| if SECRET.is_match(&p.to_string_lossy()) { Err("비밀 파일로 보여서 읽지 않습니다.") } else { Ok(()) };
        open(path)?;
        // 다른 컴퓨터의 나눔은 들여다보기만 해도 로그인 값이 가므로 디스크에 묻기 앞에 허락부터 받는다
        if paths::away(&path.to_string_lossy()) {
            return ask();
        }
        // 바로 가기와 윈도우의 짧은 이름(ENV~1)은 가리키는 파일의 이름으로도 본다
        let at = real(path);
        open(&at)?;
        // plop 의 자료(설정, 기록)는 작업 폴더 안에 있어도 그냥 읽지 않는다
        if at.starts_with(real(&self.root)) && !at.starts_with(real(&crate::conf::data())) {
            return Ok(());
        }
        ask()
    }

    fn list(&self, p: &Value) -> Done {
        let path = self.place(p);
        self.may_read(&path)?;
        let mut names: Vec<String> = std::fs::read_dir(&path)
            .map_err(|e| format!("폴더를 볼 수 없습니다: {e}"))?
            .flatten()
            .map(|e| format!("{}{}", e.file_name().to_string_lossy(), if e.path().is_dir() { "/" } else { "" }))
            .collect();
        names.sort();
        names.truncate(400);
        Ok(if names.is_empty() { "(비어 있음)".into() } else { names.join("\n") })
    }

    fn read(&self, args: &Value) -> Done {
        let path = self.place(&args["path"]);
        self.may_read(&path)?;
        let raw = std::fs::read(&path).map_err(|e| format!("읽을 수 없습니다: {e}"))?;
        if raw.iter().take(4096).any(|b| *b == 0) {
            return Err("글 파일이 아니라서 읽지 않았습니다.".into());
        }
        let count = Some(int(&args["limit"])).filter(|n| *n > 0).unwrap_or(i64::MAX) as usize;
        let text = crate::os::proc::decode(&raw);
        let part = text.lines().skip(int(&args["offset"]).max(0) as usize).take(count).collect::<Vec<_>>().join("\n");
        Ok(if part.chars().count() > MAX_READ { format!("{}\n...(뒤는 잘림. offset 으로 이어 읽기)", head(&part, MAX_READ)) } else { part })
    }

    fn search(&self, pattern: &str, p: &Value) -> Done {
        let root = self.place(p);
        self.may_read(&root)?;
        let want = Regex::new(&format!("(?i){pattern}")).map_err(|_| "정규식이 틀렸습니다.".to_string())?;
        let mut hits = vec![];
        let mut todo = vec![root];
        while let Some(path) = todo.pop() {
            if path.is_dir() {
                let inside = std::fs::read_dir(&path).into_iter().flatten().flatten().map(|e| e.path());
                todo.extend(inside.filter(|p| {
                    let name = p.file_name().unwrap_or_default().to_string_lossy();
                    !name.starts_with('.') && !["node_modules", "__pycache__", "target"].contains(&name.as_ref()) && !p.is_symlink()
                }));
            } else if !SECRET.is_match(&path.to_string_lossy()) && path.metadata().is_ok_and(|m| m.len() < 2 << 20) {
                let Ok(text) = std::fs::read_to_string(&path) else { continue };
                let name = path.strip_prefix(&self.root).unwrap_or(&path).display().to_string();
                hits.extend(text.lines().enumerate().filter(|(_, l)| want.is_match(l)).map(|(i, l)| format!("{name}:{}: {}", i + 1, head(l.trim(), 200))));
            }
            if hits.len() >= MAX_HITS || self.stop.is() {
                hits.truncate(MAX_HITS);
                return Ok(format!("{}\n...(더 있음)", hits.join("\n")));
            }
        }
        Ok(if hits.is_empty() { "찾지 못했습니다.".into() } else { hits.join("\n") })
    }

    fn write(&self, p: &Value, content: &str) -> Done {
        let path = self.place(p);
        self.may("Write", json!({"file_path": path, "content": content}))?;
        write_file(&path, content.as_bytes()).map_err(|e| format!("저장하지 못했습니다: {e}"))?;
        Ok(format!("저장했습니다: {}", path.strip_prefix(&self.root).unwrap_or(&path).display()))
    }

    fn command(&self, command: &str, about: &Value) -> Done {
        if command.is_empty() {
            return Err("명령이 비어 있습니다.".into());
        }
        self.may(if cfg!(windows) { "PowerShell" } else { "Bash" }, json!({"command": command, "description": about, "cwd": self.root}))?;
        let mut cmd = if cfg!(windows) {
            let mut c = Command::new("powershell.exe");
            c.args(["-NoProfile", "-NonInteractive", "-Command", &format!("[Console]::OutputEncoding=[Text.Encoding]::UTF8; {command}")]);
            c
        } else {
            let mut c = Command::new("/bin/sh");
            c.args(["-c", command]);
            c
        };
        let mut lines = vec![];
        cmd.current_dir(&self.root);
        let ended = cli::run(&mut cage::wrap(cmd, self.req, &self.root), "", &|t| t.elapsed() > COMMAND, self.stop, &mut |l| {
            lines.push(l.to_string());
            cli::Next::More
        })
        .map_err(|e| format!("명령을 실행하지 못했습니다: {e}"))?;
        if ended.late {
            return Err("명령이 너무 오래 걸려 멈췄습니다.".into());
        }
        let all = format!("{}\n{}", lines.join("\n"), ended.err);
        let skip = all.chars().count().saturating_sub(MAX_OUT);
        Ok(format!("(끝남, 코드 {})\n{}", ended.code, all.chars().skip(skip).collect::<String>().trim()))
    }
}
