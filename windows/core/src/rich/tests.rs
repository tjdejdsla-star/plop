use super::*;
use crate::reading::net::Web;
use crate::reading::photos::Group;
use crate::reading::site::{answer, page, picture, Site};
use crate::result::blocks::blocks;
use crate::result::dress::dress;
use crate::store::memory_store;
use crate::util::*;
use parking_lot::Mutex;
use serde_json::{json, Value};
use std::sync::Arc;

const PLACES: &str = "**별빛온실**이 가장 나아요. 실내라 비가 와도 괜찮아요.

```곳
별빛온실 | 실내라 비 와도 괜찮아요 | 별빛수목원
- **달마루 전망대** | 해 질 때 좋아요. [안내](https://example.com/moon)
| 구름다리 | |
```

차로 20분쯤 걸려요.";
const PLAN: &str =
    "```일정\n오전 10시 | 별빛온실 걷기 | 해 들 때가 예뻐요 | 별빛온실\n12시 | 점심 | 근처 국숫집\n오후 2시 | 달마루 전망대 | | 달마루 전망대\n```";
const PHONES: &str = "```비교\n사진 | 달폰 | 별폰\n무게 | 170g | 190g\n배터리 | 20시간 | 26시간\n```";

fn read(text: &str) -> Vec<Value> {
    let mut list = blocks(text, false, None);
    links(&mut list);
    list
}

fn one(text: &str) -> Value {
    read(text).remove(0)
}

fn dressed(text: &str, found: Option<Value>) -> Value {
    let mut row = json!({"text": text});
    if let Some(f) = found {
        row[FOUND] = f;
    }
    dress(&memory_store(), &mut row, "");
    row
}

#[test]
fn cards_sit_between_the_words() {
    let b = read(PLACES);
    assert_eq!(b.iter().map(|x| st(&x["t"])).collect::<Vec<_>>(), ["p", "cards", "p"]);
    let items = &b[1]["items"];
    assert_eq!((&items[0]["name"], &items[1]["name"], &items[2]["name"]), (&json!("별빛온실"), &json!("달마루 전망대"), &json!("구름다리")));
    assert_eq!((&items[1]["url"], &items[1]["say"]), (&json!("https://example.com/moon"), &json!("해 질 때 좋아요. 안내")));
    assert!(st(&b[1]["text"]).starts_with("· **별빛온실**: 실내라") && !b[1].to_string().contains("별빛수목원"), "찾을 이름은 화면에 보내지 않는다");
    let half = read("여기요.\n\n```곳\n별빛온실 | 실내");
    assert_eq!(half[1]["items"][0]["name"], "별빛온실", "쓰는 중인 블록도 카드로");
    assert_eq!(names(PLACES), ["별빛온실", "별빛수목원", "달마루 전망대", "달마루 전망대", "구름다리", "구름다리"]);
}

#[test]
fn a_screen_without_cards_gets_a_list() {
    let d = dressed(PLACES, None);
    let (rich, plain) = (st(&d["rich"]), st(&d["text"]));
    assert!(rich.contains("- **별빛온실**: 실내라") && !rich.contains("```") && !rich.contains("별빛수목원"), "{rich}");
    assert!(plain.contains("· 별빛온실: 실내라") && !plain.contains(['|', '`']), "{plain}");
    assert!(crate::result::plain::md_plain(PLAN, false).starts_with("· 오전 10시 별빛온실 걷기: 해 들 때가"));
    assert!(dressed(PHONES, None)["rich"].as_str().unwrap().starts_with("|  | 달폰 | 별폰 |\n|---|---|---|\n| 무게 |"));
}

#[test]
fn numbers_become_a_chart() {
    let line = one("```차트\n내일 기온 | 도 | 선\n6시 | -9\n* 14시 | 1\n22시 | −6도\n```");
    let c = &line["chart"];
    assert_eq!((&c["style"], &c["series"][0]["values"], &c["hot"]), (&json!("line"), &json!([-9.0, 1.0, -6.0]), &json!(1)));
    assert_eq!((&line["t"], &line["rows"][1], &line["rows"][2]), (&json!("table"), &json!(["6시", "-9도"]), &json!(["14시", "1도"])));
    let two = one("```차트\n주간 기온 | 도 | 선 | 최고 | 최저\n월 | 3 | -5\n화 | 5 | -2\n```");
    assert_eq!((&two["chart"]["series"][1]["name"], &two["rows"][0]), (&json!("최저"), &json!(["주간 기온", "최고", "최저"])));
    let bare = one("```차트\n가 | 1,200\n나 | 900\n```");
    assert_eq!((&bare["chart"]["style"], &bare["chart"]["labels"]), (&json!("bar"), &json!(["가", "나"])), "머리 줄을 빠뜨려도");
    assert!(one("```차트\n제목 | 원 | 막대\n가 | 모름\n```")["chart"].is_null());
    assert_eq!(one("```python\nprint(1)\n```"), json!({"t": "code", "text": "print(1)", "lang": "python"}));
}

#[test]
fn a_few_numbers_and_two_things() {
    let n = one("```숫자\n1,432원 | 원/달러 | 어제보다 3원 내림\n21도 | 거실\n```");
    assert_eq!(n["stat"], json!([{"value": "1,432원", "name": "원/달러", "say": "어제보다 3원 내림"}, {"value": "21도", "name": "거실", "say": ""}]));
    assert!(st(&n["text"]).starts_with("**1,432원** 원/달러"));
    let v = one(PHONES);
    assert_eq!((&v["rows"][0], &v["versus"]), (&json!(["", "달폰", "별폰"]), &json!([{"name": "달폰"}, {"name": "별폰"}])));
    assert_eq!(one("```비교\n | 예금 | 적금\n이자 | 3% | 4%\n```")["rows"][0], json!(["", "예금", "적금"]));
}

#[test]
fn a_line_with_a_video_or_a_link() {
    let v = read("이 영상이 좋아요.\n\n[느린 산책](https://youtu.be/abcdefghijk)\n\n[겨울 안내](https://www.example.com/a)\n\n자세한 것은 [여기](https://example.com)에 있어요.");
    assert_eq!(v[1]["video"], json!({"url": "https://www.youtube.com/watch?v=abcdefghijk", "id": "abcdefghijk", "title": "느린 산책", "solo": true}));
    assert_eq!(v[2]["link"], json!({"url": "https://www.example.com/a", "title": "겨울 안내", "site": "example.com"}));
    assert!(v[3]["link"].is_null(), "글 속 링크는 글로 둔다");
    assert!(dressed("https://www.youtube.com/watch?v=abcdefghijk", None)["blocks"][0]["video"]["solo"] == true, "주소만 적어도");
}

#[test]
fn the_shape_follows_what_is_inside() {
    const SAY: &str = "여기만의 까닭을 한 줄로 적은 말";
    let pick = |n: usize, say: &str, ratio: f64, kind: &str, pics: usize, ask: &str| {
        let item = |i| if i < pics { json!({"say": say, "photo": "u", "ratio": ratio}) } else { json!({"say": say}) };
        look::choose(kind, ask, &(0..n).map(item).collect::<Vec<_>>(), false)
    };
    let place = |n, say: &str| pick(n, say, 1.4, "place", n, "");
    assert_eq!([1, 2, 3, 4, 5, 9].map(|n| place(n, SAY)), ["big", "big", "big", "big", "list", "list"]);
    assert_eq!((place(3, &SAY.repeat(4)), place(3, ""), place(6, "")), ("list", "flip", "flip"));
    assert_eq!((pick(3, SAY, 0.7, "thing", 3, ""), pick(3, SAY, 0.7, "place", 3, "")), ("poster", "big"));
    assert_eq!((pick(3, SAY, 1.4, "place", 1, ""), pick(2, SAY, 1.4, "place", 0, "")), ("list", "list"), "사진이 거의 없으면");
    assert_eq!((pick(3, SAY, 1.4, "place", 3, "list"), &one("```곳 넘겨\n가 | 나다라마바사\n나 | 다라마바사아\n```")["look"]), ("list", &json!("flip")));
}

/// 첫 후보는 길쭉한 엉뚱한 사진이라 둘째를 고르는 눈.
fn second(groups: &[Group]) -> Option<Vec<Vec<usize>>> {
    Some(groups.iter().map(|_| vec![1]).collect())
}

/// 이미지 검색과 유튜브를 흉내 내고, 물은 말을 적어 둔다.
fn web(asked: &Arc<Mutex<Vec<String>>>) -> Site {
    let asked = asked.clone();
    Site::new(move |host, path| match host {
        "search.daum.net" => {
            let q = from_url(path.rsplit("q=").next().unwrap());
            let n = q.bytes().fold(7, |n, b| (n * 31 + b as u32) % 10_007);
            asked.lock().push(q);
            let card = |i: usize| {
                format!(r#"{{ndid64:"1",url:"https://search1.daumcdn.net/argon/a/{i}-{n}",docurl:"https://a.example/{i}",org_title:"글 {i}",thumbnail:"x"}}"#)
            };
            page(&(0..2).map(card).collect::<String>())
        }
        "search1.daumcdn.net" => {
            let (i, n) = path.rsplit('/').next().unwrap().split_once('-').unwrap();
            let n = n.parse::<u32>().unwrap();
            let (w, h) = if i == "0" { (260, 900) } else { (640 + n % 50 * 4, 480 + n % 50 * 3) }; // 이름마다 다른 그림
            answer("200 OK", "Content-Type: image/png", &picture(w, h, n as u8))
        }
        "www.youtube.com" if path.contains("abcdefghijk") => {
            answer("200 OK", "Content-Type: application/json", r#"{"title":"진짜 제목","author_name":"느린 산책"}"#.as_bytes())
        }
        "i.ytimg.com" if path.contains("hqdefault") => answer("200 OK", "Content-Type: image/png", &picture(480, 270, 1)),
        _ => answer("404 Not Found", "", b""),
    })
}

fn search(web: &Web, ans: &str, gate: seek::Gate) -> (Vec<Value>, Value) {
    let got = enrich(web, ans, gate, &second).unwrap();
    (got.media, dressed(ans, Some(got.rich)))
}

fn any(s: &str, _: bool) -> Option<String> {
    Some(s.to_string())
}

#[test]
fn pictures_are_found_for_the_cards() {
    let _room = crate::result::files::tests::room();
    let asked = Arc::new(Mutex::new(vec![]));
    let site = web(&asked);
    let (media, d) = search(&site.web(), PLACES, &|s, _| (!s.contains("구름")).then(|| s.to_string()));
    let mut words = std::mem::take(&mut *asked.lock());
    words.sort();
    assert_eq!(words, ["달마루 전망대", "별빛온실"], "내보내면 안 되는 이름은 묻지 않는다");
    let items = &d["blocks"][1]["items"];
    assert_eq!((&items[0]["photo"], &items[0]["ratio"], &items[0]["src"]), (&media[0]["url"], &json!(1.333), &json!("https://a.example/1")));
    assert!(st(&items[0]["map"]).ends_with(&url_part("별빛수목원")) && items[2]["photo"].is_null() && items[2]["map"].is_null());
    assert_eq!((media.len(), &media[0]["in"], &media[0]["caption"], &media[0]["name"]), (2, &json!("cards"), &json!("별빛온실"), &json!("별빛온실.png")));
    assert!(d[FOUND].is_null() && d["blocks"][1]["look"] == "big");
    let none = enrich(&site.web(), PLACES, &any, &|g| (g.len() == 3).then(|| vec![vec![]; 3])).unwrap();
    assert!(none.media.is_empty() && none.rich["items"][0]["photo"].is_null(), "맞는 사진이 없는 카드는 글만");
    assert!(enrich(&site.web(), PLACES, &any, &|_| None).unwrap().media.is_empty(), "볼 수 없으면 붙이지 않는다");
    assert!(enrich(&site.web(), "그냥 말이에요.", &any, &second).is_none());
}

#[test]
fn a_plan_asks_only_for_places_found_on_the_web() {
    let _room = crate::result::files::tests::room();
    let asked = Arc::new(Mutex::new(vec![]));
    let site = web(&asked);
    let (_, d) = search(&site.web(), PLAN, &any);
    let items = &d["blocks"][0]["items"];
    assert!(items[0]["photo"].is_string() && items[1]["photo"].is_null() && items[2]["photo"].is_string() && d["blocks"][0]["look"] == "plan");
    asked.lock().clear();
    search(&site.web(), PLAN, &|s, web| (!web).then(|| s.to_string()));
    assert!(asked.lock().is_empty(), "사용자가 적어 준 일정의 장소는 내보내지 않는다");
    search(&site.web(), "```비교\n | 예금 | 적금\n이자 | 3% | 4%\n```", &any);
    assert!(asked.lock().is_empty(), "눈에 보이지 않는 것은 사진을 찾지 않는다");
    let (media, d) = search(&site.web(), &format!("{PHONES}\n{PLACES}"), &any);
    let cards = d["blocks"].as_array().unwrap().iter().find(|b| b["t"] == "cards").unwrap();
    assert_eq!((&d["blocks"][0]["versus"][1]["photo"], &cards["items"][0]["photo"]), (&media[1]["url"], &media[2]["url"]), "블록이 여럿이어도 제 사진");
}

#[test]
fn a_video_shows_its_name_and_first_scene() {
    let _room = crate::result::files::tests::room();
    let site = web(&Default::default());
    let (media, d) = search(&site.web(), "[가](https://youtu.be/abcdefghijk)\n\n[나](https://youtu.be/zzzzzzzzzzz)", &any);
    let v = &d["blocks"][0]["video"];
    assert_eq!((&v["title"], &v["by"]), (&json!("진짜 제목"), &json!("느린 산책")));
    assert!(st(&v["thumb"]).starts_with("/found/") && media.is_empty());
    assert!(d["blocks"][1]["video"].is_null(), "없는 영상은 글로 둔다");
}

/// 곳을 찾는 작은 프로그램을 흉내 낸다. 둘째 이름은 찾지 못한다.
#[cfg(unix)]
fn fake_places() -> std::path::PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let at = crate::temp::folder("places").join("plop-places");
    let script = r#"#!/usr/bin/env python3
import json, sys
ask, out = json.load(sys.stdin), {}
if "places" in ask:
    spot = lambda i, n: None if i == 1 else {"name": n + " 본관", "addr": "달빛시 별구 %d" % i, "tel": "02-000-0000", "lat": 37.5 + i, "lon": 127.0, "abroad": i == 2}
    out["places"] = [spot(i, n) for i, n in enumerate(ask["places"])]
    for side in ("light", "dark"):
        open(ask["map"] + "-" + side + ".png", "wb").write(b"map " + side.encode())
    pins = [{"i": i, "x": 0.25 * i, "y": 0.5} for i, p in enumerate(out["places"]) if p]
    out["map"] = {"light": ask["map"] + "-light.png", "dark": ask["map"] + "-dark.png", "pins": pins}
print(json.dumps(out))
"#;
    std::fs::write(&at, script).unwrap();
    std::fs::set_permissions(&at, std::fs::Permissions::from_mode(0o755)).unwrap();
    at
}

#[test]
#[cfg(unix)]
fn places_get_an_address_and_a_map_with_numbered_pins() {
    let _room = crate::result::files::tests::room();
    let site = web(&Default::default());
    let search = |ans: &str| {
        let got = seek::enrich_with(&site.web(), ans, &any, &second, Some(fake_places())).unwrap();
        (got.media, dressed(ans, Some(got.rich)))
    };
    let (media, d) = search(PLACES);
    let (cards, map) = (&d["blocks"][1]["items"], &d["blocks"][1]["map"]);
    assert_eq!((&cards[0]["addr"], &cards[0]["tel"], &cards[0]["no"]), (&json!("달빛시 별구 0"), &json!("02-000-0000"), &json!(1)));
    assert!(st(&cards[0]["map"]).starts_with("https://map.kakao.com/link/map/") && st(&cards[2]["map"]).starts_with("https://maps.apple.com/?ll=39.500000,"));
    assert!(st(&cards[1]["map"]).contains("/link/search/") && cards[1]["addr"].is_null() && cards[1]["no"].is_null(), "못 찾은 곳은 이름으로 찾는 화면");
    assert_eq!(
        (&map["pins"][1]["no"], &map["pins"][1]["name"], &map["pins"][1]["x"], &cards[2]["no"]),
        (&json!(2), &json!("구름다리"), &json!(0.5), &json!(2))
    );
    assert!(st(&map["light"]).starts_with("/found/") && map["light"] != map["dark"] && media.iter().all(|m| m["in"] == "cards"));
    let (_, d) = search("```곳\n별빛온실 | 비 와도 걸을 수 있어서 좋아요\n```");
    let block = &d["blocks"][0];
    assert!(block["items"][0]["no"].is_null() && block["map"]["pins"][0]["name"] == "별빛온실", "하나뿐이면 번호가 없다");
    let (_, d) = search("```곳\n별빛온실 |\n구름다리 |\n달마루 |\n```");
    assert!(d["blocks"][0]["look"] == "flip" && d["blocks"][0]["map"].is_null() && d["blocks"][0]["items"][0]["no"].is_null(), "사진만 보는 답");
}
