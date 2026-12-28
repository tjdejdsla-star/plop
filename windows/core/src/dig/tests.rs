//! 네 칸, 손짓, 그림의 문. AI 는 부르지 않는다.
use super::*;
use crate::memo;
use crate::suggest::shelf::Shelf;
use crate::testing::Plop;

const DAY: f64 = 86400.0;

fn plop() -> Plop {
    let p = Plop::new();
    p.store().set("firstrun", json!({"done_at": 1}));
    memo::tables(p.store());
    let key = |url: &str| memo::link_of(url).unwrap().key;
    let found = json!([
        {"title": "글로 적으면 영상이 되는 무료 도구", "name": "HyperFrames", "one": "문구 하나만 고쳐도 돼요.", "sum": "장면을 글로 적어요.", "why": "소개 영상에 써요.",
         "points": [{"t": "편집기 없이", "d": "글만 고쳐요."}], "more": ["얼마나 걸려요?"], "url": "https://a.example/one", "key": key("https://a.example/one"), "source": "A",
         "kind": "도구", "topic": "영상", "apply": "소개 영상 구성안 만들기", "act": "구성안 만들기"},
        {"title": "둘째", "why": "까닭", "url": "https://a.example/two", "key": key("https://a.example/two"), "source": "A", "kind": "글", "topic": "글"}
    ]);
    Shelf::change(p.store(), |s| s.put(found.as_array().cloned().unwrap_or_default(), "가짜"));
    p
}

fn page(p: &Plop) -> Value {
    p.call("GET", "/dig", Value::Null).unwrap()
}

fn act(p: &Plop, key: &str, what: &str) -> Value {
    p.call("POST", &format!("/dig/{key}/{what}"), json!({})).unwrap()
}

fn keys(list: &Value) -> Vec<&str> {
    list.as_array().into_iter().flatten().map(|d| st(&d["key"])).collect()
}

#[test]
fn a_find_shows_what_it_is_and_opening_it_clears_the_mark() {
    let p = plop();
    let d = page(&p);
    assert_eq!((keys(&d["found"]), d["counts"]["new"].clone(), d["art"].clone(), d["on"].clone()), (vec!["s1", "s2"], json!(2), json!("none"), json!(true)));
    let one = &d["found"][0];
    assert_eq!(
        (one["title"].clone(), one["act"].clone(), one["more"][0]["q"].clone()),
        (json!("글로 적으면 영상이 되는 무료 도구"), json!("구성안 만들기"), json!("얼마나 걸려요?"))
    );
    assert!(one["pic"].is_null());
    assert_eq!(
        (d["found"][1]["one"].clone(), d["found"][1]["why"].clone(), d["found"][1]["act"].clone()),
        (json!("까닭"), json!(""), json!("")),
        "예전 자료에는 한 줄과 할 일이 없다"
    );
    act(&p, "s1", "open");
    assert_eq!(page(&p)["counts"]["new"], 1);
}

#[test]
fn keeping_makes_one_memo_and_the_card_stays_in_its_place() {
    let p = plop();
    act(&p, "s1", "keep");
    let d = page(&p);
    assert_eq!((keys(&d["found"]), d["found"][0]["kept"].clone(), keys(&d["kept"])), (vec!["s1", "s2"], json!(true), vec!["m1"]));
    assert_eq!(
        (d["kept"][0]["title"].clone(), d["kept"][0]["act"].clone(), d["kept"][0]["points"][0]["t"].clone()),
        (d["found"][0]["title"].clone(), json!("구성안 만들기"), json!("편집기 없이"))
    );
    assert_eq!(d["kept"][0]["pic"], d["found"][0]["pic"], "그림은 그대로");
    act(&p, "m1", "unkeep");
    let d = page(&p);
    assert_eq!(
        (d["found"][0]["kept"].clone(), keys(&d["kept"]), keys(&d["past"]["kept"])),
        (json!(false), vec![], vec![]),
        "손대지 않은 메모는 없던 일이 된다"
    );
}

#[test]
fn what_is_thrown_away_comes_back_to_where_it_was() {
    let p = plop();
    act(&p, "s2", "drop");
    act(&p, "s1", "keep");
    p.call("POST", "/dig/s1/note", json!({"text": "봄에 써 보기"})).unwrap();
    act(&p, "m1", "drop");
    let d = page(&p);
    assert_eq!((keys(&d["found"]), keys(&d["kept"]), d["bin"].as_array().unwrap().len()), (vec![], vec![], 2), "담았다 버린 것도 하나로 보인다");
    assert!(d["bin"].as_array().unwrap().iter().all(|b| b["left"] == 30));
    assert_eq!(act(&p, "s2", "back")["say"], "찾아온 것으로 복구했어요");
    assert_eq!(act(&p, "s1", "back")["say"], "저장한 것으로 복구했어요");
    let d = page(&p);
    assert_eq!((keys(&d["found"]), keys(&d["kept"]), keys(&d["bin"])), (vec!["s1", "s2"], vec!["m1"], vec![]));
    assert_eq!((d["found"][0]["kept"].clone(), d["kept"][0]["talk"][0]["me"].clone()), (json!(true), json!("봄에 써 보기")), "덧붙인 말도 함께 돌아온다");
    assert_eq!(p.call("POST", "/dig/s1/back", json!({})), Err(404));
    assert_eq!(p.call("POST", "/dig/x1/open", json!({})), Err(404));
}

#[test]
fn after_a_week_things_move_to_the_past_unless_they_wait() {
    let p = plop();
    let s = p.store();
    let memo = |title: &str, cols: Value| {
        let id = s.ins("INSERT INTO memos(title, state, created, updated) VALUES(?, 'kept', ?, ?)", (title, now() - 9.0 * DAY, now() - 9.0 * DAY));
        s.set_cols("memos", id, cols.as_object().unwrap(), "");
        format!("m{id}")
    };
    let (old, asks) = (memo("옛것", json!({})), memo("여쭤보는 것", json!({"state": "out"})));
    let tool = memo(
        "그리기 도구",
        json!({"state": "applied", "applied": json!({"line": "그리기 도구 설치하기", "jobs": [], "at": now() - 9.0 * DAY}).to_string(), "think": r#"{"install":"drawbox"}"#}),
    );
    let d = page(&p);
    assert_eq!((keys(&d["kept"]), keys(&d["past"]["kept"])), (vec![asks.as_str()], vec![old.as_str()]));
    assert_eq!((d["kept"][0]["day"].clone(), d["counts"]["ask"].clone()), (json!("답해 주세요"), json!(1)));
    assert_eq!(
        (keys(&d["installed"]), keys(&d["past"]["installed"]), d["past"]["installed"][0]["tool"].clone()),
        (vec![], vec![tool.as_str()], json!("drawbox"))
    );
    act(&p, &old, "front");
    assert_eq!(keys(&page(&p)["kept"]), [asks.as_str(), old.as_str()]);
    // 도구가 아니어도 맡긴 것이면 '적용한 것'에 있다
    let read = memo("읽고 정리한 글", json!({"state": "applied", "applied": json!({"line": "표로 정리하기", "jobs": [], "at": now()}).to_string()}));
    let d = page(&p);
    assert_eq!((keys(&d["installed"]), d["installed"][0]["used"].clone()), (vec![read.as_str()], json!(format!("{} 적용", item::date(now())))));
    act(&p, &read, "drop");
    assert_eq!(page(&p)["bin"][0]["from"], "적용한 것");
    act(&p, &old, "fold");
    s.ins("INSERT INTO jobs(raw, status, created) VALUES('drawbox 로 한 장 그려 줘', 'done', ?)", [now() - DAY]);
    let d = page(&p);
    assert_eq!((keys(&d["past"]["kept"]), keys(&d["installed"])), (vec![old.as_str()], vec![tool.as_str()]), "어제 쓴 도구는 다시 보인다");
}

#[test]
fn only_a_saved_find_still_waiting_for_its_step_can_request_an_example() {
    let p = plop();
    Shelf::change(p.store(), |s| s.item(2).unwrap()["sum"] = json!("두 색으로 표지를 만드는 예시"));
    assert_eq!(page(&p)["found"][1]["act"], "");
    act(&p, "s2", "keep");
    let saved = page(&p);
    let d = &saved["kept"][0];
    assert_eq!(d["act"], "활용법 알아보기");
    assert_eq!(d["gets"], "지금 하는 일에 맞는 예를 보여 드려요");
    assert_eq!(d["step"], memo::acts::EXAMPLE);
    let s = p.store();
    let id = int(&d["memo"]);
    let m = memo::row(s, id).unwrap();
    assert_eq!(m.s("apply_plan"), "");
    assert_eq!(st(&m.json("think")["step"]), "");
    let mut thought = m.json("think");
    thought["old"] = json!(false);
    assert!(!memo::acts::example(&m, &thought));
    thought["old"] = json!(true);
    thought["step"] = json!("표지 예시 한 장 만들기");
    assert!(!memo::acts::example(&m, &thought));
    act(&p, "s1", "keep");
    assert!(page(&p)["kept"].as_array().unwrap().iter().any(|row| row["act"] == "구성안 만들기"));
}

#[test]
fn a_title_cut_long_ago_ends_where_a_word_ends() {
    let p = plop();
    let body = "봄에 걷기 좋은 길을 여섯 곳 모아 놓은 글인데 강을 따라 걷는 길과 산을 넘는 길이 따로 나뉘어 있어서 주말에 고르기 좋았다고 적혀 있다";
    let id = p.store().ins("INSERT INTO memos(title, body, state, created, updated) VALUES(?, ?, 'kept', ?, ?)", (head(body, 70), body, now(), now()));
    let d = page(&p);
    let title = st(&d["kept"][0]["title"]);
    assert!(d["kept"][0]["key"] == format!("m{id}") && title.ends_with('…') && body.contains(&format!("{} ", title.trim_end_matches('…'))), "{title}");
    assert_eq!(d["kept"][0]["name"], "");
}

#[test]
fn a_thrown_find_is_gone_after_thirty_days() {
    let p = plop();
    act(&p, "s1", "drop");
    Shelf::change(p.store(), |s| s.item(1).unwrap()["hid_at"] = json!(now() - 31.0 * DAY));
    assert_eq!(keys(&page(&p)["bin"]), [""; 0]);
}

#[test]
fn finding_and_the_way_of_drawing_can_be_chosen() {
    let p = plop();
    let d = p.call("POST", "/dig/settings", json!({"on": false, "art": "line"})).unwrap();
    assert_eq!((d["on"].clone(), d["art"].clone(), d["found"][0]["pic"]["d"].clone()), (json!(false), json!("line"), json!("/dig/pic/tool-line-d")));
    assert_eq!(p.call("POST", "/dig/settings", json!({"art": "oil", "on": true})), Err(400));
    assert_eq!(page(&p)["on"], false);
    let d = p.call("POST", "/dig/settings", json!({"art": "none", "on": true})).unwrap();
    assert!(d["found"][0]["pic"].is_null());
    assert_eq!(d["on"], true);
    let d = p.call("POST", "/dig/settings", json!({"art": "solid"})).unwrap();
    assert_eq!(d["found"][0]["pic"]["l"], "/dig/pic/tool-solid-l");
    assert!(memo::link_of("https://a.example").is_some(), "꺼도 링크는 읽는다");
}

#[test]
fn only_known_pictures_are_handed_out() {
    let p = plop();
    for bad in ["..-solid-l", "read-solid", "0123456789abcdef-solid-l", "read-oil-l", "read-solid-x"] {
        assert_eq!(p.call("GET", &format!("/dig/pic/{bad}"), Value::Null), Err(404), "{bad}");
    }
}

#[test]
fn a_line_drawing_with_anything_else_in_it_is_refused() {
    let part = r#"<rect class="p" x="1" y="2" width="3" height="4"/>"#;
    let svg = |inside: &str| line::check(&format!("설명 <svg viewBox=\"0 0 400 400\">{}{inside}</svg> 끝", part.repeat(4)));
    assert_eq!(svg("").unwrap(), part.repeat(4));
    assert!(svg(r#"<g transform="rotate(4 2 1)"><path class="n lk t" d="M1 2L3 4Z"/></g>"#).is_ok());
    for bad in [
        "<script>alert(1)</script>",
        r#"<rect class="p" onload="x()"/>"#,
        r#"<rect fill="red"/>"#,
        r#"<image href="https://a.example/x.png"/>"#,
        "<g>",
        "글자",
        r#"<g clip-path="url(https://a.example)"></g>"#,
        r#"<path class="p" d="M1 2&#x22;"/>"#,
    ] {
        assert!(svg(bad).is_err(), "{bad}");
    }
    assert!(line::check("<svg></svg>").is_err());
    let day = line::dress(&svg("").unwrap(), false);
    assert!(day.contains("#1F1F1F") && !line::dress("", true).contains("fill:#1F1F1F"));
}

#[test]
fn every_kind_has_a_picture_in_both_ways() {
    for k in ["read", "film", "tool", "news", "data", "memo", "end", "clover", "lucky", "lens"] {
        assert!(line::check(&crate::web::text(&format!("dig/{k}.svg")).unwrap()).is_ok(), "{k}");
        assert!(crate::web::find(&format!("dig/{k}-l.webp")).is_some() && crate::web::find(&format!("dig/{k}-d.webp")).is_some(), "{k}");
    }
}
