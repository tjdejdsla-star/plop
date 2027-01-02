//! 대화: 물음에는 몇 문장으로 답하고, 시키는 말이면 일로 넘긴다.
use super::sort::any;
use super::Tool;

/// 시키는 말의 끝. 물음("찾아 줄 수 있어?")은 답으로 받는다.
const ORDERS: [&str; 3] = ["줘", "주세요", "부탁해"];
const ORDERS_EN: [&str; 12] = ["add ", "make ", "fix ", "write ", "find ", "change ", "draw ", "compare ", "please ", "build ", "clean up", "sort "];

/// 답 대신 이 말로 시작하면 plop 이 일로 넘긴다.
pub const HAND: &str = "[일로 넘김]";

/// 받은 말. 대화 글의 맨 끝에 붙어 온다.
pub fn heard(prompt: &str) -> &str {
    let said = prompt.rsplit_once("[받은 말]\n").map_or(prompt, |(_, said)| said).split("\n\n[").next().unwrap_or("").trim();
    plop_core::rules::strip_tag(said).0
}

#[test]
fn project_metadata_does_not_hide_the_request_ending() {
    assert_eq!(heard("[받은 말]\n준비물에 필기구를 추가해 줘\n(프로젝트: 독서)"), "준비물에 필기구를 추가해 줘");
}

pub fn answer(t: &Tool, said: &str) -> String {
    let low = said.to_lowercase();
    let order = !low.ends_with('?') && (ORDERS.iter().any(|e| low.trim_end_matches(['.', '!']).ends_with(e)) || ORDERS_EN.iter().any(|w| low.starts_with(w)));
    if order {
        return format!("{HAND} {said}");
    }
    if any(said, &["보관", "바게트", "keep bread", "store bread"]) {
        return t.t(
            "바게트는 산 날이 가장 맛있고, 하루를 넘기면 얼리는 편이 나아요.\n\n- 먹을 만큼 잘라 랩으로 싸고, 지퍼백에 한 번 더 넣어요.\n- 먹을 때는 녹이지 말고 물을 살짝 뿌려 190도에서 5분쯤 구워요.\n- 냉장고는 피해요. 전분이 굳어서 하루 만에 퍽퍽해져요.",
            "Baguettes are best the day you buy them; after that, freeze them.\n\n- Slice what you will eat, wrap it, and put it in a zip bag.\n- Do not thaw it first: sprinkle water and bake at 190°C for about five minutes.\n- Skip the fridge. It turns bread stale within a day.",
        );
    }
    if any(said, &["날씨", "weather"]) {
        return t.t(
            "이 보기 plop 은 인터넷을 쓰지 않아서 오늘 날씨는 몰라요. 진짜 plop 이라면 찾아서 답해요.",
            "This demo never goes online, so it cannot tell today's weather. The real plop would look it up.",
        );
    }
    if any(said, &["고마워", "thanks", "thank you"]) {
        return t.t("도움이 됐다니 다행이에요. 이어서 할 것이 있으면 여기에 적어 주세요.", "Glad it helped. If there is more to do, just write it here.");
    }
    t.t(
        "짧게 답하면 이래요.\n\n1. 새로 만들기 전에 지금 있는 것부터 봐요. 고칠 곳이 먼저 보여요.\n2. 가장 자주 쓰는 하나만 바꿔 봐요.\n3. 사흘쯤 써 보고 나머지를 정해요.\n\n이대로 맡기시려면 \"그대로 해 줘\"라고 적어 주세요.",
        "In short:\n\n1. Look at what is already there before making something new. What needs fixing shows up first.\n2. Change only the one thing you use most.\n3. Live with it for three days, then decide on the rest.\n\nWrite \"please do that\" and I will take it on.",
    )
}
