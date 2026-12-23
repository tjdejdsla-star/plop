//! 열린 터미널 하나: 껍데기가 도는 화면(pty)과 나온 글, 목록에 보일 것.
//! 보는 창이 없어도 껍데기는 살아 있고, plop 을 껐다 켜면 글만 남는다.
use super::shell::Shell;
use super::tape::Tape;
use crate::app::{App, A};
use crate::guard::Humans;
use crate::os::pty::{self, Opened, Pty};
use crate::util::*;
use parking_lot::{Condvar, Mutex};
use portable_pty::Child;
use serde_json::{json, Value};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::time::{Duration, Instant, UNIX_EPOCH};
use tokio::sync::Notify;

/// 껍데기가 끝난 뒤 남은 글이 다 나오기를 기다리는 최대.
const LAST_WORDS: Duration = Duration::from_secs(2);
/// 켜지면서 묻는 말은 이 안에 온다. 그 뒤로는 안에서 도는 프로그램의 글이다.
const GREETING: u64 = 4096;
/// 크기가 바뀐 자리는 이만큼까지만 기억한다.
const SIZES: usize = 200;

pub struct Term {
    pub id: String,
    pub cwd: PathBuf,
    /// 화면이 연 자리(thread:3, project:가게)
    pub place: String,
    pty: Option<Pty>,
    book: Mutex<Book>,
    /// 새 글이 왔거나 끝났다: 기다리는 요청과 웹소켓에 알린다
    more: Condvar,
    pub news: Notify,
}

struct Book {
    tape: Tape,
    /// 어느 자리부터 몇 칸 몇 줄로 적혔나. 다른 크기로 다시 읽으면 줄이 어긋난다
    sizes: Vec<(u64, u16, u16)>,
    title: String,
    shell: String,
    started: f64,
    last: f64,
    alive: bool,
    /// 끝난 번호. plop 이 다시 켜져 끝났으면 "restart"
    exit: Value,
    /// 안에서 도는 AI: done, waiting
    ai: String,
}

pub struct Want {
    pub place: String,
    pub cwd: PathBuf,
    pub title: String,
    pub size: (u16, u16),
    pub shell: Shell,
    pub env: Vec<(String, String)>,
    /// 열자마자 칠 명령
    pub run: String,
}

fn paper(id: &str) -> PathBuf {
    super::dir().join(format!("{id}.json"))
}

pub fn open(app: &A, id: String, want: Want) -> std::io::Result<Arc<Term>> {
    let mut cmd = want.shell.command(&want.cwd);
    cmd.env_remove("PLOP_INSIDE"); // 사람이 쓰는 터미널이다. 그 안의 AI 를 plop 의 일로 보지 않는다
    for (k, v) in crate::proxy::lent() {
        cmd.env(k, v);
    }
    for (k, v) in &want.env {
        cmd.env(k, v);
    }
    let tape = Tape::open(&super::record(&id), 0)?;
    let Opened { pty, from, child } = pty::open(cmd, want.size.0, want.size.1)?;
    app.of::<Humans>().add(pty.pid);
    let at = now();
    let sizes = vec![(0, want.size.0, want.size.1)];
    let book = Book { tape, sizes, title: want.title, shell: want.shell.name, started: at, last: at, alive: true, exit: Value::Null, ai: String::new() };
    let t = Arc::new(Term { id, cwd: want.cwd, place: want.place, pty: Some(pty), book: Mutex::new(book), more: Condvar::new(), news: Notify::new() });
    t.save();
    let (over, drained) = channel();
    let ear = t.clone();
    App::thread("터미널 읽기", move || {
        ear.listen(from);
        drop(over);
    });
    if !want.run.trim().is_empty() {
        let typist = t.clone();
        App::thread("터미널의 첫 명령", move || super::first::run(&typist, want.run.trim()));
    }
    let (app, keeper) = (app.clone(), t.clone());
    App::thread("터미널", move || keeper.outlive(&app, child, &drained));
    Ok(t)
}

impl Term {
    /// 지난번에 열었던 것. 껍데기는 plop 과 함께 끝났고 글만 남았다.
    pub fn old(path: &Path) -> Option<(Term, bool)> {
        let v = parse(&std::fs::read_to_string(path).ok()?);
        let id = path.file_stem()?.to_str()?.to_string();
        let tape = Tape::open(&super::record(&id), int(&v["base"]).max(0) as u64).ok()?;
        let cut = v["alive"] == true;
        // 도는 동안에는 때를 적지 않는다. 마지막으로 글이 나온 때는 기록 파일이 안다
        let spoke = || std::fs::metadata(super::record(&id)).and_then(|m| m.modified()).ok()?.duration_since(UNIX_EPOCH).ok().map(|d| d.as_secs_f64());
        let text = |k: &str| st(&v[k]).to_string();
        let book = Book {
            tape,
            sizes: serde_json::from_value(v["sizes"].clone()).unwrap_or_default(),
            title: text("title"),
            shell: text("shell"),
            started: num(&v["started"]),
            last: Some(cut).filter(|c| *c).and_then(|_| spoke()).unwrap_or_else(|| num(&v["last"])),
            alive: false,
            exit: if cut { json!("restart") } else { v["exit"].clone() },
            ai: String::new(),
        };
        let t = Term { id, cwd: text("cwd").into(), place: text("where"), pty: None, book: Mutex::new(book), more: Condvar::new(), news: Notify::new() };
        Some((t, cut))
    }

    pub fn save(&self) {
        let mut v = self.view();
        {
            let b = self.book.lock();
            (v["base"], v["sizes"]) = (json!(b.tape.base), json!(b.sizes));
        }
        v["pid"] = json!(self.pid());
        if let Err(e) = write_file(&paper(&self.id), v.to_string().as_bytes()) {
            crate::note!("터미널 기록을 적지 못했어요: {e}");
        }
    }

    /// 남긴 글을 지운다.
    pub fn forget(&self) {
        for f in [paper(&self.id), super::record(&self.id)] {
            let _ = std::fs::remove_file(f);
        }
    }

    /// 목록에 보일 한 줄.
    pub fn view(&self) -> Value {
        let b = self.book.lock();
        json!({"id": self.id, "title": b.title, "where": self.place, "cwd": self.cwd.to_string_lossy(), "shell": b.shell, "alive": b.alive,
            "exit": b.exit, "started": b.started, "last": b.last, "ai": b.ai, "size": b.tape.end})
    }

    /// 이 터미널에서 띄운 프로그램인가.
    pub fn holds(&self, pid: u32) -> bool {
        self.alive() && self.pty.as_ref().is_some_and(|p| p.holds(pid))
    }

    pub fn pid(&self) -> Option<u32> {
        self.pty.as_ref().map(|p| p.pid)
    }

    pub fn alive(&self) -> bool {
        self.book.lock().alive
    }

    pub fn last(&self) -> f64 {
        self.book.lock().last
    }

    pub fn title(&self) -> String {
        self.book.lock().title.clone()
    }

    pub fn rename(&self, title: &str) {
        self.book.lock().title = title.into();
        self.save();
    }

    pub fn set_ai(&self, state: &str) {
        let mut b = self.book.lock();
        b.ai = state.into();
        b.last = now();
    }

    // ---------------------------------------------------------------- 글
    /// since 부터의 글과 그 글이 적힌 크기. 뒤에서부터 세려면 음수로 준다. 처음부터 읽을 때는 크기가 바뀐 자리에서 끊어서 준다.
    pub fn read(&self, since: i64) -> Value {
        let mut b = self.book.lock();
        let from = if since < 0 { b.tape.end.saturating_sub(since.unsigned_abs()) } else { since as u64 }.max(b.tape.base);
        let at = b.sizes.iter().rposition(|s| s.0 <= from).unwrap_or(0);
        let (size, until) = (b.sizes.get(at).copied(), b.sizes.get(at + 1).filter(|_| since >= 0).map_or(u64::MAX, |s| s.0));
        let (mut data, mut next) = b.tape.read(from, until);
        if data.is_empty() && until < b.tape.end {
            (data, next) = b.tape.read(from, u64::MAX); // 글자 가운데서 크기가 바뀌었다
        }
        json!({"data": data, "next": next, "end": b.tape.end, "cols": size.map(|s| s.1), "rows": size.map(|s| s.2),
            "alive": b.alive, "exit": b.exit, "base": b.tape.base})
    }

    /// since 뒤에 새 글이 오거나 끝날 때까지 기다린다.
    pub fn wait(&self, since: i64, limit: Duration) {
        let end = Instant::now() + limit;
        let mut b = self.book.lock();
        while since >= 0 && b.alive && b.tape.end <= (since as u64).max(b.tape.base) {
            if self.more.wait_until(&mut b, end).timed_out() {
                break;
            }
        }
    }

    fn heard(&self, raw: &[u8]) {
        let mut b = self.book.lock();
        if b.tape.add(raw).is_err() {
            return; // 디스크가 가득 찼다. 껍데기는 계속 돌게 둔다
        }
        b.last = now();
        if let Some(p) = self.pty.as_ref().filter(|p| p.greeting()) {
            p.greet(&b.tape.read(0, u64::MAX).0, b.tape.end > GREETING);
        }
        drop(b);
        self.tell();
    }

    fn tell(&self) {
        self.more.notify_all();
        self.news.notify_waiters();
    }

    fn listen(&self, mut from: Box<dyn Read + Send>) {
        let mut buf = vec![0u8; 32 << 10];
        loop {
            match from.read(&mut buf) {
                Ok(0) => return,
                Ok(n) => self.heard(&buf[..n]),
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                Err(_) => return,
            }
        }
    }

    // ---------------------------------------------------------------- 하는 일
    pub fn write(&self, text: &str) -> Result<(), String> {
        let Some(p) = self.pty.as_ref().filter(|_| self.alive()) else { return Err("끝난 터미널이에요.".into()) };
        p.write(text.as_bytes()).map_err(|_| "끝난 터미널이에요.".into())
    }

    pub fn resize(&self, cols: u16, rows: u16) {
        let Some(p) = &self.pty else { return };
        let mut b = self.book.lock();
        let end = b.tape.end;
        if b.sizes.last().is_some_and(|s| (s.1, s.2) == (cols, rows)) {
            return;
        }
        b.sizes.retain(|s| s.0 != end); // 끄는 동안의 크기로는 아무것도 적히지 않았다
        b.sizes.push((end, cols, rows));
        if b.sizes.len() > SIZES {
            b.sizes.remove(0);
        }
        p.resize(cols, rows);
    }

    /// 안에서 돌던 것까지 끝낸다. 끝난 것이 목록에 보일 때까지 잠깐 기다린다.
    pub fn close(&self) {
        let Some(p) = self.pty.as_ref().filter(|_| self.alive()) else { return };
        p.kill();
        let end = Instant::now() + LAST_WORDS * 2;
        let mut b = self.book.lock();
        while b.alive && !self.more.wait_until(&mut b, end).timed_out() {}
    }

    /// 껍데기가 끝나기를 기다렸다가 화면을 닫고 끝난 것으로 적는다.
    /// 윈도우에서는 화면(ConPTY)을 닫아야 읽는 쪽이 끝을 보고, 닫으면 아직 그리지 않은 글이 버려진다.
    fn outlive(&self, app: &A, mut child: Box<dyn Child + Send + Sync>, drained: &Receiver<()>) {
        let code = child.wait().ok().map(|s| s.exit_code());
        let Some(p) = &self.pty else { return };
        let end = Instant::now() + LAST_WORDS;
        loop {
            let was = self.book.lock().tape.end;
            std::thread::sleep(Duration::from_millis(80));
            if self.book.lock().tape.end == was || Instant::now() > end {
                break;
            }
        }
        p.close();
        let _ = drained.recv_timeout(LAST_WORDS); // 다 읽었으면 보내는 쪽이 사라져 바로 돌아온다
        p.kill();
        app.of::<Humans>().remove(p.pid);
        {
            let mut b = self.book.lock();
            (b.alive, b.exit, b.last) = (false, json!(code), now());
        }
        self.save();
        self.tell();
    }
}
