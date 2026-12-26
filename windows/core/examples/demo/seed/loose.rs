//! 프로젝트 밖의 줄과 드문 상태: 대화만 한 줄, 아주 긴 이름, 계획을 세우는 중, 그만둔 일, 앞 일을 기다리는 일, 지운 줄과 프로젝트.
use crate::world::{Task, World, CARBON, GARDEN, OPUS, SONNET, TRIP};
use plop_core::prelude::*;
use plop_core::threads;

pub fn fill(w: &World) {
    garden(w);
    long(w);
    light(w);
    planning(w);
    stopped(w);
    behind(w);
    deleted(w);
}

/// 아직 프로젝트가 될지 모르는 것. 대화만 하고 일은 없다.
fn garden(w: &World) {
    let ago = w.on(1, "08:10");
    w.at(ago);
    let about = w.t("베란다에서 토마토와 상추 키우기", "Growing tomatoes and lettuce on the balcony");
    let name = threads::projects::touch(w.s(), w.name(GARDEN), "maybe", about);
    let t = threads::open(w.s(), Some(&name), w.t("토마토 모종 언제 심지", "When to plant tomatoes"));
    let ask =
        w.me(ago, Some(t), w.t("베란다에서 토마토 키우려는데 모종은 언제 심는 게 좋아?", "I want to grow tomatoes on the balcony. When should I plant them?"));
    w.plop(ago - 0.2, Some(t), w.t(
        "밤에도 10도 아래로 내려가지 않는 5월 초가 좋아요.\n\n- 남향 베란다면 4월 마지막 주도 괜찮아요.\n- 화분은 깊이 30cm가 넘는 것으로, 한 화분에 하나만 심어요.\n- 심고 일주일은 물을 많이 주지 않아야 뿌리가 깊게 내려요.",
        "Early May, once nights stay above 10°C.\n\n- On a south-facing balcony, the last week of April is fine too.\n- Use a pot deeper than 30 cm, one plant each.\n- Go easy on water for the first week so the roots grow deep.",
    ), json!({"reply_to": ask}));
    let more = w.me(ago - 3.0, Some(t), w.t("상추랑 같이 심어도 돼?", "Can I plant lettuce with it?"));
    w.plop(
        ago - 3.2,
        Some(t),
        w.t(
            "같은 화분은 피하고 옆 화분이면 좋아요. 상추는 그늘을 좋아해서 토마토가 자라면 오히려 잘 커요.",
            "Not in the same pot, but right next to it is good. Lettuce likes the shade that tomatoes make.",
        ),
        json!({"reply_to": more}),
    );
}

/// 이름과 원문이 아주 긴 줄.
fn long(w: &World) {
    let title = w.t(
        "가게 이 층 창고에 쌓인 상자를 내용물별로 나누고 버릴 것과 둘 것을 표로 정리해 이름표까지 만들기",
        "Sort the boxes upstairs by contents, list what to keep and what to throw away, and print labels for each of them",
    );
    let ago = w.on(5, "13:00");
    let t = w.thread(ago, None, "-");
    w.s().x("UPDATE threads SET title=? WHERE id=?", (head(title, 80), t));
    let id = w.order(t, Task {
        ago,
        text: w.t(
            "가게 이 층 창고에 상자가 스무 개쯤 쌓여 있어. 사진을 찍어 둘 테니까 내용물별로 나누고, 두 해 넘게 안 쓴 것은 버릴 것으로, 나머지는 둘 것으로 표에 적어 줘. 그리고 상자마다 붙일 이름표도 만들어 줘. 이름표는 멀리서도 보이게 크게, 한 장에 네 개씩 들어가면 좋겠어. 급하지는 않아",
            "There are about twenty boxes in the storage room upstairs. I will take pictures. Sort them by contents, mark what we have not used for two years as things to throw away, and list the rest as things to keep. Then make labels for each box, large enough to read from across the room, four to a page. No rush",
        ),
        title,
        steps: &[w.t("사진에서 내용물 읽기", "Read the contents from the photos"), w.t("버릴 것과 둘 것 가르기", "Split keep and throw away"), w.t("표로 적기", "Write the table"), w.t("이름표 만들기", "Make the labels"), w.t("한 장에 네 개씩 맞추기", "Fit four to a page")],
        need: "files",
        by: OPUS,
        ..Task::default()
    });
    let pdf = w.draft(
        &format!("플롭-{id}-{}.pdf", w.t("이름표", "labels")),
        crate::files::pdf(&if w.ko {
            [
                "창고 이름표",
                "1번 상자 · 겨울 장식 · 둘 것",
                "2번 상자 · 옛 포장지 · 버릴 것",
                "3번 상자 · 여분 접시 · 둘 것",
                "4번 상자 · 고장 난 저울 · 버릴 것",
            ]
        } else {
            [
                "Storage labels",
                "Box 1 · Winter decorations · Keep",
                "Box 2 · Old wrapping paper · Throw away",
                "Box 3 · Spare plates · Keep",
                "Box 4 · Broken scale · Throw away",
            ]
        }),
    );
    let csv = w.draft(&format!("플롭-{id}-{}.csv", w.t("상자-목록", "boxes")), w.t("번호,내용물,마지막으로 쓴 때,할 것\n1,겨울 장식,지난 12월,둘 것\n2,옛 포장지,3년 전,버릴 것\n3,여분 접시,지난달,둘 것\n4,고장 난 저울,4년 전,버릴 것\n", "No,Contents,Last used,Do\n1,Winter decorations,Last December,Keep\n2,Old wrapping paper,Three years ago,Throw away\n3,Spare plates,Last month,Keep\n4,Broken scale,Four years ago,Throw away\n"));
    let bundle = w.draft(
        &format!("플롭-{id}-{}.zip", w.t("모두", "all")),
        crate::files::zip(&[("labels.pdf", b"%PDF-1.4\n"), ("readme.txt", w.t("이름표와 목록이에요.\n", "Labels and the list.\n").as_bytes())]),
    );
    w.done(id, ago - 31.0, OPUS, &format!("{}{pdf}\n{}{csv} | {}\n{}{bundle} | {}", w.t(
        "스무 상자 가운데 일곱이 두 해 넘게 안 쓴 것이었어요. 저울은 고치는 값이 새것보다 비싸 버릴 것으로 넣었어요.\n\n요약: 상자 스무 개를 나누고 이름표를 만들었어요.\n바뀐 것: 무엇이 든지 모르던 상자 → 번호와 이름이 붙은 상자\n파일: ",
        "Seven of the twenty had not been used for two years. Fixing the scale costs more than a new one, so it goes.\n\n요약: Twenty boxes sorted, with labels.\n바뀐 것: Boxes no one could tell apart → Numbered and named\n파일: ",
    ), "보여 줄 것: ", w.t("상자마다 무엇이 들었는지 적은 목록", "What is in each box"), "보여 줄 것: ", w.t("한꺼번에 받는 묶음", "Everything in one file")));
    w.seen(t, id);
}

/// 파일 없이 몇 줄로 끝난 답.
fn light(w: &World) {
    let title = w.t("오븐 온도 바꿔 적기", "Convert the oven temperature");
    let ago = w.on(1, "07:40");
    let t = w.thread(ago, None, title);
    let sound = w.draft(w.t("플롭-주문-알림-소리.wav", "plop-order-chime.wav"), crate::files::chime());
    let id = w.order(
        t,
        Task {
            ago,
            text: w.t("화씨 375도면 섭씨로 몇 도야? 레시피에 바꿔 적어 줘", "What is 375°F in Celsius? Write it into the recipe"),
            title,
            steps: &[w.t("바꿔 적기", "Convert it")],
            need: "simple",
            by: SONNET,
            ..Task::default()
        },
    );
    w.done(id, ago - 1.0, SONNET, &format!("{}{sound} | {}", w.t(
        "190도예요. 바람이 도는 오븐이면 170도로 낮춰요.\n\n요약: 375도는 섭씨 190도예요.\n바뀐 것: 화씨로 적힌 레시피 → 섭씨로 적힌 레시피\n파일: 없음\n보여 줄 것: ",
        "It is 190°C. With a fan oven, use 170°C.\n\n요약: 375°F is 190°C.\n바뀐 것: A recipe in Fahrenheit → In Celsius\n파일: 없음\n보여 줄 것: ",
    ), w.t("다 구워지면 울릴 소리", "A sound for when it is done")));
    w.seen(t, id);
}

/// 막 맡겨 계획을 세우는 중.
fn planning(w: &World) {
    let title = w.t("주말 꽃 시장 다녀오는 길 짜기", "Plan the weekend flower market trip");
    let t = w.thread(0.6, None, title);
    let id = w.order(
        t,
        Task {
            ago: 0.6,
            text: w.t(
                "토요일 새벽에 꽃 시장 갔다가 가게 문 열기 전에 돌아오는 길을 짜 줘",
                "Plan a Saturday trip to the flower market that gets me back before opening",
            ),
            title,
            need: "think",
            by: SONNET,
            ..Task::default()
        },
    );
    w.s().update_job(id, json!({"status": "planning"}));
}

/// 하다가 그만둔 일.
fn stopped(w: &World) {
    let title = w.t("간판 글씨체 비교", "Compare sign lettering");
    let ago = w.on(4, "15:30");
    let t = w.thread(ago, None, title);
    let id = w.order(
        t,
        Task {
            ago,
            text: w.t("간판에 쓸 글씨체 후보를 다섯 개만 견줘 줘", "Compare five typefaces for the shop sign"),
            title,
            steps: &[w.t("후보 모으기", "Collect candidates"), w.t("멀리서 보기", "Look from afar")],
            need: "research",
            by: CARBON,
            ..Task::default()
        },
    );
    w.start(id, ago - 1.0, CARBON, 1, 4.0);
    w.at(ago - 3.0);
    w.s().update_job(id, json!({"status": "canceled", "finished": now(), "error": w.t("사용자가 그만두었어요", "You stopped it")}));
}

/// 앞 일이 끝나야 시작하는 일.
fn behind(w: &World) {
    let first =
        w.s().one("SELECT id FROM jobs WHERE status='running' AND title=?", [w.t("동선에 맞는 숙소 찾기", "Places to stay along the way")]).map(|r| r.i("id"));
    let title = w.t("숙소에서 걸어갈 곳 지도", "Walking map around the place");
    let t = w.thread(9.0, Some(TRIP), title);
    w.order(
        t,
        Task {
            ago: 9.0,
            text: w.t("숙소가 정해지면 걸어서 10분 안에 갈 곳을 지도로 그려 줘", "Once the place is chosen, draw a map of what is within ten minutes on foot"),
            title,
            steps: &[w.t("걸어갈 곳 찾기", "Find what is near"), w.t("지도 그리기", "Draw the map")],
            need: "media",
            by: OPUS,
            after: first.into_iter().collect(),
            ..Task::default()
        },
    );
}

/// 최근 삭제된 항목에 든 줄 둘과 프로젝트 하나.
fn deleted(w: &World) {
    let done = |project: Option<&str>, ago: f64, title: &str, text: &str, end: &str| {
        w.at(ago);
        let t = threads::open(w.s(), project, title);
        let id = w.order(t, Task { ago, text, title, steps: &[title], need: "write", by: SONNET, ..Task::default() });
        w.done(id, ago - 2.0, SONNET, end);
        w.seen(t, id);
        t
    };
    let end = w.t(
        "요약: 부탁한 글을 썼어요.\n바뀐 것: 없던 글 → 바로 붙여 쓸 글\n파일: 없음",
        "요약: The text is ready.\n바뀐 것: Nothing written → Text to paste\n파일: 없음",
    );
    let a = done(
        None,
        w.on(8, "12:00"),
        w.t("엘리베이터에 붙일 글", "Note for the lift"),
        w.t("엘리베이터에 붙일 공사 안내 글 써 줘", "Write a notice about the repair work for the lift"),
        end,
    );
    let b =
        done(None, w.on(11, "09:30"), w.t("생일 축하 문구", "Birthday wishes"), w.t("동생 생일 축하 문구 하나만", "One line for my sibling's birthday"), end);
    for t in [a, b] {
        w.post(&format!("/threads/{t}/delete"), json!({}));
    }
    w.at(w.on(10, "18:00"));
    let name = threads::projects::touch(w.s(), w.t("중고 거래 글", "Second-hand posts"), "on", w.t("안 쓰는 물건 내놓기", "Selling what we do not use"));
    done(
        Some(&name),
        w.on(10, "18:00"),
        w.t("유모차 파는 글", "Selling the stroller"),
        w.t("유모차 내놓는 글 써 줘. 흠집은 솔직하게", "Write a post to sell the stroller. Be honest about the scratches"),
        end,
    );
    done(Some(&name), w.on(9, "20:00"), w.t("책장 파는 글", "Selling the bookshelf"), w.t("책장 내놓는 글도 써 줘", "One for the bookshelf too"), end);
    w.post("/projects/delete", json!({"name": name}));
}
