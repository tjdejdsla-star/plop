//! 이 PC 의 진짜 껍데기를 띄워 끝까지 써 본다. 윈도우에서는 PowerShell, 명령 프롬프트, Git Bash 를 모두 돈다.
use super::*;
use crate::engines::own_app;
use crate::http;
use futures_util::{SinkExt, StreamExt};
use std::time::{Duration, Instant};
use tokio_tungstenite::tungstenite::{client::IntoClientRequest, Error, Message};

/// 처음 켜는 PowerShell 은 느린 PC 에서 오래 걸린다.
const PATIENCE: Duration = Duration::from_secs(90);

#[test]
#[cfg(unix)]
fn words_come_with_the_size_they_were_written_in() {
    let app = own_app();
    let t = super::open(&app, "", "크기", (100, 30), shell::all().remove(0), "").unwrap();
    t.write("echo 넓은-$((1+1))\r").unwrap();
    until(&t, "넓은-2");
    std::thread::sleep(Duration::from_millis(300));
    t.resize(70, 20); // 끄는 동안 지나간 크기
    t.resize(44, 20);
    t.write("echo 좁은-$((1+2))\r").unwrap();
    let (mut at, mut seen, end) = (0, vec![], Instant::now() + PATIENCE);
    while !seen.iter().any(|(_, said): &(i64, String)| said.contains("좁은-3")) {
        assert!(Instant::now() < end, "{seen:?}");
        t.wait(at, Duration::from_millis(500));
        let v = t.read(at);
        at = int(&v["next"]);
        seen.push((int(&v["cols"]), st(&v["data"]).to_string()));
    }
    assert!(seen.iter().any(|(c, said)| *c == 100 && said.contains("넓은-2")), "{seen:?}");
    assert!(seen.iter().all(|(c, said)| *c == 44 || *c == 100 && !said.contains("좁은-3")), "{seen:?}");
    t.close();
}

fn launch(app: &A, shell: Shell) -> Arc<Term> {
    super::open(app, "", "시험", (100, 30), shell, "").unwrap()
}

/// want 가 나올 때까지 기다려 지금까지의 글을 준다.
fn until(t: &Term, want: &str) -> String {
    let (end, mut at, mut said) = (Instant::now() + PATIENCE, 0, String::new());
    loop {
        let v = t.read(at);
        said += st(&v["data"]);
        at = int(&v["next"]);
        if said.contains(want) {
            return said;
        }
        assert!(Instant::now() < end, "{want:?} 를 기다렸지만 나온 것은: {said:?}");
        t.wait(at, Duration::from_millis(500));
    }
}

/// 껍데기마다 "안녕-<터미널 번호>" 를 찍는 명령.
fn greeting(shell: &str) -> &'static str {
    match shell {
        "cmd" => "echo 안녕-%PLOP_TERM%\r",
        "pwsh" | "powershell" => "echo \"안녕-$env:PLOP_TERM\"\r",
        _ => "echo \"안녕-$PLOP_TERM\"\r",
    }
}

/// 껍데기 아래에서 도는 프로그램들.
fn below(shell: u32) -> Vec<u32> {
    let all = crate::os::processes();
    let mut found = vec![shell];
    while let Some(p) = all.iter().find(|p| found.contains(&p.parent) && !found.contains(&p.pid)) {
        found.push(p.pid);
    }
    found.split_off(1)
}

fn gone(pid: u32) -> bool {
    !crate::os::processes().iter().any(|p| p.pid == pid)
}

#[test]
fn every_shell_answers_in_hangul_and_ends_when_closed() {
    let app = own_app();
    let shells = shell::all();
    assert!(!shells.is_empty());
    for s in shells {
        let id = s.id;
        let t = launch(&app, s);
        t.write(greeting(id)).unwrap();
        until(&t, &format!("안녕-{}", t.id));
        t.close();
        assert!(!t.alive(), "{id}");
        assert!(t.write("x").is_err());
        assert!(gone(t.pid().unwrap()), "{id}");
        t.forget();
    }
}

#[test]
fn the_first_command_runs_in_every_shell() {
    let app = own_app();
    for s in shell::all() {
        // 친 글이 비치는 것과 갈리게, 껍데기가 셈하거나 채운 답을 기다린다
        let t = super::open(&app, "", "시험", (100, 30), s.clone(), greeting(s.id).trim_end()).unwrap();
        until(&t, &format!("안녕-{}", t.id));
        t.close();
        t.forget();
    }
}

#[test]
fn closing_ends_what_was_running_inside() {
    let app = own_app();
    let t = launch(&app, shell::pick("").unwrap());
    let long = if cfg!(windows) { "ping -n 300 127.0.0.1\r" } else { "sleep 300 & sleep 301\r" };
    t.write(long).unwrap();
    let shell = t.pid().unwrap();
    let end = Instant::now() + PATIENCE;
    while below(shell).is_empty() {
        assert!(Instant::now() < end, "{:?}", t.read(0));
        std::thread::sleep(Duration::from_millis(200));
    }
    std::thread::sleep(Duration::from_millis(300)); // 둘째 것까지 뜰 틈
    let inside = below(shell);
    assert!(!crate::guard::is_job(&app, inside[0]), "사람이 연 터미널에서 친 것은 맡긴 일이 아니다");
    t.close();
    let end = Instant::now() + Duration::from_secs(10);
    while !inside.iter().all(|p| gone(*p)) {
        assert!(Instant::now() < end, "아직 돈다: {inside:?}");
        std::thread::sleep(Duration::from_millis(100));
    }
    t.forget();
}

#[test]
fn a_new_size_is_seen_inside() {
    let app = own_app();
    let t = launch(&app, shell::pick("").unwrap());
    t.write(greeting(shell::pick("").unwrap().id)).unwrap();
    until(&t, &format!("안녕-{}", t.id));
    t.resize(91, 23);
    t.write(if cfg!(windows) { "\"$([Console]::WindowWidth)/$([Console]::WindowHeight)\"\r" } else { "stty size | tr ' ' /\r" }).unwrap();
    until(&t, if cfg!(windows) { "91/23" } else { "23/91" });
    t.close();
    t.forget();
}

#[test]
fn a_terminal_of_the_last_run_keeps_only_its_words() {
    let app = own_app();
    let t = launch(&app, shell::pick("").unwrap());
    t.write(greeting(shell::pick("").unwrap().id)).unwrap();
    until(&t, &format!("안녕-{}", t.id));
    // plop 이 그대로 꺼졌다 켜진 것처럼: 파일만 보고 다시 읽는다
    let next = own_app();
    next.of::<Terms>().load();
    let old = next.of::<Terms>().get(&t.id).ok().unwrap();
    assert_eq!((old.alive(), &old.read(0)["exit"]), (false, &json!("restart")));
    assert!(st(&old.read(0)["data"]).contains(&format!("안녕-{}", t.id)));
    assert_eq!(old.view()["title"], "시험");
    t.close();
    t.forget();
}

#[test]
fn the_screen_and_the_shell_talk_over_a_socket() {
    let app = own_app();
    let t = launch(&app, shell::pick("").unwrap());
    let hello = greeting(shell::pick("").unwrap().id);
    app.rt.block_on(async {
        let door = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = door.local_addr().unwrap().port();
        app.opened_at(port);
        tokio::spawn(http::serve(app.clone(), door));
        let knock = |origin: Option<String>| {
            let mut ask = format!("ws://127.0.0.1:{port}/term/{}/ws?since=0", t.id).into_client_request().unwrap();
            if let Some(o) = origin {
                ask.headers_mut().insert("origin", o.parse().unwrap());
            }
            tokio_tungstenite::connect_async(ask)
        };
        for stranger in [None, Some("https://evil.example".to_string()), Some(format!("http://127.0.0.1:{}", port ^ 1))] {
            let refused = knock(stranger).await.map(|_| ()).unwrap_err();
            assert!(matches!(&refused, Error::Http(r) if r.status() == 403), "{refused:?}");
        }
        let (mut line, _) = knock(Some(format!("http://127.0.0.1:{port}"))).await.unwrap();
        line.send(Message::text(json!({"type": "input", "data": hello}).to_string())).await.unwrap();
        let mut said = String::new();
        let hear = async {
            while let Some(Ok(m)) = line.next().await {
                let v = parse(m.to_text().unwrap_or(""));
                said.push_str(st(&v["data"]));
                if v["type"] == "exit" {
                    return v["exit"].clone();
                }
                if said.contains(&format!("안녕-{}", t.id)) {
                    said.clear();
                    line.send(Message::text("exit\r")).await.unwrap(); // 글만 보내도 친 것으로 친다
                }
            }
            panic!("끝났다는 말 없이 끊겼다");
        };
        assert_eq!(tokio::time::timeout(PATIENCE, hear).await.unwrap(), json!(0));
    });
    t.forget();
}

#[test]
fn terminals_of_one_place_are_told_apart() {
    let taken = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<Vec<_>>();
    assert_eq!(numbered("가게", &taken(&[])), "가게");
    assert_eq!(numbered("가게", &taken(&["가게", "가게 3"])), "가게 2");
}

#[test]
fn a_window_size_is_kept_within_reason() {
    let of = |v: Value| routes::size(&v).ok();
    assert_eq!(of(json!({})), Some((100, 30)));
    assert_eq!(of(json!({"cols": 9999, "rows": 1})), Some((500, 5)));
    assert_eq!(of(json!({"cols": "120", "rows": 0})), Some((120, 30)));
    assert_eq!(of(json!({"cols": "넓게"})), None);
    assert_eq!(of(json!({"cols": true})), None);
}
