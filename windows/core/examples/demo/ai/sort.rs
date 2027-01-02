//! 나누기: 받은 글을 일로 나눈 JSON. 진짜 AI 라면 뜻을 읽을 것을 여기서는 낱말로 어림한다.
use super::Tool;
use crate::world::{BUDGET, CLUB, SHOP, TRIP};
use plop_core::prelude::*;

const MOST: usize = 6;
const TITLE: usize = 24;

/// 부탁의 끝말 → 일 이름의 끝말. 긴 것부터 본다.
const ENDS: [(&str, &str); 24] = [
    ("알아봐 줘", "알아보기"),
    ("정리해 줘", "정리"),
    ("만들어 줘", "만들기"),
    ("고쳐 줘", "고치기"),
    ("바꿔 줘", "바꾸기"),
    ("찾아 줘", "찾기"),
    ("넣어 줘", "넣기"),
    ("골라 줘", "고르기"),
    ("보내 줘", "보내기"),
    ("올려 줘", "올리기"),
    ("줄여 줘", "줄이기"),
    ("그려 줘", "그리기"),
    ("세어 줘", "세기"),
    ("옮겨 줘", "옮기기"),
    ("붙여 줘", "붙이기"),
    ("읽어 줘", "읽기"),
    ("적어 줘", "적기"),
    ("써 줘", "쓰기"),
    ("짜 줘", "짜기"),
    ("봐 줘", "보기"),
    ("해 줘", ""),
    ("해 주세요", ""),
    ("부탁해", ""),
    ("줘", ""),
];

/// 프로젝트마다 그 이야기로 보이는 낱말.
const ABOUT: [((&str, &str), &[&str]); 4] = [
    (SHOP, &["빵", "주문", "메뉴", "픽업", "가게", "bakery", "order", "menu", "pickup", "shop"]),
    (TRIP, &["여행", "숙소", "기차", "렌터카", "trip", "hotel", "train", "travel"]),
    (CLUB, &["모임", "소식지", "독서", "책", "club", "newsletter", "book"]),
    (BUDGET, &["가계부", "지출", "구독", "영수증", "budget", "spending", "receipt"]),
];

const NEEDS: [(&str, &[&str]); 6] = [
    ("code", &["페이지", "버튼", "화면", "코드", "버그", "오류", "page", "button", "code", "bug", "screen"]),
    ("media", &["그림", "사진", "포스터", "표지", "이미지", "영상", "picture", "photo", "poster", "cover", "video"]),
    ("research", &["찾아", "알아", "비교", "조사", "추천", "find", "compare", "look up", "research"]),
    ("files", &["시트", "엑셀", "파일", "표로", "sheet", "file", "table"]),
    ("write", &["글", "안내문", "문구", "편지", "초대", "써 줘", "write", "letter", "invite"]),
    ("think", &["계획", "정해", "고민", "plan", "decide"]),
];

pub fn any(text: &str, words: &[&str]) -> bool {
    let low = text.to_lowercase();
    words.iter().any(|w| low.contains(w))
}

pub fn answer(t: &Tool, prompt: &str) -> Value {
    let items: Vec<Value> = given(prompt).iter().take(MOST).map(|line| item(t, line)).collect();
    json!({"items": items})
}

/// 나눌 줄. 앞 대화까지 읽고 정한 일이 있으면 그것, 아니면 받은 글.
fn given(prompt: &str) -> Vec<String> {
    let decided = prompt.rsplit_once("맡기기로 한 일]\n").map(|(_, rest)| rest.split("\n\n").next().unwrap_or(rest));
    let whole = || prompt.rsplit_once("<<<").and_then(|(_, rest)| rest.split_once(">>>")).map_or("", |(text, _)| text);
    let raw = decided.unwrap_or_else(whole);
    let text = plop_core::rules::strip_tag(raw.split("\n\n[").next().unwrap_or(raw).trim()).0;
    let list: Vec<String> = text.lines().map(str::trim).filter_map(|l| l.strip_prefix("- ").or(l.strip_prefix("* "))).map(String::from).collect();
    let lines = if decided.is_some() || list.len() > 1 { list } else { vec![one_line(text)] };
    lines.into_iter().filter(|l| !l.is_empty()).collect()
}

#[test]
fn project_metadata_does_not_enter_the_acknowledgement() {
    assert_eq!(given("<<<초대장을 써 줘\n(프로젝트: 독서)>>>"), ["초대장을 써 줘"]);
}

/// 부탁하는 말에서 일 이름을 만든다.
pub fn title(text: &str) -> String {
    let first = text.split(['.', '!', '?', '\n']).map(str::trim).find(|s| !s.is_empty()).unwrap_or(text);
    let spaced = first.replace("해줘", "해 줘").replace("어줘", "어 줘").replace("려줘", "려 줘").replace("꿔줘", "꿔 줘").replace("쳐줘", "쳐 줘");
    let named = ENDS.iter().find_map(|(end, name)| Some(format!("{}{name}", spaced.trim().strip_suffix(end)?)));
    let english = |s: &str| {
        let s = ["Can you ", "Could you ", "Please ", "please ", "can you "].iter().fold(s, |s, p| s.strip_prefix(p).unwrap_or(s));
        let mut c = s.chars();
        c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
    };
    cut(named.unwrap_or_else(|| english(first)).trim(), TITLE)
}

fn item(t: &Tool, line: &str) -> Value {
    let need = NEEDS.iter().find(|(_, words)| any(line, words)).map_or("simple", |(n, _)| *n);
    let topic = ABOUT.iter().find(|(_, words)| any(line, words)).map(|(name, _)| t.t(name.0, name.1));
    let big = any(line, &["큰일", "큰 일", "나눠서", "여러 ai", "big job", "split it"]);
    let mut d = json!({
        "raw": line, "title": title(line), "cat": t.t("작업실", "Workshop"), "body": line, "plan": steps(t, need),
        "size": if big { "heavy" } else { "light" }, "need": need, "level": if big { "hard" } else { "normal" }, "uses": if need == "research" { json!(["web"]) } else { json!([]) },
    });
    let (task, first) = (title(line), &steps(t, need)[0]);
    d["say"] = json!(t.t(&format!("‘{task}’ 맡았어요. ‘{first}’부터 할게요."), &format!("I'll work on “{task}”. First, {first}.")));
    if let Some(topic) = topic {
        d["topic"] = json!(topic);
    }
    if big {
        d["missions"] = missions(t, line);
    }
    // 새로 만드는 큰일이면 시작하기 전에 묻는 카드가 선다
    if big && any(line, &["만들", "make", "build"]) {
        let side = any(line, &["곁가지", "떠오른", "side idea"]);
        d["make"] = json!(true);
        d["side"] = json!(side);
        d["side_why"] = json!(if side {
            t.t("켜 둔 프로젝트와 닿지 않아요", "It is not part of any open project")
        } else {
            t.t("지금 하는 일과 이어져요", "It goes with what you are doing")
        });
        d["checks"] = json!([t.t("처음 쓰는 사람도 막힘없이 쓴다", "A newcomer can use it without help")]);
        d["brief"] = json!({
            "goal": t.t("바로 써 볼 수 있는 첫 판이 생겨요", "You get a first version you can try right away"),
            "scope": t.t("새 폴더 하나만 생기고, 있던 것은 그대로예요", "Only a new folder is added; nothing else changes"),
            "undo": t.t("폴더를 휴지통에 넣으면 돼요", "Move the folder to the trash"),
        });
    }
    d
}

fn steps(t: &Tool, need: &str) -> Vec<String> {
    let [a, b, c] = match need {
        "code" => [("지금 화면 살펴보기", "Look at the screen as it is"), ("고칠 곳 고치기", "Make the change"), ("눌러 보며 확인하기", "Click through it")],
        "media" => [("분위기 정하기", "Settle the mood"), ("그림 그리기", "Draw it"), ("크기 맞추기", "Fit the sizes")],
        "research" => [("믿을 만한 곳 찾기", "Find sources worth trusting"), ("견주어 보기", "Compare them"), ("한 장으로 정리하기", "Sum it up on one page")],
        "files" => [("파일 읽기", "Read the files"), ("한 표로 모으기", "Gather it into one table"), ("합계 맞춰 보기", "Check the totals")],
        "write" => [("쓸 이야기 고르기", "Pick what to say"), ("초안 쓰기", "Write a draft"), ("소리 내어 읽고 다듬기", "Read it aloud and tidy")],
        _ => [("필요한 것 살펴보기", "See what is needed"), ("해 보기", "Do it"), ("다시 확인하기", "Check it again")],
    };
    [a, b, c].iter().map(|s| t.t(s.0, s.1)).collect()
}

/// 큰일을 여러 AI 가 나눠 맡게.
fn missions(t: &Tool, line: &str) -> Value {
    let part = |title: (&str, &str), body: (&str, &str), need: &str, after: Value| json!({"title": t.t(title.0, title.1), "body": format!("{} ({line})", t.t(body.0, body.1)), "need": need, "level": "normal", "uses": [], "after": after});
    json!([
        part(
            ("자료 모으기", "Gather material"),
            ("쓸 만한 자료와 본보기를 모아 한 장으로 적는다", "Collect useful examples on one page"),
            "research",
            json!([])
        ),
        part(("만들기", "Build it"), ("모은 것을 바탕으로 만든다", "Build it from what was gathered"), "code", json!([1])),
        part(
            ("쓰는 법 적기", "Write how to use it"),
            ("쓰는 사람이 읽을 짧은 안내를 쓴다", "Write a short guide for the people who use it"),
            "write",
            json!([1])
        ),
    ])
}
