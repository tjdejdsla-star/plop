//! 가을 여행: 표가 넓은 문서와 사진, 도는 일, 고르기, 봐 달라는 부탁, 영상, 한도를 기다리는 일.
use crate::paint;
use crate::world::{Task, World, ASTRA, CARBON, NEON, OPUS, SONNET, TRIP};
use plop_core::choice::{self, Question};
use plop_core::prelude::*;
use plop_core::work;

pub fn fill(w: &World) {
    movie(w);
    tickets(w);
    eats(w);
    car(w);
    plan(w);
    stay(w);
}

/// 새로 끝난 문서: 넓은 표와 사진 두 장. 아직 열어 보지 않았다.
fn plan(w: &World) {
    let title = w.t("3박 4일 일정 초안", "Four-day itinerary draft");
    let t = w.thread(66.0, Some(TRIP), title);
    let id = w.order(
        t,
        Task {
            ago: 66.0,
            text: w.t(
                "11월 둘째 주에 바다랑 산을 다 보는 3박 4일 일정을 짜 줘. 부모님이랑 가니까 많이 걷지 않게",
                "Plan four days in the second week of November with both the sea and the mountains. My parents are coming, so not much walking",
            ),
            title,
            steps: &[
                w.t("걷는 거리 재기", "Measure the walking"),
                w.t("날마다 묶기", "Group it by day"),
                w.t("비 오는 날 대신할 것 찾기", "Find rainy-day swaps"),
                w.t("표로 옮기기", "Put it in a table"),
            ],
            need: "research",
            by: NEON,
            why: w.t("넓게 찾아보는 일이라 Gemini에게 맡겼어요.", "Wide searching goes to Gemini."),
            ..Task::default()
        },
    );
    let doc = w.draft(&format!("플롭-{id}-{}.md", w.t("일정-초안", "itinerary")), w.t(include_str!("text/plan.ko.md"), include_str!("text/plan.en.md")));
    let sea = w.draft(&format!("플롭-{id}-{}.jpg", w.t("바다", "sea")), paint::sea(1200, 800, 0.2).jpeg(86));
    let hills = w.draft(&format!("플롭-{id}-{}.jpg", w.t("단풍", "leaves")), paint::hills(1200, 800).jpeg(86));
    w.done(id, 25.0, NEON, &format!("{}{doc}\n{}", w.t(
        "하루에 걷는 거리를 3km 안으로 묶었어요. 둘째 날 산은 케이블카로 오르고, 비가 오면 넷째 날과 바꾸면 돼요.\n\n요약: 하루 3km만 걷는 3박 4일이 나왔어요.\n바뀐 것: 가고 싶은 곳만 있었어요 → 날마다 갈 곳과 쉬는 때가 정해졌어요\n근거: 곳마다 문 여는 시간과 걷는 거리를 지도에서 재 봤어요\n파일: ",
        "Each day stays under 3 km on foot. On day two you take the cable car up, and if it rains you can swap it with day four.\n\n요약: Four days with less than 3 km of walking a day.\n바뀐 것: A list of wishes → A plan with places and breaks for each day\n근거: Measured walking and opening hours on the map\n파일: ",
    ), w.t(
        "보여 줄 것: {sea} | 첫날 저녁에 갈 등대 앞\n보여 줄 것: {hills} | 둘째 날 케이블카에서 보이는 산\n못 한 것: 등대 옆 식당은 11월 여는 시간을 찾지 못했어요\n다음: 하루 줄이기 | 2박 3일로 줄여 줘\n다음: 짐 목록 | 이 일정에 맞는 짐 목록을 만들어 줘",
        "보여 줄 것: {sea} | The lighthouse on the first evening\n보여 줄 것: {hills} | The view from the cable car on day two\n못 한 것: Could not find November hours for the restaurant by the lighthouse\n다음: Cut a day | Make it three days\n다음: Packing list | Make a packing list for this trip",
    ).replace("{sea}", &sea).replace("{hills}", &hills)));
}

/// 도는 중: 네 단계 가운데 셋째.
fn stay(w: &World) {
    let title = w.t("동선에 맞는 숙소 찾기", "Places to stay along the way");
    let t = w.thread(12.0, Some(TRIP), title);
    let id = w.order(
        t,
        Task {
            ago: 12.0,
            text: w.t(
                "일정에 맞춰서 방 두 개 있는 숙소를 찾아 줘. 1박 15만 원 아래, 계단 적은 곳으로",
                "Find a two-bedroom place that fits the plan. Under 150,000 won a night, with few stairs",
            ),
            title,
            steps: &[
                w.t("동네 정하기", "Pick the area"),
                w.t("조건에 맞는 곳 모으기", "Collect what fits"),
                w.t("후기에서 계단 이야기 찾기", "Check reviews for stairs"),
                w.t("셋으로 줄이기", "Cut it to three"),
            ],
            need: "research",
            by: CARBON,
            why: w.t("넓게 찾아보는 일이라 Gemini에게 맡겼어요.", "Wide searching goes to Gemini."),
            ..Task::default()
        },
    );
    w.start(id, 11.5, CARBON, 1, 3.6);
    w.at(11.0);
    w.s().note_said(id, w.t("일정의 셋째 날이 바다 쪽이라 항구 동네로 정했어요.", "Day three is by the sea, so I settled on the harbour side."));
    w.start(id, 11.5, CARBON, 2, 3.6);
    w.at(7.0);
    w.s().note_said(id, w.t("조건에 맞는 곳이 아홉 군데예요.", "Nine places fit."));
    w.start(id, 7.9, CARBON, 2, 3.6);
    w.at(2.0);
    w.s().note_said(
        id,
        w.t("후기 214개에서 계단과 엘리베이터 이야기를 찾고 있어요. 네 곳이 남았어요.", "Going through 214 reviews for stairs and lifts. Four are left."),
    );
}

/// 골라야 이어지는 일.
fn car(w: &World) {
    let title = w.t("렌터카 고르기", "Choosing a rental car");
    let t = w.thread(150.0, Some(TRIP), title);
    let id = w.order(
        t,
        Task {
            ago: 150.0,
            text: w.t("넷이 타고 짐 네 개 싣는 렌터카를 비교해 줘", "Compare rental cars for four people and four bags"),
            title,
            steps: &[w.t("크기와 값 모으기", "Collect sizes and prices"), w.t("보험까지 더해 견주기", "Compare with insurance added")],
            need: "research",
            by: SONNET,
            ..Task::default()
        },
    );
    w.done(id, 131.0, SONNET, w.t(
        "사흘 값에 보험까지 더해 견줬어요. 셋 다 전날까지는 취소할 때 돈이 들지 않아요.\n\n| 차 | 사흘 값 | 짐 | 타고 내리기 |\n|---|---|---|---|\n| 작은 SUV | 21만 원 | 큰 것 3, 작은 것 1 | 조금 높아요 |\n| 넓은 승용차 | 18만 원 | 큰 것 2, 작은 것 2 | 낮고 편해요 |\n| 승합차 | 27만 원 | 큰 것 4 | 발판이 있어요 |\n\n요약: 셋으로 줄였어요. 하나만 골라 주시면 돼요.\n바뀐 것: 볼 것이 열일곱 대 → 세 대\n파일: 없음",
        "I compared three-day prices with insurance included. All three can be cancelled for free until the day before.\n\n| Car | Three days | Bags | Getting in |\n|---|---|---|---|\n| Small SUV | 210,000 won | 3 large, 1 small | A bit high |\n| Wide sedan | 180,000 won | 2 large, 2 small | Low and easy |\n| Van | 270,000 won | 4 large | Has a step |\n\n요약: Down to three. You only need to pick one.\n바뀐 것: Seventeen cars → Three\n파일: 없음",
    ));
    w.at(130.8);
    let options = json!([
        {"label": w.t("넓은 승용차", "Wide sedan"), "does": w.t("가장 싸고 타고 내리기 편해요. 짐 하나는 안고 타요", "Cheapest and easiest to get into. One bag rides inside")},
        {"label": w.t("작은 SUV", "Small SUV"), "does": w.t("짐이 다 들어가요. 타는 자리가 조금 높아요", "All bags fit. The seats are a bit high")},
        {"label": w.t("승합차", "Van"), "does": w.t("가장 넓지만 좁은 골목에서 돌리기 어려워요", "The most room, but hard to turn in narrow lanes")},
    ]);
    let q = Question {
        q: &json!(w.t("어느 차로 예약할까요?", "Which car should I book?")),
        options: &options,
        rec: &json!(0),
        why: &json!(w.t("부모님이 타고 내리기 가장 편해요", "It is the easiest one for your parents")),
        hold: true,
        via: "line",
        race: None,
        then: None,
    };
    let _ = choice::create(w.s(), id, &q);
}

/// 봐 달라는 부탁: 볼 그림과 볼 곳이 있다.
fn tickets(w: &World) {
    let title = w.t("기차표 예매 확인", "Train tickets, please check");
    let ago = w.on(1, "14:20");
    let t = w.thread(ago, Some(TRIP), title);
    let id = w.order(
        t,
        Task {
            ago,
            text: w.t("기차표 네 장 예매 화면까지 채워 줘. 결제는 내가 할게", "Fill in the booking page for four train tickets. I will pay myself"),
            title,
            steps: &[w.t("시간 고르기", "Pick the time"), w.t("예매 칸 채우기", "Fill in the form")],
            need: "simple",
            by: ASTRA,
            ..Task::default()
        },
    );
    let shot = w.draft(&format!("플롭-{id}-{}.png", w.t("예매-화면", "booking")), paint::phone(true, 1).png());
    w.done(id, ago - 9.0, ASTRA, &w.t(
        "11월 12일 오전 9시 12분 기차, 네 자리가 나란히 붙은 칸으로 채웠어요. 결제 앞에서 멈춰 두었어요.\n\n요약: 결제만 남기고 예매 칸을 다 채웠어요.\n바뀐 것: 빈 예매 칸 → 네 자리가 담긴 칸\n파일: 없음\n확인할 것: 날짜와 자리를 보고 결제해 주세요 | {shot} | 예매 앱의 장바구니 (https://rail.example.com/cart) | 오늘 밤 11시까지 자리를 잡아 둬요",
        "I picked the 9:12 train on 12 November with four seats side by side, and stopped before paying.\n\n요약: Everything is filled in except the payment.\n바뀐 것: An empty form → Four seats in the basket\n파일: 없음\n확인할 것: Check the date and seats, then pay. 봐 주세요 | {shot} | The basket in the booking app (https://rail.example.com/cart) | The seats are held until 11 pm tonight",
    ).replace("{shot}", &shot));
    w.seen(t, id);
}

/// 사진 여러 장과 영상.
fn movie(w: &World) {
    let title = w.t("여행 영상 맛보기", "A taste of the trip video");
    let ago = w.on(2, "21:10");
    let t = w.thread(ago, Some(TRIP), title);
    let id = w.order(
        t,
        Task {
            ago,
            text: w.t("지난번에 찍은 바다 사진으로 짧은 영상 하나 만들어 줘", "Make a short video from the sea photos I took last time"),
            title,
            steps: &[w.t("사진 고르기", "Pick the photos"), w.t("이어 붙이기", "Join them"), w.t("소리 넣기", "Add sound")],
            need: "media",
            by: SONNET,
            ..Task::default()
        },
    );
    let video = w.draft(&format!("플롭-{id}-{}.mov", w.t("바다", "sea")), crate::files::movie());
    let shots: String = [0.05, 0.4, 0.7, 0.95]
        .iter()
        .zip([
            ("낮의 등대", "The lighthouse by day"),
            ("해가 내려올 때", "The sun coming down"),
            ("노을", "Dusk"),
            ("불이 켜진 저녁", "Lights on in the evening"),
        ])
        .map(|(at, (ko, en))| {
            let file = w.draft(&format!("플롭-{id}-{}.jpg", w.t(ko, en).replace(' ', "-")), paint::sea(1080, 720, *at).jpeg(84));
            format!("\n보여 줄 것: {file} | {}", w.t(ko, en))
        })
        .collect();
    w.done(id, ago - 22.0, SONNET, &format!("{}{video}{shots}\n{}", w.t(
        "사진 넉 장을 시간 차례로 이어 4초짜리로 만들었어요. 소리는 넣지 않았어요.\n\n요약: 해가 지는 4초짜리 영상이 나왔어요.\n바뀐 것: 따로 있던 사진 넉 장 → 이어지는 영상 하나\n파일: ",
        "Four photos in order of time make a four-second clip. There is no sound yet.\n\n요약: A four-second clip of the sunset.\n바뀐 것: Four separate photos → One clip\n파일: ",
    ), w.t("못 한 것: 어울리는 파도 소리를 찾지 못해 소리 없이 두었어요\n다음: 조금 더 길게 | 8초로 늘려 줘", "못 한 것: Found no wave sound that fits, so it is silent\n다음: A bit longer | Make it eight seconds")));
    w.seen(t, id);
}

/// 줄에서 기다리는 일: 한도가 풀려야 시작한다.
fn eats(w: &World) {
    let title = w.t("맛집 목록 만들기", "A list of places to eat");
    let t = w.thread(48.0, Some(TRIP), title);
    let id = w.order(
        t,
        Task {
            ago: 48.0,
            text: w.t(
                "항구 근처에서 부모님이랑 갈 만한 식당 열 곳을 표로 만들어 줘. 의자 있는 곳만",
                "Make a table of ten restaurants near the harbour to visit with my parents. Only ones with chairs",
            ),
            title,
            steps: &[w.t("식당 모으기", "Collect restaurants"), w.t("후기 읽기", "Read the reviews"), w.t("표로 만들기", "Make the table")],
            need: "research",
            by: OPUS,
            ..Task::default()
        },
    );
    w.s().update_job(id, json!({"want": "claude"}));
    work::rest::put(w.s(), id, w.now + 5_400.0);
}
