//! 설명 없이 던진 주소나 파일(server/dropin.py). 무엇을 바라는지 되묻지 않고 열어 보고 바로 답하게, 이번 말에만 안내(prompts/drop.md)를 붙인다.
use super::ATT_MARK;
use crate::prelude::*;
use crate::prompts;
use crate::reading::{self, link};
use regex::Regex;
use std::sync::LazyLock;

const MOST: usize = 6;
/// 글 없이 파일만 보냈을 때 받는 쪽이 넣는 말
const NO_WORDS: &str = "첨부한 것을 보고 알아서 처리해 줘.";

macro_rules! rx {
    ($($name:ident = $pat:expr;)*) => { $(static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new($pat).unwrap());)* };
}

rx! {
    URL = r#"(?i)https?://[^\s<>"'`]+"#;
    VIDEO = r"(?i)(?:youtube\.com/(?:watch\?|shorts/|live/|embed/|v/)|youtu\.be/)";
    DRIVE = r"(?i)docs\.google\.com/(?:document|spreadsheets|presentation)|drive\.google\.com/";
    FILE = r"^- (사진|음성|문서|영상): (.+)$";
    // 던지며 붙이는 말: "이 영상 좀 봐 줘", "요약", "뭐야?"
    FILL = r"(?i)[\x{1F300}-\x{1FAFF}\x{2600}-\x{27BF}\x{FE0F}]|이\s*(?:영상|동영상|링크|주소|글|기사|파일|문서|사진|그림|사이트|페이지|자료|논문|음성|녹음)|이거|이것|이건|요거|여기|좀|한\s*번|빨리|그냥|대충|간단히|짧게|(?:봐|읽어|확인해|요약해|정리해|알려|설명해|들어)\s*(?:줘|주세요|줄래|봐)?|보고|확인|요약|정리|내용|뭐야|뭔지|뭐임|뭔가요|어때|어떤지|참고|부탁해?|해\s*줘|줘|은|는|을|를|이|가|도|만|의";
    MARKS = r#"[\s.,!?~…:;·"'()\[\]-]+"#;
    ASKED = r"만들|작성|써\s*(?:줘|주|서)|쓰기|기획|구현|적용|고쳐|수정|저장|보내|올려|옮겨|번역|계획서|보고서|파일로|표로|비교|조사|찾아|검색|왜|어떻게|언제|누가|얼마|몇";
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Video,
    Media,
    Web,
    Drive,
    /// plop 이 먼저 읽어 두는 곳
    Post(link::Kind),
    Pdf,
    Doc,
    Picture,
    Audio,
}

impl Kind {
    fn of_url(u: &str) -> Kind {
        let path = u.split(['?', '#']).next().unwrap_or("").to_lowercase();
        let ends = |of: &[&str]| of.iter().any(|e| path.ends_with(e));
        let place = link::Kind::of(u);
        match () {
            _ if reading::reads(place) => Kind::Post(place),
            _ if VIDEO.is_match(u) => Kind::Video,
            _ if ends(&[".pdf"]) => Kind::Pdf,
            _ if ends(&[".png", ".jpg", ".jpeg", ".webp", ".gif", ".heic"]) => Kind::Picture,
            _ if ends(&[".mp4", ".mov", ".webm", ".m4v", ".mp3", ".m4a", ".wav", ".ogg"]) => Kind::Media,
            _ if DRIVE.is_match(u) => Kind::Drive,
            _ => Kind::Web,
        }
    }

    fn of_file(name: &str) -> Kind {
        match name {
            "사진" => Kind::Picture,
            "음성" => Kind::Audio,
            "영상" => Kind::Media,
            _ => Kind::Doc,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Kind::Video => "유튜브 영상",
            Kind::Media => "영상·음성",
            Kind::Web => "웹 글",
            Kind::Drive => "구글 문서",
            Kind::Post(of) => of.label(),
            Kind::Pdf => "PDF 문서",
            Kind::Doc => "문서",
            Kind::Picture => "사진",
            Kind::Audio => "음성",
        }
    }

    /// 열어 보는 법과, 답의 셋째 자리에 적을 것.
    fn how(self) -> &'static str {
        match self {
            Kind::Video | Kind::Media => {
                "소리와 화면을 직접 받을 수 있으면 직접 보고 답하고, 셋째 자리에는 눈여겨볼 대목 두세 곳을 `분:초 무엇` 으로 적는다. \
                 직접 받을 수 없으면 그 주소의 제목·설명 글·자막을 읽을 수 있는 만큼만 읽고, 첫 줄에 \"영상을 직접 보지는 못했고 설명 글만 읽었어요\"라고 밝힌다. \
                 영상 안의 내용을 짐작해 적지 않는다."
            }
            Kind::Web | Kind::Drive | Kind::Post(_) => {
                "그 주소를 직접 열어 읽는다. 셋째 자리에는 글이 내세우는 근거나 숫자 한두 가지를 적는다. 열리지 않으면(로그인, 막힘) 그렇게 밝힌다."
            }
            Kind::Pdf | Kind::Doc => {
                "직접 열어 읽는다. 셋째 자리에는 해야 할 일(기한, 금액, 낼 것, 연락할 곳)이 있으면 그것을, 없으면 결론을 적는다."
            }
            Kind::Picture => {
                "파일을 열어 직접 본다. 화면을 찍은 것이면 무슨 화면인지와 거기 적힌 중요한 글자를 그대로 옮기고, 사진이면 무엇이 찍혔는지 말한다. \
                 셋째 자리에는 눈에 띄는 점 한두 가지."
            }
            Kind::Audio => {
                "받아쓴 글이 있으면 그것으로 답한다. 없고 직접 들을 수도 없으면 듣지 못했다고 밝힌다. 셋째 자리에는 정해진 것·할 일을 적는다."
            }
        }
    }

    fn uses(self) -> &'static [&'static str] {
        match self {
            Kind::Video | Kind::Media => &["web", "hear", "see"],
            Kind::Web | Kind::Drive => &["web"],
            Kind::Pdf | Kind::Doc => &["long"],
            Kind::Picture | Kind::Post(_) => &["see"],
            Kind::Audio => &["hear"],
        }
    }
}

/// 던진 것들과 함께 적은 말.
pub(super) struct Thrown {
    items: Vec<(Kind, String)>,
    say: String,
}

/// 주소나 파일뿐인 말이면 그것들. 한마디라도 시킨 것("배경 지워 줘")이 있으면 던진 것이 아니다.
pub(super) fn look(text: &str) -> Option<Thrown> {
    let (body, files) = text.split_once(ATT_MARK).unwrap_or((text, ""));
    let mut items: Vec<(Kind, String)> = vec![];
    let urls = URL.find_iter(body).map(|m| m.as_str().trim_end_matches(['.', ',', ';', ':', '!', '?', ')', ']', '}', '>', '。', '，', '、']));
    let files = files.lines().filter_map(|l| FILE.captures(l)).map(|c| (Kind::of_file(&c[1]), c[2].trim().to_string()));
    for it in urls.map(|u| (Kind::of_url(u), u.to_string())).chain(files) {
        if !items.contains(&it) {
            items.push(it);
        }
    }
    items.truncate(MOST);
    let say = one_line(&URL.replace_all(body, " "));
    let say = if say == NO_WORDS { String::new() } else { say };
    let left = MARKS.replace_all(&FILL.replace_all(&say, " "), "").into_owned();
    (!items.is_empty() && left.is_empty() && !ASKED.is_match(&say)).then_some(Thrown { items, say })
}

/// 말에 든 첫 주소와, 영상 주소가 들었는지.
pub(super) fn link(text: &str) -> (Option<&str>, bool) {
    let body = text.split(ATT_MARK).next().unwrap_or("");
    (URL.find(body).map(|m| m.as_str()), VIDEO.is_match(body))
}

impl Thrown {
    /// AI 를 고를 때 볼 필요한 것(route 의 uses).
    pub fn uses(&self) -> String {
        let mut all: Vec<&str> = self.items.iter().flat_map(|(k, _)| k.uses()).copied().collect();
        all.sort_unstable();
        all.dedup();
        all.join(",")
    }

    /// 여는 데 걸리는 시간까지 넉넉히(초).
    pub fn limit(&self) -> u64 {
        if self.items.iter().any(|(k, _)| matches!(k, Kind::Video | Kind::Media)) {
            420
        } else {
            240
        }
    }

    /// 답할 AI 에게 줄 안내. ahead 는 주소를 plop 이 먼저 읽어 준 말(없으면 그 AI 가 스스로 연다).
    pub fn guide(&self, ahead: impl Fn(&str) -> Option<String>) -> String {
        let how = |k: &Kind, at: &str| matches!(k, Kind::Post(_) | Kind::Video).then(|| ahead(at)).flatten().unwrap_or_else(|| k.how().into());
        let list = self.items.iter().enumerate().map(|(n, (k, at))| format!("{}. {}: {at}\n   {}", n + 1, k.name(), how(k, at)));
        let say = if self.say.is_empty() {
            "함께 적은 말은 없다.".into()
        } else {
            format!("함께 적은 말: \"{}\" (이 말에 맞춰 답의 무게를 둔다)", self.say)
        };
        let many = if self.items.len() > 1 {
            "여러 개를 던졌으니 하나씩 번호를 붙여 같은 틀로 짧게 답하고, 서로 이어지는 점이 있으면 끝에 한 줄 덧붙인다."
        } else {
            ""
        };
        let fills = [("{items}", list.collect::<Vec<_>>().join("\n")), ("{say}", say), ("{many}", many.into()), ("{programs}", String::new())];
        fills.iter().fold(prompts::read("drop.md"), |t, (k, v)| t.replace(k, v)).trim().into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_thrown_thing_gets_the_guide() {
        let kinds = |t: &str| look(t).map(|d| d.items.iter().map(|i| i.0).collect::<Vec<_>>());
        assert_eq!(kinds("https://youtu.be/abcdefghijk?si=1"), Some(vec![Kind::Video]));
        assert_eq!(kinds("이 글 좀 요약해 줘 https://a.kr/x.pdf, https://a.kr/y"), Some(vec![Kind::Pdf, Kind::Web]));
        assert_eq!(
            kinds(&format!("{NO_WORDS}{ATT_MARK}- 사진: C:\\a\\1.png\n- 문서: C:\\a\\2.docx\n  뽑은 글: C:\\a\\2.docx.txt")),
            Some(vec![Kind::Picture, Kind::Doc])
        );
        assert_eq!(kinds("https://a.kr/x 표로 만들어 줘"), None);
        assert_eq!(kinds("https://a.kr/x 배경 지워 줘"), None);
        assert_eq!(kinds("고래는 왜 물을 뿜어?"), None);
    }

    #[test]
    fn what_plop_read_ahead_takes_the_place_of_the_how() {
        let d = look("https://www.instagram.com/p/AbCdEfGh1/?igsh=x 이거 봐 줘").unwrap();
        assert_eq!((d.items[0].0, d.uses().as_str()), (Kind::Post(link::Kind::Instagram), "see"));
        let g = d.guide(|at| at.contains("AbCdEfGh1").then(|| "미리 읽은 글".into()));
        assert!(g.contains("1. 인스타그램: https://www.instagram.com/p/AbCdEfGh1/?igsh=x\n   미리 읽은 글"), "{g}");
    }

    #[test]
    fn the_guide_names_each_thing() {
        let d = look("https://youtu.be/abcdefghijk https://a.kr/y 이거 뭐야?").unwrap();
        let g = d.guide(|_| None);
        assert!(
            g.contains("1. 유튜브 영상: https://youtu.be/abcdefghijk") && g.contains("2. 웹 글: https://a.kr/y") && g.contains("함께 적은 말: \"이거 뭐야?\""),
            "{g}"
        );
        assert!(!g.contains("{items}") && !g.contains("{many}") && !g.contains("{programs}"));
        assert_eq!((d.uses().as_str(), d.limit()), ("hear,see,web", 420));
    }
}
