//! 화면 없이 plop 만 켠다. Mac 에서는 앱이 이것을 늘 켜 두고(launchd), 윈도우에서는 시험과 개발에만 쓴다(창이 있는 것은 windows/app).
use plop_core::app::{self, Trouble};
use plop_core::os::proc;
use plop_core::work::again;
use std::time::Duration;

/// 고친 본체를 넣었으니 다시 켜라는 말이 올 때까지. 윈도우에서는 창을 쥔 앱이 켜고 끈다.
async fn told_again(app: &app::A) {
    match cfg!(unix) {
        true => again::wanted(app).await,
        false => std::future::pending().await,
    }
}

/// 끄라는 말(launchd 와 앱의 SIGTERM, 터미널의 Ctrl-C)이 올 때까지.
async fn until_told() {
    #[cfg(unix)]
    if let Ok(mut told) = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
        tokio::select! {
            _ = told.recv() => {}
            _ = tokio::signal::ctrl_c() => {}
        }
        return;
    }
    let _ = tokio::signal::ctrl_c().await;
}

fn main() {
    if let Some(code) = plop_core::cli::run(std::env::args().skip(1)) {
        std::process::exit(code);
    }
    // 잘못 적은 부속 이름으로 plop 이 하나 더 켜지지 않게 한다
    if let Some(word) = std::env::args().nth(1).filter(|w| !w.starts_with('-')) {
        eprintln!("모르는 명령이에요: {word}");
        std::process::exit(2);
    }
    let me = std::env::current_exe();
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().thread_stack_size(1 << 20).build().expect("tokio");
    let port = std::env::var("PLOP_SERVER_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(8787);
    let app = match rt.block_on(app::start(port)) {
        Ok(a) => a,
        // 하나면 된다. 고장이 아니므로 launchd 가 거듭 켜지 않게 잘 끝난 것으로 마친다
        Err(Trouble::AlreadyOn(port)) => return println!("이미 켜져 있어요: http://127.0.0.1:{port}"),
        Err(e) => {
            eprintln!("켜지 못했어요: {e:?}");
            std::process::exit(1);
        }
    };
    println!("{}", app.url());
    let over = rt.block_on(async {
        tokio::select! {
            () = until_told() => false,
            () = told_again(&app) => true,
        }
    });
    app.stop();
    proc::end_all();
    rt.shutdown_timeout(Duration::from_secs(2));
    #[cfg(unix)]
    if let (true, Ok(me)) = (over, me) {
        eprintln!("다시 켜지 못했어요: {}", proc::start_over(&me));
        std::process::exit(1);
    }
    #[cfg(not(unix))]
    let _ = (over, me);
}
