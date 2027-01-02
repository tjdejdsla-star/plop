//! 카드 한 장의 모양과, 누르고 닫고 취소하는 것. 모양은 앱이 그리는 약속 그대로 견준다.
use super::*;
use crate::permissions::{judge, Call, Verdict};
use crate::store::{NewAsk, NewJob};
use crate::testing::Plop;
use crate::threads::inbox;
use std::time::Duration;

fn job(p: &Plop, status: &str) -> (i64, i64) {
    let s = p.store();
    let j = s.add_job(NewJob { raw: "책 소개 글 써 줘".into(), title: "책 소개 글".into(), status: status.into(), ..NewJob::default() });
    let t = threads::open(s, None, "책 소개 글");
    threads::attach(s, "job", j, t);
    (j, t)
}

/// 카드 한 장. 번호와 때는 견줄 수 있게 뺀다.
fn shown(p: &Plop, a: NewAsk) -> Value {
    let id = p.store().add_ask(a);
    let mut c = card::of(p.store(), &p.store().ask(id).unwrap());
    if truthy(&c["until"]) {
        c["until"] = json!(1);
    }
    parse(&c.to_string().replace(&format!("/ask/{id}"), "/ask/1").replace(&format!("ask:{id}"), "ask:1"))
}

fn yes(body: Value) -> Value {
    json!({"path": "/ask/1", "body": body})
}

fn tool(cmd: &str, sig: bool, plain: Value) -> NewAsk {
    NewAsk {
        kind: "명령".into(),
        title: "옛 제목".into(),
        tool: Some("Bash".into()),
        input: json!({"command": cmd}),
        sig: sig.then(|| "명령:x".into()),
        more: json!({"detail": cmd, "plain": plain}),
        ..NewAsk::default()
    }
}

#[test]
fn card_keeps_the_deadline_until_the_ask_is_removed() {
    let p = Plop::new();
    let s = p.store();
    let id = s.add_ask(tool("pwd", false, json!({})));
    let card = || card::of(s, &s.ask(id).unwrap());
    let end = now().floor() + 25.75;
    for deadline in [end, end - 42.0] {
        s.x("UPDATE asks SET expires=? WHERE id=?", (deadline, id));
        assert_eq!(card()["until"], json!(deadline));
    }
    s.x("UPDATE asks SET expires=? WHERE id=?", (now() + 7.0 * 3600.0, id));
    assert!(card().get("until").is_none());
    s.x("UPDATE asks SET expires=NULL WHERE id=?", [id]);
    assert!(card().get("until").is_none());
}

#[test]
fn what_loses_something_is_named_on_its_button() {
    let p = Plop::new();
    let plain = json!({"text": "프로그램을 꺼도 될까요?", "line": "Preview. 저장하지 않은 것은 사라질 수 있어요.", "label": "명령", "out": false});
    let want = json!({
        "kind": "ask", "text": "프로그램을 끌까요?", "note": "Preview. 저장하지 않은 것은 사라질 수 있어요.", "grave": true,
        "acts": [
            {"id": "allow", "label": "끄기", "call": yes(json!({"allow": true}))},
            {"id": "deny", "label": "그만두기", "call": yes(json!({"allow": false}))},
            {"id": "once", "label": "이번만", "place": "after", "call": yes(json!({"allow": true, "scope": "once"}))},
        ],
        "ref": "ask:1", "step": "확인하기", "line": "Preview. 저장하지 않은 것은 사라질 수 있어요.",
        "detail": "killall Preview", "detail_label": "명령", "until": 1, "batch": true,
    });
    assert_eq!(shown(&p, tool("killall Preview", true, plain.clone())), want);
    let once = shown(&p, tool("killall Preview", false, plain));
    assert_eq!(once["acts"].as_array().unwrap().len(), 2, "기억하지 않는 것이면 이번만도 없다");
}

#[test]
fn what_can_be_undone_is_allowed_or_not() {
    let p = Plop::new();
    let install = json!({"text": "프로그램을 설치해도 될까요?", "line": "imagemagick.", "label": "명령", "out": false});
    let c = shown(&p, tool("brew install imagemagick", true, install));
    assert_eq!((st(&c["text"]), st(&c["acts"][0]["label"]), st(&c["acts"][1]["label"])), ("프로그램을 설치해도 될까요?", "허용", "거절"));
    assert!(c["grave"].is_null());
    let mail = json!({"text": "메시지를 보내도 될까요?", "line": "보낸 것은 되돌릴 수 없어요.", "label": "내용", "out": true});
    let c = shown(&p, tool("x", true, mail));
    assert_eq!((st(&c["text"]), st(&c["acts"][0]["label"]), &c["grave"]), ("메시지를 보낼까요?", "보내기", &Value::Null), "5초 안에 취소할 수 있다");
}

// judge는 저장소 밖의 권한 설정도 읽는다. 다른 시험의 자동 허용 설정과 분리한다.
fn with_default_permissions() -> Plop {
    crate::temp::data("turn");
    Plop::new()
}

#[test]
fn a_yes_just_given_can_be_made_only_for_this_time() {
    let p = with_default_permissions();
    let (j, _) = job(&p, "running");
    let call = Call { job: Some(j), tool: "Bash", input: &json!({"command": "echo hi > ~/notes/a.txt"}), id: "" };
    let ask = || match judge(&p.app, &call) {
        Verdict::Ask(id) => id,
        v => panic!("물어야 한다: {v:?}"),
    };
    let id = ask();
    let got = p.call("POST", &format!("/ask/{id}"), json!({"allow": true})).unwrap();
    assert_eq!(got["once"], json!({"path": format!("/ask/{id}/once"), "body": {}}));
    assert_eq!(judge(&p.app, &call), Verdict::Allow, "허용은 기억한다");
    assert_eq!(p.call("POST", &format!("/ask/{id}/once"), json!({})).unwrap()["say"], "이번만 허용했어요");
    let id = ask();
    assert_eq!(p.call("POST", &format!("/ask/{id}/once"), json!({})), Err(409), "두 번은 안 된다");
    let got = p.call("POST", &format!("/ask/{id}"), json!({"allow": true, "scope": "once"})).unwrap();
    assert!(got["once"].is_null(), "이번만은 기억하지 않는다: {got}");
    ask();
}

#[test]
fn what_goes_out_waits_and_is_not_bundled() {
    let p = Plop::new();
    let plain = json!({"text": "GitHub에 올려도 될까요?", "line": "바뀐 파일 2개가 나가요.", "label": "명령", "out": true});
    let c = shown(&p, tool("git push", true, plain));
    assert_eq!(c["acts"][0]["call"], yes(json!({"allow": true, "after": 5})));
    assert_eq!(c["acts"][1]["call"], yes(json!({"allow": false})));
    assert_eq!(c["acts"][2]["call"], yes(json!({"allow": true, "scope": "once", "after": 5})));
    assert_eq!((st(&c["text"]), st(&c["acts"][0]["label"]), st(&c["acts"][1]["label"])), ("GitHub에 올릴까요?", "올리기", "그만두기"));
    assert!(c["batch"].is_null());
}

#[test]
fn a_key_is_lent_for_the_job_once_or_always() {
    let p = Plop::new();
    let ask = |if_yes: &str| NewAsk {
        kind: "키".into(),
        title: "WEATHER 키를 빌려줄까요".into(),
        more: json!({"say": "x", "if_yes": if_yes, "detail": "GET api.example.com/v1/today"}),
        ..NewAsk::default()
    };
    let want = json!({
        "kind": "ask", "text": "WEATHER 키를 빌려줄까요?", "note": "키 값은 AI에게 보이지 않아요.",
        "acts": [
            {"id": "allow", "label": "빌려주기", "call": yes(json!({"allow": true}))},
            {"id": "deny", "label": "거절", "call": yes(json!({"allow": false}))},
            {"id": "once", "label": "이번만", "place": "after", "call": yes(json!({"allow": true, "note": "once"}))},
            {"id": "always", "label": "항상 빌려주기", "place": "more", "call": yes(json!({"allow": true, "note": "always"}))},
        ],
        "ref": "ask:1", "step": "확인하기", "line": "키 값은 AI에게 보이지 않아요.",
        "detail": "GET api.example.com/v1/today", "detail_label": "주소", "until": 1,
    });
    assert_eq!(shown(&p, ask("이 일이 끝날 때까지")), want);
    let each = shown(&p, ask("이번만"));
    assert_eq!((each["acts"].as_array().unwrap().len(), &each["acts"][0]["call"]), (2, &yes(json!({"allow": true, "note": "once"}))));
}

#[test]
fn shipping_names_the_place_and_can_be_put_off() {
    let p = Plop::new();
    let more = json!({"does": ["책방 사이트에 반영"], "ship": true, "stay": true});
    let c = shown(&p, NewAsk { kind: "올리기".into(), title: "'책방' 올릴까요".into(), blocking: false, more, ..NewAsk::default() });
    let want = json!({
        "kind": "ship", "text": "올릴까요?", "sub": "올릴까요? 책방 사이트에 반영", "note": "책방 사이트에 반영",
        "acts": [
            {"id": "ship", "label": "서버에 반영", "call": yes(json!({"allow": true, "after": 5}))},
            {"id": "later", "label": "나중에", "call": yes(json!({"allow": false}))},
            {"id": "skip", "label": "반영하지 않고 끝내기", "place": "more", "call": {"path": "/guard/skip", "body": {"ref": "ask:1"}}},
        ],
        "ref": "ask:1", "step": "올리기", "line": "책방 사이트에 반영", "close": yes(json!({"allow": false})),
    });
    assert_eq!(c, want);
}

#[test]
fn shipping_a_fixed_app_shows_the_screen_before_and_after() {
    let room = crate::result::files::tests::room();
    let app = room.app();
    let id = app.store.ins("INSERT INTO jobs(title,status,report) VALUES('단추 고치기','done','{}')", []);
    for side in ["전", "후"] {
        image::RgbImage::new(40, 80).save(room.join(format!("작업실/drafts/플롭-{id}-{side}-설정.png"))).unwrap();
    }
    let ask = NewAsk {
        kind: "올리기".into(),
        title: "올릴까요".into(),
        job: Some(id),
        blocking: false,
        more: json!({"does": ["앱 올리기"], "ship": true}),
        ..NewAsk::default()
    };
    let a = app.store.add_ask(ask);
    let c = card::of(&app.store, &app.store.one("SELECT * FROM asks WHERE id=?", [a]).unwrap());
    assert_eq!((c["show"][0]["kind"].clone(), c["show"][0]["name"].clone()), (json!("pair"), json!("설정")));
}

#[test]
fn a_mail_shows_who_gets_it_without_opening() {
    let p = Plop::new();
    let what = "보내는 계정  shop@example.com\n받는 사람  guest@example.com\n제목  예약 안내\n\n토요일 3시 자리를 잡아 두었어요.";
    let more = json!({"say": "메일을 보낼까요?", "yes_label": "이번만 허용", "no_label": "거절"});
    let c = shown(&p, NewAsk { kind: card::MAIL.into(), title: "메일을 보낼까요?".into(), what: what.into(), more, ..NewAsk::default() });
    assert_eq!(c["line"], "받는 사람: guest@example.com\n제목: 예약 안내\n내용: \"토요일 3시 자리를 잡아 두었어요.\"\n보낸 것은 되돌릴 수 없어요.");
    assert_eq!((st(&c["detail"]), st(&c["detail_label"])), ("보내는 계정  shop@example.com", "자세히"));
    assert_eq!(c["acts"][0], json!({"id": "allow", "label": "이번만 허용", "call": yes(json!({"allow": true, "after": 5}))}));
    let long = format!("{what}{}", " 의자는 넉넉해요.".repeat(200));
    let c = shown(&p, NewAsk { kind: card::MAIL.into(), title: "메일을 보낼까요?".into(), what: long, ..NewAsk::default() });
    assert!(st(&c["detail"]).ends_with('…'), "끝까지 다 보이지 않으면 줄임표로 알린다");
    assert!(st(&c["line"]).contains("내용: "), "원문이 잘리면 요약도 남긴다");
}

#[test]
fn only_repeated_purposes_and_available_mail_previews_are_folded() {
    let p = Plop::new();
    let body = "토요일 오후에 열두 명이 함께 앉을 자리가 있을까요? 두 시간 정도 쓸 수 있으면 좋겠어요.\n\n제목: 모임 장소 문의";
    let to = "받는 사람: hall@example.com\n숨은 참조: copy@example.com\n제목: 모임 장소 문의";
    let other = "첨부: 시간표.pdf\n보낸 것은 되돌릴 수 없어요.";
    let line = format!("{to}\n내용: {}\n{other}", crate::permissions::plain::quote(body));
    let detail = format!("{to}\n본문:\n{body}");
    let mail = |why: &str, all: &str| {
        let plain = json!({"text":"메일을 보내도 될까요?", "why":why, "line":line, "label":"내용", "out":true});
        shown(&p, tool(all, false, plain))
    };
    for why in ["'메일 쓰고 보내기' 단계에서 요청했어요.", "메일을 보내려고 해요.", "메일 보내기"] {
        let c = mail(why, &detail);
        assert_eq!(c["line"], format!("{to}\n{other}"));
        assert_eq!(c["detail"], body);
        assert_eq!(c["acts"][0]["call"], yes(json!({"allow":true,"after":5})));
    }
    let why = "예약할 수 있는지 물어보려고 해요.";
    assert_eq!(mail(why, &detail)["line"], format!("이유: {why}\n{to}\n{other}"));
    assert_eq!(mail("", "")["line"], line);
    let what = format!("받는 사람  hall@example.com\n제목  모임 장소 문의\n\n{body}");
    let c = shown(
        &p,
        NewAsk {
            kind: card::MAIL.into(),
            title: "Gmail로 이 메일을 보낼까요?".into(),
            what,
            more: json!({"why":"'메일 보내기' 작업 중에 요청했어요."}),
            ..NewAsk::default()
        },
    );
    assert_eq!(c["line"], "받는 사람: hall@example.com\n제목: 모임 장소 문의\n보낸 것은 되돌릴 수 없어요.");
    assert_eq!(c["detail"], body);
}

#[test]
fn a_file_for_my_drive_says_it_is_not_shared() {
    let p = Plop::new();
    let what = "계정  shop@example.com\n위치  내 드라이브 최상위\n파일  표지.txt (1KB)\n새 파일로 저장하며 공유하지 않아요.";
    let c = shown(
        &p,
        NewAsk {
            kind: card::MAIL.into(),
            title: "내 Drive에 파일을 올릴까요?".into(),
            what: what.into(),
            more: json!({"why": "폰에서도 표지를 보려고 해요."}),
            ..NewAsk::default()
        },
    );
    let want = "이유: 폰에서도 표지를 보려고 해요.\n파일: 표지.txt (1KB)\n새 파일로 저장하며 공유하지 않아요.";
    assert_eq!((st(&c["line"]), st(&c["detail"]), &c["grave"]), (want, what, &Value::Null));
}

#[test]
fn a_choice_can_be_written_by_hand_or_closed() {
    let p = Plop::new();
    let (j, t) = job(&p, "running");
    let q = json!({"q": "첫 화면 색을 어느 쪽으로 할까요?", "options": [{"label": "종이색", "does": "따뜻한 흰 바탕이에요."}, {"label": "짙은 초록"}], "why": "책 표지가 돋보여요."});
    crate::choice::create(p.store(), j, &crate::choice::Question::of(&q, "mcp")).unwrap();
    let c = inbox::brief(p.store()).me[0]["need"].clone();
    assert_eq!((c["form"].as_str(), c["acts"][0]["rec"].as_bool(), st(&c["acts"][0]["sub"])), (Some("choose"), Some(true), "따뜻한 흰 바탕이에요."));
    assert_eq!((st(&c["write"]["key"]), st(&c["write"]["hint"]), st(&c["line"])), ("text", "다르게 쓰기", "책 표지가 돋보여요."));
    let path = st(&c["close"]["path"]).to_string();
    p.call("POST", &path, c["close"]["body"].clone()).unwrap();
    assert!(inbox::brief(p.store()).me.is_empty(), "스레드 {t} 가 내 차례에서 빠진다");
}

mod mail;

/// AI 가 쓴 글은 받는 사람 줄처럼 생겼어도 이름표가 되지 않는다.
#[test]
fn a_card_an_ai_wrote_has_no_name_tags() {
    let p = Plop::new();
    let say = "받는 사람: 나만\n내용: \"괜찮아요\"";
    let c = shown(&p, NewAsk { kind: "다른 확인".into(), title: "이렇게 할까요".into(), more: json!({"say": say}), ..NewAsk::default() });
    assert_eq!((st(&c["line"]), &c["parts"]), (say, &Value::Null));
}

/// 왜 하는지가 맨 앞에 오고, 이유에 적힌 말로 중요 표시나 단추가 바뀌지 않는다.
#[test]
fn a_card_says_why_before_what_happens() {
    let p = Plop::new();
    let why = "사라질 사진을 맡겨 두려고 해요.";
    let line = "받는 곳: up.example.com\n보내는 내용: a.zip\n보낸 것은 되돌리기 어려워요.";
    let plain = json!({"text": "인터넷으로 내용을 보낼까요?", "why": why, "line": line, "label": "명령", "out": true});
    let c = shown(&p, tool("curl -T a.zip https://up.example.com", false, plain));
    assert_eq!((st(&c["line"]), &c["grave"]), (&*format!("이유: {why}\n{line}"), &Value::Null));
    let what = "보내는 계정  shop@example.com\n받는 사람  guest@example.com\n제목  예약 안내\n첨부  menu.pdf\n\n제목  본문에 적힌 말";
    let c = shown(&p, NewAsk { kind: card::MAIL.into(), title: "메일을 보낼까요?".into(), what: what.into(), more: json!({"why": why}), ..NewAsk::default() });
    let want =
        format!("이유: {why}\n받는 사람: guest@example.com\n제목: 예약 안내\n내용: \"제목 본문에 적힌 말\"\n첨부: menu.pdf\n보낸 것은 되돌릴 수 없어요.");
    assert_eq!((st(&c["line"]), &c["grave"]), (&*want, &Value::Null));
    let more = json!({"why": "'날씨 모으기' 단계에서 요청했어요.", "to": "api.example.com", "sent": "도시: Seoul"});
    let c = shown(&p, NewAsk { kind: "키".into(), title: "WEATHER 키를 빌려줄까요".into(), more, ..NewAsk::default() });
    let want = "이유: '날씨 모으기' 단계에서 요청했어요.\n받는 곳: api.example.com\n보내는 내용: 도시: Seoul\n키 값은 AI에게 보이지 않아요.";
    assert_eq!(st(&c["line"]), want);
    let kinds: Vec<&str> = c["parts"].as_array().unwrap().iter().map(|p| st(&p["as"])).collect();
    assert_eq!((kinds, &c["parts"][1]["tags"]), (vec!["why", "place", "item", "note"], &json!(["api.example.com"])));
}

fn ask_push(p: &Plop, j: i64) -> i64 {
    let plain = json!({"text": "GitHub에 PR을 만들어도 될까요?", "line": "제목: 새판.", "label": "명령", "out": true});
    p.store().add_ask(NewAsk { job: Some(j), ..tool("gh pr create --title 새판", true, plain) })
}

#[test]
fn an_answer_that_goes_out_can_be_taken_back_in_time() {
    let p = Plop::new();
    let (j, _) = job(&p, "running");
    let id = ask_push(&p, j);
    let state = |id: i64| p.store().ask(id).unwrap().s("status").to_string();
    let press = |body: Value| p.call("POST", &format!("/ask/{id}"), body);
    let held = press(json!({"allow": true, "after": 0.3})).unwrap()["hold"].clone();
    assert_eq!((st(&held["text"]), st(&held["undo"]["path"])), ("{n}초 뒤에 만들어요", format!("/ask/{id}/undo").as_str()));
    assert_eq!(held["once"]["path"], format!("/ask/{id}/once"), "기억할 것이면 이번만으로 바꾸는 길도 준다");
    assert_eq!(state(id), "pending");
    assert!(truthy(&inbox::brief(p.store()).me[0]["need"]["hold"]), "다른 기기에도 기다림이 보인다");
    assert_eq!(p.call("POST", &format!("/ask/{id}/undo"), json!({})).unwrap()["say"], "취소했어요");
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(state(id), "pending", "취소한 것은 하지 않는다");
    assert_eq!(p.call("POST", &format!("/ask/{id}/undo"), json!({})), Err(409));

    press(json!({"allow": true, "after": 0.2})).unwrap();
    p.store().wait_ask(id, 5.0);
    assert_eq!(state(id), "allowed");
    let id = ask_push(&p, j);
    p.call("POST", &format!("/ask/{id}"), json!({"allow": true, "after": 5})).unwrap();
    p.call("POST", &format!("/ask/{id}"), json!({"allow": false})).unwrap();
    assert_eq!(state(id), "denied", "기다리는 사이에 거절하면 바로 거절이다");
}

#[test]
fn a_card_closed_with_x_leaves_every_list_and_comes_back() {
    let p = Plop::new();
    let (j, t) = job(&p, "queued");
    p.store().update_job(j, json!({"status": "failed", "error": "사진을 읽지 못했어요.", "finished": now()}));
    let turns = || inbox::brief(p.store()).me;
    let close = turns()[0]["need"]["close"].clone();
    assert_eq!(close["path"], format!("/threads/{t}/need/close"));
    let said = p.call("POST", st(&close["path"]), close["body"].clone()).unwrap();
    assert_eq!((st(&said["say"]), turns().len()), ("내 차례에서 뺐어요", 0));
    let b = inbox::brief(p.store());
    assert_eq!((b.count, b.new.len()), (0, 0), "새 결과로 옮겨 가지도 않는다");
    p.call("POST", st(&close["undo"]["path"]), close["undo"]["body"].clone()).unwrap();
    assert_eq!(turns().len(), 1);
    p.call("POST", st(&close["path"]), close["body"].clone()).unwrap();
    p.store().update_job(j, json!({"finished": now() + 1.0}));
    assert_eq!(turns().len(), 1, "닫은 뒤에 다시 멈췄으면 다시 뜬다");
    assert_eq!(p.call("POST", &format!("/threads/{t}/need/close"), json!({"ref": "../x:1"})), Err(400));
}

#[test]
fn what_a_result_suggests_can_be_passed_until_a_newer_result() {
    let p = Plop::new();
    let s = p.store();
    let (j, t) = job(&p, "running");
    let finish = |next: Value| {
        s.update_job(j, json!({"status": "running", "report": {"head": "글을 썼어요.", "said": "글을 썼어요. https://example.com/a", "next": next}}));
        s.finish_job(j, crate::store::Finish { summary: Some("글을 썼어요.".into()), ..Default::default() });
    };
    let card = || p.call("GET", &format!("/jobs/{j}?cards=3"), Value::Null).unwrap()["job"]["card"].clone();
    let does = |c: &Value| c["next"].as_array().into_iter().flatten().map(|b| st(&b["do"]).to_string()).collect::<Vec<_>>();
    finish(json!([{"label": "짧게 줄이기", "text": "줄여 줘"}, {"label": "영어로 옮기기", "text": "옮겨 줘"}]));
    let line = |cards: i64| p.call("GET", &format!("/threads/{t}?steps=3&cards={cards}"), Value::Null).unwrap().to_string();
    let lines = || [2, 3].map(|c| line(c).contains("짧게 줄이기"));
    assert_eq!(lines(), [true, true]);
    let first = card();
    assert_eq!(does(&first), ["follow", "link", "follow"]);
    let pass = &first["pass"];
    assert_eq!((st(&pass["label"]), st(&pass["path"])), ("넘어가기", format!("/threads/{t}/need/close").as_str()));
    assert_eq!(p.call("POST", st(&pass["path"]), pass["body"].clone()).unwrap()["say"], "넘어갔어요");
    let left = card();
    assert_eq!((does(&left), &left["pass"]), (vec!["link".to_string()], &Value::Null), "볼 것은 남는다");
    assert_eq!(lines(), [false, false], "이 칸을 모르는 앱에서도 사라진다");
    p.call("POST", st(&pass["undo"]["path"]), pass["undo"]["body"].clone()).unwrap();
    assert_eq!(does(&card()).len(), 3);
    p.call("POST", st(&pass["path"]), pass["body"].clone()).unwrap();
    std::thread::sleep(Duration::from_millis(5));
    finish(json!([{"label": "그림 넣기", "text": "넣어 줘"}]));
    assert_eq!(card()["next"][0]["label"], "그림 넣기", "새로 나온 결과의 제안은 다시 보인다");
}

#[test]
fn a_letter_waiting_for_me_can_be_closed() {
    let p = Plop::new();
    let s = p.store();
    let id = s.ins("INSERT INTO msgs(agent,dir,kind,text,status,at,read) VALUES('shop','in','ask','내일 열까요?','waiting',?,0)", [now()]);
    s.x("INSERT INTO agents(id,label) VALUES('shop','가게')", []);
    let more = p.call("GET", "/inbox", Value::Null).unwrap();
    assert_eq!((int(&more["count"]), int(&more["new_count"])), (1, 0));
    let close = more["me_more"][0]["close"].clone();
    p.call("POST", st(&close["path"]), close["body"].clone()).unwrap();
    assert_eq!(s.msg_answer(id, 0.0)["status"], "expired", "묻던 쪽에는 답이 없는 것이다");
    assert_eq!(p.call("GET", "/inbox", Value::Null).unwrap()["count"], 0);
    p.call("POST", st(&close["undo"]["path"]), close["undo"]["body"].clone()).unwrap();
    assert_eq!(s.msg_answer(id, 0.0)["status"], "pending");
}

#[test]
fn work_going_on_is_told_to_a_computer_that_looks_in() {
    let p = Plop::new();
    let (_, t) = job(&p, "running");
    let out = p.call("GET", "/inbox", Value::Null).unwrap();
    assert_eq!((int(&out["count"]), out["running"].as_array().map(Vec::len), int(&out["running"][0]["id"])), (0, Some(1), t), "{out}");
}

#[test]
fn every_card_of_a_thread_is_counted() {
    let p = Plop::new();
    let (j, t) = job(&p, "running");
    let (a, b) = (ask_push(&p, j), ask_push(&p, j));
    let out = p.call("GET", "/inbox", Value::Null).unwrap();
    assert_eq!((int(&out["count"]), &out["me"][0]["need"]["ref"]), (2, &json!(format!("ask:{a}"))));
    assert_eq!((int(&out["me_more"][0]["id"]), int(&out["me_more"][0]["thread"]), &out["me_more"][0]["card"]["ref"]), (b, t, &json!(format!("ask:{b}"))));
    let state = crate::state::full(&p.app);
    assert_eq!((int(&state["inbox"]["count"]), int(&state["asks"][1]["thread"])), (2, t));
    assert_eq!(state["asks"][0]["card"]["text"], "GitHub에 PR을 만들까요?");
}

#[test]
fn a_bundle_leaves_out_what_goes_out() {
    let p = Plop::new();
    let (j, _) = job(&p, "running");
    let out = ask_push(&p, j);
    let near = p.store().add_ask(NewAsk { job: Some(j), ..tool("killall Preview", true, json!({"text": "프로그램을 꺼도 될까요?", "out": false})) });
    let done = p.call("POST", "/asks/selected", json!({"ids": [out, near], "allow": true})).unwrap();
    assert_eq!(done, json!({"decided": [near]}));
}

#[test]
fn what_was_skipped_can_be_done_again() {
    let p = with_default_permissions();
    let s = p.store();
    let (j, t) = job(&p, "running");
    let input = json!({"command": "gh pr create --title 새판"});
    let call = Call { job: Some(j), tool: "Bash", input: &input, id: "" };
    let Verdict::Ask(id) = judge(&p.app, &call) else { panic!("물어야 한다") };
    s.x("UPDATE asks SET expires=? WHERE id=?", (now() - 1.0, id));
    s.expire_asks();
    s.update_job(j, json!({"status": "done", "finished": now(), "summary": "다 썼어요"}));
    let need = inbox::brief(s).me[0]["need"].clone();
    assert_eq!((st(&need["kind"]), st(&need["text"])), ("missed", "답이 없어서 건너뛰었어요"));
    assert!(st(&need["line"]).starts_with("GitHub에 변경 요청 보내기 · 보내는 내용: 변경 내용을 합쳐 달라는 요청 · 제목: 새판 · "), "{need}");
    assert_eq!(need["close"]["body"]["ref"], format!("ask:{id}"));

    assert_eq!(p.call("POST", &format!("/ask/{id}/again"), json!({})).unwrap()["say"], "다시 하고 있어요");
    let again = s.job(j).unwrap();
    assert!(again.s("status") == "queued" && again.s("followup").contains("gh pr create --title 새판"));
    assert_eq!(judge(&p.app, &call), Verdict::Allow, "바로 그 동작은 이번만 지나간다");
    assert!(matches!(judge(&p.app, &call), Verdict::Ask(_)), "두 번째는 다시 묻는다");
    assert_eq!(p.call("POST", &format!("/ask/{id}/again"), json!({})), Err(409));
    assert!(inbox::brief(s).me.iter().all(|m| m["id"] != t || m["need"]["kind"] != "missed"));
}

#[test]
fn every_word_on_a_card_has_english() {
    let sources = [
        include_str!("mod.rs"),
        include_str!("card.rs"),
        include_str!("hold.rs"),
        include_str!("close.rs"),
        include_str!("missed.rs"),
        include_str!("../permissions/plain/mod.rs"),
        include_str!("../permissions/plain/cmd.rs"),
        include_str!("../permissions/plain/progs.rs"),
        include_str!("../permissions/plain/git.rs"),
        include_str!("../permissions/plain/sends.rs"),
        include_str!("../permissions/plain/why.rs"),
    ];
    let names =
        ["플롭 본문 변경", "받는 사람  ", "5초 뒤에 보내기", "건너뛴 일 다시 하기", "보낸 것", "내일 아침 8시", "오늘 저녁 7시", "다음 주 월요일 아침 8시"]; // 견주거나 기록에만 쓰는 이름
    let said = sources
        .iter()
        .flat_map(|s| crate::testing::korean_in(s))
        .filter(|s| !names.contains(&s.as_str()) && !s.contains("도 될까요\\?") && s != "도 될까요")
        .map(|s| s.replace("3.3 ", "3. ").replace("뒤에 3", "뒤에 올려요"));
    assert_eq!(crate::testing::without_english(said), Vec::<String>::new());
}

#[test]
fn a_card_can_be_put_off_and_brought_back() {
    let p = Plop::new();
    let (j, t) = job(&p, "failed");
    p.store().update_job(j, json!({"error": "창고 문이 잠겨 있어요", "finished": now()}));
    let me = || inbox::brief(p.store()).me;
    let later = me()[0]["need"]["later"].clone();
    let options = later["options"].as_array().unwrap();
    assert_eq!((st(&later["path"]), st(&options[0]["label"])), (format!("/threads/{t}/later").as_str(), "내일 아침"));
    let said = p.call("POST", st(&later["path"]), json!({"until": options[0]["until"]})).unwrap();
    assert_eq!((st(&said["say"]), me().len()), ("내일 오전 8시에 다시 보여 드릴게요.", 0));
    p.call("POST", st(&said["undo"]["path"]), said["undo"]["body"].clone()).unwrap();
    assert_eq!(me().len(), 1);
    assert_eq!(p.call("POST", st(&later["path"]), json!({"until": "글쎄"})), Err(400));
}

#[test]
fn what_to_look_at_is_a_line_on_the_result() {
    let p = Plop::new();
    let (j, t) = job(&p, "done");
    p.store().update_job(j, json!({"summary": "글을 썼어요", "finished": now()}));
    let detail = json!({"text": "첫 문단을 봐 주세요", "show": [], "where": {"how": "이름이 맞는지 봐 주세요."}}).to_string();
    p.store().x("INSERT INTO mine(title,status,kind,detail,created,job_id) VALUES('글 확인','open','check',?,?,?)", (detail, now() + 1.0, j));
    assert!(p.call("GET", &format!("/threads/{t}?steps=3&cards=3"), Value::Null).unwrap()["need"].is_null());
    let card = p.call("GET", &format!("/jobs/{j}?cards=3"), Value::Null).unwrap()["job"]["card"].clone();
    let look = json!({"id": "look", "state": "doc", "text": "첫 문단을 봐 주세요", "line": "이름이 맞는지 봐 주세요.", "acts": []});
    assert_eq!(card["lines"], json!([look]));
}

#[test]
fn a_file_confirmation_shows_only_sanitized_proposed_changes() {
    let p = Plop::new();
    let card = |input| shown(&p, NewAsk { input, ..tool("작업 진단", false, json!({})) });
    let c = card(json!({"file_path":"src/label.swift","old_string":"이전 값","new_string":"token=demo_value_only"}));
    assert_eq!(c["impact"]["before"], "이전 값");
    assert_eq!(c["impact"]["after"], "token=[가림]");
    assert!(!c.to_string().contains("demo_value_only"));
    let hidden = card(json!({"file_path":".env.local","old_string":"a","new_string":"b"}));
    assert!(hidden["impact"].is_null());
    let renamed = card(json!({"old_path":"첫 이름.txt","new_path":"긴 ".repeat(30)+"새 이름.txt"}));
    assert!(st(&renamed["impact"]["after"]).ends_with("새 이름.txt"));
}
