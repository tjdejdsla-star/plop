//! 윈도우용 plop. 몸통(plop-core)을 켜고 트레이, 창, 알림을 붙인다.
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
mod app;

#[cfg(windows)]
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    std::process::exit(app::run(&args));
}

#[cfg(not(windows))]
fn main() {
    eprintln!("창은 윈도우에서만 켤 수 있어요. 몸통만 켜려면 plop-core 를 쓰세요.");
    std::process::exit(1);
}
