//! 인터넷의 사진(server/webphotos.py). 공개 이미지 검색 결과의 작은 그림만 받아 답 아래에 띄우고, 어디 것인지 함께 적는다.
use super::html;
use super::net::{Web, PICTURE, TEXT};
use crate::conf;
use crate::prelude::*;
use regex::Regex;
use std::path::PathBuf;
use std::sync::LazyLock;
use std::time::{Duration, Instant};

const WAIT: Duration = Duration::from_secs(10);
/// 받지 못하는 그림이 있어도 몇 장 더 해 본다
const SPARE: usize = 4;
/// 카드에 붙일 그림의 짧은 쪽은 이만큼은 된다
const LEAST: u32 = 240;
/// 검색 결과의 그림 주소에서 크기를 적는 자리와, 카드에 맞는 크기
const BIG: &str = "/argon/656x0_80_wr/";
/// 답 하나에 붙이는 그림
pub const SHOWN: usize = 6;

macro_rules! rx {
    ($($name:ident = $pat:expr;)*) => { $(static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new($pat).unwrap());)* };
}

rx! {
    CARD = r"\bndid64\s*:";
    THUMB = r"^https://search[0-9]+\.(?:daum|kakao)cdn\.net/argon/[a-zA-Z0-9_]+/[a-zA-Z0-9_-]+$";
    SIZED = r"/argon/[^/]+/";
    PICTURE_AT = r#"\burl\s*:\s*("(?:[^"\\]|\\.)*")"#;
    PAGE_AT = r#"\bdocurl\s*:\s*("(?:[^"\\]|\\.)*")"#;
    // 눌러 여는 글이 되므로 글의 표시를 깨뜨릴 글자가 든 주소는 쓰지 않는다
    SOURCE = r#"^https://[\w.-]+/[^\s<>()"'\[\]\\]*$"#;
    ODD = r"[^\w ·'-]+";
    NAME = r"^\w[\w ·'-]{0,59}$";
    // 사람과 자기 것을 가리키는 말. 검색으로 내보내지 않는다
    PRIVATE = r"(?i)(?:^|\s)(?:내|제|제가|내가|우리|저희|나|맥|폰|아이폰|최근|어제|오늘|지난주|이번\s*주|이|저|방금|지난|그때|전에|핸드폰|휴대폰|컴퓨터|Mac|PC)(?:\s|에|의|가|서|$)|보관함|갤러리|앨범|드라이브|카톡|저장|찍[은었어]|받[은았]|나온\s*사진|스크린\s*샷|캡[처쳐]|첨부|학생|학번|학교|우리반|가족|친구|선생님|주소|연락처|전화|비밀|비번|암호|개인|비공개|증명|여권|신분|[0-9]{5}|공유|보내|편집|올려|그리고|말고|직접|그려|보여\s*준|아까\s*본|결과|작업|이전|화면|보관|기록|우리|엄마|아빠|동생|아들|딸|얼굴|학년|[0-9]반|어제|메일|카메라|로컬|방금|내가|내꺼";
    FILES = r"(?i)파일|문서|자료|폴더|안내서|보고서|계획서|설명서|한글|hwp|pdf|엑셀|ppt|다운로드|효과음|음성|녹음|오디오|\b(?:mp3|wav|m4a|mp4|mov)\b|https?://|로그|서버";
}

/// 찾은 것: 답에 적을 말과 받아 둔 그림(자리, 설명).
pub struct Found {
    pub say: String,
    pub files: Vec<(PathBuf, String)>,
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

/// 받아 둔 그림 하나와 그 그림이 있는 글.
pub struct Pic {
    pub path: PathBuf,
    pub source: String,
    size: (u32, u32),
}

impl Pic {
    /// 너비 나누기 높이
    pub fn ratio(&self) -> f64 {
        self.size.0 as f64 / self.size.1.max(1) as f64
    }
}

/// 그림 하나를 받아 내용으로 이름 지어 둔다.
pub fn fetch(web: &Web, url: &str, source: String) -> Option<Pic> {
    let got = web.get(url, &PICTURE).ok()?;
    let (ext, size) = super::measured(&got.body)?;
    let path = conf::attach_dir().join("웹사진").join(format!("{}.{ext}", sha256_hex(&got.body)));
    write_file(&path, &got.body).map_err(|e| note!("웹 사진을 저장하지 못했어요: {e}")).ok()?;
    Some(Pic { path, source, size })
}

/// 카드에 크게 붙일 사진 후보, 찾은 차례대로.
pub fn candidates(web: &Web, subject: &str, most: usize) -> Vec<Pic> {
    let got = web.get(&page_of(subject), &TEXT).map(|g| results(&String::from_utf8_lossy(&g.body))).unwrap_or_default();
    std::thread::scope(|on| {
        let big = |(thumb, source): (String, String)| on.spawn(move || fetch(web, &SIZED.replace(&thumb, BIG), source));
        let asked: Vec<_> = got.into_iter().take(most).map(big).collect();
        asked.into_iter().filter_map(|a| a.join().ok()?).filter(|p| p.size.0.min(p.size.1) >= LEAST).collect()
    })
}

/// 대상 하나의 그림들과 그 그림이 있는 글.
fn pictures(web: &Web, subject: &str, most: usize) -> Vec<(PathBuf, String)> {
    let end = Instant::now() + WAIT;
    let mut out: Vec<(PathBuf, String)> = vec![];
    let got = web.get(&page_of(subject), &TEXT).map(|g| results(&String::from_utf8_lossy(&g.body))).unwrap_or_default();
    for (thumb, source) in got.into_iter().take(most + SPARE) {
        if out.len() >= most || Instant::now() >= end {
            break;
        }
        if let Some(pic) = fetch(web, &thumb, source).filter(|p| out.iter().all(|(path, _)| *path != p.path)) {
            out.push((pic.path, pic.source));
        }
    }
    out
}

/// 대상마다 most 장까지, 모두 해서 SHOWN 장까지 한꺼번에 찾는다. 찾지 못한 대상은 검색 쪽으로 이어 둔다.
pub fn search(web: &Web, subjects: &[String], most: usize) -> Found {
    let subjects = &subjects[..subjects.len().min(SHOWN)];
    if let [one] = subjects {
        return alone(one, pictures(web, one, most));
    }
    let each = most.min(SHOWN / subjects.len().max(1)).max(1);
    let got: Vec<_> = std::thread::scope(|on| {
        let asked: Vec<_> = subjects.iter().map(|s| on.spawn(move || pictures(web, s, each))).collect();
        asked.into_iter().map(|a| a.join().unwrap_or_default()).collect()
    });
    let (mut files, mut from, mut none): (Vec<(PathBuf, String)>, Vec<String>, Vec<String>) = Default::default();
    for (subject, mut pics) in subjects.iter().zip(got) {
        pics.retain(|(path, _)| files.iter().all(|(p, _)| p != path));
        match pics.first() {
            Some((_, source)) => from.push(format!("[{subject}]({source})")),
            None => none.push(format!("[{subject}]({})", page_of(subject))),
        }
        files.extend(pics.into_iter().map(|(path, _)| (path, subject.clone())));
    }
    let say = [("사진 출처", from), ("사진을 찾지 못한 것은 검색 결과로 이어 뒀어요", none)];
    let say = say.into_iter().filter(|(_, list)| !list.is_empty()).map(|(what, list)| format!("{what}: {}", list.join(" · ")));
    Found { say: say.collect::<Vec<_>>().join("\n\n"), files }
}

fn alone(subject: &str, pics: Vec<(PathBuf, String)>) -> Found {
    if pics.is_empty() {
        return Found { say: format!("지금은 사진을 불러오지 못했어요. [이미지 검색 결과]({})", page_of(subject)), files: vec![] };
    }
    let from = pics.iter().enumerate().map(|(i, (_, url))| format!("[출처 {}]({url})", i + 1)).collect::<Vec<_>>().join(" · ");
    let say = format!("{subject} 사진 {}장이에요. {from}", pics.len());
    Found { say, files: pics.into_iter().enumerate().map(|(i, (path, _))| (path, format!("{subject} {}", i + 1))).collect() }
}

/// 검색 쪽에 적힌 (작은 그림, 그 그림이 있는 글). 같은 그림은 한 번만.
fn results(page: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = vec![];
    for card in CARD.split(page).skip(1) {
        let card = card.split("thumbnail:").next().unwrap_or("");
        let value = |rx: &Regex| rx.captures(card).map(|c| html::words(st(&parse(&c[1])))).unwrap_or_default();
        let (thumb, source) = (value(&PICTURE_AT), value(&PAGE_AT));
        // 대화의 글에서는 https 만 열린다. 블로그의 옛 주소는 같은 글로 이어진다
        let source = if source.starts_with("http://blog.naver.com/") { source.replacen("http:", "https:", 1) } else { source };
        if THUMB.is_match(&thumb) && source.len() <= 600 && SOURCE.is_match(&source) && !out.iter().any(|(t, _)| *t == thumb) {
            out.push((thumb, source));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn private_words_never_go_out() {
        let go = |name: &str| subject(name, "우리반학생사진보여줘레서판다계약서파일");
        assert_eq!((go("레서판다"), go("레서판다 김민수")), (Some("레서판다".into()), Some("레서판다".into())));
        assert_eq!((go("김민수"), go("우리반 학생"), go("계약서 파일")), (None, None, Some("계약서".into())));
    }

    #[test]
    fn a_result_needs_a_small_picture_and_a_safe_page() {
        let card = |url: &str, doc: &str| format!(r#"{{ndid64:"1",url:"{url}",docurl:"{doc}",thumbnail:"x",url:"https://no"}}"#);
        let (good, old) = ("https://search3.daumcdn.net/argon/320x320_85_c/AbC-1", "https://search3.kakaocdn.net/argon/130x130_85_c/AbC-1");
        let page = [
            card(good, "http://blog.naver.com/a/1"),
            card(good, "https://a.kr/2"),
            card(old, "https://a.kr/3"),
            card("https://evil.kr/x", "https://a.kr/4"),
            card("https://search1.daumcdn.net/argon/a/b", "https://a.kr/(5)"),
        ]
        .concat();
        assert_eq!(results(&page), [(good.into(), "https://blog.naver.com/a/1".into()), (old.into(), "https://a.kr/3".into())]);
    }
}
