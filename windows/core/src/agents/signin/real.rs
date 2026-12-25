//! 진짜 화면에서: 시험용 브라우저를 새 프로필과 가짜 열쇠고리로 띄우고, 지어낸 사이트에 지어낸 계정으로 들어간다.
//!   PLOP_TRY_BROWSER="…/Google Chrome for Testing.app" cargo test signin::real -- --ignored
use super::*;
use crate::os::mac_browser::{At, Front};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;

const USER: &str = r#"<input name=u autocomplete=username aria-label="아이디">"#;
const PASS: &str = r#"<input name=p type=password autocomplete="current-password" aria-label="암호">"#;

fn form(title: &str, to: &str, fields: &str, button: &str) -> String {
    format!(r#"<title>{title}</title><h1>{title}</h1><form method=post action="{to}">{fields}<button>{button}</button></form>"#)
}

fn page(path: &str) -> String {
    match path {
        "/login" | "/in?step" => form("책방 로그인", "/in", &format!("{USER}{PASS}"), "로그인"),
        "/step" => form("책방 로그인", "/in?step", USER, "다음"),
        "/two" => form("책방", "/in", &format!("{USER}{PASS}{PASS}"), "로그인"),
        "/pay" => form("카드 결제", "/in", &format!("{USER}{PASS}"), "로그인"),
        "/in" => "<title>들어옴</title><h1>들어왔어요</h1>".into(),
        _ => String::new(),
    }
}

/// 지어낸 사이트. 들어온 계정을 적어 둔다.
fn shop() -> (u16, Arc<Mutex<Vec<String>>>) {
    let (door, got) = (TcpListener::bind("127.0.0.1:0").unwrap(), Arc::new(Mutex::new(vec![])));
    let (port, seen) = (door.local_addr().unwrap().port(), got.clone());
    std::thread::spawn(move || {
        for mut c in door.incoming().flatten() {
            let _ = c.set_read_timeout(Some(Duration::from_millis(500)));
            let (mut raw, mut buf) = (vec![], [0; 8192]);
            while let Ok(n @ 1..) = c.read(&mut buf) {
                raw.extend(&buf[..n]);
                let text = String::from_utf8_lossy(&raw);
                if text.split_once("\r\n\r\n").is_some_and(|(_, body)| text.starts_with("GET") || body.contains("u=")) {
                    break;
                }
            }
            let text = String::from_utf8_lossy(&raw).into_owned();
            let path = text.split(' ').nth(1).unwrap_or("").to_string();
            if path == "/in" {
                seen.lock().push(text.split("\r\n\r\n").nth(1).unwrap_or("").to_string());
            }
            let body = format!("<!doctype html><meta charset=utf-8>{}", page(&path));
            let _ = write!(c, "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
        }
    });
    (port, got)
}

struct Open(Child, Front);

impl Drop for Open {
    fn drop(&mut self) {
        let _ = Command::new("/bin/kill").arg(self.0.id().to_string()).status();
        let _ = self.0.wait();
    }
}

fn browser(at: &str, profile: &std::path::Path) -> Open {
    let app = PathBuf::from(std::env::var_os("PLOP_TRY_BROWSER").expect("PLOP_TRY_BROWSER"));
    let run = std::fs::read_dir(app.join("Contents/MacOS")).unwrap().flatten().next().unwrap().path();
    let flags = ["--use-mock-keychain", "--no-first-run", "--no-default-browser-check", "--force-renderer-accessibility", "--window-size=700,500"];
    let mut cmd = Command::new(run);
    cmd.arg(format!("--user-data-dir={}", profile.display())).args(flags).arg(at).stdout(Stdio::null()).stderr(Stdio::null());
    let child = cmd.spawn().unwrap();
    std::thread::sleep(Duration::from_secs(4));
    let front = Front::by(child.id()).unwrap();
    Open(child, front)
}

fn find(node: &At, role: &str, name: &str) -> Option<At> {
    let named = || [node.tag("AXTitle"), node.tag("AXDescription")].contains(&name.to_string());
    if node.tag("AXRole") == role && named() {
        return Some(node.clone());
    }
    node.kids().iter().find_map(|k| find(k, role, name))
}

#[test]
#[ignore = "화면에 시험용 브라우저를 띄운다"]
fn a_browser_signs_in_with_the_account_it_saved() {
    assert!(crate::os::mac_allow::control(), "이 터미널에 Mac 제어가 켜져 있어야 한다");
    let (p, (port, got), profile) = (tests::plop("signin-real"), shop(), crate::temp::folder("signin-profile"));
    let at = |path: &str| format!("http://127.0.0.1:{port}{path}");
    let came = || std::mem::take(&mut *got.lock());
    let one = "u=shopkeeper&p=fake-pass-1";
    {
        let b = browser(&at("/login"), &profile);
        for (name, text) in [("아이디", "shopkeeper"), ("암호", "fake-pass-1")] {
            find(&b.1.whole(), "AXTextField", name).unwrap().write(text);
        }
        find(&b.1.whole(), "AXButton", "로그인").unwrap().press();
        std::thread::sleep(Duration::from_secs(2));
        ["저장", "Save"].iter().find_map(|n| find(&b.1.whole(), "AXButton", n)).expect("저장할지 묻는 창").press();
        std::thread::sleep(Duration::from_millis(1500));
    }
    assert_eq!(came(), [one]);
    let go = |path: &str| {
        let (b, j) = (browser(&at(path), &profile), tests::job(&p));
        let d = json!({"app": "chrome", "site": "127.0.0.1"});
        run(&Turn { app: &p.app, job: &j, d: &d }, |_| Ok(Front::by(b.0.id()).unwrap())).map_err(|e| (e.code, e.msg))
    };
    for (path, steps) in [("/login", json!(["로그인"])), ("/step", json!(["다음", "로그인"]))] {
        let said = go(path).unwrap();
        assert!(said["ok"] == true && said["pressed"] == steps && !said.to_string().contains("shopkeeper"), "{path}: {said}");
        assert_eq!(came(), [one], "{path}");
    }
    for path in ["/pay", "/two"] {
        assert_eq!(go(path).unwrap_err().0, 403, "{path}");
        assert_eq!(came(), Vec::<String>::new(), "{path}");
    }
}
