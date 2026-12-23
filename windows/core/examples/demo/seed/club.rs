//! 독서 모임 소식지: 시안 고르기, 눌러 보는 화면, 한도에 걸려 다른 AI 가 이어받은 일, 못 한 것이 남은 문서, 미뤄 둔 일.
use crate::paint;
use crate::world::{Task, World, ASTRA, CLUB, FABLE, NEON, OPUS, SONNET};
use plop_core::prelude::*;

pub fn fill(w: &World) {
    notes(w);
    invite(w);
    page(w);
    survey(w);
    cover(w);
}

/// 시안 셋 가운데 고르기.
fn cover(w: &World) {
    let title = w.t("11월호 표지", "November cover");
    let t = w.thread(210.0, Some(CLUB), title);
    let id = w.order(
        t,
        Task {
            ago: 210.0,
            text: w.t(
                "11월호 표지 시안을 세 가지로 그려 줘. 이번 책은 밤에 읽기 좋은 단편집이야",
                "Draw three cover ideas for November. The book is a set of short stories for reading at night",
            ),
            title,
            steps: &[w.t("분위기 정하기", "Settle the mood"), w.t("시안 셋 그리기", "Draw three"), w.t("작은 크기로 보기", "Check them small")],
            need: "media",
            by: FABLE,
            why: w.t("그림을 그리는 일이라 Claude의 큰 모델에게 맡겼어요.", "Drawing goes to the larger Claude model."),
            ..Task::default()
        },
    );
    let names = [
        ("A", w.t("책 더미와 달", "Books and the moon"), w.t("밤 색을 써서 단편집의 분위기가 바로 보여요", "Night colours set the mood right away")),
        (
            "B",
            w.t("겹친 동그라미", "Overlapping circles"),
            w.t("밝고 단순해서 작은 화면에서도 눈에 띄어요", "Bright and simple, so it stands out even when small"),
        ),
        ("C", w.t("불 켜진 창", "A lit window"), w.t("집에서 읽는 느낌이 따뜻해요", "Warm, like reading at home")),
    ];
    let mut lines = String::new();
    let mut items = vec![];
    for (i, (key, name, desc)) in names.into_iter().enumerate() {
        let file = w.draft(&format!("플롭-{id}-{}-{key}.png", w.t("시안", "draft")), paint::cover(i as u32, 720, 960).png());
        lines += &format!("\n시안: {key} | {name} | {desc} | {file}\n보여 줄 것: {file} | {key} · {name}");
        items.push(json!({"key": key, "name": name, "desc": desc, "path": file}));
    }
    w.done(id, 176.0, FABLE, &format!("{}{lines}", w.t(
        "셋 다 제목 자리를 같은 곳에 비워 두어서 어느 것을 골라도 글이 그대로 들어가요.\n\n요약: 표지 시안 세 가지를 그렸어요.\n바뀐 것: 표지가 없었어요 → 고를 수 있는 시안이 셋 생겼어요\n파일: 없음",
        "All three keep the title in the same place, so the text fits whichever you pick.\n\n요약: Three cover ideas are ready.\n바뀐 것: No cover → Three to choose from\n파일: 없음",
    )));
    w.s().set(&format!("drafts:{id}"), json!({"state": "open", "round": 1, "items": items}));
}

/// 눌러 볼 수 있는 화면 하나. 새로 끝났다.
fn page(w: &World) {
    let title = w.t("소식지 웹판", "Newsletter on the web");
    let t = w.thread(300.0, Some(CLUB), title);
    let id = w.order(
        t,
        Task {
            ago: 300.0,
            text: w.t(
                "10월 소식지를 폰에서 넘겨 볼 수 있는 한 장짜리 페이지로 만들어 줘",
                "Turn the October newsletter into a single page people can flip through on a phone",
            ),
            title,
            steps: &[w.t("글 옮기기", "Move the text"), w.t("넘기는 단추 넣기", "Add the page buttons"), w.t("좁은 화면에서 보기", "Check a narrow screen")],
            need: "code",
            by: SONNET,
            ..Task::default()
        },
    );
    let html =
        w.draft(&format!("플롭-{id}-{}.html", w.t("소식지", "newsletter")), w.t(include_str!("text/letter.ko.html"), include_str!("text/letter.en.html")));
    w.done(id, 262.0, SONNET, &format!("{}{html}\n{}", w.t(
        "세 쪽으로 나누고 아래 단추로 넘기게 했어요. 글자는 폰에서 확대하지 않아도 읽히는 크기예요.\n\n요약: 폰에서 넘겨 보는 소식지가 나왔어요.\n바뀐 것: 문서 파일 하나 → 눌러서 넘기는 페이지\n근거: 폭 320, 390, 1280에서 넘겨 봤어요\n파일: ",
        "It has three pages with buttons at the bottom. The text is readable on a phone without zooming.\n\n요약: A newsletter you can flip through on a phone.\n바뀐 것: A document file → A page you can tap through\n근거: Flipped through it at 320, 390 and 1280 wide\n파일: ",
    ), w.t("다음: 어두운 화면도 | 밤에 보기 좋게 어두운 색도 넣어 줘\n더 알아둘 것: 사진은 넣지 않아 받는 데 1초가 안 걸려요", "다음: Dark colours too | Add dark colours for reading at night\n더 알아둘 것: Without photos it loads in under a second")));
}

/// 앞 AI 가 한도에 닿아 다른 AI 가 이어받아 끝냈다.
fn notes(w: &World) {
    let title = w.t("지난 모임 글 정리", "Write up the last meeting");
    let ago = w.on(1, "10:30");
    let t = w.thread(ago, Some(CLUB), title);
    let id = w.order(
        t,
        Task {
            ago,
            text: w.t("녹음 받아 적은 글을 읽고 나눈 이야기를 한 쪽으로 정리해 줘", "Read the transcript and sum up what we talked about on one page"),
            title,
            steps: &[w.t("받아 적은 글 읽기", "Read the transcript"), w.t("이야기 갈래 나누기", "Sort the topics"), w.t("한 쪽으로 쓰기", "Write one page")],
            need: "write",
            by: OPUS,
            ..Task::default()
        },
    );
    w.start(id, ago - 0.5, OPUS, 2, 3.0);
    w.note(id, ago - 1.0, w.t("받아 적은 글이 52쪽이에요. 앞에서부터 읽고 있어요.", "The transcript is 52 pages. Reading from the start."));
    w.note(id, ago - 6.0, w.t("Claude: 사용 한도에 닿았어요. 다음 AI 로 넘겨서 이어 해요.", "Claude: 사용 한도에 닿았어요. 다음 AI 로 넘겨서 이어 해요."));
    w.note(id, ago - 6.1, w.t("Claude 한도로 끊겨 Gemini가 넘김 파일을 받아 이어받았어요.", "Claude 한도로 끊겨 Gemini가 넘김 파일을 받아 이어받았어요."));
    let mut plan = w.s().job(id).map(|j| j.v("plan").clone()).unwrap_or_default();
    for (i, mut p) in plan.as_array().cloned().unwrap_or_default().into_iter().enumerate().skip(1) {
        let from = w.now - (ago - 6.0 - 4.0 * (i as f64 - 1.0)) * 60.0;
        for (k, v) in [("who", json!("Gemini")), ("engine", json!(NEON.0)), ("model", json!(NEON.2)), ("model_label", json!(NEON.3)), ("s", json!("d"))] {
            p[k] = v;
        }
        (p["started"], p["finished"], p["dur_ms"]) = (json!(from), json!(from + 240.0), json!(240_000));
        plan[i] = p;
    }
    let mut pick = w.pick(NEON, w.t("Claude가 한도에 닿아 Gemini가 이어받았어요.", "Claude hit its limit, so Gemini took over."));
    (pick["by"], pick["fell"]) = (json!("handoff"), json!(true));
    w.s().update_job(id, json!({"plan": plan, "engine": NEON.0, "model": NEON.2, "pick": pick, "handoff": {"n": 1, "from": "Claude", "to": "Gemini", "fail": "limit", "file": format!("data/handoff/{id}.md")}}));
    let doc = w.draft(&format!("플롭-{id}-{}.md", w.t("모임-정리", "meeting")), w.t(include_str!("text/meeting.ko.md"), include_str!("text/meeting.en.md")));
    w.done(id, ago - 14.0, NEON, &format!("{}{doc}", w.t(
        "갈래 셋으로 묶고, 누가 한 말인지는 이름 대신 순서로 적었어요.\n\n요약: 두 시간 이야기를 한 쪽으로 줄였어요.\n바뀐 것: 받아 적은 글 52쪽 → 정리한 글 한 쪽\n파일: ",
        "Grouped into three topics. Speakers are numbered, not named.\n\n요약: Two hours of talk on one page.\n바뀐 것: 52 pages of transcript → One page\n파일: ",
    )));
    w.seen(t, id);
}

/// 다 못 한 것이 남은 문서(워드 파일).
fn invite(w: &World) {
    let title = w.t("모임 안내문", "Meeting invitation");
    let ago = w.on(3, "16:00");
    let t = w.thread(ago, Some(CLUB), title);
    let id = w.order(
        t,
        Task {
            ago,
            text: w.t("11월 모임 안내문을 워드 파일로 써 줘. 처음 오는 분도 있어", "Write the November invitation as a Word file. Some people will be new"),
            title,
            steps: &[w.t("지난 안내문 읽기", "Read the last one"), w.t("새로 쓰기", "Write the new one")],
            need: "write",
            by: ASTRA,
            ..Task::default()
        },
    );
    let lines = if w.ko {
        vec![
            "11월 독서 모임에 초대해요",
            "11월 셋째 토요일 오후 4시, 가게 이 층에서 만나요.",
            "이번 책은 밤에 한 편씩 읽기 좋은 단편집이에요. 다 읽지 않아도 괜찮아요.",
            "처음 오시는 분께: 책과 물만 들고 오세요. 의자와 빵은 저희가 준비해요.",
            "못 오게 되면 전날까지 알려 주세요.",
        ]
    } else {
        vec![
            "You are invited to the November meeting",
            "We meet on the third Saturday of November at 4 pm, upstairs at the shop.",
            "The book is a set of short stories, one for each night. It is fine if you have not finished it.",
            "New here? Bring the book and some water. We have chairs and bread.",
            "If you cannot come, let us know the day before.",
        ]
    };
    let doc = w.draft(&format!("플롭-{id}-{}.docx", w.t("모임-안내문", "invitation")), crate::files::docx(&lines));
    w.done(id, ago - 7.0, ASTRA, &format!("{}{doc}\n{}", w.t(
        "처음 오는 분이 궁금해할 것(가져올 것, 자리, 못 올 때)을 앞으로 옮겼어요.\n\n요약: 처음 오는 분도 바로 알 수 있는 안내문이에요.\n바뀐 것: 지난달 안내문 → 11월에 맞춘 새 안내문\n파일: ",
        "What newcomers ask first (what to bring, where to sit, what if you cannot come) is now near the top.\n\n요약: An invitation that newcomers understand at once.\n바뀐 것: Last month's text → A new one for November\n파일: ",
    ), w.t("못 한 것: 주차할 곳은 지난 안내문에 없어서 비워 두었어요", "못 한 것: The last invitation had no parking details, so I left them out")));
    w.seen(t, id);
}

/// 나중에 하기로 미뤘다. 사흘 뒤에 다시 떠오른다.
fn survey(w: &World) {
    let title = w.t("회원 설문 만들기", "Member survey");
    let ago = w.on(2, "09:15");
    let t = w.thread(ago, Some(CLUB), title);
    let id = w.order(
        t,
        Task {
            ago,
            text: w.t("내년에 읽고 싶은 책을 묻는 설문 문항을 다섯 개만 만들어 줘", "Write five survey questions about what to read next year"),
            title,
            steps: &[w.t("문항 쓰기", "Write the questions")],
            need: "write",
            by: SONNET,
            ..Task::default()
        },
    );
    w.done(id, ago - 3.0, SONNET, w.t(
        "1. 올해 가장 좋았던 책은 무엇이었나요?\n2. 내년에 꼭 읽고 싶은 책이 있나요?\n3. 한 달에 몇 쪽까지 괜찮으세요?\n4. 소설 말고 다른 갈래도 좋으세요?\n5. 모임 시간은 지금이 괜찮으세요?\n\n요약: 1분이면 답하는 다섯 문항이에요.\n바뀐 것: 없던 설문 → 다섯 문항\n파일: 없음\n확인할 것: 문항을 읽어 봐 주세요 | | 이 스레드의 결과 | 고칠 문항은 번호로 말해 주세요",
        "1. Which book did you like most this year?\n2. Is there one you really want to read next year?\n3. How many pages a month are fine?\n4. Would you like something other than novels?\n5. Does the meeting time still work for you?\n\n요약: Five questions, one minute to answer.\n바뀐 것: No survey → Five questions\n파일: 없음\n확인할 것: Read the questions. 봐 주세요 | | The result in this thread | Tell me by number what to change",
    ));
    w.seen(t, id);
    w.s().x("UPDATE threads SET later_until=? WHERE id=?", (w.now + 3.0 * 86_400.0, t));
}
