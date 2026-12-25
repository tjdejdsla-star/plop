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
    let mut says = vec![];
    let next = || app().rt.block_on(async { tokio::time::timeout(Duration::from_millis(1100), seat.feed.next()).await.ok() });
    while let Some((event, data)) = next() {
        let v: Value = serde_json::from_str(&data).unwrap_or_default();
        if event == "doing" && v["reply_id"] == t.reply {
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

#[test]
fn searches_are_told_one_after_another() {
    let script = vec![
        (0.0, word("찾아볼게요.")),
        (0.1, search("a", "부산 날씨")),
        (0.0, search("b", "제주 날씨")),
        (2.0, back("a")),
        (0.0, back("b")),
        (1.2, word("\n부산이 따뜻해요.")),
        (1.2, word(" 제주는 흐려요.")),
    ];
    let says = told("부산과 제주 날씨 견줘 줘", script);
    assert_eq!(says[says.len() - 4..], ["‘부산 날씨’ 검색 중", "‘제주 날씨’ 검색 중", "내용 정리하는 중", "답하는 중"], "{says:?}");
}

#[test]
fn what_waits_is_skipped_once_the_answer_comes() {
    let script = vec![
        (0.0, search("a", "서점 하나")),
        (0.0, search("b", "서점 둘")),
        (0.0, back("a")),
        (0.0, back("b")),
        (0.1, word("세 곳이 있어요.")),
        (2.0, word(" 모두 걸어갈 수 있어요.")),
    ];
    let says = told("가까운 서점 찾아봐 줘", script);
    assert_eq!(says.last().map(String::as_str), Some("답하는 중"));
    assert!(!says.iter().any(|s| s.contains("서점 둘")), "{says:?}");
}

#[test]
fn a_booking_is_told_as_one() {
    let says = told("다음 주 화요일마다 알려 줘", vec![(0.1, word("[예약] 화요일마다 알리기")), (1.0, word("\n"))]);
    assert_eq!(says, ["생각하는 중", "예약하는 중"]);
}
