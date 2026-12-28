//! 보기 plop: 지어낸 자료로 채운 폴더에서 진짜 몸통(plop-core)을 켠다. 화면을 만들고 눌러 보고 찍을 때 쓴다.
//! 쓰는 법은 옆의 README.md. AI 도 인터넷도 쓰지 않는다: 이 파일이 가짜 claude·codex·agy·gh 가 되어 답한다.
mod ai;
mod charts;
mod files;
mod paint;
mod place;
mod seed;
mod stage;
mod web;
mod world;

use place::{Options, Place};
use plop_core::app;

const USAGE: &str = "\
cargo run --example demo --features practice -- <빈 폴더> [포트] [옵션]
  --lang ko|en        글의 언어(기본 ko)
  --empty             아무것도 없는 처음 켠 상태. AI 는 로그인·설치가 남아 있다
  --many              스레드 300개와 긴 목록
  --pro               과정을 자세히 보는 것으로(전문가용 줄까지 보인다)
  --speed N           가짜 AI 의 빠르기(기본 1, 10 이면 열 배 빠르게, 0 이면 시작한 채 멈춰 있음)
  --clock HH:MM       늘 이 시각에 켜진 것처럼(\"2026-10-15 14:20\" 처럼 날짜까지 적어도 된다)
  --ai mixed|ready|new  AI 연결 상태(기본 mixed: Codex 만 로그인이 남음)
  --phone             폰을 짝지을 수 있게 와이파이 문을 연다
  --keep              앞서 채운 자료를 그대로 두고 켠다";

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if let Some(code) = ai::played(&args) {
        std::process::exit(code);
    }
    if let Some(code) = plop_core::cli::run(args.iter().skip(1).cloned()) {
        std::process::exit(code);
    }
    if let Err(why) = run(&args[1..]) {
        eprintln!("{why}");
        std::process::exit(1);
    }
}

fn run(args: &[String]) -> Result<(), String> {
    let opt = Options::read(args).map_err(|e| format!("{e}\n\n{USAGE}"))?;
    let place = Place::ready(&opt)?;
    place.enter(&opt)?;
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().map_err(|e| e.to_string())?;
    let app = rt.block_on(app::start_demo(opt.port, place.kept)).map_err(|e| format!("켜지 못했어요: {e:?}"))?;
    let _server = if opt.empty { None } else { place.server() };
    if !place.kept {
        seed::fill(&app, &place, &opt);
    }
    stage::watch(&app, opt.ko);
    println!("{}", app.url());
    let _ = rt.block_on(tokio::signal::ctrl_c());
    app.stop();
    Ok(())
}
