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

macro_rules! rx {
    ($($name:ident = $pat:expr;)*) => { $(static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new($pat).unwrap());)* };
}

rx! {
    CARD = r"\bndid64\s*:";
    THUMB = r"^https://search[0-9]+\.(?:daum|kakao)cdn\.net/argon/[a-zA-Z0-9_]+/[a-zA-Z0-9_-]+$";
    PICTURE_AT = r#"\burl\s*:\s*("(?:[^"\\]|\\.)*")"#;
    PAGE_AT = r#"\bdocurl\s*:\s*("(?:[^"\\]|\\.)*")"#;
    // 눌러 여는 글이 되므로 글의 표시를 깨뜨릴 글자가 든 주소는 쓰지 않는다
    SOURCE = r#"^https://[\w.-]+/[^\s<>()"'\[\]\\]*$"#;
    NAME = r"^\w[\w ·'-]{0,59}$";
    // 사람과 자기 것을 가리키는 말. 검색으로 내보내지 않는다
    PRIVATE = r"(?i)(?:^|\s)(?:내|제|제가|내가|우리|저희|나|맥|폰|아이폰|최근|어제|오늘|지난주|이번\s*주|이|저|방금|지난|그때|전에|핸드폰|휴대폰|컴퓨터|Mac|PC)(?:\s|에|의|가|서|$)|보관함|갤러리|앨범|드라이브|카톡|저장|찍[은었어]|받[은았]|나온\s*사진|스크린\s*샷|캡[처쳐]|첨부|학생|학번|학교|우리반|가족|친구|선생님|주소|연락처|전화|비밀|비번|암호|개인|비공개|증명|여권|신분|[0-9]{5}|공유|보내|편집|올려|그리고|말고|직접|그려|보여\s*준|아까\s*본|결과|작업|이전|화면|보관|기록|우리|엄마|아빠|동생|아들|딸|얼굴|학년|[0-9]반|어제|메일|카메라|로컬|방금|내가|내꺼";
    FILES = r"(?i)파일|문서|자료|폴더|안내서|보고서|계획서|설명서|한글|hwp|pdf|엑셀|ppt|다운로드|효과음|음성|녹음|오디오|\b(?:mp3|wav|m4a|mp4|mov)\b|https?://|로그|서버";
}

/// 찾은 것: 답에 적을 말과 받아 둔 그림(자리, 이름).
pub struct Found {
    pub say: String,
    pub files: Vec<(PathBuf, String)>,
}

/// 인터넷에 보낼 검색어: 대상 이름 가운데 사람이 직접 말한 낱말만. 기억이나 파일에서 온 이름은 내보내지 않는다.
pub fn subject(s: &Store, said: &str, name: &str) -> Option<String> {
    let before = s.q("SELECT text FROM talk WHERE role='me' ORDER BY id DESC LIMIT 8", []);
    let all: String = std::iter::once(said).chain(before.iter().map(|r| r.s("text"))).flat_map(str::split_whitespace).collect::<String>().to_lowercase();
    let words = name.split_whitespace().filter(|w| all.contains(&w.to_lowercase())).collect::<Vec<_>>().join(" ");
    (NAME.is_match(&words) && !PRIVATE.is_match(&words) && !FILES.is_match(&words)).then_some(words)
}

pub fn search(web: &Web, subject: &str, most: usize) -> Found {
    let page = format!("https://search.daum.net/search?w=img&q={}", url_part(subject));
    let end = Instant::now() + WAIT;
    let (mut files, mut from): (Vec<(PathBuf, String)>, Vec<String>) = (vec![], vec![]);
    let got = web.get(&page, &TEXT).map(|g| results(&String::from_utf8_lossy(&g.body))).unwrap_or_default();
    for (thumb, source) in got.into_iter().take(most + SPARE) {
        if files.len() >= most || Instant::now() >= end {
            break;
        }
        let Ok(got) = web.get(&thumb, &PICTURE) else { continue };
        let Some(ext) = super::picture(&got.body) else { continue };
        let path = conf::attach_dir().join("웹사진").join(format!("{}.{ext}", sha256_hex(&got.body)));
        if files.iter().any(|(p, _)| *p == path) {
            continue;
        }
        if let Err(e) = write_file(&path, &got.body) {
            note!("웹 사진을 저장하지 못했어요: {e}");
            break;
        }
        files.push((path, format!("{subject} {}", files.len() + 1)));
        from.push(format!("[출처 {}]({source})", from.len() + 1));
    }
    let say = if files.is_empty() {
        format!("지금은 사진을 불러오지 못했어요. [이미지 검색 결과]({page})")
    } else {
        format!("{subject} 사진 {}장이에요. {}", files.len(), from.join(" · "))
    };
    Found { say, files }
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
    use crate::store::memory_store;

    #[test]
    fn only_words_the_person_said_go_out() {
        let s = memory_store();
        s.add_talk("me", "판다 알아?", true, json!({}));
        let go = |name: &str| subject(&s, "레서판다 사진 보여 줘", name);
        assert_eq!(go("레서판다"), Some("레서판다".into()));
        assert_eq!(go("판다 김민수"), Some("판다".into()), "사람이 말하지 않은 이름은 뺀다");
        assert_eq!(go("김민수"), None);
        assert_eq!(subject(&s, "우리반 학생 사진 보여 줘", "우리반 학생"), None);
        assert_eq!(subject(&s, "계약서 파일 보여 줘", "계약서 파일"), None);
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
