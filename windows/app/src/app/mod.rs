//! 켜고 끄는 차례.
//!
//! ```text
//! plop.exe                창까지 켠다
//! plop.exe --tray         트레이만(PC 를 켤 때)
//! plop.exe --line         한 줄 보내기
//! plop.exe --open=ask:12  그 자리로 창을 연다
//! plop.exe --quit         켜져 있는 plop 을 끝내고 기다린다(설치 파일이 부른다)
//! plop.exe --forget       맡겨 둔 열쇠를 모두 지운다(자료까지 지울 때 설치 파일이 부른다)
//! ```
//! 이미 켜져 있으면 그 plop 에게 넘기고 끝난다.
mod answer;
mod bead;
mod boot;
mod door;
mod drop;
mod keys;
mod line;
mod look;
mod manner;
mod mark;
mod menu;
mod once;
mod shell;
mod spot;
mod strip;
mod toast;
mod tray;
mod view;
mod warm;
mod win;
mod window;
mod zoom;

use door::Word;
use plop_core::app::{self, Trouble};
use std::time::{Duration, Instant};
use windows::core::{w, HSTRING};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};

pub const TITLE: &str = "plop";
/// resources/ 의 그림 번호(build.rs 와 같게)
pub const ICON: u16 = 1;
pub const ICON_TURN: u16 = 2;
const PORT: u16 = 8787;

/// 웹 화면 밖에 적는 글(트레이, 알림, 한 줄 창)도 화면과 같은 언어로.
fn say(ko: &str) -> HSTRING {
    HSTRING::from(plop_core::i18n::note(ko))
}

/// 다른 plop 이나 명령줄에서 온 한마디.
fn asked(word: &str) -> Word {
    match word.split_once('=').unwrap_or((word, "")) {
        ("line", _) => Word::Line,
        ("quit", _) => Word::Quit,
        ("tray", _) => Word::Rest,
        (_, key) => Word::Open(key.into()),
    }
}

pub fn run(args: &[String]) -> i32 {
    let word = match args.first().map(String::as_str) {
        Some("--quit") => {
            once::end();
            return 0;
        }
        Some("--forget") => {
            plop_core::os::secret_clear();
            return 0;
        }
        Some("--warm") => {
            use_com();
            return warm::run().is_err().into();
        }
        // 알림을 눌러 윈도우가 켰다. 무엇을 눌렀는지는 answer 로 온다
        Some("--toast" | "-Embedding" | "--tray") => "tray",
        Some("--line") => "line",
        Some(open) if open.starts_with("--open=") => &open[2..],
        _ => "open",
    };
    if once::tell(word) {
        return 0;
    }
    let began = Instant::now();
    use_com();
    // 일꾼은 하나면 된다. 기다리는 일은 모두 따로 뜨는 스레드(spawn_blocking)에서 하고, 그것은 쉬면 사라진다
    let rt = match tokio::runtime::Builder::new_multi_thread().worker_threads(1).enable_all().thread_stack_size(1 << 20).build() {
        Ok(rt) => rt,
        Err(e) => return trouble(&e.to_string()),
    };
    let port = std::env::var("PLOP_SERVER_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(PORT);
    let core = match rt.block_on(app::start(port)) {
        Ok(core) => core,
        Err(Trouble::AlreadyOn(port)) => return second(word, port),
        Err(Trouble::Other(why)) => return trouble(&why),
    };
    tray::follow_dark();
    toast::register();
    let shell = match shell::Shell::start(&core) {
        Ok(s) => s,
        Err(e) => return trouble(&e.to_string()),
    };
    answer::listen(&core, shell.door.clone());
    toast::hook(&core, shell.door.clone());
    mark::hook(&core, shell.door.clone());
    shell.hear(asked(word));
    plop_core::note!("창과 트레이를 켰어요: {}ms", began.elapsed().as_millis());
    win::run(|m| shell.first(m));
    let ending = Instant::now();
    core.stop();
    // 막 적던 것(창의 자리)이 끝날 틈만 준다. AI 의 답처럼 오래 걸리는 것은 기다리지 않는다
    rt.shutdown_timeout(Duration::from_millis(500));
    plop_core::note!("끝냈어요: {}ms", ending.elapsed().as_millis());
    0
}

/// WebView2 와 알림이 이 스레드(STA)를 쓴다.
fn use_com() {
    // SAFETY: main 스레드에서 한 번
    let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
}

/// 몸통이 이미 켜져 있다. 막 켜지는 중이면 창이 생길 때까지 잠깐 기다려 넘기고, 창이 없는 것(plop-core)이면 브라우저로 연다.
fn second(word: &str, port: u16) -> i32 {
    let end = Instant::now() + Duration::from_secs(5);
    while Instant::now() < end {
        if once::tell(word) {
            return 0;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    if port > 0 && word != "tray" {
        let _ = plop_core::os::open(&format!("http://127.0.0.1:{port}/"));
    }
    0
}

fn trouble(why: &str) -> i32 {
    plop_core::note!("켜지 못했어요: {why}");
    // SAFETY: 글이 부르는 동안 살아 있다
    unsafe { MessageBoxW(None, &HSTRING::from(format!("{}\n{why}", say("plop 을 켜지 못했어요."))), w!("plop"), MB_OK | MB_ICONERROR) };
    1
}
