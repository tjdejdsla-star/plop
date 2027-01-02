//! 답을 기다리는 동안 알리는 하는 일 한 줄: 실제 답하기를 쓰고 AI 만 대역이다.
use super::*;

/// (이만큼 쉬고, 이 소식을)
type Script = Vec<(f64, Event)>;

fn word(text: &str) -> Event {
    Event::Delta(text.into())
}

fn search(id: &str, what: &str) -> Event {
    Event::Tool { id: id.into(), name: "WebSearch".into(), input: json!({"query": what}) }
}

fn back(id: &str) -> Event {
    Event::ToolEnd { id: id.into(), ok: true, text: String::new() }
}

/// 이렇게 답하는 AI 에게 물었을 때 알린 글들.
fn told(text: &str, script: Script) -> Vec<String> {
    let (seat, t) = (app().bus.join(true), asked(text));
    let e = ai("one", move |_, on, _| {
        let mut whole = String::new();
        for (wait, ev) in &script {
            std::thread::sleep(Duration::from_secs_f64(*wait));
            if let Event::Delta(d) = ev {
                whole.push_str(d);
            }
            on(ev.clone());
        }
        Outcome { text: whole, ..Default::default() }
    });
    reply::answer(app(), &t, vec![super::seat(e)]);
    heard(&seat, t.reply, 1100)
}

/// 그 답을 기다리는 화면에 온 글들. 이만큼(ms) 조용하면 끝난 것이다.
fn heard(seat: &crate::feed::Seat, reply: i64, quiet: u64) -> Vec<String> {
    let mut says = vec![];
    let next = || app().rt.block_on(async { tokio::time::timeout(Duration::from_millis(quiet), seat.feed.next()).await.ok() });
    while let Some((event, data)) = next() {
        let v: Value = serde_json::from_str(&data).unwrap_or_default();
        if event == "doing" && v["reply_id"] == reply {
            says.push(st(&v["say"]).to_string());
        }
    }
    says
}

#[test]
fn it_thinks_and_answers() {
    let says = told("커피 원두 어떻게 보관해", vec![(0.2, word("서늘한 곳에 두세요.")), (1.2, word(" 두 주 안에 드세요."))]);
    assert_eq!(says, ["생각하는 중", "답하는 중"]);
}

/// 답이 자라는 동안 화면에 온 말풍선의 글들.
fn grown(script: Script) -> Vec<String> {
    let (seat, t) = (app().bus.join(true), asked("비 오는 날 갈 카페 알려 줘"));
    let e = ai("one", move |_, on, _| {
        for (wait, ev) in &script {
            std::thread::sleep(Duration::from_secs_f64(*wait));
            on(ev.clone());
        }
        Outcome { text: "다 적은 답이에요.".into(), ..Default::default() }
    });
    reply::answer(app(), &t, vec![super::seat(e)]);
    let next = || app().rt.block_on(async { tokio::time::timeout(Duration::from_millis(300), seat.feed.next()).await.ok() });
    let all = std::iter::from_fn(next).map(|(event, data)| (event, serde_json::from_str::<Value>(&data).unwrap_or_default()));
    all.filter(|(event, v)| event == "talk" && v["id"] == t.reply && v["done"] == false).map(|(_, v)| st(&v["text"]).to_string()).collect()
}

/// 찾아보고 온 답은 한꺼번에 쏟아진 뒤 사진을 찾느라 멈춘다. 그동안 첫 글자만 보이면 안 된다.
#[test]
fn an_answer_that_pours_out_at_once_is_shown_whole() {
    let poured = || vec![(0.0, search("a", "카페")), (0.0, back("a")), (0.1, word("첫")), (0.0, word(" 집은 조용")), (0.0, word("해요."))];
    assert_eq!(grown(poured()), ["첫 집은 조용해요."]);
    let mut then = poured();
    then.extend([(0.5, Event::Gap), (0.0, word("둘")), (0.0, word("째 집은 넓어요.")), (0.5, Event::Beat)]);
    assert_eq!(grown(then), ["첫 집은 조용해요.", "첫 집은 조용해요.\n\n둘째 집은 넓어요."]);
}

#[test]
fn searches_are_told_one_after_another() {
    let script = vec![
        (0.0, word("찾아볼게요.")),
        (0.1, search("a", "부산 날씨")),
        (0.0, search("b", "제주 날씨")),
        (3.0, back("a")),
        (0.0, back("b")),
        (1.2, word("\n부산이 따뜻해요.")),
        (1.2, word(" 제주는 흐려요.")),
    ];
    let says = told("부산과 제주 날씨 비교해 줘", script);
    assert_eq!(says[says.len() - 4..], ["‘부산 날씨’ 검색 중", "‘제주 날씨’ 검색 중", "내용 정리하는 중", "답하는 중"], "{says:?}");
}

/// 번호가 음수인 것은 다른 시험이 만든 답과 겹치지 않게 하려는 것이다.
#[test]
fn something_long_is_told_again_and_again() {
    let seat = app().bus.join(true);
    let out = super::super::doing::keep(app(), -77, "photo", "그림 그리는 중", || {
        std::thread::sleep(Duration::from_millis(350));
        5
    });
    let told = heard(&seat, -77, 300);
    assert!(out == 5 && (3..=5).contains(&told.len()) && told.iter().all(|t| t == "그림 그리는 중"), "{told:?}");
}

#[test]
fn a_booking_is_told_as_one() {
    let says = told("다음 주 화요일마다 알려 줘", vec![(0.1, word("[예약] 화요일마다 알리기")), (1.0, word("\n"))]);
    assert_eq!(says, ["생각하는 중", "예약하는 중"]);
}
