//! 빵집 주문 페이지: 허용을 묻는 일, 올릴까요, 키 빌리기, 여러 AI 가 나눈 큰일, 도표가 든 문서, 다시 해 볼 수 있는 실패.
use crate::world::{Task, World, ASTRA, FABLE, NEON, OPUS, SHOP, SONNET};
use plop_core::permissions::{judge_in, Call};
use plop_core::prelude::*;
use plop_core::store::NewAsk;

pub fn fill(w: &World) {
    flow(w);
    alarm(w);
    stock(w);
    launch(w);
    payment(w);
    pickup(w);
}

/// 허용을 묻는 중: 새 도구를 깔아도 되는지.
fn pickup(w: &World) {
    let title = w.t("픽업 시간 고르기", "Pick-up time picker");
    let t = w.thread(16.0, Some(SHOP), title);
    let id = w.order(
        t,
        Task {
            ago: 16.0,
            text: w.t(
                "주문할 때 빵 찾아갈 시간을 30분 단위로 고르게 해 줘. 문 닫기 30분 앞까지만 보이면 돼",
                "Let people choose a pick-up time in 30-minute steps when they order. Stop half an hour before closing",
            ),
            title,
            steps: &[
                w.t("지금 주문 칸 살펴보기", "Look at the order form"),
                w.t("시간 고르는 칸 넣기", "Add the time picker"),
                w.t("닫는 시간 앞뒤로 눌러 보기", "Test around closing time"),
            ],
            need: "code",
            by: OPUS,
            why: w.t("코드를 만들고 고치는 일이라 Claude에게 맡겼어요.", "Building and fixing code goes to Claude."),
            ..Task::default()
        },
    );
    w.start(id, 15.0, OPUS, 2, 4.0);
    w.note(
        id,
        14.2,
        w.t("주문 칸은 index.html 한곳에 모여 있어요. 시간은 아직 글로 받고 있어요.", "The order form lives in index.html. Time is still typed by hand."),
    );
    w.note(
        id,
        9.0,
        w.t("문 여는 시간을 menu.json 에서 읽어 30분씩 나누고 있어요.", "Reading the opening hours from menu.json and cutting them into 30-minute steps."),
    );
    w.at(6.0);
    let input = json!({"command": "npm install date-fns", "description": w.t("시간 계산 도구 받기", "Get a small date library")});
    judge_in(&w.app, &Call { job: Some(id), tool: "Bash", input: &input, id: "" }, None);
}

/// 올릴까요: 고친 것은 끝났고 실제 페이지에 올리는 것만 남았다.
fn launch(w: &World) {
    let title = w.t("가을 신메뉴 올리기", "Autumn menu goes live");
    let t = w.thread(95.0, Some(SHOP), title);
    let id = w.order(
        t,
        Task {
            ago: 95.0,
            text: w.t("밤 식빵이랑 무화과 스콘을 메뉴에 넣고 맨 위에 보이게 해 줘", "Add the chestnut loaf and the fig scone to the menu, and show them first"),
            title,
            steps: &[
                w.t("메뉴에 두 가지 넣기", "Add both to the menu"),
                w.t("사진과 값 맞추기", "Match photos and prices"),
                w.t("폰에서 확인하기", "Check on a phone"),
            ],
            need: "code",
            by: SONNET,
            ..Task::default()
        },
    );
    let page = w.draft(&format!("플롭-{id}-{}.png", w.t("가을-메뉴", "autumn-menu")), crate::paint::phone(true, 0).png());
    w.done(id, 71.0, SONNET, &format!("{}{page}\n{}", w.t(
        "밤 식빵과 무화과 스콘을 메뉴 맨 위에 넣었어요. 값은 적어 주신 가을 메뉴표를 따랐고, 다 팔리면 저절로 흐리게 보여요.\n\n요약: 가을 메뉴 두 가지가 맨 위에 보여요.\n바뀐 것: 여름 메뉴가 맨 위 → 밤 식빵과 무화과 스콘이 맨 위\n근거: 폰 화면 두 크기에서 담기까지 눌러 봤어요\n파일: ",
        "The chestnut loaf and the fig scone now sit at the top of the menu. Prices follow your autumn list, and they fade by themselves once sold out.\n\n요약: The two autumn items show first.\n바뀐 것: Summer items on top → Chestnut loaf and fig scone on top\n근거: Added them to the basket on two phone sizes\n파일: ",
    ), w.t(
        "올리기: 주문 페이지에 가을 메뉴 | 지금 페이지를 새 것으로 바꾸고 첫 화면이 열리는지 봐요. 어제 판으로 언제든 되돌릴 수 있어요.",
        "올리기: Autumn menu on the order page | Swaps the live page for the new one and checks that it opens. Yesterday's version can be put back at any time.",
    )));
}

/// 키를 빌려 달라는 중.
fn stock(w: &World) {
    let title = w.t("재고 시트 연결", "Connect the stock sheet");
    let t = w.thread(34.0, Some(SHOP), title);
    let id = w.order(
        t,
        Task {
            ago: 34.0,
            text: w.t("재고 시트의 남은 수를 읽어서 다 팔린 빵은 품절로 보이게 해 줘", "Read what is left from the stock sheet and mark sold-out bread"),
            title,
            steps: &[
                w.t("시트의 칸 읽기", "Read the sheet"),
                w.t("품절 표시 잇기", "Hook up the sold-out mark"),
                w.t("빵 하나로 시험하기", "Try it with one item"),
            ],
            need: "code",
            by: ASTRA,
            why: w.t("바깥 서비스와 잇는 일을 잘해 온 Codex에게 맡겼어요.", "Codex has done well at connecting outside services."),
            ..Task::default()
        },
    );
    w.start(id, 33.0, ASTRA, 1, 6.0);
    w.note(id, 31.0, w.t("시트 주소와 칸 이름을 확인했어요. 읽으려면 키가 있어야 해요.", "Found the sheet and its columns. Reading it needs a key."));
    w.at(30.0);
    let name = "SHEET_KEY";
    w.s().add_ask(NewAsk {
        kind: "키".into(),
        title: w.t("SHEET_KEY 키를 빌려줄까요", "Lend the key SHEET_KEY?").into(),
        what: "GET /v4/spreadsheets/stock/values/A1:C40".into(),
        from: title.into(),
        job: Some(id),
        timeout: Some(86_400.0),
        cat: Some("secret".into()),
        why: Some(w.t("키 보관소의 키를 이 일에서 처음 써요.", "This job uses the key for the first time.").into()),
        more: json!({
            "say": w.t("'재고 시트 연결'이 SHEET_KEY 키로 sheets.example.com 에 요청을 보내려 해요.", "'Connect the stock sheet' wants to call sheets.example.com with SHEET_KEY."),
            "does": [w.t("키 값은 AI 에게 보이지 않고 plop 이 대신 붙여 보내요.", "plop adds the key itself; the AI never sees it."), w.t("보내는 곳: sheets.example.com", "Goes to: sheets.example.com")],
            "if_yes": w.t("이 일이 끝날 때까지 SHEET_KEY 키를 빌려 써요.", "The job may use SHEET_KEY until it ends."),
            "if_no": w.t("이 요청은 실패하고, AI 는 키 없이 할 수 있는 길로 이어 가요.", "The request fails, and the AI carries on without the key."),
            "detail": "GET /v4/spreadsheets/stock/values/A1:C40", "key": name,
        }),
        ..NewAsk::default()
    });
}

/// 고정해 둔 문서: 제목, 목록, 넓은 표, 코드, 흐름 그림이 모두 있다.
fn flow(w: &World) {
    let title = w.t("주문 흐름 정리", "How an order flows");
    let t = w.thread(w.on(6, "10:05"), Some(SHOP), title);
    let id = w.order(
        t,
        Task {
            ago: w.on(6, "10:05"),
            text: w.t(
                "주문이 들어와서 손님이 찾아갈 때까지 어떻게 도는지 한 장으로 정리해 줘. 새로 온 사람도 볼 거야",
                "Write one page on what happens from an order to the pick-up. A new helper will read it too",
            ),
            title,
            steps: &[
                w.t("코드에서 흐름 따라가기", "Follow the flow in the code"),
                w.t("그림과 표로 옮기기", "Turn it into a chart and a table"),
                w.t("쉬운 말로 다듬기", "Put it in plain words"),
            ],
            need: "write",
            by: FABLE,
            why: w.t("길게 읽고 쉽게 풀어 쓰는 일이라 Claude의 큰 모델에게 맡겼어요.", "Long reading and plain writing, so the larger Claude model took it."),
            ..Task::default()
        },
    );
    let doc = w.draft(&format!("플롭-{id}-{}.md", w.t("주문-흐름-정리", "order-flow")), w.t(include_str!("text/flow.ko.md"), include_str!("text/flow.en.md")));
    let picture = crate::charts::steps(
        w.t("주문이 지나가는 네 자리", "Four stops of an order"),
        &if w.ko {
            [("받기", "페이지에서 담고 보내요"), ("굽기", "아침 6시에 목록이 나와요"), ("담기", "이름표를 붙여 둬요"), ("건네기", "번호를 말하면 드려요")]
        } else {
            [
                ("Order", "Sent from the page"),
                ("Bake", "The list prints at 6 am"),
                ("Pack", "Each bag gets a label"),
                ("Hand over", "Say the number, get the bag"),
            ]
        },
    );
    w.draft(&format!("플롭-{id}-{}-설명.svg", w.t("주문-흐름-정리", "order-flow")), picture);
    w.done(id, w.on(6, "10:22"), FABLE, &format!("{}{doc}\n{}", w.t(
        "코드와 지금 하시는 순서를 견주어 한 장으로 정리했어요. 처음 온 사람이 가장 많이 묻는 세 가지는 끝에 따로 두었어요.\n\n요약: 주문부터 건네기까지 한 장에 담았어요.\n바뀐 것: 말로만 전하던 순서 → 그림과 표가 있는 한 장\n파일: ",
        "I compared the code with how you work now and put it on one page. The three questions new helpers ask most are at the end.\n\n요약: From order to hand-over on one page.\n바뀐 것: Steps passed on by word of mouth → One page with a chart and a table\n파일: ",
    ), w.t("다음: 벽에 붙일 크기로 | A4 한 장에 맞춰 글씨를 키워 줘\n다음: 영어로도 | 같은 내용을 영어로 옮겨 줘", "다음: Fit it to the wall | Make it one A4 page with larger text\n다음: Korean version | Write the same page in Korean")));
    w.seen(t, id);
    w.s().x("UPDATE threads SET pinned=? WHERE id=?", (now(), t));
}

/// 멈췄고 다시 해 볼 수 있다.
fn alarm(w: &World) {
    let title = w.t("주문 알림 문자 보내기", "Text customers about orders");
    let ago = w.on(1, "18:40");
    let t = w.thread(ago, Some(SHOP), title);
    let id = w.order(
        t,
        Task {
            ago,
            text: w.t("빵이 다 구워지면 손님에게 문자가 가게 해 줘", "Text the customer when the bread is ready"),
            title,
            steps: &[
                w.t("보내는 길 고르기", "Pick a way to send"),
                w.t("보내는 코드 넣기", "Add the sending code"),
                w.t("내 번호로 시험하기", "Test with my own number"),
            ],
            need: "code",
            by: OPUS,
            ..Task::default()
        },
    );
    w.start(id, ago - 0.5, OPUS, 1, 5.0);
    w.failed(id, ago - 1.0, "waiting", w.t("연결되지 않아 실행을 마치지 못했어요.", "There was no connection, so it could not finish."), true);
}

/// 큰일을 여러 AI 가 나눠 하는 중. 하나는 끝났고, 하나는 하고 있고, 하나는 그것을 기다린다.
fn payment(w: &World) {
    let title = w.t("결제 전 확인 화면 새로 짜기", "Rebuild the review-before-paying screen");
    let t = w.thread(58.0, Some(SHOP), title);
    let text = w.t(
        "결제 누르기 전에 담은 것, 찾아갈 시간, 합계를 한 번에 보여 주는 화면을 새로 짜 줘. 여러 AI가 나눠서 해도 돼",
        "Build a new screen that shows the basket, the pick-up time and the total before paying. Split it between AIs if you like",
    );
    let id = w.order(t, Task { ago: 58.0, text, title, steps: &[text], need: "code", by: OPUS, kind: Some("project"), ..Task::default() });
    w.start(id, 57.0, OPUS, 1, 50.0);
    let part = |ago: f64, by, title: &str, text: &str, need, after| {
        w.job(t, Task { ago, text, title, steps: &[text], need, by, kind: Some("mission"), parent: Some(id), after, ..Task::default() })
    };
    let look = part(
        57.0,
        NEON,
        w.t("다른 가게 화면 살펴보기", "Look at how others do it"),
        w.t("담은 것을 다시 보여 주는 화면 여섯 곳을 견주어 적는다", "Compare six review screens and note what works"),
        "research",
        vec![],
    );
    w.done(look, 44.0, NEON, w.t(
        "여섯 곳을 견줘 보니 넷은 합계를 맨 아래에 붙여 두고, 고치는 단추는 줄마다 두었어요.\n\n요약: 여섯 곳에서 쓸 만한 것 셋을 골랐어요.\n바뀐 것: 참고할 것이 없었어요 → 따라 할 것 셋을 정했어요\n파일: 없음",
        "Four of the six keep the total at the bottom and put an edit button on each line.\n\n요약: Picked three ideas out of six shops.\n바뀐 것: No examples → Three ideas to follow\n파일: 없음",
    ));
    let build = part(
        57.0,
        OPUS,
        w.t("화면 만들기", "Build the screen"),
        w.t("담은 것, 시간, 합계를 한 화면에 놓고 줄마다 고치기를 둔다", "Basket, time and total on one screen, with an edit button on each line"),
        "code",
        vec![look],
    );
    w.start(build, 43.5, OPUS, 1, 40.0);
    w.note(build, 40.0, w.t("앞 일이 고른 셋을 읽고 화면의 뼈대를 잡고 있어요.", "Reading the three ideas and laying out the frame."));
    w.note(build, 12.0, w.t("합계를 아래에 붙였어요. 이제 줄마다 고치기를 잇고 있어요.", "The total sticks to the bottom now. Wiring up the edit buttons."));
    part(
        57.0,
        ASTRA,
        w.t("금액 계산 시험", "Test the sums"),
        w.t("값과 할인이 맞는지 열 가지 경우로 시험한다", "Check prices and discounts in ten cases"),
        "code",
        vec![build],
    );
    w.at(43.0);
    w.s().update_job(id, json!({"council": {"review": {"by": "codex"}}}));
}
