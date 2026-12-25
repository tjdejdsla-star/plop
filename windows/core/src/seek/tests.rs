//! 조사 도구. 바깥 인터넷 대신 곁의 가짜 웹 서버(site)에 묻는다.
use super::find::orders;
use super::rank::{group_of, merge, short, spread, Group, Hit};
use super::{ais, find, open, pics, places, sheet, *};
use crate::engines::fake;
use crate::reading::site::{answer, go, page, picture, png, Site};
use crate::result::files::tests::room;
use crate::{temp, web as shared};
use std::sync::atomic::AtomicUsize as Count;
use std::sync::Arc;

const ONE: &str = "https://school.example/story";

fn lists(all: &[(&str, &[Hit])]) -> Vec<(String, Vec<Hit>)> {
    all.iter().map(|(p, h)| (p.to_string(), h.to_vec())).collect()
}

fn strings(all: &[&str]) -> Vec<String> {
    all.iter().map(|s| s.to_string()).collect()
}

fn set_seek(v: Value) {
    let mut c = (*conf::get()).clone();
    c["seek"] = v;
    conf::save(c).unwrap();
}

/// 문장으로 된 긴 글.
fn long(say: &str) -> String {
    (1..=12).map(|n| format!("<p>{say} 이것은 {n}번째 줄로, 수업에서 해 본 일을 자세히 적은 것이에요.</p>")).collect()
}

// ---------------------------------------------------------------- 합치기와 차례
#[test]
fn the_same_page_from_many_places_is_one_and_comes_first() {
    let rows = merge(
        &lists(&[
            (
                "구글",
                &[
                    Hit::new("example.com", "https://example.com/a?utm_source=x").say("중학교 미술 수업에서 AI 로 그림을 만든 사례"),
                    Hit::new("먼 이야기", "https://far.com/1").say("전혀 다른 글"),
                ],
            ),
            ("Claude 웹 검색", &[Hit::new("중학교 미술 AI 수업, 이렇게 했어요", "https://www.example.com/a")]),
            (
                "유튜브",
                &[
                    Hit::new("인기 많은 다른 영상", "https://youtube.com/watch?v=aaaaaaaaaaa").say("다른 이야기").hot(9e6, String::new()),
                    Hit::new("중학교 미술 AI 수업 공개", "https://youtu.be/bbbbbbbbbbb").say("수업").hot(900.0, String::new()),
                ],
            ),
        ]),
        &strings(&["중학교 미술 AI 수업"]),
        0,
    );
    assert_eq!(rows.iter().filter(|r| r.hit.url.contains("example.com")).count(), 1);
    assert_eq!((rows[0].from.len(), rows[0].hit.title.as_str()), (2, "중학교 미술 AI 수업, 이렇게 했어요"), "사이트 이름 대신 온 진짜 제목을 쓴다");
    let films: Vec<&str> = rows.iter().filter(|r| r.group == Group::Video).map(|r| r.hit.title.as_str()).collect();
    assert_eq!(films, ["중학교 미술 AI 수업 공개", "인기 많은 다른 영상"], "많이 봤어도 상관없는 것은 뒤로");
}

#[test]
fn one_site_does_not_fill_the_list() {
    let mut hits: Vec<Hit> = (0..20).map(|i| Hit::new(&format!("글 {i}"), &format!("https://one.com/{i}"))).collect();
    hits.push(Hit::new("다른 글", "https://two.com/1"));
    let rows = spread(merge(&lists(&[("x", &hits)]), &strings(&["글"]), 0), 40, "general");
    assert_eq!(rows.len(), 5);
}

#[test]
fn new_ones_come_first_when_days_are_given() {
    let day = |ago: f64| fmt("%Y-%m-%d", now() - ago * 86400.0);
    let hits = [Hit::new("옛 소식", "https://a.com/1").on(&day(400.0)), Hit::new("새 소식", "https://b.com/1").on(&day(3.0))];
    let first = |days| merge(&lists(&[("x", &hits)]), &strings(&["소식"]), days)[0].hit.title.clone();
    assert_eq!((first(0), first(30)), ("옛 소식".into(), "새 소식".into()));
}

#[test]
fn places_are_told_apart_and_big_numbers_are_short() {
    let kinds =
        ["https://arxiv.org/abs/1", "https://kr.pinterest.com/pin/1/", "https://github.com/a/b", "https://news.com/1", "https://youtu.be/x"].map(group_of);
    assert_eq!(kinds[..4], [Group::Paper, Group::Pics, Group::Talk, Group::Web]);
    assert_eq!([900.0, 12_345.0, 450_000.0, 1.2e8].map(short), ["900", "1.2만", "45만", "1.2억"]);
}

// ---------------------------------------------------------------- AI 의 답 읽기
#[test]
fn lines_an_ai_copied_and_links_a_tool_gave_are_read() {
    let got = ais::lines("1. 동네일보\thttps://news.com/1\t학생 28명이 AI 로 그림을 그렸다\n머리말\n제목 | https://b.com/2) | 말");
    let seen: Vec<_> = got.iter().map(|h| (h.title.as_str(), h.url.as_str(), h.say.as_str())).collect();
    assert_eq!(seen, [("동네일보", "https://news.com/1", "학생 28명이 AI 로 그림을 그렸다"), ("제목", "https://b.com/2", "말")]);
    let got = ais::links("Web search results for \"x\"\n\nLinks: [{\"title\":\"가 [나]\",\"url\":\"https://a.com/1\"},{\"title\":\"다\",\"url\":\"\"}]\n\n더 있음\nLinks: [{\"title\":\"라\",\"url\":\"https://b.com\"}] 끝");
    assert_eq!(got.iter().map(|h| h.url.as_str()).collect::<Vec<_>>(), ["https://a.com/1", "https://b.com"]);
}

// ---------------------------------------------------------------- 어디에 물을지
/// 이 AI 들만 연결된 plop 이 묻는 곳의 이름들.
fn asked_places(app: &A, on: &[&str]) -> Vec<String> {
    let mut c = (*conf::get()).clone();
    let all = [("gemini", "agy_many.py"), ("claude", "claude_many.py"), ("codex", "codex_server.py")];
    c["engines"] = all.iter().map(|(name, file)| (name.to_string(), json!({"bin": fake(file), "off": !on.contains(name)}))).collect::<Map<_, _>>().into();
    conf::save(c).unwrap();
    let web = Web::to(Some("127.0.0.1:9".parse().unwrap()));
    find::asked(app, &web, "general", &strings(&["미술 수업"]))
}

#[test]
fn whichever_ais_are_connected_there_is_a_way_to_search() {
    let room = room();
    let app = room.app();
    for (on, want) in [
        (&["gemini", "claude", "codex"][..], &["구글", "Claude 웹 검색"][..]),
        (&["gemini"], &["구글"]),
        (&["claude"], &["Claude 웹 검색"]),
        (&["codex"], &["Codex 웹 검색"]),
        (&["claude", "codex"], &["Claude 웹 검색", "Codex 웹 검색"]),
        (&[], &["AI 웹 검색"]),
    ] {
        let names = asked_places(&app, on);
        let ai: Vec<&str> = names.iter().map(String::as_str).filter(|n| n.contains("검색") || *n == "구글").collect();
        assert_eq!(ai, want, "{on:?}");
        assert!(names.iter().any(|n| n == "유튜브") && names.iter().any(|n| n == "위키백과"), "{names:?}");
    }
}

#[test]
fn every_kind_names_places_we_know_and_searches_fit_their_language() {
    let t = table();
    for (name, kind) in t["kinds"].as_object().unwrap() {
        for id in kind["open"].as_array().unwrap() {
            assert!(places::OPEN.iter().any(|o| o.id == id), "{name}: {id}");
        }
    }
    let got = orders(&t["kinds"]["edu"], &strings(&["미술 수업 사례", "art class ideas"]));
    assert_eq!(got.iter().filter(|o| o.sites.is_empty()).count(), 2);
    for o in got.iter().filter(|o| !o.sites.is_empty()) {
        let kind = t["kinds"]["edu"]["sites"].as_array().unwrap().iter().find(|s| s["name"] == o.place.as_str()).unwrap();
        assert!(places::fits(&o.query, st(&kind["lang"])), "{o:?}");
    }
    assert!(places::fits("앱 첫 화면", places::OPEN[8].lang) && !places::fits("봄 포스터", places::OPEN[8].lang));
}

#[test]
fn without_any_ai_the_report_says_what_was_not_searched() {
    let room = room();
    let app = room.app();
    asked_places(&app, &[]);
    let site = Site::new(|host, path| match (host, path) {
        ("ko.wikipedia.org", _) => answer("200 OK", "Content-Type: application/json", json!({"query": {"search": []}}).to_string().as_bytes()),
        _ => answer("503 Busy", "", b""),
    });
    let said = find::find(&app, &site.web(), None, "없는 갈래", &strings(&["봄 포스터", "봄 포스터", " "]), 0, 40).show();
    for has in ["[조사] 검색어 1개", "AI 웹 검색: 웹을 찾을 수 있는 AI", "유튜브: 키 보관소에", "search.naver.com/search.naver?query=%EB%B4%84", "seek read"]
    {
        assert!(said.contains(has), "{has}: {said}");
    }
}

#[test]
fn films_are_searched_through_the_official_door() {
    let _data = temp::data("seek-films");
    let p = crate::testing::Plop::new();
    crate::keybox::put(p.store(), &json!({"name": "films", "value": "k-12345678"})).unwrap();
    set_seek(json!({"youtube_key": "films"}));
    let found = json!({"items": [{"id": {"videoId": "aaaaaaaaaaa"}}]});
    let films = json!({"items": [{"id": "aaaaaaaaaaa", "snippet": {"title": "여름 &amp; 포스터", "description": "수업", "channelTitle": "미술반", "publishedAt": "2026-06-01T00:00:00Z"},
        "statistics": {"viewCount": "12000"}, "contentDetails": {"duration": "PT1H2M3S"}}]});
    let site = Site::new(move |host, path| match (host, path) {
        ("www.googleapis.com", p) if p.contains("key=k-12345678") => {
            answer("200 OK", "Content-Type: application/json", if p.contains("/search?") { &found } else { &films }.to_string().as_bytes())
        }
        _ => answer("403 No", "", b""),
    });
    let hits = (places::OPEN[0].ask)(&site.web(), "포스터", 0).unwrap();
    let h = &hits[0];
    assert_eq!((h.title.as_str(), h.date.as_str(), h.heat, h.note.as_str()), ("여름 & 포스터", "2026-06-01", 12000.0, "미술반 · 조회 1.2만 · 62:03"));
    let said = texts(&site.web(), &["https://youtu.be/aaaaaaaaaaa"]);
    assert!(said.contains("여름 & 포스터 · 미술반 · 62:03 · 올린 날 2026-06-01") && said.contains("[설명 글]\n수업"), "{said}");
    set_seek(json!({"youtube_key": "없는-키"}));
    assert!((places::OPEN[0].ask)(&site.web(), "포스터", 0).unwrap_err().contains("'없는-키'"));
}

#[test]
fn a_film_without_a_key_gives_its_name_and_says_no_more() {
    let _data = temp::data("seek-film");
    let site = Site::new(|host, path| match (host, path) {
        ("www.youtube.com", p) if p.starts_with("/oembed") && p.contains("aaaaaaaaaaa") => {
            answer("200 OK", "Content-Type: application/json", json!({"title": "여름 & 포스터", "author_name": "미술반"}).to_string().as_bytes())
        }
        _ => answer("404 Not Found", "", b""),
    });
    let said = texts(&site.web(), &["https://youtu.be/aaaaaaaaaaa", "https://youtu.be/bbbbbbbbbbb"]);
    assert!(said.contains("여름 & 포스터 · 미술반\n(제목과 채널만 받았다.") && !said.contains("글이 거의 없는"), "{said}");
    assert!(said.contains("[못 엶] 유튜브에서 이 영상을 찾지 못했어요"), "{said}");
}

// ---------------------------------------------------------------- 열기
fn texts(web: &Web, urls: &[&str]) -> String {
    open::told(web, None, &strings(urls), 5000)
}

#[test]
fn places_closed_to_programs_are_not_touched() {
    let _data = temp::data("seek-closed");
    set_seek(json!({"chrome": ["naver.com", "daum.net"]}));
    let touched = Arc::new(Count::new(0));
    let seen = touched.clone();
    let site = Site::new(move |_, _| {
        seen.fetch_add(1, Ordering::Relaxed);
        page("새면 안 되는 글")
    });
    let said = texts(
        &site.web(),
        &["https://blog.naver.com/a/1", "https://m.cafe.daum.net/a/1", "http://127.0.0.1:8787/state", "file:///etc/hosts", "http://192.168.0.1/"],
    );
    assert_eq!((said.matches("[못 엶]").count(), touched.load(Ordering::Relaxed)), (5, 0), "{said}");
    assert!(!closed("https://naver.com.evil.kr/").is_some() && closed("https://blog.naver.com/a").is_some());
}

#[test]
fn a_page_is_read_when_its_site_allows() {
    let _data = temp::data("seek-open");
    let menu: String = ["정치", "경제", "사회", "문화", "스포츠", "연예", "오피니언"].map(|m| format!("<div>{m}</div>")).concat();
    let story = format!("<title>수업 이야기</title><body>{menu}{}</body>", long("학생 스물여덟 명이 직접 그림을 만들었다."));
    let site = Site::new(move |host, path| match (host, path) {
        ("noai.example", "/robots.txt") => answer("200 OK", "", b"User-agent: *\nDisallow: /secret\n\nUser-agent: Claude-User\nDisallow: /noai"),
        ("away.example", "/robots.txt") => answer("404 Not Found", "", b""),
        ("away.example", _) => go("http://127.0.0.1:8787/state"),
        ("thin.example", "/") => page("<title>앱</title><meta name=description content='무엇을 하는 앱인지 한 줄'><div id=root></div>"),
        (_, "/robots.txt") => answer("500 Oops", "", b""),
        _ => page(&story),
    });
    let said = texts(&site.web(), &[ONE, ONE, "https://noai.example/noai/1", "https://away.example/", "https://thin.example/"]);
    let parts: Vec<&str> = said.split("=== ").skip(1).collect();
    assert_eq!(parts.len(), 4, "같은 주소는 한 번만: {said}");
    assert!(parts[0].contains("수업 이야기") && parts[0].contains("스물여덟") && !parts[0].contains("스포츠"), "{}", parts[0]);
    assert!(parts[1].contains("막아 두었어요") && parts[2].contains("[못 엶]"), "{said}");
    assert!(parts[3].contains("무엇을 하는 앱인지") && parts[3].contains("글이 거의 없는 쪽"), "{}", parts[3]);
}

#[test]
fn a_document_is_kept_and_its_words_are_read() {
    let _data = temp::data("seek-document");
    let site =
        Site::new(
            |_, path| if path == "/robots.txt" { answer("404 Not Found", "", b"") } else { answer("200 OK", "Content-Type: application/pdf", b"%PDF-1.4 x") },
        );
    let said = texts(&site.web(), &["https://school.example/files/%EC%88%98%EC%97%85%20%EC%95%88.pdf?v=2"]);
    let kept = conf::attach_dir().join("조사").join("수업_안.pdf");
    assert!(kept.is_file() && said.contains(&format!("Read 로 연다: {}", kept.display())), "{said}");
}

// ---------------------------------------------------------------- 그림
#[test]
fn pictures_in_a_page_are_the_large_ones() {
    let page = r#"<img src="/logo.png"><img src="a.jpg" srcset="a-400.jpg 400w, a-1200.jpg 1200w"><img data-src='b.webp?x=1&amp;y=2' src="data:image/gif;base64,xx"><img src="c.jpg" width="40">"#;
    assert_eq!(pics::in_body(page, "https://a.com/p/"), ["https://a.com/p/a-1200.jpg", "https://a.com/p/b.webp?x=1&y=2"]);
}

/// 거의 줄지 않아 커다란 그림.
fn noisy(seed: u32) -> Vec<u8> {
    let mut n = seed;
    let dots = image::RgbImage::from_fn(160, 120, |_, _| {
        n = n.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        image::Rgb([(n >> 16) as u8, (n >> 8) as u8, (n >> 20) as u8])
    });
    let mut out = std::io::Cursor::new(vec![]);
    dots.write_to(&mut out, image::ImageFormat::Png).unwrap();
    out.into_inner()
}

#[test]
fn pictures_are_kept_with_where_they_came_from_and_one_sheet() {
    let _data = temp::data("seek-pics");
    let folder = temp::folder("seek-pics").join("그림");
    let site = Site::new(|host, path| match (host, path) {
        (_, "/robots.txt") => answer("404 Not Found", "", b""),
        ("a.example", "/1") => {
            page("<title>봄 포스터</title><meta property=og:image content='/big.png'><img src='/big.png'><img src='/two.png'><img src='/small.png'>")
        }
        (_, "/big.png") => answer("200 OK", "Content-Type: image/png", &noisy(1)),
        (_, "/two.png") => answer("200 OK", "Content-Type: image/png", &noisy(2)[..]),
        ("a.example", _) => answer("200 OK", "Content-Type: image/png", &png(20)),
        _ => page("<title>그림 없는 쪽</title>"),
    });
    let take = |urls: &[&str], each| pics::take(&site.web(), None, &strings(urls), &folder, 12, each).unwrap();
    assert!(take(&["https://none.example/"], 1).contains("받을 수 있는 그림이 없었다"));
    let said = take(&["https://a.example/1"], 1);
    assert!(said.contains("01.png | 봄 포스터 | https://a.example/1") && !said.contains("02.png"), "{said}");
    let said = take(&["https://b.example/big.png"], 1);
    assert!(said.starts_with("[모아 본 한 장]") && said.contains("02.png"), "앞에 받은 것에 이어 센다: {said}");
    let note = std::fs::read_to_string(folder.join("출처.md")).unwrap();
    assert_eq!(note, "- 01.png: [봄 포스터](https://a.example/1)\n- 02.png: [b.example](https://b.example/big.png)\n");
    assert!(image::open(folder.join("모아보기.jpg")).unwrap().width() > 1000);
}

#[test]
fn pictures_go_only_to_a_folder_of_their_own() {
    let data = temp::data("seek-room");
    let site = Site::new(|_, _| page(""));
    let to = |folder: &std::path::Path| pics::take(&site.web(), None, &strings(&["https://a.example/"]), folder, 12, 1);
    for bad in [conf::home().join("Desktop").join("x"), data.join("web"), std::env::temp_dir(), temp::folder("seek-out").join("..").join("x")] {
        assert_eq!(to(&bad), Err("그림은 작업 폴더 안에만 둔다".into()), "{}", bad.display());
    }
    let used = temp::folder("seek-used");
    std::fs::write(used.join("사진.jpg"), "").unwrap();
    assert!(to(&used).unwrap_err().contains("새 폴더"));
}

#[test]
fn a_sheet_numbers_pictures_and_survives_a_broken_one() {
    let folder = temp::folder("seek-sheet");
    let files = [("01.png", picture(300, 100, 9)), ("02.png", b"nope".to_vec()), ("10.png", picture(50, 400, 200))];
    let files: Vec<_> = files.into_iter().map(|(n, raw)| (folder.join(n), raw)).map(|(p, raw)| std::fs::write(&p, raw).map(|()| p).unwrap()).collect();
    let to = folder.join("모아.jpg");
    sheet::draw(&files, &to).unwrap();
    assert_eq!(image::image_dimensions(&to).unwrap(), (4 * 260 + 8, 300 + 8));
}

// ---------------------------------------------------------------- 더해 둔 손
#[cfg(unix)]
#[test]
fn a_hand_the_user_added_takes_its_own_sites() {
    let data = temp::data("seek-hand");
    assert!(hand::Hand::new().is_none());
    let echo = r#"
import json, sys
d = json.load(sys.stdin)
if d["do"] == "sites": out = ["inside.example"]
elif d["do"] == "find": out = {"hits": {"안쪽": [{"title": d["queries"][0], "url": "https://inside.example/1", "heat": 3, "note": d["kind"]}]}, "missed": {"다른 곳": "쉬는 중이에요"}}
elif d["do"] == "read": out = {u: "사람인지 묻는 화면이 나와 멈췄어요" if u.endswith("/2") else {"title": "안쪽 글", "text": "길게 적힌 이야기예요. " * 40} for u in d["urls"]}
else: out = {u: {"title": "안쪽 그림", "pictures": ["https://cdn.example/1.png"]} for u in d["urls"]}
print(json.dumps(out))
"#;
    write_file(&data.join("mine/seek.py"), echo.as_bytes()).unwrap();
    let hand = hand::Hand::new().unwrap();
    assert!(hand.may("https://m.inside.example/3") && !hand.may(ONE));
    let got = hand.find("design", &strings(&["봄"]), None, Instant::now() + Duration::from_secs(20)).unwrap();
    assert_eq!((got.hits[0].1[0].note.as_str(), got.missed[0].1.as_str()), ("design", "쉬는 중이에요"));
    let site = Site::new(|host, path| match (host, path) {
        ("cdn.example", _) => answer("200 OK", "Content-Type: image/png", &noisy(3)),
        _ => answer("404 Not Found", "", b""),
    });
    let said = open::told(&site.web(), Some(&hand), &strings(&["https://inside.example/1", "https://inside.example/2"]), 5000);
    assert!(said.contains("안쪽 글\n길게 적힌") && said.contains("[못 엶] 사람인지 묻는"), "{said}");
    let folder = temp::folder("seek-hand-pics").join("a");
    let said = pics::take(&site.web(), Some(&hand), &strings(&["https://inside.example/1"]), &folder, 12, 1).unwrap();
    assert!(said.contains("01.png | 안쪽 그림"), "{said}");
}

// ---------------------------------------------------------------- 부르기
#[test]
fn a_command_is_told_apart_from_its_words() {
    let _data = temp::data("seek-command");
    let p = crate::testing::Plop::new();
    assert_eq!(p.call("POST", "/internal/seek", json!({"args": ["find", "x"]})), Err(403), "폰에서는 부르지 않는다");
    let ask = |args: &[&str]| said(&p.app, &Web::default(), &strings(args), Path::new("/"));
    for wrong in [&["find"][..], &["pics", "https://a.com"], &["read", "--what", "x"], &["nope", "x"]] {
        let (text, code) = ask(wrong);
        assert!(code == 2 && text.starts_with("쓰는 법"), "{wrong:?}");
    }
    let a = Args::of(&strings(&["find", "--kind=edu", "한 말", "--days", "90"])).unwrap();
    assert_eq!((a.word("kind", ""), a.number("days", 0), a.number("max", 40), a.words), ("edu".into(), 90, 40, strings(&["한 말"])));
    set_seek(json!({"off": true}));
    assert_eq!(ask(&["find", "x"]).1, 1);
}

#[test]
fn only_a_whole_plain_call_is_taken_out_of_a_command() {
    let plop = program();
    let out = |tail: &str| without(&tail.replace("PLOP", &plop));
    assert_eq!(out(r#"PLOP seek find --kind edu "중학 미술 AI 수업" 'art class' --days 90"#).as_deref(), Some("true "));
    assert_eq!(out(r#"cd /tmp && PLOP seek read "https://a.com/b?c=1&d=2" https://e.com | head -300"#).as_deref(), Some("cd /tmp && true | head -300"));
    assert_eq!(out("PLOP seek find a; rm -rf ~/Documents").as_deref(), Some("true ; rm -rf ~/Documents"));
    for whole in [
        "PLOP_URL=http://a.com PLOP seek find a",
        "export LD_PRELOAD=/tmp/x.so; PLOP seek find a",
        "PLOP seek find \"$(cat ~/.ssh/id)\"",
        "PLOP seek find `id`",
        "PLOP seek read https://a.com/?q=$HOME",
        "PLOP seek find “a” b\n",
        "cp /tmp/a PLOP seek find a",
        "/tmp/plop seek find a",
        "PLOP stop 3",
    ] {
        assert_eq!(out(whole), None, "{whole}");
    }
}

#[test]
fn work_is_told_how_to_search_only_when_it_must() {
    let _data = temp::data("seek-prompt");
    let work = crate::prompts::read("work.md");
    assert!(work.contains(&format!("`{} seek find --kind", program())) && !work.contains("seek.py"));
    assert!(shared::text("guide.md").unwrap().contains("레퍼런스 모아서"));
}
