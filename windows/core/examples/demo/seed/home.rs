//! 첫 화면의 대화: 답, 사진을 붙인 물음, 링크를 담은 것, 찾아 온 파일, 일로 넘긴 말, 하지 못한 답.
use crate::paint;
use crate::world::World;
use plop_core::prelude::*;
use plop_core::threads;

pub fn fill(w: &World) {
    let ago = w.on(1, "09:20");
    let ask = w.me(ago, None, w.t("바게트 남은 거 어떻게 보관하는 게 제일 나아?", "What is the best way to keep leftover baguettes?"));
    w.plop(ago - 0.2, None, w.t(
        "하루를 넘길 것 같으면 바로 얼리는 편이 가장 나아요.\n\n- 먹을 만큼 잘라 랩으로 싸고, 지퍼백에 한 번 더 넣어요.\n- 먹을 때는 녹이지 말고 물을 살짝 뿌려 **190도에서 5분** 구워요.\n- 냉장고는 피해요. 하루 만에 퍽퍽해져요.\n\n남은 것이 자주 생기면 크루통으로 만들어 두는 방법도 있어요. 만드는 순서를 적어 드릴까요?",
        "If it will last more than a day, freeze it right away.\n\n- Slice what you will eat, wrap it, and put it in a zip bag.\n- Do not thaw it: sprinkle water and bake at **190°C for five minutes**.\n- Skip the fridge. It goes stale within a day.\n\nIf you often have leftovers, croutons are a good way out. Shall I write down the steps?",
    ), json!({"reply_to": ask}));
    let more = w.me(ago - 2.0, None, w.t("응 적어 줘", "Yes please"));
    w.plop(ago - 2.3, None, w.t(
        "1. 바게트를 한입 크기로 잘라요.\n2. 올리브유 두 숟갈, 소금 조금, 마늘 가루를 넣고 버무려요.\n3. 180도에서 10분, 한 번 뒤집어 5분 더 구워요.\n4. 식힌 뒤 병에 담으면 일주일은 바삭해요.",
        "1. Cut the baguette into bite-size pieces.\n2. Toss with two spoons of olive oil, a little salt and garlic powder.\n3. Bake at 180°C for ten minutes, turn, and bake five more.\n4. Once cool, they stay crisp in a jar for a week.",
    ), json!({"reply_to": more}));
    photo(w);
    link(w);
    found(w);
    failed(w);
}

/// 붙인 파일의 자리. 앱이 올린 것과 같은 폴더, 같은 이름이다.
pub fn attach(w: &World, min_ago: f64, ext: &str, data: &[u8]) -> String {
    let at = w.now - min_ago * 60.0;
    let path = conf::attach_dir().join(day(at)).join(format!("{}-1.{ext}", fmt("%H%M%S", at)));
    write_file(&path, data).expect("첨부 폴더에 쓰기");
    path.to_string_lossy().into_owned()
}

fn photo(w: &World) {
    let ago = w.on(1, "15:05");
    let path = attach(w, ago, "jpg", &paint::bread(1200, 900, 1).jpeg(85));
    let ask = w.me(ago, None, &format!("{}\n\n[첨부]\n- 사진: {path}", w.t("이 빵 사진, 메뉴에 쓰기에 괜찮아?", "Is this photo good enough for the menu?")));
    w.plop(ago - 0.3, None, w.t(
        "네, 써도 좋아요. 빵이 가운데에 있고 칼집이 또렷해요.\n\n다만 접시가 흰색이라 밝은 배경에서는 끝이 묻혀요. 바탕을 조금 어둡게 하거나 나무 접시로 바꾸면 빵이 더 살아나요.",
        "Yes, you can use it. The loaf is centred and the cuts are clear.\n\nThe plate is white, though, so its edge gets lost on a light page. A darker background or a wooden plate would bring the bread out.",
    ), json!({"reply_to": ask}));
}

fn link(w: &World) {
    let ago = w.on(1, "21:30");
    let url = "https://bread.example.com/sourdough-schedule";
    let ask = w.me(ago, None, &format!("{url} {}", w.t("이거 나중에 볼래, 담아 둬", "Keep this for later")));
    let title = w.t("주말에 굽는 천연 발효빵 시간표", "A weekend schedule for sourdough");
    w.plop(
        ago - 0.2,
        None,
        w.t("담아 뒀어요. 읽어 보고 쓸 곳이 떠오르면 알려 드릴게요.", "Saved. I will read it and tell you if I see a use for it."),
        json!({"reply_to": ask, "link_memo": {"title": title, "url": url, "kind": "web", "kind_label": w.t("링크", "Link")}}),
    );
}

fn found(w: &World) {
    let ask = w.me(41.0, None, w.t("지난번에 만든 등대 사진 어디 있지?", "Where is the lighthouse photo we made?"));
    let mut got = threads::find::look(w.s(), w.t("낮의 등대", "lighthouse"), "plop", 6);
    if got["items"].as_array().is_none_or(Vec::is_empty) {
        got = threads::find::look(w.s(), "jpg", "plop", 6);
    }
    let n = got["items"].as_array().map_or(0, Vec::len);
    let say = if w.ko {
        format!("여행 영상을 만들 때 쓴 사진에서 {n}개를 찾았어요.")
    } else {
        format!("Found {n} among the photos used for the trip video.")
    };
    w.plop(40.7, None, &say, json!({"reply_to": ask, "find": got}));
}

/// 답하지 못한 말. 다시 물을 수 있다.
fn failed(w: &World) {
    let ask = w.me(29.0, None, w.t("이번 주말에 비 와?", "Will it rain this weekend?"));
    w.at(28.6);
    let id = w.s().add_talk("hub", "", false, json!({"reply_to": ask}));
    w.s().set_talk(id, w.t("답을 받지 못했어요. 잠시 뒤 다시 물어봐 주세요.", "I could not get an answer. Please ask again in a moment."), true, true, None);
}
