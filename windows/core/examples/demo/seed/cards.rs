//! 내 차례 카드와 결과 카드의 나머지 꼴: 세 단추, 한 번 가면 돌이킬 수 없는 것, 시작 전, 놓친 물음, 마지막 확인 중, 내가 고른 것, 닫아 둔 실패, 옮긴 말.
use crate::world::{Ai, Task, World, ASTRA, BUDGET, CLUB, OPUS, SHOP, SONNET, TRIP};
use plop_core::choice::{self, Question, Reply};
use plop_core::permissions::{judge_in, Call, Verdict, START};
use plop_core::prelude::*;
use plop_core::store::NewAsk;
use plop_core::work::early;

pub fn fill(w: &World) {
    moved(w);
    closed(w);
    skipped(w);
    missed(w);
    chosen(w);
    album(w);
    checking(w);
    letter(w);
    faster(w);
}

/// 하는 중인 일 하나: 두 단계 가운데 둘째.
fn doing(w: &World, at: f64, project: crate::world::Both, by: Ai, title: &str, text: &str, steps: [&str; 2]) -> i64 {
    let t = w.thread(at, Some(project), title);
    let id = w.order(t, Task { ago: at, text, title, steps: &steps, need: "code", by, ..Task::default() });
    w.start(id, at - 0.5, by, 2, 3.0);
    id
}

fn ask(w: &World, at: f64, job: i64, tool: &str, input: Value) -> i64 {
    w.at(at);
    match judge_in(&w.app, &Call { job: Some(job), tool, input: &input, id: "" }, None) {
        Verdict::Ask(id) => id,
        v => panic!("물어야 하는 보기다: {input} {v:?}"),
    }
}

/// 허용하면 기억하는 것: 거절, 이번만, 허용. '픽업 시간 고르기'의 것과 함께 한꺼번에 답할 수 있다.
fn faster(w: &World) {
    let id = doing(
        w,
        12.0,
        SHOP,
        SONNET,
        w.t("주문 페이지 빨리 열리게", "Faster order page"),
        w.t("주문 페이지가 처음 열릴 때 느려. 빨리 열리게 해 줘", "The order page is slow to open. Make it faster"),
        [w.t("무거운 것 찾기", "Find what is heavy"), w.t("줄여서 다시 만들기", "Shrink and rebuild")],
    );
    w.note(id, 9.0, w.t("사진 석 장이 3MB나 돼요. 작게 줄여서 다시 만들려고 해요.", "Three photos weigh 3 MB. I will shrink them and rebuild."));
    ask(w, 4.0, id, "Bash", json!({"command": "npm run build", "description": w.t("페이지 다시 만들기", "Rebuild the page")}));
}

/// 다른 사람에게 가는 것: 늘 묻고, 허용해도 5초 안에 거둘 수 있다.
fn letter(w: &World) {
    let id = doing(
        w,
        26.0,
        CLUB,
        OPUS,
        w.t("모임 장소에 문의 메일", "Ask about the meeting room"),
        w.t(
            "11월 셋째 토요일 오후 4시에 자리가 있는지 모임 장소에 메일로 물어봐 줘",
            "Email the venue and ask if 4 pm on the third Saturday of November is free",
        ),
        [w.t("물어볼 것 정리", "List what to ask"), w.t("빈자리가 있는지 묻기", "Ask for a free slot")],
    );
    let body = w.t(
        "안녕하세요. 11월 셋째 토요일 오후 4시부터 두 시간, 열두 명이 쓸 자리가 있을까요?\n의자와 물만 있으면 돼요.",
        "Hello. Is a room for twelve free for two hours from 4 pm on the third Saturday of November?\nWe only need chairs and water.",
    );
    let subject = w.t("11월 모임 자리 문의", "Room for November");
    ask(
        w,
        20.0,
        id,
        "mcp__gmail__send_message",
        json!({"to": "room@venue.example.com", "subject": subject, "body": body, "attachments": [w.t("모임 안내문.docx", "Meeting notice.docx")]}),
    );
}

/// 시작하기 앞에 무엇을 할지 보여 주는 것. 고쳐서 시작할 수 있다.
fn album(w: &World) {
    let title = w.t("여행 사진첩 만들기", "Make a trip photo album");
    let t = w.thread(48.0, Some(TRIP), title);
    let text = w.t(
        "여행 다녀와서 가족에게 줄 사진첩을 만들고 싶어. 사진은 폴더에 다 있어",
        "I want a photo album for the family after the trip. The photos are all in the folder",
    );
    let steps = [w.t("사진 고르기", "Pick the photos"), w.t("쪽 나누기", "Lay out the pages"), w.t("인쇄할 파일 만들기", "Make the print file")];
    let id = w.order(t, Task { ago: 48.0, text, title, steps: &steps, need: "media", by: OPUS, ..Task::default() });
    w.at(47.0);
    let line = |k: (&str, &str), v: (&'static str, &'static str)| json!({"k": w.t(k.0, k.1), "v": w.t(v.0, v.1)});
    w.s().add_ask(NewAsk {
        kind: START.into(),
        title: w.t("이대로 시작할까요?", "Start like this?").into(),
        from: title.into(),
        job: Some(id),
        blocking: true,
        timeout: None,
        more: json!({"yes_label": w.t("시작", "Start"), "no_label": w.t("나중에", "Later"), "brief": [
            line(("만들 것", "What"), ("사진 40장을 골라 24쪽으로 묶은 사진첩", "A 24-page album with 40 photos")),
            line(("안 하는 것", "Not included"), ("사진 색은 고치지 않아요", "Colours stay as they are")),
            line(("걸릴 시간", "Time"), ("30분쯤", "About 30 minutes")),
        ]}),
        ..NewAsk::default()
    });
}

/// 자리를 비운 사이 지나간 물음 때문에 다 못 한 일. 내 차례에 '다시 하기'가 뜬다.
fn missed(w: &World) {
    let id = doing(
        w,
        200.0,
        CLUB,
        ASTRA,
        w.t("책 목록 고친 것 알리기", "Share the fixed book list"),
        w.t("책 목록에서 틀린 제목을 고치고 PR 을 만들어 줘", "Fix the wrong titles in the book list and open a PR on GitHub"),
        [w.t("틀린 제목 고치기", "Fix the titles"), w.t("PR 만들기", "Open the PR")],
    );
    let title = w.t("책 제목 세 곳 고침", "Fix three book titles");
    ask(w, 190.0, id, "Bash", json!({"command": format!("gh pr create --title '{title}' --fill")}));
    pass_by(w, id, 60.0, ASTRA, w.t(
        "제목 세 곳의 맞춤법과 지은이 이름을 고쳤어요.\n\n요약: 책 목록의 틀린 제목 세 곳을 고쳤어요.\n바뀐 것: 틀린 제목 셋 → 책 표지와 같은 제목\n파일: 없음\n못 한 것: 답이 없어 PR 은 만들지 못했어요",
        "Fixed the spelling in three titles and one author.\n\n요약: Three wrong titles in the book list are fixed.\n바뀐 것: Three wrong titles → The same as on the covers\n파일: 없음\n못 한 것: No answer, so the PR was not opened",
    ));
}

/// 지나간 물음이 있었지만 할 일은 다 했다. 결과 아래 한 줄로만 남는다.
fn skipped(w: &World) {
    let id = doing(
        w,
        420.0,
        SHOP,
        SONNET,
        w.t("메뉴 값 두 번 확인", "Double-check the prices"),
        w.t("메뉴에 적힌 값이 가격표와 같은지 봐 줘", "Check that the menu prices match the price list"),
        [w.t("값 견주기", "Compare the prices"), w.t("시험 돌려 보기", "Run the tests")],
    );
    ask(w, 412.0, id, "Bash", json!({"command": "npm run test", "description": w.t("값 열네 가지 견주는 시험", "Tests for the fourteen prices")}));
    pass_by(
        w,
        id,
        300.0,
        SONNET,
        w.t(
            "열네 가지를 하나씩 견줬어요.\n\n요약: 메뉴 값이 가격표와 모두 같아요.\n바뀐 것: 눈으로만 보던 값 → 열네 가지를 모두 맞춰 봤어요\n파일: 없음",
            "Compared all fourteen one by one.\n\n요약: Every menu price matches the list.\n바뀐 것: Checked by eye → All fourteen compared\n파일: 없음",
        ),
    );
}

/// 답할 때가 지나가게 두고 끝맺는다.
fn pass_by(w: &World, id: i64, ago: f64, by: Ai, text: &str) {
    w.at(ago + 2.0);
    w.s().expire_asks();
    w.done(id, ago, by, text);
    let thread = plop_core::threads::of(w.s(), "job", id).unwrap_or_default();
    w.seen(thread, id);
}

/// 물어서 고른 대로 끝낸 일. 고른 것이 대화에 한 마디로 남는다.
fn chosen(w: &World) {
    let ago = w.on(1, "15:30");
    let title = w.t("가족 모임 식당", "Dinner with the family");
    let id = doing(
        w,
        ago,
        BUDGET,
        SONNET,
        title,
        w.t("이번 달 남은 돈으로 여섯이 저녁 먹을 곳을 찾아 줘", "Find a place for six to have dinner with what is left this month"),
        [w.t("남은 돈 보기", "See what is left"), w.t("식당 견주기", "Compare the places")],
    );
    w.at(ago - 4.0);
    let options = json!([
        {"label": w.t("두부 집", "Tofu house"), "does": w.t("한 사람 만 이천 원. 방이 따로 있어요", "12,000 won each, with a private room")},
        {"label": w.t("칼국수 집", "Noodle house"), "does": w.t("한 사람 구천 원. 줄을 설 수 있어요", "9,000 won each, maybe a queue")},
    ]);
    let (q, why) = (json!(w.t("어느 집으로 할까요?", "Which one?")), json!(w.t("아이가 있어 방이 편해요", "A room is easier with a child")));
    if let Ok(ask) =
        choice::create(w.s(), id, &Question { q: &q, options: &options, rec: &json!(0), why: &why, hold: true, via: "line", race: None, then: None })
    {
        w.at(ago - 9.0);
        choice::answer(w.s(), ask, &Reply::Pick(0), "card");
        choice::state(w.s(), ask, true); // 하던 일이 답을 읽어 갔다
    }
    w.done(id, ago - 13.0, SONNET, w.t(
        "토요일 저녁 6시에 방이 비어 있어요. 전화로만 예약을 받아요.\n\n요약: 두부 집이면 여섯이 칠만 이천 원이에요.\n바뀐 것: 정하지 못한 저녁 → 집과 값이 정해졌어요\n파일: 없음",
        "The room is free at 6 pm on Saturday. They take bookings by phone only.\n\n요약: The tofu house comes to 72,000 won for six.\n바뀐 것: No plan → A place and a price\n파일: 없음",
    ));
    w.seen(plop_core::threads::of(w.s(), "job", id).unwrap_or_default(), id);
}

/// 만든 것은 나왔고 다른 AI 가 마지막으로 보는 중.
fn checking(w: &World) {
    let (s, title) = (w.s(), w.t("알레르기 표 만들기", "Make an allergy table"));
    let t = w.thread(40.0, Some(SHOP), title);
    let text = w.t(
        "빵마다 든 알레르기 재료를 표로 만들어 줘. 틀리면 안 되니까 한 번 더 확인해 줘",
        "Make a table of allergens for each bread. It has to be right, so check it twice",
    );
    let id = w.order(t, Task { ago: 40.0, text, title, steps: &[text], by: OPUS, kind: Some("project"), ..Task::default() });
    w.start(id, 39.0, OPUS, 1, 50.0);
    let part = |by: Ai, title: &str, kind, after| {
        w.job(t, Task { ago: 39.0, text: title, title, steps: &[title], by, kind: Some(kind), parent: Some(id), after, ..Task::default() })
    };
    let make = part(OPUS, w.t("표 만들기", "Make the table"), "mission", vec![]);
    let csv = w.draft(
        &format!("플롭-{id}-{}.csv", w.t("알레르기-표", "allergens")),
        w.t(
            "빵,밀,우유,달걀,견과류\n밤 식빵,있음,있음,없음,있음\n무화과 스콘,있음,있음,있음,없음\n바게트,있음,없음,없음,없음\n",
            "Bread,Wheat,Milk,Eggs,Nuts\nChestnut loaf,yes,yes,no,yes\nFig scone,yes,yes,yes,no\nBaguette,yes,no,no,no\n",
        ),
    );
    w.done(make, 8.0, OPUS, &format!("{}{csv}", w.t(
        "재료표에 적힌 것만 옮겼어요.\n\n요약: 빵 열네 가지의 알레르기 재료를 표로 만들었어요.\n바뀐 것: 재료표에 흩어져 있던 것 → 한눈에 보는 표\n파일: ",
        "Only what the ingredient list says.\n\n요약: Allergens for fourteen breads in one table.\n바뀐 것: Spread over the ingredient list → One table\n파일: ",
    )));
    let judge = part(ASTRA, w.t("다른 AI 의 검토", "Review by another AI"), "review", vec![make]);
    w.start(judge, 7.0, ASTRA, 1, 30.0);
    w.at(6.9);
    if let (Some(p), Some(last)) = (s.job(id), s.job(make)) {
        early::show(s, &p, &last, early::CHECK);
    }
}

/// 멈춘 일을 내 차례에서 닫아 둔 것. 까닭과 '다시 하기'는 대화 안의 카드에 남는다.
fn closed(w: &World) {
    let ago = w.on(1, "09:40");
    let title = w.t("재료 값 오른 것 찾기", "Find what got more expensive");
    let id = doing(
        w,
        ago,
        BUDGET,
        SONNET,
        title,
        w.t("지난달보다 값이 오른 재료를 찾아 줘", "Find the ingredients that cost more than last month"),
        [w.t("지난달 영수증 읽기", "Read last month's receipts"), w.t("값 견주기", "Compare the prices")],
    );
    w.failed(id, ago - 3.0, "failed", w.t("영수증 사진이 흐려서 값을 읽지 못했어요.", "The receipt photos are too blurry to read."), false);
    let thread = plop_core::threads::of(w.s(), "job", id).unwrap_or_default();
    w.seen(thread, id);
    clock::back();
    w.post(&format!("/threads/{thread}/need/close"), json!({"ref": format!("job:{id}")}));
}

/// 다른 스레드의 일이라 그리로 옮긴 말.
fn moved(w: &World) {
    let ago = w.on(1, "12:20");
    let t = w.thread(ago, Some(TRIP), w.t("여행 준비물 챙기기", "What to pack"));
    let said = w.me(ago, Some(t), w.t("바닷가라 저녁에 추울까?", "Will the evenings be cold by the sea?"));
    w.plop(
        ago - 0.2,
        Some(t),
        w.t(
            "10월 말 바닷가는 저녁에 12도까지 내려가요. 얇은 겉옷을 하나 더 챙기세요.",
            "It drops to 12°C in the evening by the sea in late October. Pack one more light jacket.",
        ),
        json!({"reply_to": said}),
    );
    let to = w.s().one("SELECT id, project FROM threads WHERE title=?", [w.t("동선에 맞는 숙소 찾기", "Places to stay along the way")]);
    let Some(to) = to else { return };
    let said = w.me(ago - 5.0, Some(t), w.t("숙소는 엘리베이터가 꼭 있어야 해", "The place must have a lift"));
    let text = w.t(
        "이 부탁은 '동선에 맞는 숙소 찾기'에 이어지는 일이라 그 스레드로 옮겼어요.",
        "This request continues \"Places to stay along the way\", so it moved to that thread.",
    );
    w.plop(ago - 5.1, Some(t), text, json!({"reply_to": said, "relocated": {"job": 0, "thread": to.i("id"), "project": to.v("project"), "why": "next"}}));
}
