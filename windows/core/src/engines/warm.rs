//! 대화용으로 켜 둔 Claude(server/engines/warm.py, claudewarm.py). 물을 때마다 새로 켜면 켜지는 데만 몇 초가 들고 지난 대화도 다시 읽는다.
//! 그래서 답을 마친 자리를 켜 둔 채 같은 대화의 다음 말을 기다리고, 새 대화가 쓸 빈 자리도 하나 켜 둔다.
//! 자리 하나가 메모리를 몇백 MB 먹어 둘까지만 두고, 몇 분 말이 없으면 모두 끈다. 켜 둔 것에 탈이 나면 한 번 켜고 끝나는 길로 묻는다.
use super::claude_read::Reader;
use super::cli::{pump, tail, Ended};
use super::*;
use crate::app::App;
use crate::os::proc::{self, Proc};
use std::io::{self, Write};
use std::process::{ChildStdin, Command, Stdio};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::time::Instant;

/// 이만큼 말이 없으면 끈다.
const REST: Duration = Duration::from_secs(5 * 60);
/// 하던 대화와 빈 자리 하나.
const MOST: usize = 2;
/// 한 자리가 맡는 차례의 끝. 오래 켜 둔 프로그램에 쌓이는 것을 털어 낸다.
const TURNS: u32 = 60;
/// 이만큼 한 줄도 내지 않으면 고장 난 자리다.
const MUTE: Duration = Duration::from_secs(20);

/// 켜 둔 프로그램 하나 = 대화 하나.
struct Seat {
    /// 켠 모양(인자, 폴더, 계정). 모양이 다른 물음에는 쓰지 않는다
    shape: String,
    /// 맡은 대화. 아직 말한 적 없는 빈 자리면 None
    session: Option<String>,
    proc: Proc,
    to: Sender<String>,
    lines: Receiver<String>,
    err: Receiver<String>,
    turns: u32,
    at: Instant,
}

#[derive(Default)]
pub struct Seats {
    list: Mutex<Vec<Seat>>,
    /// 마지막에 켠 모양. 말마다 모양이 바뀌면 빈 자리를 켜 두어도 쓰지 못한다
    last: Mutex<Option<String>>,
}

/// 한 차례를 어디까지 들었나.
#[derive(Default)]
struct Heard {
    done: bool,
    any: bool,
    late: bool,
}

/// 프로그램이 읽지 않고 있어도 여기서 멈추지 않게 따로 쓴다. 보내는 쪽을 놓으면 입력이 닫힌다.
fn feeder(mut to: ChildStdin) -> Sender<String> {
    let (tx, rx) = channel::<String>();
    std::thread::spawn(move || rx.iter().try_for_each(|l| to.write_all(l.as_bytes()).and_then(|_| to.flush())));
    tx
}

impl Seat {
    fn open(shape: &str, mut cmd: Command, session: Option<&str>) -> io::Result<Seat> {
        cmd.args(["--input-format", "stream-json"]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        if let Some(id) = session {
            cmd.args(["--resume", id]);
        }
        let mut proc = proc::spawn(&mut cmd)?;
        let to = proc.child.stdin.take().map(feeder).ok_or_else(|| io::Error::other("입력 통로가 없어요"))?;
        let (lines, err) = (pump(proc.child.stdout.take()), tail(proc.child.stderr.take()));
        Ok(Seat { shape: shape.into(), session: session.map(String::from), proc, to, lines, err, turns: 0, at: Instant::now() })
    }

    fn alive(&mut self) -> bool {
        matches!(self.proc.child.try_wait(), Ok(None))
    }

    fn turn(&mut self, req: &Req, read: &mut Reader, on: &mut dyn FnMut(Event), stop: &Stop) -> Heard {
        let (start, mut heard) = (Instant::now(), Heard::default());
        let line = json!({"type": "user", "message": {"role": "user", "content": req.prompt}});
        if self.to.send(format!("{line}\n")).is_err() {
            return heard;
        }
        while !heard.done && !heard.late && !stop.is() {
            match self.lines.recv_timeout(Duration::from_millis(300)) {
                Ok(l) => {
                    heard.any = true;
                    heard.done = read.line(&l, on);
                }
                Err(RecvTimeoutError::Disconnected) => break,
                Err(RecvTimeoutError::Timeout) if !heard.any && start.elapsed() > MUTE => break,
                Err(RecvTimeoutError::Timeout) => {}
            }
            heard.late = start.elapsed() > req.limit;
        }
        heard
    }
}

/// 켜 둔 자리에 물어도 되는 것: 흘려 받는 대화.
pub fn fits(req: &Req) -> bool {
    req.role == Role::Talk && req.stream && req.tools != Tools::All && req.schema.is_none()
}

/// 이어 갈 대화면 그 대화의 자리, 새 대화면 빈 자리. 꺼낸 자리는 돌려놓을 때까지 다른 차례가 쓰지 못한다.
fn take(app: &A, shape: &str, session: Option<&str>) -> Option<Seat> {
    let seats = app.of::<Seats>();
    let mut list = seats.list.lock();
    list.retain_mut(Seat::alive);
    let i = list.iter().position(|s| s.shape == shape && s.session.as_deref() == session)?;
    Some(list.swap_remove(i))
}

/// 자리를 (다시) 놓는다. 넘치면 오래 쉰 것부터 끈다.
fn keep(app: &A, seat: Seat) {
    let seats = app.of::<Seats>();
    let mut list = seats.list.lock();
    list.push(seat);
    list.sort_by_key(|s| s.at);
    let over = list.len().saturating_sub(MOST);
    let gone: Vec<Seat> = list.drain(..over).collect();
    drop(list); // 끄는 동안 다른 차례가 자리를 찾을 수 있게
    drop(gone);
}

/// 다음 새 대화가 기다리지 않게 빈 자리를 하나 켜 둔다.
fn prepare(app: &A, shape: &str, cmd: Command) {
    let seats = app.of::<Seats>();
    let was = seats.last.lock().replace(shape.into());
    if was.is_some_and(|w| w != shape) || seats.list.lock().iter().any(|s| s.session.is_none() && s.shape == shape) {
        return;
    }
    let (app, shape) = (app.clone(), shape.to_string());
    App::thread("대화 자리 켜 두기", move || match Seat::open(&shape, cmd, None) {
        Ok(seat) if !app.closing() => keep(&app, seat),
        Ok(_) => {}
        Err(e) => crate::note!("대화 자리를 켜 두지 못했어요: {e}"),
    });
}

/// 켜 둔 자리에 한 차례를 묻는다. 그 자리가 아무 말 없이 끝났으면 None.
pub fn run(app: &A, shape: &str, cmd: &dyn Fn() -> Command, req: &Req, on: &mut dyn FnMut(Event), stop: &Stop) -> Option<Outcome> {
    let session = req.resume.as_deref();
    let mut seat = take(app, shape, session).or_else(|| Seat::open(shape, cmd(), session).ok())?;
    stop.watch(seat.proc.killer());
    let (started, mut read) = (Instant::now(), Reader::new(req));
    let heard = seat.turn(req, &mut read, on, stop);
    stop.unwatch();
    if !heard.done && !heard.late && !stop.is() {
        seat.proc.killer().kill();
        if read.silent() {
            return None;
        }
    }
    let err = if heard.done { String::new() } else { seat.err.recv_timeout(Duration::from_millis(500)).unwrap_or_default() };
    let mut out = read.finish(&Ended { code: 0, err, late: heard.late }, stop.is(), started.elapsed());
    out.usage["duration_ms"] = json!(started.elapsed().as_millis() as i64);
    if out.ok() && seat.turns + 1 < TURNS {
        keep(app, Seat { session: out.session.clone(), turns: seat.turns + 1, at: Instant::now(), ..seat });
        prepare(app, shape, cmd());
    }
    Some(out)
}

/// 오래 쉰 자리를 끈다(엔진 조각이 때마다 부른다).
pub fn tidy(app: &A) {
    let seats = app.of::<Seats>();
    let mut list = seats.list.lock();
    let (stay, gone): (Vec<Seat>, Vec<Seat>) = list.drain(..).partition(|s| s.at.elapsed() < REST);
    *list = stay;
    drop(list);
    drop(gone);
}

/// 모두 끈다. 계정이 바뀌었거나 plop 이 꺼질 때.
pub fn close(app: &A) {
    let gone = std::mem::take(&mut *app.of::<Seats>().list.lock());
    drop(gone);
}

#[cfg(test)]
mod tests {
    use super::super::claude::Claude;
    use super::super::tests::{fake, own_app, room};
    use super::*;

    fn many() -> Claude {
        Claude::new("claude", json!({"bin": fake("claude_many.py")}))
    }

    fn say(app: &A, e: &Claude, cwd: &std::path::Path, text: &str, resume: Option<String>) -> Outcome {
        let req = Req { tools: Tools::Read, stream: true, cwd: cwd.into(), resume, limit: Duration::from_secs(20), ..Req::new(Role::Talk, text) };
        e.run(app, &req, &mut |_| {}, &Stop::default())
    }

    fn seats(app: &A) -> usize {
        app.of::<Seats>().list.lock().len()
    }

    fn who(o: &Outcome) -> String {
        assert!(o.ok(), "{o:?}");
        o.text.split(' ').next().unwrap().to_string()
    }

    #[test]
    fn a_conversation_keeps_its_seat_and_a_new_one_finds_an_empty_seat() {
        let (app, cwd, e) = (own_app(), room("warm"), many());
        let first = say(&app, &e, &cwd, "하나", None);
        let again = say(&app, &e, &cwd, "둘", first.session.clone());
        assert_eq!(who(&first), who(&again));
        assert_eq!((num(&first.usage["cost"]), num(&again.usage["cost"])), (0.5, 0.5));
        assert_ne!(who(&say(&app, &e, &cwd, "셋", None)), who(&first));
        close(&app);
        assert_eq!(seats(&app), 0);
    }

    #[test]
    fn a_seat_that_dies_silently_is_asked_the_cold_way() {
        let (app, cwd, e) = (own_app(), room("warm-die"), many());
        assert_eq!(say(&app, &e, &cwd, "die", None).text, "cold");
        assert_eq!(seats(&app), 0);
    }

    #[test]
    fn a_program_that_answers_once_still_answers_every_time() {
        let (app, cwd, e) = (own_app(), room("warm-once"), Claude::new("claude", json!({"bin": fake("fake_claude.py")})));
        for _ in 0..2 {
            assert_eq!(say(&app, &e, &cwd, "안녕하세요", None).text, "바로 답합니다: 안녕하세요");
        }
        assert!(std::fs::read_to_string(cwd.join("talk.log")).unwrap().starts_with("warm lean"));
        close(&app);
    }
}
