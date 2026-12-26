//! 인터넷의 사진(server/webphotos.py). 이미지 검색과 위키에서 후보를 받아 두고, AI 가 직접 보고 고른 것만(talk::pick) 어디 것인지와 함께 답 아래에 띄운다.
//! 검색은 이름만 맞춰 주어 엉뚱한 것이 섞여 있다. 보지 않은 사진은 붙이지 않는다.
use super::html;
use super::net::{Web, PICTURE, TEXT};
use crate::conf;
use crate::prelude::*;
use regex::Regex;
use std::path::PathBuf;
use std::sync::LazyLock;
use std::time::Duration;

/// 검색 쪽과 그림 하나를 기다리는 시간
const PAGE: Duration = Duration::from_secs(5);
const ONE: Duration = Duration::from_secs(4);
/// 후보로 볼 그림의 짧은 쪽
const LEAST: u32 = 240;
/// 글 하나에 실린 여러 장이 자리를 다 차지하지 않게
const PER_PAGE: usize = 2;
/// 답 하나에 붙이는 그림
pub const SHOWN: usize = 6;

macro_rules! rx {
    ($($name:ident = $pat:expr;)*) => { $(static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new($pat).unwrap());)* };
}

rx! {
    CARD = r"\bndid64\s*:";
    THUMB = r"^https://search[0-9]+\.(?:daum|kakao)cdn\.net/argon/[a-zA-Z0-9_]+/[a-zA-Z0-9_-]+$";
    // 카드에 적힌 것 가운데 자르지 않은 그림. 뉴스와 블로그의 크기가 다르다
    WIDE = r"https://search[0-9]+\.(?:daum|kakao)cdn\.net/argon/([0-9]+)x0_[0-9]+_wr/[a-zA-Z0-9_-]+";
    PICTURE_AT = r#"\burl\s*:\s*("(?:[^"\\]|\\.)*")"#;
    PAGE_AT = r#"\bdocurl\s*:\s*("(?:[^"\\]|\\.)*")"#;
    TITLE_AT = r#"\borg_title\s*:\s*("(?:[^"\\]|\\.)*")"#;
    WIKI = r"^https://(?:upload|thumb)\.wikimedia\.org/";
    KIND = r"^[^:]+:|\.\w+$";
    CALLED = r"\s*(?:사진|이미지)$";
    // 눌러 여는 글이 되므로 글의 표시를 깨뜨릴 글자가 든 주소는 쓰지 않는다
    SOURCE = r#"^https://[\w.-]+/[^\s<>()"'\[\]\\]*$"#;
    ODD = r"[^\w ·'-]+";
    NAME = r"^\w[\w ·'-]{0,59}$";
    // 사람과 자기 것을 가리키는 말. 검색으로 내보내지 않는다
    PRIVATE = r"(?i)(?:^|\s)(?:내|제|제가|내가|우리|저희|나|맥|폰|아이폰|최근|어제|오늘|지난주|이번\s*주|이|저|방금|지난|그때|전에|핸드폰|휴대폰|컴퓨터|Mac|PC)(?:\s|에|의|가|서|$)|보관함|갤러리|앨범|드라이브|카톡|저장|찍[은었어]|받[은았]|나온\s*사진|스크린\s*샷|캡[처쳐]|첨부|학생|학번|학교|우리반|가족|친구|선생님|주소|연락처|전화|비밀|비번|암호|개인|비공개|증명|여권|신분|[0-9]{5}|공유|보내|편집|올려|그리고|말고|직접|그려|보여\s*준|아까\s*본|결과|작업|이전|화면|보관|기록|우리|엄마|아빠|동생|아들|딸|얼굴|학년|[0-9]반|어제|메일|카메라|로컬|방금|내가|내꺼";
    FILES = r"(?i)파일|문서|자료|폴더|안내서|보고서|계획서|설명서|한글|hwp|pdf|엑셀|ppt|다운로드|효과음|음성|녹음|오디오|\b(?:mp3|wav|m4a|mp4|mov)\b|https?://|로그|서버";
}

/// 받아 둔 사진 하나와 그 사진이 실린 글.
pub struct Pic {
    pub path: PathBuf,
    pub source: String,
    /// 실린 글의 제목
    pub title: String,
    size: (u32, u32),
}

impl Pic {
    /// 너비 나누기 높이
    pub fn ratio(&self) -> f64 {
        self.size.0 as f64 / self.size.1.max(1) as f64
    }
}

/// 사진을 붙일 대상 하나와 그 후보들.
pub struct Group {
    pub name: String,
    pub most: usize,
    pub rows: Vec<Pic>,
}

/// 후보를 보고 고르는 것: 대상마다 고른 후보의 차례. 볼 수 없었으면 None.
pub type Choose<'a> = &'a dyn Fn(&[Group]) -> Option<Vec<Vec<usize>>>;

/// 고른 것: 답에 적을 말과 붙일 그림.
pub struct Found {
    pub say: String,
    pub files: Vec<File>,
}

pub struct File {
    pub path: PathBuf,
    pub name: String,
    pub caption: String,
    /// 실린 글의 제목
    pub about: String,
}

/// 대상 이름을 검색어로 다듬는다: heard(붙여 쓴 소문자 글)에 있고 내보내도 되는 낱말만. 남는 것이 없으면 None.
pub fn subject(name: &str, heard: &str) -> Option<String> {
    let fit = |t: &str| NAME.is_match(t) && !PRIVATE.is_match(t) && !FILES.is_match(t);
    let name = ODD.replace_all(name, " ");
    let words = name.split_whitespace().filter(|w| heard.contains(&w.to_lowercase()) && fit(w)).collect::<Vec<_>>().join(" ");
    fit(&words).then_some(words)
}

fn page_of(subject: &str) -> String {
    format!("https://search.daum.net/search?w=img&q={}", url_part(subject))
}

/// 아직 받지 않은 그림: 그림의 주소, 실린 글의 주소와 제목.
#[derive(Debug, PartialEq)]
struct Hit {
    pic: String,
    source: String,
    title: String,
}

/// 그림 하나를 받아 내용으로 이름 지어 둔다.
pub fn fetch(web: &Web, url: &str, source: String, title: String) -> Option<Pic> {
    let got = web.get(url, &PICTURE).ok()?;
    let (ext, size) = super::measured(&got.body)?;
    let path = conf::attach_dir().join("웹사진").join(format!("{}.{ext}", sha256_hex(&got.body)));
    write_file(&path, &got.body).map_err(|e| note!("웹 사진을 저장하지 못했어요: {e}")).ok()?;
    Some(Pic { path, source, title, size })
}

/// 사진 후보, 찾은 차례대로. wiki 면 위키의 사진을 앞에 둔다. skip 은 앞에서 이미 본 수.
pub fn candidates(web: &Web, subject: &str, most: usize, skip: usize, wiki: bool) -> Vec<Pic> {
    let (page, one) = (web.within(PAGE), web.within(ONE));
    let mut out: Vec<Pic> = vec![];
    std::thread::scope(|on| {
        let known = wiki.then(|| on.spawn(|| known(&one, subject)));
        let got = page.get(&page_of(subject), &TEXT).map(|g| results(&String::from_utf8_lossy(&g.body))).unwrap_or_default();
        let known = known.and_then(|k| k.join().ok()).unwrap_or_default();
        let hits = known.into_iter().chain(got.into_iter().skip(skip).take(most));
        let asked: Vec<_> = hits.map(|h| (h, &one)).map(|(h, web)| on.spawn(move || fetch(web, &h.pic, h.source, h.title))).collect();
        for pic in asked.into_iter().filter_map(|a| a.join().ok()?) {
            if pic.size.0.min(pic.size.1) >= LEAST && out.iter().all(|p| p.path != pic.path) {
                out.push(pic);
            }
        }
    });
    out
}

/// 위키백과 문서에 걸린 대표 그림과, 위키미디어에 이름을 달아 올린 사진. 무엇을 찍은 것인지가 검색 결과보다 분명하다.
fn known(web: &Web, subject: &str) -> Vec<Hit> {
    let ask = |host: &str, more: &str| {
        let url = format!("https://{host}/w/api.php?action=query&format=json&generator=search&gsrsearch={}&{more}", url_part(subject));
        let got = web.get(&url, &TEXT).map(|g| parse(&String::from_utf8_lossy(&g.body))).unwrap_or_default();
        let mut pages: Vec<Value> = got["query"]["pages"].as_object().into_iter().flat_map(|o| o.values().cloned()).collect();
        pages.sort_by_key(|p| int(&p["index"]));
        pages
    };
    let lead = "gsrlimit=1&prop=pageimages%7Cinfo&inprop=url&piprop=thumbnail&pithumbsize=640";
    let named = "gsrlimit=5&gsrnamespace=6&prop=imageinfo&iiprop=url%7Cmime&iiurlwidth=640";
    let (lead, named) = std::thread::scope(|on| {
        let lead = on.spawn(|| ask("ko.wikipedia.org", lead));
        let named = ask("commons.wikimedia.org", named);
        (lead.join().unwrap_or_default(), named)
    });
    let hit = |pic: &Value, source: &Value, title: String| {
        let source = st(source).replace('(', "%28").replace(')', "%29"); // 괄호가 든 주소는 눌러 여는 글을 깨뜨린다
        (WIKI.is_match(st(pic)) && SOURCE.is_match(&source)).then(|| Hit { pic: st(pic).into(), source, title })
    };
    let lead = lead.iter().filter_map(|p| hit(&p["thumbnail"]["source"], &p["fullurl"], format!("위키백과 '{}' 문서의 대표 사진", st(&p["title"]))));
    let photo = |i: &Value| ["image/jpeg", "image/png"].contains(&st(&i["mime"]));
    let named = named.iter().map(|p| (&p["imageinfo"][0], KIND.replace_all(st(&p["title"]), ""))).filter(|(i, _)| photo(i));
    lead.chain(named.filter_map(|(i, name)| hit(&i["thumburl"], &i["descriptionurl"], format!("위키미디어 사진 '{}'", head(&name, 80))))).collect()
}

/// 대상마다 most 장까지, 모두 해서 SHOWN 장까지 찾아 고른 것만 붙인다. 맞는 것이 없거나 볼 수 없었던 대상은 그렇다고 알리고 검색 쪽으로 이어 둔다.
pub fn gather(web: &Web, subjects: &[String], most: usize, choose: Choose) -> Found {
    let subjects = &subjects[..subjects.len().min(SHOWN)];
    let count = subjects.len().max(1);
    let most = most.min(SHOWN / count).max(1);
    let some = 5.max(14 - 2 * count); // 대상 하나에 견줘 보는 수
    let look = |skip: usize| -> Vec<Group> {
        let wiki = skip == 0 && count < 3; // 위키는 한꺼번에 여럿을 물으면 막는다
        std::thread::scope(|on| {
            let asked: Vec<_> = subjects.iter().map(|s| on.spawn(move || candidates(web, s, some, skip, wiki))).collect();
            let rows = asked.into_iter().map(|a| a.join().unwrap_or_default());
            subjects.iter().zip(rows).map(|(s, rows)| Group { name: called(s), most, rows }).collect()
        })
    };
    let mut groups = look(0);
    let mut picked = choose(&groups);
    // 앞쪽 결과가 모두 엉뚱하면 그다음 것까지 한 번 더 본다
    if picked.as_ref().is_some_and(|p| p.iter().all(Vec::is_empty)) {
        groups = look(some);
        if groups.iter().any(|g| !g.rows.is_empty()) {
            picked = choose(&groups);
        }
    }
    told(subjects, groups, picked)
}

fn called(subject: &str) -> String {
    Some(CALLED.replace(subject, "").into_owned()).filter(|s| !s.is_empty()).unwrap_or(subject.into())
}

/// 고른 것을 답에 적을 말과 붙일 그림으로.
fn told(subjects: &[String], groups: Vec<Group>, picked: Option<Vec<Vec<usize>>>) -> Found {
    let blind = picked.is_none() && groups.iter().any(|g| !g.rows.is_empty());
    let mut picked = picked.unwrap_or_default().into_iter();
    let (mut files, mut from, mut none): (Vec<File>, Vec<(String, String)>, Vec<String>) = Default::default();
    for (subject, group) in subjects.iter().zip(groups) {
        let before = files.len();
        let mut rows: Vec<Option<Pic>> = group.rows.into_iter().map(Some).collect();
        for i in picked.next().unwrap_or_default() {
            let Some(pic) = rows.get_mut(i).and_then(Option::take).filter(|p| files.iter().all(|f| f.path != p.path)) else { continue };
            from.push((group.name.clone(), pic.source));
            let name = format!("{}-{}.{}", group.name, files.len() - before + 1, ext(&pic.path));
            files.push(File { path: pic.path, name, caption: group.name.clone(), about: pic.title });
        }
        if files.len() == before {
            none.push(format!("[{}]({})", group.name, page_of(subject)));
        }
    }
    let mut say = vec![];
    if let ([_], [(name, _), ..]) = (subjects, &from[..]) {
        let links: Vec<String> = from.iter().enumerate().map(|(i, (_, url))| format!("[출처 {}]({url})", i + 1)).collect();
        say.push(format!("{name} 사진 {}장이에요. {}", files.len(), links.join(" · ")));
    } else if !from.is_empty() {
        from.dedup_by(|b, a| a.0 == b.0);
        say.push(format!("사진 출처: {}", from.iter().map(|(name, url)| format!("[{name}]({url})")).collect::<Vec<_>>().join(" · ")));
    }
    if !none.is_empty() {
        let why = if blind {
            "지금은 사진을 직접 보고 확인할 수 없어서 붙이지 않았어요"
        } else {
            "맞는 사진을 찾지 못해서 붙이지 않았어요"
        };
        say.push(format!("{why}. 검색 결과로 이어 뒀어요: {}", none.join(" · ")));
    }
    Found { say: say.join("\n\n"), files }
}

/// 검색 쪽에 적힌 그림들. 같은 그림은 한 번만.
fn results(page: &str) -> Vec<Hit> {
    let mut out: Vec<Hit> = vec![];
    for card in CARD.split(page).skip(1) {
        let top = card.split("thumbnail:").next().unwrap_or("");
        let value = |rx: &Regex| rx.captures(top).map(|c| html::words(st(&parse(&c[1])))).unwrap_or_default();
        let (thumb, source) = (value(&PICTURE_AT), value(&PAGE_AT));
        // 대화의 글에서는 https 만 열린다. 블로그의 옛 주소는 같은 글로 이어진다
        let source = if source.starts_with("http://blog.naver.com/") { source.replacen("http:", "https:", 1) } else { source };
        if !THUMB.is_match(&thumb) || source.len() > 600 || !SOURCE.is_match(&source) {
            continue;
        }
        let wide = WIDE.captures_iter(card).max_by_key(|c| c[1].parse::<u32>().unwrap_or(0));
        let pic = wide.map_or(thumb, |c| c[0].into());
        if out.iter().all(|h| h.pic != pic) && out.iter().filter(|h| h.source == source).count() < PER_PAGE {
            out.push(Hit { pic, source, title: head(&value(&TITLE_AT), 90) });
        }
    }
    out
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    #[test]
    fn private_words_never_go_out() {
        let go = |name: &str| subject(name, "우리반학생사진보여줘레서판다계약서파일");
        assert_eq!((go("레서판다"), go("레서판다 김민수")), (Some("레서판다".into()), Some("레서판다".into())));
        assert_eq!((go("김민수"), go("우리반 학생"), go("계약서 파일")), (None, None, Some("계약서".into())));
    }

    #[test]
    fn a_result_needs_a_small_picture_and_a_safe_page() {
        let card = |url: &str, doc: &str| format!(r#"{{ndid64:"1",url:"{url}",docurl:"{doc}",org_title:"봄  <b>글</b>",thumbnail:"x",url:"https://no"}}"#);
        let (good, old) = ("https://search3.daumcdn.net/argon/320x320_85_c/AbC-1", "https://search3.kakaocdn.net/argon/130x130_85_c/AbC-1");
        let wide = |n: usize| format!("https://search3.daumcdn.net/argon/{n}x0_85_wr/AbC-1");
        let page = [
            card(good, "http://blog.naver.com/a/1").replace("\"x\"", &format!("{:?},big:{:?}", wide(300), wide(1200))),
            card(good, "https://a.kr/2"),
            card(good, "https://a.kr/2"),
            card(old, "https://a.kr/3"),
            card("https://evil.kr/x", "https://a.kr/4"),
            card("https://search1.daumcdn.net/argon/a/b", "https://a.kr/(5)"),
        ]
        .concat();
        let hit = |pic: &str, source: &str| Hit { pic: pic.into(), source: source.into(), title: "봄 글".into() };
        assert_eq!(results(&page), [hit(&wide(1200), "https://blog.naver.com/a/1"), hit(good, "https://a.kr/2"), hit(old, "https://a.kr/3")]);
        let many: String = (0..3).map(|n| card(&format!("https://search1.daumcdn.net/argon/a/{n}"), "https://a.kr/1")).collect();
        assert_eq!(results(&many).len(), PER_PAGE, "글 하나에서는 두 장까지");
    }

    pub fn group(name: &str, n: usize) -> Group {
        let pic =
            |i| Pic { path: format!("/{name}{i}.png").into(), source: format!("https://a.kr/{name}{i}"), title: format!("{name} 글 {i}"), size: (640, 480) };
        Group { name: name.into(), most: 2, rows: (0..n).map(pic).collect() }
    }

    #[test]
    fn only_the_chosen_ones_are_told_with_where_they_are_from() {
        let names = |list: &[&str]| list.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let one = told(&names(&["달새 사진"]), vec![group("달새", 4)], Some(vec![vec![2, 0, 9]]));
        assert_eq!(one.say, "달새 사진 2장이에요. [출처 1](https://a.kr/달새2) · [출처 2](https://a.kr/달새0)");
        assert_eq!((one.files[1].name.as_str(), one.files[1].caption.as_str(), one.files[1].about.as_str()), ("달새-2.png", "달새", "달새 글 0"));
        let two = told(&names(&["달새", "별새"]), vec![group("달새", 2), group("별새", 2)], Some(vec![vec![0, 1], vec![]]));
        assert!(
            two.say.starts_with(
                "사진 출처: [달새](https://a.kr/달새0)\n\n맞는 사진을 찾지 못해서 붙이지 않았어요. 검색 결과로 이어 뒀어요: [별새](https://search."
            ),
            "{}",
            two.say
        );
        assert!(told(&names(&["달새"]), vec![group("달새", 2)], None).say.starts_with("지금은 사진을 직접 보고 확인할 수 없어서"));
        assert!(told(&names(&["달새"]), vec![group("달새", 0)], None).say.starts_with("맞는 사진을 찾지 못해서"));
        assert_eq!((called("달새 사진"), called("사진")), ("달새".into(), "사진".into()));
    }
}
