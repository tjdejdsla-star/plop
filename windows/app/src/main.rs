//! 윈도우용 plop. 몸통(plop-core)을 켜고 트레이, 창, 알림을 붙인다.
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
mod app;

#[cfg(windows)]
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // AI 가 부르는 부속 명령(`plop.exe gate`)이면 창 없이 그것만 하고 끝난다
    let code = plop_core::cli::run(args.clone()).unwrap_or_else(|| app::run(&args));
    std::process::exit(code);
}

#[cfg(not(windows))]
fn main() {
    eprintln!("창은 윈도우에서만 켤 수 있어요. 몸통만 켜려면 plop-core 를 쓰세요.");
    std::process::exit(1);
}
