//! 폰에서만 할 수 있어 폰에 부탁한 것: 읽어 오면 일이 이어지는 것과, 쓰는 창만 열어 주는 것.
use crate::world::{Task, World, CLUB, OPUS, SONNET, TRIP};

pub fn fill(w: &World) {
    days(w);
    reminder(w);
}

fn days(w: &World) {
    let title = w.t("여행 날짜와 겹치는 약속", "Plans that clash with the trip");
    let t = w.thread(95.0, Some(TRIP), title);
    let text = w.t("여행 가는 날에 겹치는 약속이 있는지 내 폰 일정을 봐 줘", "Check the calendar on my phone for anything that clashes with the trip");
    let id = w.order(t, Task { ago: 95.0, text, title, steps: &[w.t("폰 일정과 견주기", "Compare with the phone")], by: SONNET, ..Task::default() });
    w.done(id, 93.0, SONNET, w.t(
        "폰의 일정을 봐야 알 수 있어요.\n\n요약: 폰의 일정을 읽으면 바로 견줄게요.\n파일: 없음\n아이폰: calendar.read | {\"from\": \"2026-10-23\", \"to\": \"2026-10-26\"} | 23일부터 26일까지 폰의 일정을 볼게요",
        "I need the calendar on your phone for this.\n\n요약: I will compare as soon as I can read it.\n파일: 없음\n아이폰: calendar.read | {\"from\": \"2026-10-23\", \"to\": \"2026-10-26\"} | I will look at the phone calendar from the 23rd to the 26th",
    ));
}

fn reminder(w: &World) {
    let title = w.t("모임 날짜 문자로 알리기", "Text the group about the date");
    let t = w.thread(130.0, Some(CLUB), title);
    let text = w.t("이번 모임이 토요일 4시로 바뀌었다고 문자로 알려 줘", "Text everyone that the meeting moved to Saturday at 4");
    let id = w.order(t, Task { ago: 130.0, text, title, steps: &[w.t("문자 쓰기", "Write the text")], by: OPUS, ..Task::default() });
    w.done(id, 128.0, OPUS, w.t(
        "짧게 한 통으로 적었어요.\n\n요약: 모임 시각이 바뀌었다는 문자를 써 두었어요.\n파일: 없음\n아이폰: message.compose | {\"to\": [\"010-0000-0001\", \"010-0000-0002\"], \"body\": \"이번 모임은 토요일 오후 4시로 바뀌었어요. 자리는 그대로예요.\"} | 모임 시각이 바뀌었다고 두 분께 문자를 쓸게요",
        "One short text for everyone.\n\n요약: The text about the new time is ready.\n파일: 없음\n아이폰: message.compose | {\"to\": [\"010-0000-0001\", \"010-0000-0002\"], \"body\": \"This time we meet on Saturday at 4 pm. Same place.\"} | I will write a text to two people about the new time",
    ));
}
