//! 진짜 Chrome 으로 보는 시험이 켜는 plop(windows/check/chrome/live.mjs). 보통 시험에서는 돌지 않는다.
use super::*;
use crate::permissions::{levels::Level, round};
use crate::signals::web;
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
    let lang = std::env::var("PLOP_LIVE_LANG").unwrap_or("ko".into());
    conf::save(json!({"talk_front": false, "lang": lang})).unwrap(); // 맡긴 말을 AI 없이 규칙으로 가른다
    if lang != "ko" {
        // 확장은 Mac 에서만 쓰는데, 리눅스에서 지은 사전은 윈도우의 말("PC")이라 Mac 의 말을 못 옮긴다. 원본 사전을 위에 얹는다
        let from = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../server/locales").join(format!("{lang}.json"));
        write_file(&conf::data().join("locales").join(format!("{lang}.json")), &std::fs::read(from).unwrap()).unwrap();
    }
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
    if std::env::var("PLOP_LIVE_BARE").unwrap_or_default().is_empty() {
        folder::lay(app.port()).unwrap();
    }
    let say = |v: Value| {
        println!("\nLIVE {v}");
        std::io::stdout().flush().unwrap();
    };
    say(json!({"port": app.port(), "jobs": jobs, "folder": folder::place(), "data": conf::data()}));
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        let v = parse(&line);
        say(match st(&v["do"]) {
            "start" => {
                *app.of::<Link>().gate.lock() = Gate::open(OPEN);
                look(&app)
            }
            // plop 이 띄운 프로그램, 곧 맡긴 일이 하는 짓
            "job" => {
                let args: Vec<&str> = v["args"].as_array().unwrap().iter().map(st).collect();
                let out = std::process::Command::new("node").args(args).output().unwrap();
                json!({"out": String::from_utf8_lossy(&out.stdout), "err": String::from_utf8_lossy(&out.stderr)})
            }
            "state" => look(&app),
            "asks" => json!(app.store.q("SELECT status, note, title FROM asks ORDER BY id", []).into_iter().map(|r| json!(r.0)).collect::<Vec<_>>()),
            "said" => json!(app.store.q("SELECT text FROM entries ORDER BY id", []).into_iter().map(|r| json!(r.0)).collect::<Vec<_>>()),
            // 지켜보는 페이지를 한 차례 본다. AI 대신, 새로 생긴 줄에 "열렸"이 있으면 되었다고 한다
            "watch" => {
                app.store.x("UPDATE watched SET seen=0 WHERE state='on'", []);
                let asked = std::cell::Cell::new(0);
                let judge = |prompt: &str| {
                    asked.set(asked.get() + 1);
                    let new = prompt.split("새로 생긴 줄 -----\n").nth(1)?.split("\n----- 없어진").next()?;
                    web::verdict(&json!({"met": new.contains("열렸"), "say": "신청이 열렸어요."}).to_string())
                };
                web::look(&app, &|url| glance(&app, url), &judge);
                let told = app.store.q("SELECT text FROM msgs WHERE agent='pages' ORDER BY id", []);
                json!({"pages": web::list(&app.store), "asked": asked.get(), "told": told.iter().map(|r| r.s("text")).collect::<Vec<_>>()})
            }
            // 스토어의 확장을 기다린다
            "store" => {
                *app.of::<Link>().gate.lock() = Gate::store(OPEN).unwrap();
                look(&app)
            }
            "drop" => {
                cut(&app.of::<Link>());
                json!({})
            }
            _ => break,
        });
    }
}
