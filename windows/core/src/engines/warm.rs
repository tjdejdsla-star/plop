//! 켜 둔 AI 에 한 차례씩 묻기(server/engines/warm.py). 물을 때마다 새로 켜면 켜지는 데만 몇 초가 들고 지난 대화도 다시 읽는다.
//! 그래서 답을 마친 자리를 켜 둔 채 같은 대화의 다음 말을 기다리고, 새 대화가 쓸 빈 자리도 켜 둔다. 오래 쉰 뒤의 첫 말도 기다리지 않게
//! 대화 조각이 1분마다 그 자리를 살핀다. 한 번 묻고 닫는 나누기는 말이 왔을 때 켜기 시작한 자리로 간다.
//! 자리 하나가 메모리를 몇백 MB 먹어, 남은 메모리를 보고 수를 정한다. 켜 둔 것에 탈이 나면 한 번 켜고 끝나는 길로 묻는다.
use super::cli::{pump, tail, Ended, Next};
use super::*;
use crate::app::App;
use crate::os::proc::{self, Proc};
use std::io::{self, Write};
use std::process::{ChildStdin, Command, Stdio};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::time::Instant;

/// 하던 대화가 이만큼 쉬면 끈다. 대화를 이어 가는 시간(talk/session.rs)과 같다.
const REST: Duration = Duration::from_secs(30 * 60);
/// 쓰지 않은 빈 자리가 이만큼 묵으면 다시 켠다. 그 사이 로그인이나 프로그램이 바뀌었을 수 있다.
const FRESH: Duration = Duration::from_secs(60 * 60);
/// 한 번 묻고 닫을 자리를 이만큼 쓰지 않으면 끈다. 다음 말이 오면 다시 켠다.
const ONCE: Duration = Duration::from_secs(15 * 60);
/// 이만큼 다시 부탁받지 않은 모양의 빈 자리는 이제 쓸 일이 없다(모델이나 지시문이 바뀌었다).
const WANTED: Duration = Duration::from_secs(3 * 60);
/// 말을 받기도 전에 꺼진 모양은 이만큼 다시 켜 보지 않는다.
const BAD: Duration = Duration::from_secs(60 * 60);
/// 한 자리가 맡는 차례의 끝. 오래 켜 둔 프로그램에 쌓이는 것을 털어 낸다.
const TURNS: u32 = 60;
/// 이만큼 한 줄도 내지 않으면 고장 난 자리다.
const MUTE: Duration = Duration::from_secs(20);

/// 켜 둔 AI 를 켜고 말을 거는 법. AI 마다 다르다.
pub struct Way<'a> {
    /// 켠 모양(인자, 폴더, 계정). 모양이 다른 물음에는 쓰지 않는다
    pub shape: String,
    /// 켜는 명령
    pub cmd: &'a dyn Fn() -> Command,
    /// 이어 갈 대화를 알리는 옵션
    pub resume: &'static str,
    /// 한 차례의 말을 그 AI 가 받는 꼴로
    pub say: fn(&str) -> Value,
}

/// 한 차례의 답을 줄마다 읽는 것.
pub trait Hear {
    fn line(&mut self, line: &str, on: &mut dyn FnMut(Event)) -> Next;
    /// 아직 아무 말도 하지 않았나.
    fn silent(&self) -> bool;
    fn finish(self, req: &Req, ended: &Ended, stopped: bool, took: Duration) -> Outcome;
}

/// 켜 둔 프로그램 하나 = 대화 하나.
struct Seat {
    shape: String,
    /// 맡은 대화. 아직 말한 적 없는 빈 자리면 None
    session: Option<String>,
    /// 한 번 묻고 닫을 자리
    once: bool,
    proc: Proc,
    to: Sender<String>,
    lines: Receiver<String>,
    err: Receiver<String>,
    turns: u32,
    at: Instant,
    era: u64,
}

#[derive(Default)]
struct Seats(Mutex<Room>);

#[derive(Default)]
struct Room {
    list: Vec<Seat>,
    /// 모두 끌 때마다 오른다. 그 앞에 켠 자리(앞 계정의 것)는 다시 놓지 않는다
    era: u64,
    /// 빈 자리를 켜 두라고 한 모양과 그때
    wanted: Vec<(String, Instant)>,
    /// 켜자마자 꺼진 모양과 그때
    bad: Vec<(String, Instant)>,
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
    fn open(shape: &str, mut cmd: Command, once: bool, era: u64) -> io::Result<Seat> {
        let mut proc = proc::spawn(cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()))?;
        let to = proc.child.stdin.take().map(feeder).ok_or_else(|| io::Error::other("입력 통로가 없어요"))?;
        let (lines, err) = (pump(proc.child.stdout.take()), tail(proc.child.stderr.take()));
        Ok(Seat { shape: shape.into(), session: None, once, proc, to, lines, err, turns: 0, at: Instant::now(), era })
    }

    /// 아직 말을 받은 적이 없는 자리인가.
    fn fresh(&self) -> bool {
        self.turns == 0 && self.session.is_none()
    }

    fn alive(&mut self) -> bool {
        matches!(self.proc.child.try_wait(), Ok(None))
    }

    /// 더 켜 둘 까닭이 없을 만큼 쉬었나.
    fn stale(&self) -> bool {
        let most = match () {
            _ if self.once => ONCE,
            _ if self.fresh() => FRESH,
            _ => REST,
        };
        self.at.elapsed() > most
    }

    fn turn(&mut self, app: &A, line: &Value, req: &Req, read: &mut impl Hear, on: &mut dyn FnMut(Event), stop: &Stop) -> Heard {
        let (start, mut heard) = (Instant::now(), Heard::default());
        if self.to.send(format!("{line}\n")).is_err() {
            return heard;
        }
        while !heard.done && !heard.late && !stop.is() {
            match self.lines.recv_timeout(Duration::from_millis(300)) {
                Ok(l) => {
                    heard.any = true;
                    heard.done = read.line(&l, on) != Next::More;
                }
                Err(RecvTimeoutError::Disconnected) => break,
                Err(RecvTimeoutError::Timeout) if !heard.any && start.elapsed() > MUTE => break,
                Err(RecvTimeoutError::Timeout) => {}
            }
            heard.late = req.left(app, start).is_none();
        }
        heard
    }
}

impl Room {
    /// 죽었거나 오래 쉰 자리를 뺀다 → 끌 것.
    fn sweep(&mut self) -> Vec<Seat> {
        self.wanted.retain(|w| w.1.elapsed() < WANTED);
        self.bad.retain(|b| b.1.elapsed() < BAD);
        let mut gone = vec![];
        for mut s in std::mem::take(&mut self.list) {
            let (alive, idle) = (s.alive(), s.fresh() && !s.once && !self.wanted.iter().any(|w| w.0 == s.shape));
            if !alive && s.fresh() {
                self.bad.push((s.shape.clone(), Instant::now()));
            }
            if alive && !idle && !s.stale() { &mut self.list } else { &mut gone }.push(s);
        }
        gone
    }

    /// 넘치면 오래 쉰 것부터 뺀다. 새 대화가 쓸 빈 자리는 남기되, 하나만 둘 수 있으면 하던 대화를 지킨다.
    fn trim(&mut self, most: usize) -> Vec<Seat> {
        let last = |s: &Seat| s.fresh() && most > 1;
        self.list.sort_by_key(|s| (s.once, last(s), !s.fresh(), s.at));
        let over = self.list.iter().filter(|s| !s.once).count().saturating_sub(most);
        self.list.drain(..over).collect()
    }

    /// 이 모양의 빈 자리가 있나. 곧 쓸 것이니 새로 켠 것처럼 둔다.
    fn has(&mut self, shape: &str, once: bool) -> bool {
        let found = self.list.iter_mut().find(|s| s.fresh() && s.once == once && s.shape == shape);
        found.map(|s| s.at = if once { Instant::now() } else { s.at }).is_some()
    }
}

/// 켜 둘 대화 자리의 수(빈 자리까지). 메모리가 바닥에 가까우면 0.
pub fn most() -> usize {
    const GB: u64 = 1 << 30;
    if cfg!(test) {
        return 4;
    }
    match crate::os::room() {
        Some((free, total)) if free * 100 < total * 15 => 0,
        Some((free, _)) if free < 4 * GB => 1,
        Some((free, _)) if free >= 8 * GB => 4,
        _ => 2,
    }
}

/// 켜 둔 자리에 물어도 되는 것: 흘려 받는 대화와, 정한 모양으로 답하는 나누기.
pub fn fits(req: &Req) -> bool {
    // 연결을 여는 물음은 그 서버들까지 켜져, 켜 두면 메모리를 쥐고 있다
    let plain = req.tools != Tools::All && req.allow.is_empty() && req.pics.is_empty() && !req.fork;
    plain
        && match req.role {
            Role::Talk => req.stream && req.schema.is_none(),
            Role::Plan => req.light && req.tools == Tools::None && req.schema.is_some() && req.resume.is_none(),
            Role::Work => false,
        }
}

/// 이어 갈 대화면 그 대화의 자리, 새 대화면 빈 자리. 없으면 켠다. 꺼낸 자리는 돌려놓을 때까지 다른 차례가 쓰지 못한다.
/// 한 번 묻고 닫는 것은 미리 켜 둔 자리가 있을 때만 준다: 지금 켜면 한 번 켜고 끝나는 길과 다를 것이 없다.
fn take(app: &A, way: &Way, req: &Req) -> Option<Seat> {
    let once = req.role == Role::Plan;
    let seats = app.of::<Seats>();
    let mut room = seats.0.lock();
    room.list.retain_mut(Seat::alive);
    if let Some(i) = room.list.iter().position(|s| s.shape == way.shape && s.once == once && s.session == req.resume) {
        return Some(room.list.swap_remove(i));
    }
    let era = room.era;
    drop(room);
    if once {
        return None;
    }
    let mut cmd = (way.cmd)();
    cmd.args(req.resume.iter().flat_map(|id| [way.resume, id]));
    Seat::open(&way.shape, cmd, false, era).ok().map(|s| Seat { session: req.resume.clone(), ..s })
}

/// 자리를 (다시) 놓는다.
fn keep(app: &A, seat: Seat) {
    let seats = app.of::<Seats>();
    let mut room = seats.0.lock();
    if seat.era != room.era || app.closing() {
        return;
    }
    room.list.push(seat);
    let gone = room.trim(most().max(1));
    drop(room); // 끄는 동안 다른 차례가 자리를 찾을 수 있게
    drop(gone);
}

/// 이 모양의 빈 자리가 없으면 뒤에서 하나 켠다.
fn spare(app: &A, shape: &str, cmd: Command, once: bool) {
    let (seats, most) = (app.of::<Seats>(), most());
    let mut room = seats.0.lock();
    // 메모리가 빠듯하면 하던 대화를 지킨다
    let tight = most < 2 && (once || most == 0 || room.list.iter().any(|s| !s.once));
    if tight || room.has(shape, once) || room.bad.iter().any(|b| b.0 == shape) {
        return;
    }
    let (app, shape, era) = (app.clone(), shape.to_string(), room.era);
    App::thread("자리 켜 두기", move || match Seat::open(&shape, cmd, once, era) {
        Ok(seat) => keep(&app, seat),
        Err(e) => crate::note!("AI를 미리 켜 두지 못했어요: {e}"),
    });
}

/// 곧 이런 물음이 온다: 기다리지 않게 빈 자리를 켜 둔다. 다시 부탁받지 않으면 몇 분 뒤에 끈다.
pub fn ready(app: &A, way: &Way, req: &Req) {
    let once = req.role == Role::Plan;
    if !once {
        let seats = app.of::<Seats>();
        let mut room = seats.0.lock();
        room.wanted.retain(|w| w.0 != way.shape);
        room.wanted.push((way.shape.clone(), Instant::now()));
    }
    spare(app, &way.shape, (way.cmd)(), once);
}

/// 켜 둔 자리에 한 차례를 묻는다. 그 자리가 아무 말 없이 끝났거나, 물을 자리가 없으면 None.
pub fn run(app: &A, way: &Way, req: &Req, mut read: impl Hear, on: &mut dyn FnMut(Event), stop: &Stop) -> Option<Outcome> {
    let mut seat = take(app, way, req)?;
    stop.watch(seat.proc.killer());
    let started = Instant::now();
    let heard = seat.turn(app, &(way.say)(&req.prompt), req, &mut read, on, stop);
    stop.unwatch();
    if !heard.done && !heard.late && !stop.is() {
        seat.proc.killer().kill();
        if read.silent() {
            return None;
        }
    }
    let err = if heard.done { String::new() } else { seat.err.recv_timeout(Duration::from_millis(500)).unwrap_or_default() };
    let mut out = read.finish(req, &Ended { code: 0, err, late: heard.late }, stop.is(), started.elapsed());
    out.usage["duration_ms"] = json!(started.elapsed().as_millis() as i64); // 알려 주는 값은 켜 둔 동안 더해진 것일 수 있다
    out.session = out.session.or(seat.session.take()); // 대화 번호를 처음 한 번만 알려 주는 AI 도 있다
    if out.ok() && !seat.once && out.session.is_some() && seat.turns + 1 < TURNS && most() > 0 {
        keep(app, Seat { session: out.session.clone(), turns: seat.turns + 1, at: Instant::now(), ..seat });
        if app.of::<Seats>().0.lock().wanted.iter().any(|w| w.0 == way.shape) {
            spare(app, &way.shape, (way.cmd)(), false);
        }
    }
    Some(out)
}

/// 오래 쉰 자리를 끈다(엔진 조각이 1분마다 부른다). 메모리가 바닥에 가까우면 모두 끈다.
pub fn tidy(app: &A) {
    let (seats, most) = (app.of::<Seats>(), most());
    let mut room = seats.0.lock();
    let mut gone = room.sweep();
    if most == 0 {
        gone.append(&mut room.list);
    }
    drop(room);
    drop(gone);
}

/// 모두 끈다. 계정이 바뀌었거나 plop 이 꺼질 때.
pub fn close(app: &A) {
    let seats = app.of::<Seats>();
    let mut room = seats.0.lock();
    let gone = std::mem::take(&mut *room);
    room.era = gone.era + 1;
    drop(room);
    drop(gone);
}

#[cfg(test)]
mod tests {
    use super::super::agy::Agy;
    use super::super::claude::Claude;
    use super::super::tests::{fake, own_app, room};
    use super::*;
    use std::path::Path;

    fn many() -> Claude {
        Claude::new("claude", json!({"bin": fake("claude_many.py")}))
    }

    fn gemini() -> Agy {
        Agy::new("gemini", json!({"bin": fake("agy_many.py")}))
    }

    fn talk(cwd: &Path, text: &str, resume: Option<String>) -> Req {
        Req { tools: Tools::Read, stream: true, cwd: cwd.into(), resume, limit: Duration::from_secs(20), ..Req::new(Role::Talk, text) }
    }

    fn plan(cwd: &Path, text: &str) -> Req {
        Req { schema: Some(json!({"type": "object"})), light: true, cwd: cwd.into(), limit: Duration::from_secs(20), ..Req::new(Role::Plan, text) }
    }

    fn put(app: &A, e: &dyn Engine, req: &Req) -> Outcome {
        e.run(app, req, &mut |_| {}, &Stop::default())
    }

    fn say(app: &A, e: &dyn Engine, cwd: &Path, text: &str, resume: Option<String>) -> Outcome {
        put(app, e, &talk(cwd, text, resume))
    }

    fn seats(app: &A) -> usize {
        app.of::<Seats>().0.lock().list.len()
    }

    /// 뒤에서 켜는 자리가 이만큼 놓일 때까지.
    fn until(app: &A, n: usize) {
        let start = Instant::now();
        while seats(app) != n {
            assert!(start.elapsed() < Duration::from_secs(10), "자리 {}, 바라는 것 {n}", seats(app));
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn who(o: &Outcome) -> String {
        assert!(o.ok(), "{o:?}");
        o.text.split(' ').next().unwrap().to_string()
    }

    fn pid(app: &A) -> String {
        app.of::<Seats>().0.lock().list.iter().find(|s| s.fresh()).unwrap().proc.child.id().to_string()
    }

    #[test]
    fn a_conversation_keeps_its_seat() {
        for (name, e) in [("warm-claude", &many() as &dyn Engine), ("warm-gemini", &gemini())] {
            let (app, cwd) = (own_app(), room(name));
            let first = say(&app, e, &cwd, "하나", None);
            let again = say(&app, e, &cwd, "둘", first.session.clone());
            assert_eq!((who(&first), &first.session), (who(&again), &again.session));
            // 합으로 오는 값에서 이번 몫만 남는다
            for k in ["cost", "input_tokens", "output_tokens"] {
                assert_eq!(first.usage[k], again.usage[k], "{name} {k}");
            }
            assert_ne!(who(&say(&app, e, &cwd, "셋", None)), who(&first));
            close(&app);
            assert_eq!(seats(&app), 0);
        }
    }

    #[test]
    fn a_seat_made_ready_answers_the_first_words() {
        if cfg!(windows) {
            return; // 가짜를 감싼 .cmd 의 번호는 답에 적힌 번호와 다르다
        }
        for (name, e) in [("ready-claude", &many() as &dyn Engine), ("ready-gemini", &gemini())] {
            let (app, cwd) = (own_app(), room(name));
            let blank = talk(&cwd, "", None);
            for _ in 0..2 {
                e.ready(&app, &blank);
                until(&app, 1);
            }
            let ours = pid(&app);
            assert_eq!(who(&say(&app, e, &cwd, "하나", None)), ours);
            until(&app, 2); // 그 대화의 자리와, 다음 새 대화가 쓸 자리
            assert_ne!(pid(&app), ours);
            // 끈 뒤에는, 켜는 중이던 빈 자리도 놓이지 않는다
            e.ready(&app, &talk(&room("ready-other"), "", None));
            close(&app);
            std::thread::sleep(Duration::from_millis(300));
            assert_eq!(seats(&app), 0);
        }
    }

    #[test]
    fn a_plan_is_asked_once_of_a_seat_made_ready() {
        for (name, e) in [("plan-claude", &many() as &dyn Engine), ("plan-gemini", &gemini())] {
            let (app, cwd) = (own_app(), room(name));
            assert_eq!(put(&app, e, &plan(&cwd, "하나")).data, Some(json!({"by": "cold"})), "{name}");
            e.ready(&app, &plan(&cwd, ""));
            until(&app, 1);
            assert_ne!(put(&app, e, &plan(&cwd, "둘")).data.unwrap()["by"], "cold", "{name}");
            assert_eq!(seats(&app), 0);
        }
    }

    #[test]
    fn seats_nobody_uses_are_closed() {
        let (app, cwd, e) = (own_app(), room("warm-idle"), many());
        e.ready(&app, &talk(&cwd, "", None));
        until(&app, 1);
        assert!(say(&app, &e, &cwd, "하나", None).ok());
        until(&app, 2);
        tidy(&app);
        assert_eq!(seats(&app), 2);
        let back = |sec: Duration| Instant::now().checked_sub(sec + Duration::from_secs(60)).unwrap();
        // 이제 이 모양을 바라지 않으면 빈 자리만 끈다
        app.of::<Seats>().0.lock().wanted.iter_mut().for_each(|w| w.1 = back(WANTED));
        tidy(&app);
        assert_eq!(seats(&app), 1);
        app.of::<Seats>().0.lock().list.iter_mut().for_each(|s| s.at = back(REST));
        tidy(&app);
        assert_eq!(seats(&app), 0);
    }

    #[test]
    fn a_new_seat_pushes_out_the_conversation_that_rested_longest() {
        let (app, cwd, e) = (own_app(), room("warm-many"), many());
        let mut talks = vec![];
        for n in 0..5 {
            talks.push(say(&app, &e, &cwd, &n.to_string(), None));
        }
        assert_eq!(seats(&app), 4);
        let ask = |i: usize| who(&say(&app, &e, &cwd, "또", talks[i].session.clone()));
        assert_eq!(ask(4), who(&talks[4]));
        assert_ne!(ask(0), who(&talks[0])); // 자리는 꺼졌지만 대화는 이어진다
    }

    #[test]
    fn a_program_that_dies_at_once_is_not_started_again_and_again() {
        let (app, cwd) = (own_app(), room("warm-bad"));
        let e = Claude::new("claude", json!({"bin": fake("claude_echo.py")}));
        let blank = talk(&cwd, "", None);
        app.of::<Seats>().0.lock().bad.push(("다른 모양".into(), Instant::now()));
        e.ready(&app, &blank);
        until(&app, 1);
        app.of::<Seats>().0.lock().list[0].proc.killer().kill();
        let start = Instant::now();
        while seats(&app) > 0 && start.elapsed() < Duration::from_secs(5) {
            std::thread::sleep(Duration::from_millis(20));
            tidy(&app);
        }
        e.ready(&app, &blank);
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!((seats(&app), app.of::<Seats>().0.lock().bad.len()), (0, 2));
    }

    #[test]
    fn a_seat_that_dies_silently_is_asked_the_cold_way() {
        for (name, e) in [("die-claude", &many() as &dyn Engine), ("die-gemini", &gemini())] {
            let (app, cwd) = (own_app(), room(name));
            assert_eq!(say(&app, e, &cwd, "die", None).text, "cold", "{name}");
            assert_eq!(seats(&app), 0);
        }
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
