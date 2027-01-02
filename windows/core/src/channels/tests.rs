//! 가짜 텔레그램과 Slack 으로 잇기, 받기, 보내기를 해 본다.
use super::*;
use crate::engines::own_app;
use crate::testing::{web, Said};
use std::sync::Arc;

const TOKEN: &str = "123456789:ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghi";
const SECRET: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghi";

/// 진짜 AI 가 이 PC 에 있어도 부르지 않게 한 빈 plop.
fn room(name: &str, channels: Value) -> A {
    let app = own_app();
    crate::temp::data(name);
    conf::save(json!({"engines": {"claude": {"bin": "/none/claude"}}, "channels": channels})).unwrap();
    (talk::held::PIECE.start)(&app);
    app
}

fn post(app: &A, path: &str, body: Value) -> (u16, Value) {
    crate::http::test_call(app, "POST", path, body)
}

/// 줄에 넣어 둔 말을 달라는 만큼 주는 텔레그램. 다른 부름에는 잘 됐다고 한다.
fn telegram(list: Arc<Mutex<Vec<Value>>>) -> (String, Said) {
    web(move |path, body| {
        if !path.contains(SECRET) {
            return (401, json!({"ok": false, "description": "Unauthorized"}));
        }
        let result = match path.rsplit('/').next().unwrap() {
            "getMe" => json!({"id": 1, "username": "my_plop_bot"}),
            "getUpdates" => {
                let from = int(&parse(body)["offset"]);
                let news: Vec<Value> = list.lock().iter().filter(|u| int(&u["update_id"]) >= from).cloned().collect();
                if news.is_empty() {
                    std::thread::sleep(Duration::from_millis(50));
                }
                json!(news)
            }
            _ => json!({"message_id": 1}),
        };
        (200, json!({"ok": true, "result": result}))
    })
}

fn update(id: i64, chat: i64, text: &str, date: f64) -> Value {
    json!({"update_id": id, "message": {"text": text, "date": date as i64, "from": {"id": chat, "first_name": "하늘"}, "chat": {"id": chat, "type": "private"}}})
}

/// 텔레그램이나 Slack 으로 나간 글.
fn sent(said: &Said) -> Vec<String> {
    let said = said.lock();
    let words = |body: &str| match parse(body) {
        v if v.is_object() => st(&v["text"]).to_string(),
        _ => url::form_urlencoded::parse(body.as_bytes()).find(|(k, _)| k == "text").map(|(_, v)| v.into_owned()).unwrap_or_default(),
    };
    said.iter().filter(|(p, ..)| p.ends_with("sendMessage") || p.ends_with("postMessage")).map(|(_, _, b)| words(b)).collect()
}

fn until(what: &str, mut ok: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(15);
    while !ok() {
        assert!(Instant::now() < end, "{what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn news(kind: &str, extra: Value) -> News {
    News { kind: kind.into(), title: "보고서".into(), text: "표를 고쳤어요".into(), extra }
}

#[test]
fn a_telegram_bot_is_linked_by_the_first_word_sent_to_it() {
    // 어제 다른 사람이 봇에 남긴 말로는 이어지지 않는다
    let list = Arc::new(Mutex::new(vec![update(7, 66, "누구세요", now() - 86400.0)]));
    let (base, said) = telegram(list.clone());
    let app = &room("tg-link", json!({"telegram": {"type": "telegram", "api": base}}));
    assert_eq!(telegram::status(app)["state"], "none");
    assert_eq!(post(app, "/channels/telegram/link", json!({"token": "abc"})).0, 400);
    let wrong = format!("123456789:{}", "x".repeat(35));
    let (code, v) = post(app, "/channels/telegram/link", json!({"token": wrong}));
    assert_eq!((code, st(&v["error"])), (400, "키가 맞지 않아요(401)."));
    let (_, v) = post(app, "/channels/telegram/link", json!({"token": TOKEN}));
    assert_eq!((&v["state"], &v["bot"], v["steps"].as_array().map(Vec::len)), (&json!("waiting"), &json!("my_plop_bot"), Some(4)));
    assert!(keybox::value("telegram-bot").is_none(), "이어지기 전에는 쓰던 키를 바꾸지 않는다");
    list.lock().push(update(8, 55, "안녕", now()));
    until("이어지지 않았다", || telegram::status(app)["state"] == "linked");
    let v = telegram::status(app);
    assert_eq!((&v["linked"], &v["who"], &v["on"]), (&json!("telegram"), &json!("하늘"), &json!(true)));
    let c = conf::get()["channels"]["telegram"].clone();
    assert_eq!((&c["chat_id"], &c["key"], &c["events"]), (&json!(55), &json!("telegram-bot"), &json!(["ask", "failed", "msg"])));
    assert_eq!(keybox::value("telegram-bot").as_deref(), Some(TOKEN));
    until("인사가 가지 않았다", || sent(&said).iter().any(|t| t.starts_with("plop 과 이어졌어요")));
    assert!(!c.to_string().contains(SECRET), "설정에는 키의 이름만 적는다");
    assert_eq!(app.store.n("SELECT COUNT(*) FROM talk", []), 0, "잇느라 보낸 말은 맡기지 않는다");
}

#[test]
fn only_the_linked_person_is_heard_and_each_line_once() {
    let list = Arc::new(Mutex::new(vec![
        update(1, 66, "남이 시키는 말", now()),
        update(2, 55, "/start", now()),
        update(3, 55, "꺼져 있을 때 쓴 말", now() - 7200.0),
        update(4, 55, "고래는 왜 물을 뿜어?", now()),
    ]));
    let (base, said) = telegram(list);
    let conf = json!({"type": "telegram", "key": "tg-read", "chat_id": 55, "api": base, "inbound": true, "events": []});
    let app = &room("tg-read", json!({"tg": conf}));
    keybox::put(&app.store, &json!({"name": "tg-read", "value": TOKEN})).unwrap();
    tick(app);
    until("답이 가지 않았다", || sent(&said).len() == 2);
    let told = sent(&said);
    assert!(told[0].contains("꺼져 있던 동안") && told[1].contains("쓸 수 있는 AI 가 없어요"), "{told:?}");
    let lines: Vec<String> = app.store.q("SELECT text FROM talk WHERE role='me' ORDER BY id", []).iter().map(|r| r.s("text").to_string()).collect();
    assert_eq!(lines, ["꺼져 있을 때 쓴 말", "고래는 왜 물을 뿜어?"]);
    assert_eq!(app.store.get("telegram_offset:123456789"), json!(5));
    post(app, "/channels/telegram", json!({"on": false}));
    until("끈 뒤에도 읽고 있다", || app.of::<Post>().readers.lock().is_empty());
    assert_eq!(post(app, "/channels/telegram", json!({"on": "네"})).0, 400);
}

#[test]
fn notices_go_where_they_are_wanted() {
    let app = &room("ch-wants", json!({}));
    let c = |events: Value| Channel { name: "x".into(), conf: json!({"type": "telegram", "events": events}) };
    let wants = |c: &Channel, n: News| c.wants(&app.store, &n);
    let some = c(json!(["ask"]));
    assert!(wants(&some, news("ask", json!({}))) && wants(&some, news("turn", json!({}))) && !wants(&some, news("done", json!({}))));
    let plain = c(Value::Null);
    assert!(wants(&plain, news("failed", json!({}))) && !wants(&plain, news("done", json!({}))) && !wants(&plain, news("clear", json!({"level": 1}))));
    // 여기서 맡긴 일의 끝은 고르지 않았어도 여기서 알린다
    let entry = app.store.add_entry("표를 고쳐 줘", "telegram", None);
    let job = app.store.add_job(crate::store::NewJob { entry: Some(entry), title: "표".into(), raw: "표".into(), ..Default::default() });
    assert!(wants(&some, news("done", json!({"id": job}))) && !wants(&some, news("done", json!({"id": job + 1}))));
    assert_eq!(news("done", json!({})).words(), "[끝남] 보고서\n표를 고쳤어요");
}

#[test]
fn a_refused_notice_is_shown_as_a_problem_without_the_key() {
    let (base, _) = web(|_, _| (403, json!({"ok": false, "description": "Forbidden: bot was blocked by the user"})));
    let app = &room("tg-lost", json!({"tg": {"type": "telegram", "key": "tg-lost", "chat_id": 55, "api": base, "events": ["ask"]}}));
    keybox::put(&app.store, &json!({"name": "tg-lost", "value": TOKEN})).unwrap();
    notify(app, "ask", "확인", "지울까요?", &json!({}));
    let problems = || {
        let mut m = Map::new();
        (diag::PIECE.state)(app, &mut m);
        json!(m)
    };
    until("문제가 보이지 않는다", || problems().to_string().contains("link:ch:tg"));
    let all = problems().to_string();
    assert!(all.contains("봇과의 대화가 막혀 있어요") && !all.contains(SECRET), "{all}");
    conf::patch("channels", json!({"tg": {"type": "telegram", "off": true}})).unwrap();
    tick(app);
    assert!(!problems().to_string().contains("link:ch:tg"));
}

#[test]
fn long_text_is_cut_at_line_ends() {
    assert_eq!(pieces("가나\n다라\n마", 5), ["가나\n", "다라\n마"]);
    assert_eq!(pieces("가나다라마바사", 3), ["가나다", "라마바", "사"]);
    assert_eq!(pieces("😀😀😀", 4), ["😀😀", "😀"]);
    assert!(pieces(" \n", 5).is_empty());
}

/// DM 하나와 채널 하나가 있는 Slack. 같은 말은 oldest 뒤의 것만 준다.
fn slack(dm: Arc<Mutex<Vec<Value>>>, room: Arc<Mutex<Vec<Value>>>) -> (String, Said) {
    web(move |path, body| {
        let form: HashMap<String, String> = url::form_urlencoded::parse(body.as_bytes()).into_owned().collect();
        let v = match path.rsplit('/').next().unwrap() {
            "auth.test" => json!({"ok": true, "team": "우리 팀", "user": "plop", "user_id": "UBOT0001"}),
            "conversations.open" => json!({"ok": true, "channel": {"id": "D0001"}}),
            "conversations.history" => {
                let from: f64 = form["oldest"].parse().unwrap();
                let list = if form["channel"] == "D0001" { &dm } else { &room };
                let news: Vec<Value> = list.lock().iter().rev().filter(|m| st(&m["ts"]).parse::<f64>().unwrap() > from).cloned().collect();
                json!({"ok": true, "messages": news})
            }
            _ => json!({"ok": true}),
        };
        (200, v)
    })
}

#[test]
fn slack_is_linked_turned_off_and_needs_a_person() {
    let (base, said) = slack(Default::default(), Default::default());
    let app = &room("slack-link", json!({"slack": {"type": "slack", "api": base, "off": true}}));
    let key = "xoxb-1234567890-abcdefghij";
    assert_eq!(slack::status(), json!({"linked": false, "on": false}));
    assert_eq!(post(app, "/channels/slack/link", json!({"token": "xoxp-1"})).0, 400);
    assert_eq!(post(app, "/channels/slack/link", json!({"token": key, "user": "나"})).0, 400);
    let (code, v) = post(app, "/channels/slack/link", json!({"token": key}));
    assert_eq!((code, &v["team"], &v["bot"], &v["on"]), (200, &json!("우리 팀"), &json!("plop"), &json!(false)));
    assert_eq!(said.lock()[0].1, format!("Bearer {key}"));
    assert_eq!(slack::status(), json!({"linked": true, "on": false}));
    assert_eq!(post(app, "/channels/slack", json!({"on": true})).0, 400, "받을 사람을 모른다");
    post(app, "/channels/slack/link", json!({"token": key, "user": "U0000001", "channel": "C0000001"}));
    let c = conf::get()["channels"]["slack"].clone();
    assert_eq!((&c["user"], &c["watch"], &c["off"]), (&json!("U0000001"), &json!(["C0000001"]), &json!(true)));
    assert_eq!(post(app, "/channels/slack", json!({"on": true})), (200, json!({"on": true})));
    conf::save(json!({"channels": null})).unwrap();
    assert_eq!(post(app, "/channels/slack", json!({"on": true})).0, 404);
}

#[test]
fn slack_hears_my_dm_and_my_mentions_and_answers_in_the_thread() {
    let ts = |after: f64| format!("{:.6}", now() + after);
    let old = json!({"user": "U0000001", "text": "켜기 전에 쓴 말", "ts": ts(-60.0)});
    let (dm, rooms) = (Arc::new(Mutex::new(vec![old])), Arc::new(Mutex::new(vec![])));
    let (base, said) = slack(dm.clone(), rooms.clone());
    let conf = json!({"type": "slack", "key": "slack-read", "user": "U0000001", "watch": ["C0000001"], "api": base, "inbound": true, "events": []});
    let app = &room("slack-read", json!({"slack": conf}));
    keybox::put(&app.store, &json!({"name": "slack-read", "value": "xoxb-1234567890-abcdefghij"})).unwrap();
    let c = Channel::of("slack").unwrap();
    app.of::<Post>().readers.lock().insert("slack".into(), c.clone());
    let ready = slack::open(&c).unwrap();
    slack::round(app, &c, &ready).unwrap(); // 처음에는 지금부터
    let asked = ts(1.0);
    dm.lock().push(json!({"user": "U0000001", "text": "이 글 &lt;요약&gt; <https://a.example/b|여기>", "ts": asked}));
    rooms.lock().extend([
        json!({"user": "U0000002", "text": "<@UBOT0001> 남이 시키는 말", "ts": ts(1.1)}),
        json!({"user": "U0000001", "text": "부르지 않은 말", "ts": ts(1.2)}),
        json!({"bot_id": "B1", "user": "U0000001", "text": "<@UBOT0001> 봇의 말", "ts": ts(1.3)}),
        json!({"user": "U0000001", "text": "<@UBOT0001> 회의록 정리해 줘", "ts": ts(1.4)}),
    ]);
    slack::round(app, &c, &ready).unwrap();
    slack::round(app, &c, &ready).unwrap();
    until("답이 가지 않았다", || sent(&said).len() == 2);
    let lines: Vec<String> = app.store.q("SELECT text FROM talk WHERE role='me' ORDER BY id", []).iter().map(|r| r.s("text").to_string()).collect();
    assert_eq!(lines, ["이 글 <요약> https://a.example/b", "회의록 정리해 줘"]);
    assert!(said.lock().iter().any(|(p, _, b)| p.ends_with("postMessage") && b.contains(&format!("thread_ts={asked}")) && b.contains("channel=D0001")));
}

#[test]
fn a_webhook_gets_the_shape_it_asked_for() {
    let (base, said) = web(|_, _| (200, json!({})));
    let app = &room("hook", json!({}));
    keybox::put(&app.store, &json!({"name": "hook-key", "value": "hook-secret-1"})).unwrap();
    let send = |more: Value| {
        let mut conf = json!({"type": "webhook", "url": format!("{base}/topic")});
        more.as_object().unwrap().iter().for_each(|(k, v)| conf[k] = v.clone());
        Channel { name: "ntfy".into(), conf }.send(&news("done", json!({"id": 3})))
    };
    send(json!({"key": "hook-key"})).unwrap();
    send(json!({"format": "text"})).unwrap();
    send(json!({"format": "discord", "headers": {"X-Room": "a"}})).unwrap();
    let got = said.lock().clone();
    assert_eq!((&got[0].1[..], parse(&got[0].2)), ("Bearer hook-secret-1", json!({"id": 3, "kind": "done", "title": "보고서", "text": "표를 고쳤어요"})));
    assert_eq!(got[1].2, "[끝남] 보고서\n표를 고쳤어요");
    assert_eq!(parse(&got[2].2)["content"], "[끝남] 보고서\n표를 고쳤어요");
    assert!(send(json!({"url": "file:///etc/passwd"})).is_err());
}

#[test]
fn what_the_screen_shows_is_in_english_too() {
    let said = [
        "텔레그램에 알림을 보내지 못했어요(봇과의 대화가 막혀 있어요).",
        "텔레그램에서 쓴 말을 받지 못하고 있어요(이 봇을 다른 프로그램이 이미 읽고 있어요. plop 전용 봇을 따로 만들어 주세요.).",
        "Slack에 알림을 보내지 못했어요(Slack 이 거절했어요(no_permission)).",
        "Slack 에서 쓴 말을 받지 못하고 있어요(봇이 그 채널에 들어 있지 않아요).",
        "10분 안에 봇에게 온 말이 없어요. 봇에게 말을 보낸 뒤 다시 이어 주세요.",
        "plop 과 이어졌어요. 여기서 보낸 말은 plop 에 맡겨지고, 확인할 일은 여기로 알려 줄게요.",
        "일 목록에 올렸어요 (2개).",
        "꺼진 채로 넣었어요. 켜면 내 DM 과 멘션을 몇 초마다 읽어요.",
        "텔레그램에 연결하지 못했어요(시간 초과).",
        "텔레그램에서 @BotFather 를 찾아 /newbot 을 보내요.",
        "그 키를 여기 붙여 넣어요. plop 은 키를 키 보관소에만 둬요.",
    ];
    assert_eq!(crate::testing::without_english(said), Vec::<String>::new());
}
