//! 핀터레스트(server/pinterest.py). 핀 하나, 보드, 사람의 공개 쪽과 새 글 목록만 읽고, 그림은 핀터레스트의 그림 서버에서만 받는다.
use super::link::{self, Kind};
use super::net::{Miss, Web, FEED, LONG};
use super::pin_page::{self, Board, Item, Pin};
use std::path::Path;
use url::Url;

/// 받아 두는 그림
const PICTURES: usize = 8;
const ITEMS: usize = 25;
/// 사람 이름 자리에 오지만 사람이 아닌 것
const OWN: [&str; 14] =
    ["pin", "search", "ideas", "today", "explore", "business", "_", "resource", "settings", "login", "signup", "about", "categories", "topics"];

/// 주소가 가리키는 것.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Place {
    Pin(String),
    /// 사람/보드, 또는 사람/보드/나눔
    Board(String),
    Person(String),
}

pub(super) fn told(web: &Web, url: &str) -> String {
    let read = place(web, url).and_then(|p| read(web, &p).map(|text| (p, text)));
    match read {
        Ok((place, text)) => format!(
            "plop 이 로그인 없이 공개 페이지에서 미리 읽고 그림을 받아 두었다. '받아 둔 그림' 파일을 직접 열어 보고 답한다. \
             글만 보고 그림을 짐작하지 않는다. 첫 줄에는 무엇을 담은 그림인지와 누가 만든 것인지. {}\
             셋째 자리에는 참고로 쓸 점(색, 구도, 글꼴, 재질, 분위기) 두세 가지를 적는다. {}",
            if matches!(place, Place::Pin(_)) {
                ""
            } else {
                "핀들에 공통된 색·구도·분위기를 먼저 한 줄로 말하고, 눈에 띄는 핀 두세 개를 번호로 짚는다. "
            },
            super::quoted("핀터레스트", &text)
        ),
        Err(why) => format!(
            "plop 이 이 주소를 미리 읽지 못했다({why}). 주소를 직접 열 수 있으면 열어 보고, 못 열면 첫 줄에 그렇게 밝힌다. \
             핀터레스트는 로그인 없이 보이는 것이 적으니 짐작해 채우지 않는다."
        ),
    }
}

fn ours(u: &Url) -> bool {
    Kind::of(u.as_str()) == Kind::Pinterest
}

/// 그림 서버
fn pictures(host: &str) -> bool {
    host == "i.pinimg.com"
}

/// 짧은 주소(pin.it)는 따라가 진짜 주소를 본다.
fn place(web: &Web, url: &str) -> Result<Place, String> {
    let at = link::parse(url).ok_or("주소가 이상함")?;
    let at = if at.host_str() == Some("pin.it") {
        link::parse(&web.get(url, &LONG).map_err(|m| said(&m))?.url)
            .filter(|u| ours(u) && u.host_str() != Some("pin.it"))
            .ok_or("짧은 주소가 핀으로 이어지지 않음")?
    } else {
        at
    };
    of(&at).ok_or_else(|| "핀이나 보드의 주소가 아님".into())
}

pub(super) fn of(at: &Url) -> Option<Place> {
    let parts: Vec<&str> = at.path().split('/').filter(|p| !p.is_empty()).collect();
    match parts.as_slice() {
        ["pin", id, ..] => Some(Place::Pin(id.to_string())),
        [] => None,
        [first, ..] if OWN.contains(&first.to_lowercase().as_str()) => None,
        [person] => Some(Place::Person(person.to_string())),
        more => Some(Place::Board(more[..more.len().min(3)].join("/"))),
    }
}

fn read(web: &Web, place: &Place) -> Result<String, String> {
    let name = match place {
        Place::Pin(id) => id.clone(),
        Place::Board(key) => format!("보드-{key}"),
        Place::Person(who) => format!("사람-{who}"),
    };
    super::kept(&super::folder(Kind::Pinterest, &name), |folder| match place {
        Place::Pin(id) => {
            let page = open(web, &format!("pin/{id}/"))?;
            let pin = pin_page::pin(&page, id).ok_or("로그인 없이는 열리지 않는 핀(광고·상품 핀이거나 비공개)")?;
            Ok(one(web, &pin, id, folder))
        }
        Place::Board(key) => {
            let board = pin_page::board(&open(web, &format!("{key}/"))?, key);
            // 보드 안의 나눔은 새 글 목록이 없다
            let items = if key.matches('/').count() == 1 { feed(web, &format!("{key}.rss")) } else { vec![] };
            many(web, &board, key, items, folder)
        }
        Place::Person(who) => many(web, &Board::default(), who, feed(web, &format!("{who}/feed.rss")), folder),
    })
}

fn open(web: &Web, path: &str) -> Result<String, String> {
    let got = web.get(&format!("https://www.pinterest.com/{path}"), &LONG).map_err(|m| said(&m))?;
    if !link::parse(&got.url).is_some_and(|u| ours(&u)) {
        return Err("핀터레스트 밖으로 넘어가는 주소".into());
    }
    Ok(String::from_utf8_lossy(&got.body).into_owned())
}

fn feed(web: &Web, path: &str) -> Vec<Item> {
    let got = web.get(&format!("https://www.pinterest.com/{path}"), &FEED);
    got.map(|g| pin_page::items(&String::from_utf8_lossy(&g.body), ITEMS)).unwrap_or_default()
}

fn said(m: &Miss) -> String {
    match m {
        Miss::Status(404) => "없는 핀이거나 비공개 (404)".into(),
        Miss::Status(403 | 429) => "핀터레스트가 잠시 막음, 조금 뒤에 다시".into(),
        m => m.to_string(),
    }
}

/// 핀 하나의 글. 원본이 너무 크면 보기 좋은 크기로 받는다.
fn one(web: &Web, pin: &Pin, id: &str, folder: &Path) -> String {
    let get = |(n, u): (usize, &String)| {
        let stem = if n == 0 { id.to_string() } else { format!("{id}-{}", n + 1) };
        super::fetch(web, u, pictures, folder, &stem).or_else(|| super::fetch(web, &u.replacen("/originals/", "/736x/", 1), pictures, folder, &stem))
    };
    let files: Vec<_> = pin.pictures.iter().take(PICTURES).enumerate().filter_map(get).collect();
    format!("핀터레스트 핀: {}\n주소: https://www.pinterest.com/pin/{id}/\n{}{}", or(&pin.title, "(제목 없음)"), pin.lines(), super::files(&files))
}

fn many(web: &Web, board: &Board, key: &str, items: Vec<Item>, folder: &Path) -> Result<String, String> {
    if items.is_empty() {
        return Err("이 페이지의 핀들은 로그인해야 보임. 핀 하나나 보드의 주소면 읽을 수 있음".into());
    }
    let mut out = format!(
        "핀터레스트 {}: {}\n주소: https://www.pinterest.com/{key}/\n{}",
        if key.contains('/') { "보드" } else { "사람" },
        or(&board.title, key),
        board.lines()
    );
    for (n, it) in items.iter().enumerate() {
        let file = (n < PICTURES).then(|| super::fetch(web, &it.picture, pictures, folder, &format!("{:02}", n + 1))).flatten();
        let at = file.map(|f| format!(" - 받아 둔 그림: {}", f.display())).unwrap_or_default();
        out += &format!("{}. {}{at} ({})\n", n + 1, or(&it.title, "(제목 없음)"), it.url);
    }
    Ok(out)
}

fn or<'a>(s: &'a str, other: &'a str) -> &'a str {
    if s.is_empty() {
        other
    } else {
        s
    }
}
