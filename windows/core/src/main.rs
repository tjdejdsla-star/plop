//! 화면 없이 plop 만 켠다(시험과 개발용). 윈도우 창이 있는 것은 windows/app.
use plop_core::app;

fn main() {
    if let Some(code) = plop_core::cli::run(std::env::args().skip(1)) {
        std::process::exit(code);
    }
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().thread_stack_size(1 << 20).build().expect("tokio");
    let port = std::env::var("PLOP_SERVER_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(8787);
    let app = match rt.block_on(app::start(port)) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("켜지 못했어요: {e:?}");
            std::process::exit(1);
        }
    };
    println!("{}", app.url());
    let _ = rt.block_on(tokio::signal::ctrl_c());
    app.stop();
}
