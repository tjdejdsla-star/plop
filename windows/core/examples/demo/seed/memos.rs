//! 메모: 읽는 중, 막 담은 것, 꺼내 묻는 것, 적용한 것(하는 중과 끝난 것), 묶음, 사진과 파일을 붙인 것, 주고받은 말, 걸어 둔 알림, 보관, 지운 것.
use super::home::attach;
use crate::paint;
use crate::world::{World, BUDGET, CLUB, SHOP, TRIP};
use plop_core::prelude::*;
use plop_core::threads;

/// 메모 하나. think 는 읽고 따져 본 생각이다.
#[derive(Default)]
struct Note<'a> {
    days: i64,
    hm: &'a str,
    /// 링크면 (주소, 종류, 곳)
    link: Option<(&'a str, &'a str, &'a str)>,
    title: &'a str,
    /// 적은 글. 링크면 함께 적은 말
    said: &'a str,
    project: &'a str,
    think: Value,
    /// 이 밖의 칸
    more: Value,
}

pub fn fill(w: &World) {
    let s = w.s();
    read(w);
    asked(w);
    applied(w);
    group(w);
    pasted(w);
    let gone = put(
        w,
        Note {
            days: 7,
            hm: "12:00",
            title: w.t("가게 앞 화분 바꾸기", "New planter for the shop front"),
            said: w.t("가게 앞 화분 바꾸기. 겨울에도 파란 것으로", "New planter for the shop front, something green in winter"),
            ..Note::default()
        },
    );
    w.post(&format!("/memos/{gone}/delete"), json!({}));
    s.changed();
}

fn think(w: &World, line: (&str, &str), gist: (&str, &str), place: (&str, &str), step: (&str, &str), fit: i64) -> Value {
    json!({
        "gist": w.t(gist.0, gist.1), "line": w.t(line.0, line.1), "where": w.t(place.0, place.1), "cost": w.t("20분", "20 minutes"), "block": "", "step": w.t(step.0, step.1),
        "act": w.t("해 보기", "Try it"), "topic": "", "ask": "", "why": "", "small": true, "safe": true, "needs": [], "fit": fit, "same": [], "read": "all", "by": "Claude",
    })
}

fn put(w: &World, n: Note) -> i64 {
    let ago = w.on(n.days, if n.hm.is_empty() { "10:00" } else { n.hm });
    w.at(ago);
    let (url, kind, source) = n.link.unwrap_or(("", "note", ""));
    let s = w.s();
    let id = s.ins(
        "INSERT INTO memos(url,norm_url,kind,title,source,summary,program,raw_notes,created,updated) VALUES(?,?,?,?,?,?,?,?,?,?)",
        (
            url,
            url.trim_start_matches("https://"),
            kind,
            n.title,
            source,
            if url.is_empty() { n.said } else { st(&n.think["gist"]) },
            n.project,
            n.said,
            now(),
            now(),
        ),
    );
    let mut cols = json!({
        "state": "kept", "origin": if url.is_empty() { "note" } else { "link" }, "body": n.said, "read_at": now(), "ponder_n": 1, "pondered_at": now() + 40.0,
        "log": json!([{"at": now(), "text": "담았어요."}, {"at": now() + 40.0, "text": "읽고 생각을 적어 뒀어요."}]).to_string(),
    });
    if n.think.is_object() {
        let mut t = n.think;
        t["project"] = json!(n.project);
        cols["think"] = json!(t.to_string());
    }
    if let (Some(all), Some(more)) = (cols.as_object_mut(), n.more.as_object()) {
        // 표의 칸은 글이라 목록과 묶음은 JSON 글로 적는다
        all.extend(more.iter().map(|(k, v)| (k.clone(), if v.is_array() || v.is_object() { json!(v.to_string()) } else { v.clone() })));
    }
    s.set_cols("memos", id, cols.as_object().unwrap_or(&Map::new()), "");
    id
}

/// 읽는 중인 것과 막 읽은 것, 읽지 못한 것.
fn read(w: &World) {
    let shop = w.name(SHOP);
    let idea = |p: &str, idea: (&str, &str), why: (&str, &str)| json!({"program": p, "idea": w.t(idea.0, idea.1), "why": w.t(why.0, why.1)});
    put(
        w,
        Note {
            hm: "07:50",
            link: Some(("https://bread.example.com/pre-order-pages", "web", "bread.example.com")),
            title: w.t("예약 주문을 두 배로 늘린 작은 빵집 이야기", "How a small bakery doubled its pre-orders"),
            said: w.t("주문 페이지에 써먹을 거 있나 봐 줘", "See if there is anything for our order page"),
            project: shop,
            think: think(
                w,
                ("주문 페이지 첫 화면에 바로 써 볼 만해요", "Worth trying on the first screen of the order page"),
                (
                    "첫 화면에서 고를 것을 셋으로 줄이고 '어제 가장 많이 나간 빵'을 맨 앞에 두었더니 끝까지 주문하는 사람이 두 배가 됐다는 이야기예요.",
                    "They cut the first screen to three choices and put yesterday's best seller first. Twice as many people finished their order.",
                ),
                ("빵집 주문 페이지의 메뉴 맨 위", "The top of the menu on the order page"),
                ("어제 가장 많이 나간 빵 셋을 메뉴 맨 위에 두기", "Put yesterday's three best sellers at the top of the menu"),
                86,
            ),
            more: json!({"fresh": 1, "tags": [w.t("주문", "orders"), w.t("첫 화면", "first screen")], "proposals": [
                idea(shop, ("어제 가장 많이 나간 빵 셋을 메뉴 맨 위에 두기", "Put yesterday's three best sellers at the top"), ("고르는 시간이 줄어요", "Less time choosing")),
                idea(shop, ("주문이 끝나면 다음 주 예약을 한 번에 받기", "Offer next week's order right after checkout"), ("다시 오는 손님이 늘어요", "More people come back")),
                idea(w.name(CLUB), ("소식지에 이번 달 빵 한 가지 소개하기", "Feature one bread in the newsletter"), ("모임 사람도 손님이에요", "Members are customers too")),
            ]}),
            ..Note::default()
        },
    );
    put(
        w,
        Note {
            hm: "08:20",
            title: w.t("결제 화면에 '아이가 먹어요' 칸을 두면 어떨까", "What about a 'for a child' box at checkout"),
            said: w.t(
                "결제 화면에 '아이가 먹어요' 칸을 두면 어떨까. 견과류 빼 달라는 말이 많아",
                "What about a 'for a child' box at checkout. People often ask to leave out nuts",
            ),
            project: shop,
            think: think(
                w,
                ("결제 전 확인 화면을 짜는 지금이 넣기 좋은 때예요", "Now is a good time, as the review screen is being built"),
                ("견과류를 빼 달라는 부탁을 글로 쓰지 않고 누르게 하자는 생각이에요.", "Let people tap instead of typing that nuts should be left out."),
                ("결제 전 확인 화면", "The review-before-paying screen"),
                ("확인 화면에 누르는 칸 하나 넣기", "Add one checkbox to the review screen"),
                74,
            ),
            more: json!({"fresh": 1, "pinned": 1}),
            ..Note::default()
        },
    );
    half_read(w, shop);
}

/// 앞부분만 읽은 영상과 아직 읽고 있는 글.
fn half_read(w: &World, shop: &str) {
    put(
        w,
        Note {
            days: 1,
            hm: "22:40",
            link: Some(("https://video.example.com/watch/window-light", "video", "video.example.com")),
            title: w.t("창가 빛으로 빵 사진 찍기", "Shooting bread by the window"),
            think: {
                let mut t = think(
                    w,
                    ("영상은 앞부분만 읽었어요", "I could only read the first part of the video"),
                    (
                        "오전 창가에서 흰 종이 한 장으로 그늘을 밝히는 방법을 보여 줘요.",
                        "Shows how one sheet of white paper lifts the shadows by a morning window.",
                    ),
                    ("메뉴 사진 다시 찍을 때", "When you retake the menu photos"),
                    ("내일 아침 스콘 한 장만 찍어 보기", "Take one photo of a scone tomorrow morning"),
                    58,
                );
                t["read"] = json!("part");
                t
            },
            project: shop,
            more: json!({"lack": w.t("영상의 앞 4분만 글로 옮겨져 있었어요", "Only the first four minutes had a transcript")}),
            ..Note::default()
        },
    );
    // 읽을 AI 가 돌아오면 스스로 읽는다. 사진을 찍는 동안에는 읽는 중으로 남게 때를 뒤로 둔다
    put(
        w,
        Note {
            hm: "09:05",
            link: Some(("https://letters.example.org/typography-basics", "web", "letters.example.org")),
            title: "letters.example.org/typography-basics",
            more: json!({"state": "reading", "ponder_n": 0, "pondered_at": null, "read_at": null, "try_at": w.now + 86_400.0, "log": [{"at": w.now - 60.0, "text": "담았어요."}]}),
            ..Note::default()
        },
    );
}

/// 스레드로 꺼내 지금 해 볼지 묻는 것.
fn asked(w: &World) {
    let title = w.t("소식지 끝에 다음 책 투표 넣기", "Add a vote for the next book to the newsletter");
    let mut t = think(
        w,
        ("이번 호를 만드는 동안 넣기 좋아요", "Easy to add while this issue is being made"),
        ("다음 달 책을 소식지에서 바로 고르게 하자는 생각이에요.", "Let members pick next month's book right in the newsletter."),
        ("소식지 웹판 마지막 쪽", "The last page of the web newsletter"),
        ("마지막 쪽에 책 셋과 고르는 단추 넣기", "Put three books and a button on the last page"),
        82,
    );
    t["act"] = json!(w.t("소식지에 넣기", "Add it"));
    t["ask"] = json!(w.t("다음 책 투표를 소식지 웹판에 넣어 볼까요?", "Shall I add a next-book vote to the web newsletter?"));
    t["out_why"] = json!(w.t("관련 스레드에 최근 활동이 있어요", "The thread it belongs to moved recently"));
    let thread = w.thread(74.0, Some(CLUB), title);
    let id = put(
        w,
        Note {
            days: 4,
            hm: "19:30",
            title,
            said: w.t("소식지 끝에 다음 책 투표 넣기", "Add a vote for the next book to the newsletter"),
            project: w.name(CLUB),
            think: t,
            more: json!({"state": "out", "out_at": w.now - 74.0 * 60.0, "out_thread": thread}),
            ..Note::default()
        },
    );
    w.plop(74.0, Some(thread), w.t("담아 둔 메모를 지금 해 볼까요?", "Shall we try this note now?"), json!({"memo": id}));
    w.s().set("memo_out", json!({"day": today(), "n": 1}));
    threads::inbox::add_news(w.s(), thread);
}

/// 일로 넘긴 것: 하나는 끝났고 하나는 하는 중이다.
fn applied(w: &World) {
    let (photos, screen) = (
        w.job_named(w.t("모바일 메뉴 사진 크기", "Menu photos on phones")),
        w.job_named(w.t("결제 전 확인 화면 새로 짜기", "Rebuild the review-before-paying screen")),
    );
    let shop = w.name(SHOP);
    for (days, job, title, line) in [
        (
            2,
            photos,
            w.t("사진이 클수록 더 많이 담는다는 조사", "A study: larger photos, fuller baskets"),
            w.t("메뉴 사진을 화면 폭에 맞추기", "Make menu photos as wide as the screen"),
        ),
        (
            3,
            screen,
            w.t("결제 앞에서 그만두는 까닭 다섯 가지", "Five reasons people quit at checkout"),
            w.t("결제 전에 한 번에 보여 주기", "Show everything once before paying"),
        ),
    ] {
        put(
            w,
            Note {
                days,
                link: Some(("https://shops.example.com/notes", "web", "shops.example.com")),
                title,
                project: shop,
                think: think(
                    w,
                    ("적용했어요", "Applied"),
                    ("가게 200곳의 화면을 견준 짧은 글이에요.", "A short comparison of 200 shop pages."),
                    ("빵집 주문 페이지", "The order page"),
                    (line, line),
                    80,
                ),
                more: json!({"state": "applied", "applied": {"to": shop, "jobs": job.into_iter().collect::<Vec<_>>(), "line": line, "at": w.now}}),
                ..Note::default()
            },
        );
    }
}

/// 같은 얘기로 묶인 둘과, 나중으로 미룬 것, 알림을 걸어 둔 것, 보관한 것.
fn group(w: &World) {
    let trip = w.name(TRIP);
    for (hm, title, said) in [
        ("20:10", w.t("등대 옆 찻집은 월요일에 쉰대", "The tea house by the lighthouse closes on Mondays"), ""),
        ("20:40", w.t("유람선은 바람 불면 안 뜬대", "The boat stays in when it is windy"), ""),
    ] {
        put(
            w,
            Note {
                days: 3,
                hm,
                title,
                said: if said.is_empty() { title } else { said },
                project: trip,
                think: think(
                    w,
                    ("여행 일정의 셋째 날에 닿아요", "It touches day three of the trip"),
                    (title, title),
                    ("3박 4일 일정", "The four-day itinerary"),
                    ("일정표의 셋째 날에 한 줄 적기", "Add a line to day three"),
                    66,
                ),
                more: json!({"grp": "trip-sea"}),
                ..Note::default()
            },
        );
    }
    w.s().set("memo_groups", json!({"trip-sea": {"title": w.t("바닷가에서 헛걸음하지 않기", "No wasted steps by the sea"), "line": w.t("둘 다 셋째 날 순서를 정할 때 볼 것이에요", "Both matter when you order day three")}}));
    put_off(w);
}

/// 할 일로 옮긴 것, 나중으로 미룬 것, 접은 것.
fn put_off(w: &World) {
    let later = put(
        w,
        Note {
            days: 6,
            hm: "09:30",
            title: w.t("전기 요금 자동 이체 할인 알아보기", "Check the discount for automatic payment of electricity"),
            said: w.t("전기 요금 자동 이체 할인 알아보기", "Check the discount for automatic payment of electricity"),
            project: w.name(BUDGET),
            think: think(
                w,
                ("한 달에 천 원쯤 줄어요", "Saves about 1,000 won a month"),
                ("자동 이체로 바꾸면 매달 조금씩 깎아 줘요.", "Automatic payment comes with a small monthly discount."),
                ("우리 집 가계부", "Home budget"),
                ("전기 고객센터에 전화해서 바꾸기", "Call the power company and switch"),
                55,
            ),
            ..Note::default()
        },
    );
    w.post(&format!("/memos/{later}/apply"), json!({"to": "remind"}));
    put(
        w,
        Note {
            days: 9,
            title: w.t("영수증 사진은 그날 찍기", "Photograph receipts the same day"),
            said: w.t("영수증 사진은 그날 찍기", "Photograph receipts the same day"),
            project: w.name(BUDGET),
            more: json!({"later_at": w.now - 5.0 * 86_400.0, "later_n": 1}),
            ..Note::default()
        },
    );
    put(
        w,
        Note {
            days: 14,
            title: w.t("여름 메뉴 이름 후보", "Names for the summer menu"),
            said: w.t("여름 메뉴 이름 후보: 얼린 살구, 바다 소금, 초록 매실", "Names for the summer menu: frozen apricot, sea salt, green plum"),
            more: json!({"state": "folded", "archived": 1}),
            ..Note::default()
        },
    );
}

/// 사진과 파일을 붙이고 말을 주고받은 것.
fn pasted(w: &World) {
    let ago = w.on(2, "18:20");
    let (a, b) = (
        attach(w, ago, "jpg", &paint::shop(1200, 800).jpeg(85)),
        attach(
            w,
            ago - 1.0,
            "pdf",
            &crate::files::pdf(&[
                w.t("간판 견적서", "Sign estimate"),
                w.t("나무 간판 1개, 38만 원", "One wooden sign, 380,000 won"),
                w.t("붙이는 값 5만 원", "Fitting, 50,000 won"),
            ]),
        ),
    );
    let at = |min: f64| w.now - (ago - min) * 60.0;
    put(
        w,
        Note {
            days: 2,
            hm: "18:20",
            title: w.t("차양 색을 초록으로 바꾸면", "What if the awning were green"),
            said: w.t("차양 색을 초록으로 바꾸면 어떨까. 견적서도 붙여 둘게", "What if the awning were green? The estimate is attached"),
            project: w.name(SHOP),
            think: think(
                w,
                ("봄에 간판을 바꿀 때 함께 하면 돈이 덜 들어요", "Cheaper if done with the sign in spring"),
                ("차양과 간판을 따로 바꾸면 붙이는 값이 두 번 들어요.", "Changing them separately means paying for the fitting twice."),
                ("가게 앞", "The shop front"),
                ("간판 가게에 둘을 함께 한 값을 물어보기", "Ask for one price for both"),
                61,
            ),
            more: json!({
                "files": [{"kind": "사진", "path": a, "name": w.t("가게 앞.jpg", "shop-front.jpg")}, {"kind": "문서", "path": b, "name": w.t("간판 견적서.pdf", "sign-estimate.pdf")}],
                "log": [
                    {"at": at(0.0), "text": "담았어요."}, {"at": at(1.0), "text": "읽고 생각을 적어 뒀어요."},
                    {"at": at(30.0), "who": "me", "text": format!("덧붙이셨어요: {}", w.t("간판이랑 같이 하면 얼마야?", "How much together with the sign?")), "say": w.t("간판이랑 같이 하면 얼마야?", "How much together with the sign?")},
                    {"at": at(31.0), "who": "plop", "text": w.t("견적서에는 차양 값이 없어요. 붙이는 값 5만 원은 한 번만 내면 되니, 둘을 함께 한 값을 물어보는 글을 써 둘까요?", "The estimate has no price for the awning. You would pay the 50,000 won fitting once. Shall I write the question for them?")},
                ],
            }),
            ..Note::default()
        },
    );
}
