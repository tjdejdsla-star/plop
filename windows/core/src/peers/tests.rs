use super::*;
use crate::link::far::Place;
use crate::link::noise;
use crate::testing::{without_english, Plop};

#[test]
fn a_computer_says_what_it_is_and_what_it_can_do() {
    crate::temp::data("peers");
    let p = Plop::new();
    let v = p.call("GET", "/health", json!({})).unwrap()["computer"].clone();
    assert_eq!((&v["os"], &v["can"]["terminal"], &v["can"]["awake"]), (&json!(os()), &json!(true), &json!(true)), "{v}");
    assert!(!st(&v["name"]).is_empty() && v["can"].as_object().is_some_and(|c| c.values().all(Value::is_boolean)));
    let list = p.call("GET", "/peers", json!({})).unwrap();
    assert_eq!((&list["computer"], &list["peers"]), (&v, &json!([])));
    assert_eq!(p.call("POST", "/peers/%EC%84%9C%EC%9E%AC/forget", json!({})).unwrap_err(), 404);
    assert_eq!(p.call("GET", "/state", json!({})).unwrap()["macs"], Value::Null);
}

#[test]
fn a_pasted_code_is_read_whole_or_refused() {
    let key = noise::b64(&[7; 32]);
    let room = "a".repeat(26);
    let good = format!("  plop://pair#v=1&k={key}&r={room}&t=word&u=https://relay.example/&n=%EC%84%9C%EC%9E%AC&l=192.168.0.4:47821,10.0.0.2:1\n");
    let (to, word, name) = book::read_qr(&good).unwrap();
    assert_eq!((to.key, to.relay.as_str(), to.lan.len(), word.as_str(), name.as_str()), ([7; 32], "https://relay.example", 2, "word", "서재"));
    let web = good.replace("plop://pair#", "https://link.example/#");
    assert_eq!(book::read_qr(&web).unwrap().0, to, "브라우저를 위한 주소도 같은 글이다");
    assert_eq!(book::read_qr(&good.replace("plop://", "plop-next://")).unwrap().0, to);
    for bad in
        ["https://plop.example", "https://plop.example/#top", "plop://pair#v=1", "zoom://pair#v=1", &good.replace("&t=word", ""), &good.replace(&room, "../x")]
    {
        assert_eq!(book::read_qr(bad).unwrap_err().code, 400, "{bad}");
    }
}

#[test]
fn a_pasted_address_explains_what_to_check_after_a_failed_connection() {
    let old = "plop://pair#v=1&until=100\n";
    let stale = Miss::Refused("pair-expired".into());
    for why in [Miss::Away, stale.clone()] {
        let error = pair_error(why, old);
        assert_eq!(error.code, 410);
        assert!(error.msg.contains("만료") && error.msg.contains("새 주소"));
    }
    let refused = pair_error(stale, "plop://pair#v=1");
    assert_eq!(refused.code, 403);
    assert!(refused.msg.contains("취소"));
    for qr in ["plop://pair#v=1", "plop://pair#v=1&until=bad", "plop://pair#v=1&until=9999999999"] {
        let error = pair_error(Miss::Away, qr);
        assert_eq!(error.code, 502);
        assert!(error.msg.contains("기다리고"));
    }
    assert_eq!(pair_error(Miss::Refused("too-many-devices".into()), old).code, 403);
}

#[test]
fn two_computers_of_one_name_are_told_apart_and_one_joined_twice_is_one() {
    let s = crate::store::memory_store();
    let at = |n: u8| Place { key: [n; 32], room: "r".into(), relay: String::new(), lan: vec![] };
    let add = |n: u8, name: &str| book::add(&s, "내 방", name, &at(n), &json!("d")).ok().unwrap();
    assert_eq!([add(1, "서재"), add(2, "서재"), add(1, "거실/큰 것")], ["서재", "서재 2", "거실 큰 것"]);
    assert_eq!(book::all(&s).len(), 2);
    assert_eq!(add(3, "내 방"), "내 방 2", "이 컴퓨터와도 헷갈리지 않게");
    assert!(book::drop(&s, "서재 2") && !book::drop(&s, "서재 2"));
}

#[test]
fn what_people_read_has_english() {
    let misses = [Miss::Away, Miss::Refused("unknown-device".into()), Miss::Refused("other".into()), Miss::Keyless];
    assert_eq!(without_english(misses.iter().map(said)), [""; 0]);
    let source = [include_str!("mod.rs"), include_str!("book.rs"), include_str!("screen.rs")].concat();
    let spoken = crate::testing::korean_in(&source).into_iter().filter(|s| s.contains("요"));
    assert_eq!(without_english(spoken), [""; 0]);
}
