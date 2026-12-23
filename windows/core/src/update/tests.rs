//! 가짜 릴리스 서버로 받기와 확인을, 저장소로 때 정하기를 본다. 진짜 GitHub 은 부르지 않는다.
use super::*;
use crate::store::memory_store;
use std::io::{Read, Write};

/// 온 요청마다 answer(주소)가 준 (끝 번호, 몸통)으로 답하는 서버. 주소를 준다.
fn server(answer: impl Fn(&str) -> (u16, Vec<u8>) + Send + 'static) -> String {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let at = format!("http://{}", l.local_addr().unwrap());
    std::thread::spawn(move || {
        for s in l.incoming() {
            let mut s = s.unwrap();
            let mut buf = [0u8; 4096];
            let n = s.read(&mut buf).unwrap_or(0);
            let line = String::from_utf8_lossy(&buf[..n]).into_owned();
            let (code, body) = answer(line.split_whitespace().nth(1).unwrap_or(""));
            let _ = write!(s, "HTTP/1.1 {code} x\r\ncontent-length: {}\r\nconnection: close\r\n\r\n", body.len());
            let _ = s.write_all(&body);
        }
    });
    at
}

fn found(version: &str, url: String, body: &[u8]) -> Found {
    Found {
        version: version.into(),
        notes: String::new(),
        url,
        size: body.len() as u64,
        digest: format!("sha256:{}", sha256_hex(body)),
        published: chrono::DateTime::from_timestamp(now() as i64 - 3 * 86400, 0).unwrap().to_rfc3339(),
        pre: false,
    }
}

fn temp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("plop-update-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn a_file_that_differs_from_the_release_is_thrown_away() {
    let d = temp("file");
    let at = server(|_| (200, b"setup".to_vec()));
    let to = d.join("plop-9.0.0-setup.exe");
    let good = found("9.0.0", format!("{at}/a"), b"setup");
    assert_eq!(fetch::download(&good, &to), Ok(()));
    assert_eq!(std::fs::read(&to).unwrap(), b"setup");
    std::fs::remove_file(&to).unwrap();

    let other = Err("받은 파일이 릴리스와 달라요".to_string());
    assert_eq!(fetch::download(&found("9.0.0", format!("{at}/a"), b"other"), &to), other);
    assert_eq!(fetch::download(&Found { size: 3, ..good.clone() }, &to), other, "알려 준 것보다 길다");
    assert_eq!(fetch::download(&Found { size: 9, ..good.clone() }, &to), other, "알려 준 것보다 짧다");
    assert_eq!(fetch::download(&Found { digest: String::new(), ..good }, &to), Err("릴리스에 파일 확인 값이 없어요".into()));
    assert_eq!(std::fs::read_dir(&d).unwrap().count(), 0, "받다 만 것도 남지 않는다");
    std::fs::remove_dir_all(&d).unwrap();
}

#[test]
fn a_server_that_refuses_gives_its_number() {
    let at = server(|_| (404, b"{}".to_vec()));
    assert_eq!(fetch::releases(&at, REPO), Err("404".into()));
    let to = std::env::temp_dir().join("plop-none-setup.exe");
    assert_eq!(fetch::download(&found("9.0.0", format!("{at}/a"), b"x"), &to), Err("새 판을 받지 못했어요(404)".into()));
    assert!(!to.exists());
}

#[test]
fn the_list_is_asked_where_releases_live() {
    let at = server(|path| if path == "/repos/tjdejdsla-star/plop/releases?per_page=30" { (200, b"[]".to_vec()) } else { (500, vec![]) });
    assert_eq!(fetch::releases(&at, REPO), Ok(json!([])));
}

#[test]
fn it_goes_up_by_itself_only_at_night_after_two_days_and_once() {
    let s = memory_store();
    let f = found("9.0.0", "http://x/a".into(), b"x");
    assert!(time_to(&s, &f, 3));
    assert!(!time_to(&s, &f, 1) && !time_to(&s, &f, 5), "새벽 2시부터 5시 앞까지만");
    let fresh = Found { published: chrono::Utc::now().to_rfc3339(), ..f.clone() };
    assert!(!time_to(&s, &fresh, 3));
    assert_eq!(plan(&s, Prefs::of(&s), &fresh).as_deref(), Some("2일 뒤 밤에 저절로 올려요"));
    assert_eq!(plan(&s, Prefs::of(&s), &f).as_deref(), Some("오늘 밤 새벽에 저절로 올려요"));
    s.set(TRIED, "9.0.0");
    assert!(!time_to(&s, &f, 3), "한 판에 한 번만");
    assert_eq!(plan(&s, Prefs::of(&s), &f), None);
}

#[test]
fn it_waits_while_work_is_running() {
    let s = memory_store();
    let f = found("9.0.0", "http://x/a".into(), b"x");
    s.x("INSERT INTO jobs(title,status,created) VALUES('일','running',?)", [now()]);
    assert!(working(&s) && !time_to(&s, &f, 3));
}

#[test]
fn a_person_can_turn_it_off_and_choose() {
    let s = memory_store();
    assert_eq!(Prefs::of(&s).show(), json!({"check": true, "auto": "night", "channel": "stable", "delay_days": 2}));
    assert!(!Prefs::change(&s, &json!({"auto": "ask", "delay_days": 99})).unwrap());
    assert_eq!(Prefs::of(&s).show(), json!({"check": true, "auto": "ask", "channel": "stable", "delay_days": 30}));
    assert!(Prefs::change(&s, &json!({"channel": "beta"})).unwrap(), "갈래가 바뀌면 다시 본다");
    for (wrong, say) in [
        (json!({"check": 1}), "check 는 true·false 예요"),
        (json!({"auto": "늘"}), "auto 는 night·ask 예요"),
        (json!({"delay_days": "둘"}), "delay_days 는 0~30 이에요"),
    ] {
        assert_eq!(Prefs::change(&s, &wrong).unwrap_err().msg, say);
    }
    assert!(!time_to(&s, &found("9.0.0", "http://x/a".into(), b"x"), 3), "묻기만 하기로 했다");
}

#[test]
fn only_a_higher_version_is_waiting_and_the_reason_is_shown() {
    let s = memory_store();
    s.set(LAST, found("0.0.1", "http://x/a".into(), b"x").record());
    assert_eq!(waiting(&s), None);
    s.set(LAST, found("9.0.0", "http://x/a".into(), b"x").record());
    assert!(waiting(&s).is_some());
    s.set(FAIL, json!({"ver": "9.0.0", "why": "저장 공간이 모자라요"}));
    assert_eq!(failed(&s, "9.0.0").as_deref(), Some("저장 공간이 모자라요"));
}

#[test]
fn the_version_before_is_the_highest_lower_one() {
    let d = temp("kept");
    for name in ["plop-1.17.0.exe", "plop-1.9.0.exe", "plop-1.18.0.exe", "plop-1.19.0-setup.exe", "swap.log"] {
        std::fs::write(d.join(name), "x").unwrap();
    }
    assert_eq!(kept(&d).iter().map(|k| k.0.as_str()).collect::<Vec<_>>(), ["1.18.0", "1.17.0", "1.9.0"]);
    assert_eq!(before(&d, "1.18.0").unwrap().0, "1.17.0");
    assert_eq!(before(&d, "1.9.0"), None);
    std::fs::remove_dir_all(&d).unwrap();
}

#[test]
fn a_plop_run_from_its_source_says_so_and_asks_nobody() {
    let app = crate::engines::test_app();
    let v = status(app);
    assert_eq!((&v["can"], &v["remove"]), (&json!(false), &json!(false)));
    assert_eq!(v["say"], "원본에서 바로 도는 plop 이라 새 판 받기는 꺼져 있어요");
    check(app, true);
    assert_eq!(app.store.get(LAST), Value::Null);
    assert_eq!(apply(app, true).unwrap_err().code, 409);
}
