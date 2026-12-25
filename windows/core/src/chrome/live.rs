//! 진짜 Chrome 으로 보는 시험이 켜는 plop(windows/check/chrome/live.mjs). 보통 시험에서는 돌지 않는다.
use super::*;
use crate::permissions::{levels::Level, round};
use crate::store::{memory_store, NewJob};
use std::io::{BufRead, Write};

/// 표준 출력에 자리와 표를 적고, 표준 입력으로 한 줄씩 시키는 것을 한다.
#[test]
#[ignore = "check/chrome/live.mjs 가 부른다"]
fn serve_for_the_browser() {
    let _d = crate::temp::data("chrome-live");
    let rt = tokio::runtime::Builder::new_multi_thread().enable_all().build().unwrap();
    let app = App::with(rt.handle().clone(), memory_store());
    app.store.set("paused", true);
    let door = rt.block_on(tokio::net::TcpListener::bind("127.0.0.1:0")).unwrap();
    app.opened_at(door.local_addr().unwrap().port());
    rt.spawn(crate::http::serve(app.clone(), door));
    let jobs: Vec<Value> = [Level::Super, Level::Super, Level::Auto]
        .into_iter()
        .map(|level| {
            let id = app.store.add_job(NewJob { raw: "가게에서 담아 줘".into(), title: "장보기".into(), ..NewJob::default() });
            app.store.update_job(id, json!({"status": "running"}));
            round::open(&app.store, id, Some(level));
            crate::agents::server(&app, id, true).unwrap()["env"].clone()
        })
        .collect();
    let say = |v: Value| {
        println!("\nLIVE {v}");
        std::io::stdout().flush().unwrap();
    };
    say(json!({"port": app.port(), "jobs": jobs, "folder": folder::place()}));
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        let v = parse(&line);
        say(match st(&v["do"]) {
            "code" => {
                folder::lay().unwrap();
                let code = format!("{}-{}", app.port(), token(24));
                *app.of::<Link>().code.lock() = Some((code.clone(), now() + CODE));
                json!({"code": code})
            }
            // plop 이 띄운 프로그램, 곧 맡긴 일이 하는 짓
            "job" => {
                let args: Vec<&str> = v["args"].as_array().unwrap().iter().map(st).collect();
                let out = std::process::Command::new("node").args(args).output().unwrap();
                json!({"out": String::from_utf8_lossy(&out.stdout), "err": String::from_utf8_lossy(&out.stderr)})
            }
            "state" => look(&app),
            "asks" => json!(app.store.q("SELECT status, note, title FROM asks ORDER BY id", []).into_iter().map(|r| json!(r.0)).collect::<Vec<_>>()),
            "drop" => {
                *app.of::<Link>().line.lock() = None;
                json!({})
            }
            _ => break,
        });
    }
}
