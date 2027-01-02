use super::{flow, make};
use serde_json::{json, Value};

fn drawn(want: &str, body: &str) -> Value {
    make(body, want).expect("읽을 수 있는 블록")["glance"].clone()
}

#[test]
fn before_and_after_keep_small_words_and_one_mark() {
    let g = drawn(
        "전후",
        "동시 작업 10개\n* 함께 도는 일 | 최대 3개 / 램 경고면 1개 | 최대 10개\n* 겹치는 일 | 8개만 봄 | 하는 중인 일 먼저\n> 시험은 12개로 했어요.",
    );
    assert_eq!(g["kind"], "change");
    assert_eq!(g["title"], "동시 작업 10개");
    assert_eq!(g["foot"], "시험은 12개로 했어요.");
    assert_eq!(g["rows"][0], json!({"of": "함께 도는 일", "was": "최대 3개", "wasSub": "램 경고면 1개", "now": "최대 10개", "key": true}));
    assert!(g["rows"][1].get("key").is_none(), "짚는 것은 하나뿐이다");
}

#[test]
fn numbers_share_one_ruler_or_stay_a_table() {
    let g = drawn("달라진수", "읽은 비율 | 12월 2일 | 이번\n쓴 글자 | 42% | 92%\n안 쓴 글자 | 16% | 85%");
    assert_eq!((g["max"].as_f64(), g["names"][1].as_str(), g["rows"][1]["now"].as_f64()), (Some(100.0), Some("이번"), Some(85.0)));
    let mixed = make("시간\n열기 | 3초 | 1초\n크기 | 4MB | 1MB", "달라진수").unwrap();
    assert!(mixed.get("glance").is_none() && mixed["rows"].as_array().unwrap().len() == 3);
    let g = drawn("수", "나누는 힘 | 76점\n분배 | 8.5/10\n* 구조 | 6.0/10 | 유지보수");
    assert_eq!((g["max"].as_f64(), g["value"].as_str(), g["rows"][1]["sub"].as_str()), (Some(10.0), Some("76점"), Some("유지보수")));
}

#[test]
fn comparing_needs_the_two_names() {
    let body = "네 단계 | 있는 것 | 빈 곳\n승인 | 확인 카드 | 비밀 파일 보호\n검증 | 새 AI | 시험 보호";
    assert_eq!(drawn("비교하기", body)["cols"], json!(["있는 것", "빈 곳"]));
    assert_eq!(drawn("견주기", body), drawn("비교하기", body)); // 전에 적어 둔 답도 그대로 열린다
    assert!(make("네 단계\n승인 | 가 | 나\n검증 | 다 | 라", "비교하기").unwrap().get("glance").is_none());
    let g = drawn("되는 것", "어디까지 되나\nO | 검색\nX | 문자 읽기\nX | 몰래 보내기");
    assert_eq!((g["yes"].clone(), g["no"].as_array().unwrap().len()), (json!(["검색"]), 2));
}

#[test]
fn a_flow_splits_and_can_be_shown_twice() {
    let g = drawn("갈래", "정리하는 길\n[지금 | 32초]\n요청 | 한 줄로\n정리\n[바꾼 뒤]\n요청\n- 바로 통과 | 20% | 0.5초\n- * 가볍게 | 40% | 2초");
    assert_eq!((g["parts"][0]["value"].as_str(), g["parts"][0]["steps"].as_array().unwrap().len()), (Some("32초"), 2));
    assert_eq!(g["parts"][1]["steps"][0]["to"][1], json!({"name": "가볍게", "sub": "40%", "value": "2초", "key": true}));
    let g = drawn("판단", "어디에 둘지\n들어온 부탁 | 비교해 봄\n- 같은 곳이면 | 합침\n- 급하면 | 앞으로");
    assert_eq!((g["from"]["name"].as_str(), g["rows"][1]["then"].as_str()), (Some("들어온 부탁"), Some("앞으로")));
    let g = drawn("되풀이", "고치기\n일하기\n확인 | 새 AI\n고치기\n다시 | 세 번까지");
    assert_eq!((g["steps"].as_array().unwrap().len(), g["back"].as_str()), (3, Some("세 번까지")));
    let g = drawn("진행", "올리기\n받기 | 마침\n올림 | 지금 | 기다리는 중\n폰에 뜨기 | 남음");
    assert_eq!(g["steps"][1], json!({"name": "올림", "sub": "기다리는 중", "state": "now"}));
}

#[test]
fn time_is_as_long_as_it_says() {
    let g = drawn("시간", "영상 30초 | 대사 없음\n0초 | 입력창\n3초 | 도시 | 음악 시작\n8초 | 노을\n30초 | 끝");
    let long: Vec<f64> = g["spans"].as_array().unwrap().iter().map(|s| s["len"].as_f64().unwrap()).collect();
    assert_eq!((long, g["end"].as_str(), g["note"].as_str()), (vec![3.0, 5.0, 22.0], Some("30초"), Some("대사 없음")));
    let g = drawn("시간", "오늘\n오전 | 회의\n점심 | 식사");
    assert!(g["spans"][0].get("len").is_none());
}

#[test]
fn things_are_joined() {
    let g = drawn("이어짐", "한 번 답하면\n들어옴 | 조회\n들어옴 | 곁가지\n가운데 | Mac | 기록해요\n나감 | 아이폰");
    assert_eq!((g["mid"][0]["sub"].as_str(), g["from"].as_array().unwrap().len()), (Some("기록해요"), 2));
    let g = drawn("주고받기", "키 빌리기\nAI > 문 | 부탁\n문 | 확인\n문 -> 바깥 | 진짜 키로\n바깥 → 문 | 결과");
    assert_eq!(g["who"], json!(["AI", "문", "바깥"]));
    assert_eq!((g["says"][1]["a"].clone(), g["says"][1]["b"].clone(), g["says"][3]["b"].clone()), (json!(1), json!(1), json!(1)));
    let g = drawn("구성", "두 덩어리\n누리집\n- 게시판 | 한 장에 | 4.4MB\n  - 무거움\n  - 쌓임\n- 전시관");
    assert_eq!(g["to"][0]["items"], json!(["무거움", "쌓임"]));
}

#[test]
fn the_kind_is_known_from_the_lines() {
    let kind = |body: &str| drawn("", body)["kind"].as_str().unwrap_or("").to_string();
    assert_eq!(kind("제목\n가 | 전 | 후\n나 | 전 | 후"), "change");
    assert_eq!(kind("제목\n받기 | 모아 둠\n정리"), "steps");
    assert_eq!(kind("제목\n요청\n- 바로\n- 깊게"), "split");
    assert_eq!(kind("제목\n가 > 나 | 부탁\n나 > 가 | 답"), "talk");
}

#[test]
fn too_much_or_too_little_stays_a_table() {
    let long = (1..15).map(|i| format!("{i}번째 | 말")).collect::<Vec<_>>().join("\n");
    let b = make(&format!("긴 차례\n{long}"), "차례").unwrap();
    assert!(b.get("glance").is_none() && b["rows"].as_array().unwrap().len() == 15);
    assert!(make("제목뿐", "전후").is_none());
    assert!(make("", "").is_none());
}

#[test]
fn the_middle_can_be_passed_one_after_another() {
    let g = drawn("이어짐", "집 서버\n들어옴 | 폰\n가운데 | 문지기 | 로그인 확인\n*가운데 | 집 Mac\n나감 | 백업");
    assert_eq!((g["mid"][0]["name"].as_str(), g["mid"][1]["key"].as_bool()), (Some("문지기"), Some(true)));
}

#[test]
fn the_flow_block_wears_the_same_shape() {
    let steps = [json!({"title": "받기", "sub": "**글**을 읽어요"}), json!({"title": "하기", "branch": [{"title": "급하면"}, {"title": "아니면"}]})];
    assert_eq!(flow(&steps[..1]).unwrap(), json!({"kind": "steps", "steps": [{"name": "받기", "sub": "글을 읽어요"}]}));
    assert_eq!(flow(&steps).unwrap()["parts"][0]["steps"][1]["to"][1]["name"], "아니면");
}

#[test]
fn small_words_are_never_lost() {
    let g = drawn("시간", "발표\n0~3분 | 왜\n3~10분 / 길게 | 보여 주기 / 만든 것 | 7분 / 가장 중요");
    assert_eq!((g["spans"][1]["at"].as_str(), g["spans"][1]["sub"].as_str()), (Some("3~10분, 길게"), Some("만든 것, 7분, 가장 중요")));
    assert_eq!(drawn("달라진 수", "속도 | 전 | 후\n첫 글자 / 평균 | 6초 | 1초")["rows"][0]["sub"], "평균");
}
