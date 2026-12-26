//! 저절로 도는 것: 예약의 모든 꼴과 차례마다의 기록, 바깥에서 온 신호, 만든 기능.
use crate::world::{World, BUDGET, CLUB, SHOP, TRIP};
use plop_core::prelude::*;
use plop_core::threads::{self, inbox};
use plop_core::util::clock;

pub fn fill(w: &World) {
    clock::back();
    schedules(w);
    signals(w);
    addons(w);
}

fn book(w: &World, text: (&str, &str), when: &str, more: Value) -> i64 {
    let mut d = json!({"text": w.t(text.0, text.1), "when": when});
    if let (Some(d), Some(more)) = (d.as_object_mut(), more.as_object()) {
        d.extend(more.clone());
    }
    int(&w.post("/schedule", d)["item"]["id"])
}

/// 앞서 돈 차례들. days 일 전마다 하나, 가장 가까운 것이 끝. 넘겨받은 일은 가장 가까운 차례에 붙는다.
fn ran(w: &World, id: i64, hm: &str, days: &[(i64, &str)], jobs: &[i64]) {
    let runs: Vec<Value> = days
        .iter()
        .enumerate()
        .map(|(i, (d, note))| {
            let at = w.now - w.on(*d, hm) * 60.0;
            let last = i + 1 == days.len();
            let mut it = json!({"at": at as i64, "jobs": if last { json!(jobs) } else { json!([]) }, "note": note, "manual": false});
            if note.starts_with("바뀐") || note.starts_with("Nothing") {
                it["skipped"] = json!(true);
            }
            it
        })
        .collect();
    let (last, n) = (runs.last().map_or(0.0, |r| num(&r["at"])), runs.len() as i64);
    w.s().set(&format!("sched_runs:{id}"), json!(runs));
    w.s().x(
        "UPDATE sched SET last=?, last_note=?, last_ref=?, runs=?, created=? WHERE id=?",
        (last, days.last().map_or("", |d| d.1), json!({"jobs": jobs}).to_string(), n, w.now - 30.0 * 86_400.0, id),
    );
}

fn schedules(w: &World) {
    let s = w.s();
    let (done, same) = (w.t("했어요", "Done"), w.t("바뀐 것이 없어 건너뛰었어요", "Nothing had changed, so I skipped it"));
    let daily = book(
        w,
        ("오늘 할 일과 어제 끝난 것을 짧게 알려 줘", "Tell me what is on today and what finished yesterday"),
        "매일 아침 7시 30분",
        json!({"quiet": true}),
    );
    ran(w, daily, "07:30", &[(3, done), (2, done), (1, done)], &[]);
    let sales =
        book(w, ("지난주 빵별 판매를 표로 정리해 줘", "Put last week's sales per bread in a table"), "매주 월요일 오전 9시", json!({"project": w.name(SHOP)}));
    let table = w.job_named(w.t("9월 지출 정리", "September spending"));
    let monday = w.since(0);
    ran(w, sales, "09:00", &[(monday + 14, done), (monday + 7, same), (monday, done)], table.as_slice());
    let sheet = w.work.join(w.t("재고.csv", "stock.csv"));
    write_file(&sheet, w.t("재료,남은 양\n강력분,12kg\n버터,3kg\n", "item,left\nbread flour,12kg\nbutter,3kg\n").as_bytes()).expect("재고표를 적어요");
    let stock = book(
        w,
        ("재고표가 바뀌었으면 모자란 재료를 알려 줘", "If the stock sheet changed, tell me what is running low"),
        "평일 오후 5시",
        json!({"project": w.name(SHOP), "checks": {"file": sheet}}),
    );
    ran(w, stock, "17:00", &[(4, done), (3, same), (2, same), (1, same)], &[]);
    book(w, ("구독료 나가는 날이라고 알려 줘", "Remind me that subscriptions are due"), "매달 25일 오전 10시", json!({}));
    book(w, ("기차표 결제하라고 알려 줘", "Remind me to pay for the train tickets"), "내일 오후 6시", json!({"project": w.name(TRIP)}));
    let few = book(w, ("오븐 예열표를 한 번 더 확인해 줘", "Check the oven table once more"), "매일 저녁 8시", json!({"max_runs": 5}));
    ran(w, few, "20:00", &[(2, done), (1, done)], &[]);
    let news = book(
        w,
        ("소식지에 실을 만한 책 이야기를 찾아 줘", "Look for book stories for the newsletter"),
        "격주 금요일 오후 3시",
        json!({"project": w.name(CLUB), "thread": true}),
    );
    ran(w, news, "15:00", &[(w.since(4), done)], &[]);
    let paused =
        book(w, ("가게 앞 날씨를 보고 우산꽂이 내놓으라고 알려 줘", "Check the weather and remind me about the umbrella stand"), "매일 아침 6시", json!({}));
    w.post(&format!("/schedule/{paused}/pause"), json!({}));
    // 멈춘 것과, PC 가 꺼져 있어 지나간 것
    let stopped = book(w, ("가계부 표 만들어 줘", "Make the budget table"), "매달 1일 오전 9시", json!({"project": w.name(BUDGET)}));
    let failed = w.job_named(w.t("카드 내역 가져오기", "Fetch the card statement"));
    ran(w, stopped, "09:00", &[(1, w.t("실패했어요", "Failed"))], failed.as_slice());
    s.set_cols("sched", stopped, &obj(json!({"status": "paused", "last_note": w.t("두 번 이어서 실패해 멈췄어요. 고친 뒤 다시 켜 주세요.", "It failed twice in a row, so I paused it. Fix it and turn it back on.")})), "");
    let missed = book(w, ("어제 판매 기록을 표에 옮겨 줘", "Copy yesterday's sales into the sheet"), "내일 아침 5시", json!({}));
    s.set_cols("sched", missed, &obj(json!({"next": w.now - w.on(0, "05:00") * 60.0})), "");
    book(w, ("바닷가 여행 떠나는 날", "The seaside trip starts"), "다음 달 14일 오전 8시", json!({"project": w.name(TRIP)}));
    s.changed();
}

pub(super) fn obj(v: Value) -> Map<String, Value> {
    v.as_object().cloned().unwrap_or_default()
}

/// 바깥에서 온 신호. 실제 바깥 서비스에는 닿지 않는다.
fn signals(w: &World) {
    let s = w.s();
    let site = |ago: f64, state: &str, title: &str, ask: &str, task: &str, text: &str, thread: Option<i64>| {
        w.at(ago);
        let id = s.ins(
            "INSERT INTO signals(source,key,title,text,who,trusted,state,ask,task,project,at,updated,detail,thread) VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?,?)",
            rusqlite::params![
                "server",
                format!("server:order:{}", now() as i64),
                title,
                text,
                "order.example.com",
                true,
                state,
                ask,
                task,
                w.name(SHOP),
                now(),
                now(),
                "{}",
                thread
            ],
        );
        if let Some(t) = thread {
            threads::attach(s, "talk", s.add_talk("hub", &format!("{} · {title}", w.t("서버", "Server")), true, json!({"signal": id})), t);
            inbox::add_news(s, t);
        }
        id
    };
    let title = w.t("주문 서버가 응답하지 않아요", "The order server is not answering");
    let thread = w.thread(17.0, Some(SHOP), title);
    site(
        17.0,
        "new",
        title,
        w.t("왜 멈췄는지 살펴볼까요?", "Shall I look into why it stopped?"),
        w.t("주문 서버가 응답하지 않는 까닭 찾기", "Find out why the order server stopped"),
        w.t("order.example.com 이 3분째 답하지 않아요 (503)", "order.example.com has not answered for 3 minutes (503)"),
        Some(thread),
    );
    site(
        w.on(3, "14:10"),
        "gone",
        w.t("주문 서버가 응답하지 않아요", "The order server is not answering"),
        "",
        "",
        w.t("11분 뒤 스스로 돌아왔어요", "It came back by itself after 11 minutes"),
        None,
    );
    clock::back();
}

/// 만든 기능: 정해진 때 도는 것, 일정 간격으로 도는 것, 꺼 둔 것, 명령이 든 것.
fn addons(w: &World) {
    let make = |name: &str, prompt: &str, when: Value, more: Value| {
        let mut d = json!({"name": name, "prompt": prompt, "when": when, "on": true});
        if let (Some(d), Some(more)) = (d.as_object_mut(), more.as_object()) {
            d.extend(more.clone());
        }
        let r = w.post("/addons", d);
        r["addons"].as_array().into_iter().flatten().find(|a| a["name"] == name).map(|a| st(&a["id"]).to_string()).unwrap_or_default()
    };
    let last = |id: &str, ago: f64, ok: bool, note: &str, did: bool| {
        w.s().set(&format!("addon_last:{id}"), json!({"at": w.now - ago * 60.0, "ok": ok, "note": note, "did": did}))
    };
    let brief = make(
        w.t("아침 브리핑", "Morning briefing"),
        w.t("오늘 일정과 어제 끝난 일을 세 문장으로 알려 줘.", "Tell me today's plans and what finished yesterday in three sentences."),
        json!({"at": ["07:20"], "days": "1-5"}),
        json!({"links": ["calendar"]}),
    );
    last(&brief, w.on(0, "07:20"), true, w.t("오늘은 일정이 둘이고, 어제 끝난 일이 셋이에요.", "Two plans today, three jobs finished yesterday."), true);
    let watch = make(
        w.t("재료 값 살피기", "Ingredient price watch"),
        w.t("밀가루와 버터 값이 지난주보다 5% 넘게 올랐으면 알려 줘.", "Tell me if flour or butter went up more than 5% since last week."),
        json!({"every": 10800, "hours": "8-20"}),
        json!({}),
    );
    last(&watch, 95.0, true, w.t("알릴 것이 없었어요", "Nothing to report"), false);
    let review = make(
        w.t("새 후기 모으기", "Collect new reviews"),
        w.t("지도와 블로그의 새 후기를 모아 좋은 말과 고칠 것으로 나눠 줘.", "Collect new reviews and split them into praise and things to fix."),
        json!({"at": ["21:00"], "days": "5"}),
        json!({}),
    );
    last(
        &review,
        w.on(5, "21:00"),
        false,
        w.t("후기 화면을 열지 못했어요. 다음 차례에 다시 해요.", "Could not open the review page. It will try again next time."),
        false,
    );
    let off = make(
        w.t("가게 문 닫는 시간 알림", "Closing time"),
        w.t("저녁 8시에 문 닫을 때 할 일을 알려 줘.", "At 8 pm, tell me the closing checklist."),
        json!({"at": ["20:00"]}),
        json!({}),
    );
    w.post(&format!("/addons/{off}"), json!({"on": false}));
    // 명령이 든 기능은 폴더로만 붙는다
    let dir = w.s().dir.join("addons").join("photo-tidy");
    let conf = json!({"name": w.t("사진 폴더 정리", "Tidy the photo folder"), "about": w.t("새 사진을 날짜별 폴더로 옮겨요", "Moves new photos into folders by date"), "version": "1.2", "on": false, "when": {"at": ["23:00"]}, "fetch": ["python3", "fetch.py"], "perms": ["files.read", "files.write", "run"]});
    for (name, text) in [
        ("addon.json", conf.to_string()),
        ("prompt.md", w.t("새 사진을 찍은 날짜별로 나눠 줘.", "Sort new photos by the day they were taken.").into()),
        ("fetch.py", "print('{\"new\": 0}')\n".into()),
    ] {
        write_file(&dir.join(name), text.as_bytes()).expect("기능 폴더를 적어요");
    }
}
