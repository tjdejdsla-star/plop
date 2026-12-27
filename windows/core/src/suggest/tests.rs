//! 찾은 것을 고르고, 두고, 손짓하는 데까지. AI 는 부르지 않는다.
use super::shelf::{act, public, Shelf};
use super::*;
use crate::memo;
use crate::store::memory_store;

const ANSWER: &str = r#"찾아봤어요. {"items":[
 {"title":"두 가지 색 표지","why":"바로 써 볼 만해요","url":"https://www.a.example/one?utm_source=x","kind":"글","topic":"표지","apply":"표지 시안 하나 만들어 보기"},
 {"title":"같은 글","url":"http://a.example/one/"}, {"title":"둘째","url":"https://a.example/two"}, {"title":"셋째","url":"https://a.example/three"},
 {"title":"파일","url":"file:///etc/passwd"}, {"title":"영상","url":"https://youtu.be/abcdefghijk","apply":"없음"}]}"#;

fn store() -> Store {
    let s = memory_store();
    memo::tables(&s);
    s
}

#[test]
fn only_new_links_are_picked_and_no_site_takes_over() {
    let got = find::pick(ANSWER, &json!([]), 5);
    assert_eq!(got.iter().map(|i| st(&i["title"])).collect::<Vec<_>>(), ["두 가지 색 표지", "둘째", "영상"]);
    assert_eq!((got[0]["apply"].clone(), got[2]["apply"].clone(), got[2]["kind"].clone()), (json!("표지 시안 하나 만들어 보기"), Value::Null, json!("영상")));
    let seen = json!([got[0]["key"], got[2]["key"]]);
    assert_eq!(find::pick(ANSWER, &seen, 5).iter().map(|i| st(&i["title"])).collect::<Vec<_>>(), ["둘째", "셋째"], "내놓았던 것은 다시 내놓지 않는다");
    assert!(find::pick("못 찾았어요", &json!([]), 5).is_empty());
}

#[test]
fn a_kept_find_becomes_a_memo_and_goes_back() {
    let s = store();
    Shelf::change(&s, |shelf| shelf.put(find::pick(ANSWER, &json!([]), 5), "가짜"));
    let (item, say) = act(&s, 1, "keep").unwrap();
    assert_eq!((item["status"].clone(), say), (json!("kept"), "메모에 저장했어요. 비슷한 것을 더 찾을게요."));
    let memo = s.one("SELECT * FROM memos", []).unwrap();
    assert_eq!((memo.s("title"), memo.s("state"), memo.s("origin")), ("두 가지 색 표지", "kept", "found"));
    assert_eq!(Shelf::read(&s).0["more"]["표지"], 1);
    act(&s, 1, "unkeep").unwrap();
    assert_eq!(s.one("SELECT * FROM memos", []).unwrap().s("state"), "folded");
    assert!(Shelf::read(&s).0["more"].as_object().unwrap().is_empty());
}

#[test]
fn what_is_not_wanted_is_hidden_and_can_come_back() {
    let s = store();
    Shelf::change(&s, |shelf| shelf.put(find::pick(ANSWER, &json!([]), 5), "가짜"));
    act(&s, 1, "hide").unwrap();
    let shelf = Shelf::read(&s);
    assert_eq!((shelf.fresh().len(), shelf.hidden().len(), shelf.0["less"]["표지"].clone()), (2, 1, json!(1)));
    act(&s, 1, "unhide").unwrap();
    assert_eq!(Shelf::read(&s).fresh().len(), 3);
    assert!(act(&s, 99, "hide").is_none());
}

#[test]
fn an_empty_find_is_read_ahead_and_its_memo_is_filled_too() {
    let s = store();
    let full = r#"{"items":[{"title":"내용이 있는 것","url":"https://c.example/1","sum":"이미 읽었어요."}]}"#;
    Shelf::change(&s, |shelf| {
        shelf.put(find::pick(ANSWER, &json!([]), 1), "가짜");
        shelf.put(find::pick(full, &json!([]), 1), "가짜");
    });
    act(&s, 1, "keep").unwrap();
    let i = ahead::next(&s).unwrap();
    assert_eq!(i["id"], 1, "내용이 있는 것은 다시 읽지 않는다");
    ahead::miss(&s, &i);
    assert!(ahead::next(&s).is_none(), "못 읽었으면 바로 다시 하지 않는다");
    ahead::put(
        &s,
        &i,
        &json!({"title": "두 색 표지", "sum": "색 두 가지로 된 표지예요.", "points": [{"t": "색 둘", "d": "흰색과 검정"}], "why": "", "gets": "표지 시안을 만들어 드려요.", "more": ["무슨 색인가요?"]}),
    );
    let item = Shelf::read(&s).item(1).cloned().unwrap();
    assert_eq!(
        (item["sum"].clone(), item["one"].clone(), item["why"].clone()),
        (json!("색 두 가지로 된 표지예요."), json!("바로 써 볼 만해요"), json!("바로 써 볼 만해요"))
    );
    assert_eq!((item["title"].clone(), item["name"].clone()), (json!("두 색 표지"), i["title"].clone()), "원래 제목은 이름으로 남는다");
    let memo = s.one("SELECT * FROM memos", []).unwrap();
    let think = memo.json("think");
    assert_eq!(
        (memo.s("title"), think["gist"].clone(), think["points"][0]["t"].clone(), think["gets"].clone(), think["more"][0].clone()),
        ("두 색 표지", json!("색 두 가지로 된 표지예요."), json!("색 둘"), json!("표지 시안을 만들어 드려요."), json!("무슨 색인가요?"))
    );
    s.x("UPDATE memos SET title='내가 고친 제목'", []);
    ahead::put(&s, &item, &json!({"title": "또 다른 제목"}));
    assert_eq!(s.one("SELECT * FROM memos", []).unwrap().s("title"), "내가 고친 제목", "손으로 고친 제목은 바꾸지 않는다");
    assert_eq!(s.n("SELECT COUNT(*) FROM msgs", []), 0, "미리 읽는 것은 알리지 않는다");
}

#[test]
fn a_find_leaves_the_list_after_a_week() {
    let s = store();
    Shelf::change(&s, |shelf| {
        shelf.put(find::pick(ANSWER, &json!([]), 5), "가짜");
        shelf.item(1).unwrap()["at"] = json!(now() - 8.0 * DAY);
    });
    let mut shelf = Shelf::read(&s);
    assert_eq!((shelf.fresh().len(), st(&shelf.item(1).unwrap()["status"])), (2, "old"));
    let shown = public(&s, shelf.item(2).unwrap());
    assert!(shown["key"].is_null() && shown["title"] == "둘째");
}

#[test]
fn what_was_said_is_known_without_addresses_and_secrets() {
    let s = store();
    for t in ["표지 색 골라 줘 https://a.example/x", "표지 색 골라 줘 https://b.example/y"] {
        s.add_talk("me", t, true, json!({}));
    }
    s.add_talk("me", &format!("내 비밀번호는 {}", "abcd1234"), true, json!({}));
    s.add_talk("hub", "답한 말", true, json!({}));
    assert_eq!(know::done(&s).recent, ["표지 색 골라 줘 (주소)"]);
}

#[test]
fn the_next_search_is_at_the_set_time() {
    let s = store();
    s.set(CONF, json!({"at": "23:59"}));
    plan(&s);
    let next = num(&s.get(NEXT));
    assert!(next > now() && next - now() <= DAY + 60.0 && hm(next) == "23:59");
    assert_eq!((clock("07:30"), clock("7:30"), clock("24:00")), (Some(27000.0), None, None));
}

#[test]
fn the_notice_of_new_finds_opens_the_found_ones() {
    let s = store();
    find::tell(&s, &find::pick(ANSWER, &json!([]), 5));
    let sent = s.msg_public(&s.one("SELECT * FROM msgs", []).unwrap());
    assert_eq!((&sent["to"], &sent["card"]["open"]["path"]), (&json!("memo"), &json!("/suggest")));
}
