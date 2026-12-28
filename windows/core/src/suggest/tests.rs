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

/// 대어 본 AI 의 답.
const FITTED: &str = r#"봤어요. {"title":"두 색 표지","one":"흰색과 검정만으로 표지를 만드는 법이에요","points":[{"t":"지금은","d":"소식지 표지에 색이 여섯이에요"},{"t":"써 보면","d":"제목만 남고 또렷해져요"},{"t":"무료예요","d":"글꼴만 있으면 돼요"}],
 "sum":"색 두 가지로 된 표지예요.","why":"지난주에 만든 표지는 색이 많아요.","project":"소식지","place":"소식지 · 표지","apply":"지난주 소식지 표지를 두 색으로 바꿔 전후를 나란히 보여 주기","act":"두 색으로 보기!","gets":"내 표지를 두 색으로 바꿔 와요","more":["무슨 색인가요?"],"install":"","ask":"표지를 두 색으로 바꿔 볼까요?","fit":70}"#;

#[test]
fn a_find_is_held_against_my_work_ahead_and_its_memo_is_filled_too() {
    let s = store();
    crate::threads::project(&s, "소식지", true);
    Shelf::change(&s, |shelf| shelf.put(find::pick(ANSWER, &json!([]), 1), "가짜"));
    act(&s, 1, "keep").unwrap();
    let i = ahead::next(&s).remove(0);
    ahead::tried(&s, &i);
    assert!(ahead::next(&s).is_empty(), "못 했으면 바로 다시 하지 않는다");
    ahead::put(&s, &i, &fit::heard(FITTED).unwrap());
    let item = Shelf::read(&s).item(1).cloned().unwrap();
    assert_eq!((item["title"].clone(), item["name"].clone(), item["act"].clone()), (json!("두 색 표지"), i["title"].clone(), json!("두 색으로 보기")));
    assert_eq!(know::found(&item), ("두 가지 색 표지", "바로 써 볼 만해요"), "인터넷을 보는 AI 에게는 찾을 때 적힌 말만 간다");
    assert!(know::done(&s).liked[0].starts_with("두 가지 색 표지"));
    let memo = s.one("SELECT * FROM memos", []).unwrap();
    let think = memo.json("think");
    assert_eq!((memo.s("title"), memo.i("ponder_n"), think["old"].clone()), ("두 색 표지", 1, Value::Null), "가벼운 AI 가 다시 따져 덮지 않는다");
    assert_eq!((think["project"].clone(), think["where"].clone(), think["points"][0]["t"].clone()), (json!("소식지"), json!("소식지 · 표지"), json!("지금은")));
    assert_eq!((think["step"].clone(), think["safe"].clone(), think["fit"].clone()), (item["apply"].clone(), json!(true), json!(70)));
    assert_eq!(s.n("SELECT COUNT(*) FROM msgs", []), 0, "대어 보는 것은 알리지 않는다");
}

#[test]
fn a_title_changed_by_hand_and_a_step_already_given_stay() {
    let s = store();
    Shelf::change(&s, |shelf| shelf.put(find::pick(ANSWER, &json!([]), 5), "가짜"));
    (1..=2).for_each(|id| drop(act(&s, id, "keep")));
    s.x("UPDATE memos SET title='내가 고친 제목' WHERE id=1", []);
    s.x("UPDATE memos SET state='applied' WHERE id=2", []);
    for id in 1..=2 {
        let i = Shelf::read(&s).item(id).cloned().unwrap();
        ahead::put(&s, &i, &fit::heard(FITTED).unwrap());
    }
    let memos = s.q("SELECT * FROM memos ORDER BY id", []);
    assert_eq!((memos[0].s("title"), memos[0].i("ponder_n")), ("내가 고친 제목", 1));
    assert_eq!((memos[1].s("title"), memos[1].i("ponder_n")), ("둘째", 0), "이미 맡긴 메모는 그대로 둔다");
}

#[test]
fn a_find_with_nowhere_to_go_asks_for_nothing() {
    let d = fit::heard(&FITTED.replace("지난주 소식지 표지를 두 색으로 바꿔 전후를 나란히 보여 주기", "")).unwrap();
    assert!(["apply", "act", "gets", "ask"].iter().all(|k| !truthy(&d[*k])), "{d}");
    assert!(fit::heard("모르겠어요").is_none() && fit::heard(r#"{"title":"제목뿐"}"#).is_none());
    let s = store();
    Shelf::change(&s, |shelf| shelf.put(find::pick(ANSWER, &json!([]), 1), "가짜"));
    let i = ahead::next(&s).remove(0);
    ahead::put(&s, &i, &d);
    assert_eq!(Shelf::read(&s).item(1).unwrap()["apply"], "", "찾을 때 적은 할 일도 거둔다");
}

#[test]
fn a_saved_find_missing_a_step_goes_first_within_the_same_budget() {
    let s = store();
    let all = json!({"items": (0..15).map(|n| json!({"title": format!("자료 {n}"), "url": format!("https://{n}.example/a")})).collect::<Vec<_>>()});
    Shelf::change(&s, |shelf| shelf.put(find::pick(&all.to_string(), &json!([]), 15), "가짜"));
    act(&s, 1, "keep").unwrap();
    let pair = ahead::next(&s);
    assert_eq!((pair.len(), int(&pair[0]["id"]), int(&pair[1]["id"])), (2, 1, 15));
    ahead::tried(&s, &pair[0]);
    assert!(ahead::next(&s).iter().all(|i| i["id"] != 1));
    for _ in 0..11 {
        ahead::tried(&s, &ahead::next(&s)[0]);
    }
    act(&s, 2, "keep").unwrap();
    assert!(ahead::next(&s).is_empty(), "저장해도 하루 몫이나 재시도 횟수를 늘리지 않는다");
}

#[test]
fn a_heap_of_finds_is_read_a_few_a_day() {
    let s = store();
    let link = |n: usize| json!({"title": format!("자료 {n}"), "url": format!("https://{n}.example/a")});
    let all = json!({"items": (0..15).map(link).collect::<Vec<_>>()}).to_string();
    Shelf::change(&s, |shelf| shelf.put(find::pick(&all, &json!([]), 15), "가짜"));
    let mut n = 0;
    while let Some(i) = ahead::next(&s).into_iter().next() {
        ahead::tried(&s, &i);
        n += 1;
    }
    assert_eq!(n, 12);
}

#[test]
fn what_is_done_and_where_it_lives_is_told_but_a_strangers_words_fill_nothing() {
    let app = crate::engines::test_app();
    let s = &app.store;
    crate::threads::project(s, "소식지", true);
    s.x("INSERT INTO jobs(title,summary,topic,status,created,finished) VALUES('표지 만들기','색 여섯으로 만들었어요.','소식지','done',?1,?1)", [now()]);
    let said = fit::prompt(app, &json!({"title": "두 색", "url": "https://a.example/one"}), "글 {me} 끝");
    assert!(said.contains("- [소식지] 표지 만들기: 색 여섯으로 만들었어요.") && said.contains("- 소식지: "), "{said}");
    assert!(said.contains("글 {me} 끝"), "자료 안의 칸은 채우지 않는다");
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
    let new = Shelf::change(&s, |shelf| shelf.put(find::pick(ANSWER, &json!([]), 5), "가짜"));
    find::tell(&s, &new);
    let sent = s.msg_public(&s.one("SELECT * FROM msgs", []).unwrap());
    assert_eq!((&sent["to"], &sent["card"]["open"]["path"]), (&json!("memo"), &json!("/suggest")));
}
