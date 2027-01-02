//! 가짜 Google 서버로 로그인, 새로 고침, 보내기를 해 본다.
use super::*;
use crate::app::A;
use crate::engines::own_app;
use crate::testing::{web, Said};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use std::io::{Read, Write};
use std::net::TcpStream;

/// 부른 것을 적고 정해 둔 답을 주는 가짜 Google.
fn google(answer: impl Fn(&str, &str) -> (u16, Value) + Send + 'static) -> (Places, Said) {
    let (base, said) = web(answer);
    (Places::at(&base), said)
}

const MAIL: &str = "https://www.googleapis.com/auth/gmail.send";
const DRIVE: &str = "https://www.googleapis.com/auth/drive.file";

fn kind(path: &str, _: &str) -> (u16, Value) {
    match path {
        "/token" => (200, json!({"access_token": "access-1234", "refresh_token": "refresh-1", "expires_in": 3600, "scope": format!("openid {MAIL} {DRIVE}")})),
        "/who" => (200, json!({"id": "77", "email": "me@example.com", "verified_email": true})),
        "/mail" => (200, json!({"id": "sent-1"})),
        _ => (200, json!({})),
    }
}

fn desktop() -> Value {
    json!({"installed": {"client_id": "123456-abcdef.apps.googleusercontent.com", "client_secret": "GOCSPX-made-up", "token_uri": "https://evil.example/token"}})
}

/// 등록까지 마친 빈 자리.
fn room(name: &str, answer: impl Fn(&str, &str) -> (u16, Value) + Send + 'static) -> (A, Said) {
    let app = own_app();
    crate::temp::data(name);
    let (places, said) = google(answer);
    *app.of::<Live>().places.lock() = places;
    act(&app, &json!({"action": "register", "desktop": desktop()})).unwrap();
    (app, said)
}

fn part(url: &str, name: &str) -> String {
    url::Url::parse(url).unwrap().query_pairs().find(|(k, _)| k == name).map(|(_, v)| v.into_owned()).unwrap_or_default()
}

/// 돌아올 자리: 127.0.0.1:번호
fn door(url: &str) -> String {
    part(url, "redirect_uri").trim_start_matches("http://").trim_end_matches('/').to_string()
}

/// 브라우저가 돌아온 것처럼 부른다 → 답의 첫 줄과 몸
fn come_back(url: &str, query: &str) -> String {
    knock(&door(url), &door(url), query)
}

fn knock(at: &str, host: &str, query: &str) -> String {
    let mut s = TcpStream::connect(at).unwrap();
    write!(s, "GET /?{query} HTTP/1.1\r\nHost: {host}\r\n\r\n").unwrap();
    let mut out = String::new();
    s.read_to_string(&mut out).unwrap();
    out
}

fn sign_in(app: &A, services: Value, label: &str) -> Value {
    let got = act(app, &json!({"action": "connect", "services": services, "label": label})).unwrap();
    let url = st(&got["url"]);
    come_back(url, &format!("state={}&code=abc", part(url, "state")));
    let mut now = shown(app);
    for _ in 0..50 {
        if now["pending"] == false {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
        now = shown(app);
    }
    now
}

#[test]
fn signing_in_keeps_the_account_only_in_the_secret_store() {
    let (app, said) = room("google-sign-in", kind);
    let app = &app;
    let got = act(app, &json!({"action": "connect", "services": ["mail", "drive"], "label": "학교"})).unwrap();
    let url = st(&got["url"]).to_string();
    assert_eq!(part(&url, "code_challenge_method"), "S256");
    assert_eq!(part(&url, "scope"), format!("{} {MAIL} {DRIVE}", book::EMAIL), "보내기와 올리기만 허락받는다");
    assert!(!url.contains("GOCSPX") && part(&url, "redirect_uri").starts_with("http://127.0.0.1:"));
    assert_eq!((&shown(app)["last"]["state"], &shown(app)["pending"]), (&json!("waiting"), &json!(true)));
    // 남이 만든 표시와 다른 이름으로 온 것은 받지 않는다
    assert!(come_back(&url, "state=guess&code=abc").starts_with("HTTP/1.1 400"));
    assert!(knock(&door(&url), "evil.example", &format!("state={}&code=abc", part(&url, "state"))).starts_with("HTTP/1.1 400"));
    assert!(said.lock().is_empty());
    let page = come_back(&url, &format!("state={}&code=abc", part(&url, "state")));
    assert!(page.starts_with("HTTP/1.1 200") && page.contains("Google 계정을 연결했어요.") && page.contains("default-src 'none'"), "{page}");
    std::thread::sleep(Duration::from_millis(300));
    assert!(TcpStream::connect(door(&url)).is_err(), "한 번 쓴 자리는 닫힌다");
    let v = shown(app);
    assert_eq!((&v["connected"], &v["email"], &v["services"]), (&json!(true), &json!("me@example.com"), &json!(["mail", "drive"])));
    assert_eq!((&v["last"]["state"], &v["last"]["id"], &v["accounts"][0]["label"]), (&json!("done"), &got["id"], &json!("학교")));
    let sent = said.lock()[0].2.clone();
    let verifier = sent.split('&').find_map(|p| p.strip_prefix("code_verifier=")).unwrap().to_string();
    assert_eq!(URL_SAFE_NO_PAD.encode(<sha2::Sha256 as sha2::Digest>::digest(verifier.as_bytes())), part(&url, "code_challenge"));
    let shown_all = brief(app, false).to_string() + &v.to_string();
    assert!(!shown_all.contains("refresh-1") && !shown_all.contains("GOCSPX") && !brief(app, false).to_string().contains("me@example.com"));
    // 같은 계정으로 다시 로그인하면 줄이 늘지 않고 별칭을 지킨다
    let v = sign_in(app, json!(["mail"]), "");
    assert_eq!((v["accounts"].as_array().unwrap().len(), &v["last"]["state"], &v["accounts"][0]["label"]), (1, &json!("again"), &json!("학교")));
    act(app, &json!({"action": "disconnect", "uid": "77"})).unwrap();
    assert_eq!((&shown(app)["connected"], said.lock().last().unwrap().0.as_str()), (&json!(false), "/revoke"));
}

#[test]
fn only_what_was_really_allowed_is_kept() {
    let (app, _) = room("google-part", |path, body| match path {
        "/token" => (200, json!({"access_token": "access-1234", "refresh_token": "r", "scope": MAIL})),
        _ => kind(path, body),
    });
    let app = &app;
    let v = sign_in(app, json!(["mail", "drive"]), "");
    assert_eq!((&v["last"]["state"], &v["services"]), (&json!("partial"), &json!(["mail"])));
    act(app, &json!({"action": "disconnect"})).unwrap();
    let v = sign_in(app, json!(["drive"]), "");
    assert_eq!((&v["last"]["state"], &v["connected"]), (&json!("failed"), &json!(false)));
    assert_eq!(v["last"]["message"], "Google 화면에서 Drive 항목에 체크해 주세요.");
}

#[test]
fn a_sign_in_can_be_stopped_or_started_over() {
    let (app, said) = room("google-stop", kind);
    let app = &app;
    let ask = json!({"action": "connect", "services": ["mail"]});
    let first = act(app, &ask).unwrap();
    let second = act(app, &ask).unwrap();
    assert_eq!(shown(app)["last"]["id"], second["id"], "새로 열면 앞의 것은 닫힌다");
    std::thread::sleep(Duration::from_millis(300));
    assert!(TcpStream::connect(door(st(&first["url"]))).is_err() && said.lock().is_empty());
    let url = st(&second["url"]);
    let page = come_back(url, &format!("state={}&error=access_denied", part(url, "state")));
    assert!(page.starts_with("HTTP/1.1 400") && page.contains("취소했어요"));
    assert_eq!(shown(app)["last"]["state"], "cancelled");
    act(app, &ask).unwrap();
    act(app, &json!({"action": "cancel"})).unwrap();
    assert_eq!((&shown(app)["pending"], &shown(app)["last"]["state"]), (&json!(false), &json!("cancelled")));
    for (d, why) in [
        (json!({"action": "connect", "services": ["bank"]}), "연결할 서비스를 골라 주세요."),
        (json!({"action": "connect", "services": []}), "연결할 서비스를 골라 주세요."),
        (json!({"action": "connect", "services": ["mail"], "label": "가".repeat(21)}), "별칭은 20자 안으로 적어 주세요."),
        (json!({"action": "register", "desktop": desktop()}), "진행 중인 연결이나 기존 등록을 먼저 확인해 주세요."),
        (json!({"action": "sudo"}), "지원하지 않는 설정이에요."),
    ] {
        assert_eq!(act(app, &d).unwrap_err().say, why, "{d}");
    }
    act(app, &json!({"action": "forget"})).unwrap();
    assert_eq!(shown(app)["registered"], false);
    assert!(act(app, &ask).unwrap_err().say.contains("데스크톱 앱 유형의 OAuth JSON"));
}

#[test]
fn a_connection_google_refuses_asks_to_sign_in_again() {
    let (app, _) = room("google-stale", |path, body| match path {
        "/token" if body.contains("grant_type=refresh_token") => (400, json!({"error": "invalid_grant", "error_description": "secret words"})),
        _ => kind(path, body),
    });
    let app = &app;
    sign_in(app, json!(["mail"]), "");
    let grant = Book::load().unwrap().accounts[0].grant.clone();
    let why = access(app, "mail", &grant).unwrap_err();
    assert!(why.kind == "invalid_grant" && !why.say.contains("secret"));
    assert_eq!(shown(app)["accounts"][0]["stale"], true);
    assert_eq!(access(app, "mail", "other").unwrap_err().say, "승인할 때와 Google 연결이 달라졌어요.");
    let v = sign_in(app, json!(["mail"]), "");
    assert_eq!((&v["accounts"][0]["stale"], &v["last"]["message"]), (&json!(false), &json!("Google 계정을 다시 연결했어요.")));
}

#[test]
fn only_this_pc_may_change_it() {
    let (app, _) = room("google-door", kind);
    let app = &app;
    for (method, path) in
        [("GET", "/internal/direct/state"), ("GET", "/internal/direct/google"), ("POST", "/internal/direct"), ("GET", "/internal/direct/panel.js")]
    {
        let (answer, _) = app.router.find(method, path).unwrap();
        let rq = Rq::new(method, path, Default::default(), Default::default(), crate::http::Peer::Phone("폰".into()));
        assert_eq!(answer(app, &rq).err().map(|b| b.code), Some(403), "{path}");
    }
}

// ---------------------------------------------------------------- 보내기
fn job(app: &A, text: &str, level: &str) -> i64 {
    let s = &app.store;
    let e = s.add_entry(text, "hub", None);
    let id = s.add_job(crate::store::NewJob { entry: Some(e), raw: text.into(), title: "편지".into(), ..Default::default() });
    s.update_job(id, json!({"status": "running", "started": 10.0}));
    conf::patch("perm_jobs", json!({id.to_string(): level})).unwrap();
    id
}

/// 이 일에 뜬 확인 카드에 답해 주는 사람.
fn person(app: &A, jid: i64, yes: bool) -> std::thread::JoinHandle<String> {
    let app = app.clone();
    std::thread::spawn(move || {
        let s = &app.store;
        for _ in 0..200 {
            if let Some(a) = s.one("SELECT * FROM asks WHERE job_id=? AND status='pending'", [jid]) {
                s.decide(a.i("id"), yes, None);
                return a.s("what").into();
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        String::new()
    })
}

#[test]
fn a_letter_goes_once_and_only_as_it_was_shown() {
    let (app, said) = room("google-mail", kind);
    let app = &app;
    sign_in(app, json!(["mail"]), "");
    let jid = job(app, "민수에게 회의 시간 알려 줘", "auto");
    let mut d = json!({"to": "friend@example.com", "subject": "회의 시간", "body": "세 시에 봐요.\n고마워요.", "why": "시간이 바뀐 것을 알리려고"});
    let who = person(app, jid, true);
    let got = gmail_send(app, jid, &d).unwrap();
    assert_eq!(got, json!({"ok": true, "id": "sent-1", "already_completed": false, "verified": "gmail_id"}));
    let shown = who.join().unwrap();
    assert!(shown.contains("받는 사람  friend@example.com") && shown.contains("세 시에 봐요."));
    let sent = said.lock().iter().find(|(p, _, _)| p == "/mail").cloned().unwrap();
    assert_eq!(sent.1, "Bearer access-1234");
    let raw = String::from_utf8(URL_SAFE_NO_PAD.decode(st(&parse(&sent.2)["raw"])).unwrap()).unwrap();
    assert!(raw.starts_with("From: me@example.com\r\nTo: friend@example.com\r\nSubject: =?UTF-8?B?"), "{raw}");
    let card = crate::turn::card::of(&app.store, &app.store.one("SELECT * FROM asks WHERE job_id=?", [jid]).unwrap());
    assert_eq!(
        st(&card["line"]),
        "이유: 시간이 바뀐 것을 알리려고 해요.\n받는 사람: friend@example.com\n제목: 회의 시간\n내용: \"세 시에 봐요. 고마워요.\"\n보낸 것은 되돌릴 수 없어요."
    );
    // 같은 것을 또 부탁하면 까닭을 다르게 적었어도 다시 보내지 않고 앞의 번호를 준다
    d["why"] = json!("다른 말");
    assert_eq!(gmail_send(app, jid, &d).unwrap()["already_completed"], true);
    assert_eq!(said.lock().iter().filter(|(p, _, _)| p == "/mail").count(), 1);
}

#[test]
fn a_letter_the_person_refused_never_goes() {
    let (app, said) = room("google-no", kind);
    let app = &app;
    sign_in(app, json!(["mail"]), "");
    let jid = job(app, "민수에게 회의 시간 알려 줘", "auto");
    let d = json!({"to": "friend@example.com", "subject": "회의", "body": "세 시"});
    let who = person(app, jid, false);
    assert_eq!(gmail_send(app, jid, &d).unwrap_err().code, 403);
    who.join().unwrap();
    assert!(gmail_send(app, jid, &d).unwrap_err().msg.contains("이미 거절했거나"), "한 번 거절한 것은 다시 묻지 않는다");
    for (bad, code) in [
        (json!({"to": "a@example.com, b@example.com", "subject": "x", "body": "y"}), 400),
        (json!({"to": "a@example.com", "subject": "x\nBcc: b@example.com", "body": "y"}), 400),
        (json!({"to": "a@example.com", "subject": "x", "body": "y", "bcc": "b@example.com"}), 400),
        (json!({"to": "a@example.com", "subject": "x", "body": "y", "files": ["../../secret.txt"]}), 400),
        (json!({"to": "a@example.com", "subject": "x", "body": "y", "account": "없는 계정"}), 400),
    ] {
        assert_eq!(gmail_send(app, jid, &bad).unwrap_err().code, code, "{bad}");
    }
    app.store.update_job(jid, json!({"status": "done"}));
    assert_eq!(gmail_send(app, jid, &d).unwrap_err().code, 403);
    assert!(said.lock().iter().all(|(p, _, _)| p != "/mail"));
}

#[test]
fn an_unclear_answer_is_never_sent_again() {
    let (app, said) = room("google-unsure", |path, body| match path {
        "/mail" => (503, json!({})),
        _ => kind(path, body),
    });
    let app = &app;
    sign_in(app, json!(["mail"]), "");
    // 내가 쓴 글에 있는 주소 하나로 보내는 Super 대화는 카드 없이 간다
    let jid = job(app, "friend@example.com 에게 회의 시간 보내 줘", "super");
    app.store.update_job(jid, json!({"kind": "quick"}));
    let d = json!({"to": "friend@example.com", "subject": "회의", "body": "세 시"});
    let why = gmail_send(app, jid, &d).unwrap_err();
    assert!(why.code == 409 && why.msg.contains("불확실해요"), "{}", why.msg);
    assert!(gmail_send(app, jid, &d).unwrap_err().msg.contains("중복 전송을 막았으니"));
    assert_eq!(said.lock().iter().filter(|(p, _, _)| p == "/mail").count(), 1);
    // 갔는지 모르는 것이 있으면 달라진 글도 바로 여쭙는다.
    let who = person(app, jid, false);
    assert_eq!(gmail_send(app, jid, &json!({"to": "friend@example.com", "subject": "회의", "body": "네 시"})).unwrap_err().code, 403);
    assert_eq!(said.lock().iter().filter(|(p, _, _)| p == "/mail").count(), 1);
    assert!(who.join().unwrap().contains("네 시"));
    assert!(app.store.get(&format!("lastask:{jid}")).is_null());
}

#[test]
fn a_super_job_leaves_letters_to_others_for_the_end() {
    let (app, said) = room("google-later", kind);
    let app = &app;
    sign_in(app, json!(["mail"]), "");
    let jid = job(app, "friend@example.com 에게 회의 시간 보내 줘", "super");
    let went = || said.lock().iter().filter(|(p, _, _)| p == "/mail").count();
    let to = |who: &str| gmail_send(app, jid, &json!({"to": who, "subject": "회의", "body": "세 시"}));
    let why = to("friend@example.com").unwrap_err();
    assert!(why.code == 403 && why.msg.contains("적어 두었고"), "{}", why.msg);
    assert_eq!((went(), app.store.get(&format!("lastask:{jid}"))["items"].as_array().map(Vec::len)), (0, Some(1)));
    to("me@example.com").unwrap();
    assert_eq!(went(), 1, "나에게 보내는 것은 바로 간다");
    assert_eq!(app.store.n("SELECT COUNT(*) FROM asks WHERE job_id=? AND status='pending'", [jid]), 0);
}

#[test]
fn a_file_goes_up_from_the_workshop_only() {
    let (app, said) = room("google-drive", |path, body| match path {
        "/drive" => (200, json!({"id": "file-1", "name": "표지.txt", "size": "6", "sha256Checksum": sha256_hex("초안".as_bytes())})),
        _ => kind(path, body),
    });
    let app = &app;
    sign_in(app, json!(["drive"]), "");
    let jid = job(app, "표지를 내 드라이브에 올려 줘", "super");
    let shop = conf::workshop_dir();
    write_file(&shop.join("drafts/표지.txt"), "초안".as_bytes()).unwrap();
    write_file(&shop.join("drafts/password.txt"), b"x").unwrap();
    write_file(&shop.join("표지.txt"), b"x").unwrap();
    for no in ["drafts/password.txt", "표지.txt", "drafts/../표지.txt", "C:\\Windows\\win.ini"] {
        assert!(drive_upload(app, jid, &json!({"file": no})).is_err(), "{no}");
    }
    let got = drive_upload(app, jid, &json!({"file": "drafts/표지.txt"})).unwrap();
    assert_eq!((&got["id"], &got["verified"]), (&json!("file-1"), &json!("checksum")));
    let sent = said.lock().last().unwrap().2.clone();
    assert!(sent.contains("{\"name\":\"표지.txt\",\"mimeType\":\"text/plain") && sent.contains("초안"), "{sent}");
    // 답한 파일이 보낸 것과 다르면 됐다고 하지 않는다
    write_file(&shop.join("drafts/표지.txt"), "다른 글".as_bytes()).unwrap();
    assert!(drive_upload(app, jid, &json!({"file": "drafts/표지.txt"})).unwrap_err().msg.contains("원본이 달라요"));
}

#[test]
fn a_job_is_told_which_tool_sends() {
    let (app, _) = room("google-note", kind);
    let app = &app;
    assert!(job_note("mail", true, false).is_none(), "이은 계정이 없으면 이 길을 말하지 않는다");
    sign_in(app, json!(["mail"]), "학교");
    assert!(job_note("mail", true, false).unwrap().contains("plop_gmail_send"));
    assert!(job_note("mail", false, false).is_none() && job_note("drive", false, true).is_none());
    conf::patch("connectors", json!({"off": ["mail"]})).unwrap();
    assert!(job_note("mail", true, false).is_none());
    conf::patch("connectors", json!({"off": []})).unwrap();
}

#[test]
fn every_sentence_has_its_english() {
    let said = [
        "Google Cloud에서 데스크톱 앱 유형의 OAuth JSON을 선택하세요.",
        pc!("이 PC에 등록해 둔 앱이 없어요."),
        "Google 연결을 확인해 주세요. 해제하지 못했어요.",
        "받는 사람  friend@example.com",
        "파일  cover.txt (1KB)",
        "새 파일로 저장하며 공유하지 않아요.",
        "그 파일을 찾지 못했어요. 작업실 안의 경로를 적어 주세요.",
        pc!("이 PC 에서 로그인 응답을 받을 준비를 하지 못했어요. 방화벽이나 백신을 확인해 주세요."),
    ];
    assert_eq!(crate::testing::without_english(said.map(String::from)), [""; 0]);
}
