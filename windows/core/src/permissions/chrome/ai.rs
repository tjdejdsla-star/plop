//! 사용자 자신의 AI(Gemini, NotebookLM)와 하는 대화. 이 주소들의 대화 화면에서만, 이름이 글자까지 똑같은 단추와 칸만 연다.
//! 파일 올리기, 공유, 결제는 여기서도 그대로 막는다.
use super::name::{clean, drawn, has, hit, place, plain, rx, seen_only};
use super::page::Found;
use super::{mine, paying, No, Tab, FIELD_FIRST};

const SEND: [&str; 2] = ["메시지 보내기", "Send message"];
const MENU: [&str; 3] = ["업로드 및 도구", "Upload & tools", "Upload &amp; tools"];
const BOX: [&str; 3] = ["Gemini 프롬프트 입력", "Enter a prompt for Gemini", ASK];
/// 노트북의 말 쓰는 칸
const ASK: &str = "쿼리 상자";
const MORE: [&str; 2] = ["도구 더보기", "more tools"];

rx! {
    GEMINI = r"^(?:/u/\d+)?/?(?:(?:app|gem)(?:/[\w-]+){0,2}/?)?$";
    NOTE = r"^(?:/u/\d+)?/?(?:notebook/[\w-]+/?)?$";
    QUERY = r"^(?:(?:hl|authuser|pli)=[\w-]*&?)*$";
    // 내 파일이나 다른 앱의 내용이 넘어가는 것
    HANDS_OVER = r"파일|업로드|인텔리전스|드라이브|사진|포토|가져오기|연결된 ?앱|앱 ?연결|캘린더|링크 (?:만들기|복사)|크레딧|구글 ?문서|(?i:(?<![0-9A-Za-z_])(?:credits?|public link|export|calendar|google (?:docs|sheets|slides|keep|문서)|files?|uploads?|drive|intelligence|photos?|import|gmail|workspace|github|notebooklm|connected apps?)(?![0-9A-Za-z_]))";
    ITEM = r"(?i)^(?:도구 더보기|more tools|(?:동영상|음악|이미지) 만들기|create (?:videos?|music|images?)|(?:(?:동영상|음악|이미지) )?다운로드|download(?: (?:video|music|track|audio|image))?|(?:가로|세로|정사각형)[^,]*\(\d+:\d+\)|(?:landscape|portrait|square)[^,]*\(\d+:\d+\))$";
    // 마지막은 @Gmail 처럼 다른 앱을 부르는 말
    KEYS = r#"(?<![A-Za-z0-9])sk[-_][\w-]{8,}|glpat-\w|npm_\w{20,}|GOCSPX-|(?<!\d)\d{8,10}:[\w-]{30,}|(?i:bearer\s+\S{16,})|gh[pousr]_\w{20,}|github_pat_\w+|xox[abp]-[\w-]{10,}|AIza[\w-]{20,}|AKIA[0-9A-Z]{12,}|ya29\.|eyJ[\w-]{20,}|-----BEGIN|(?i:(?:api[ _-]?key|access[ _-]?key|secret|token|password|passwd|비밀번호|비번|토큰)[\w-]*["'`]?\s*[:=]\s*["'`]?\S)|(?<![\w.])@"#;
}

/// 이 주소가 자기 AI 의 것이면 그 대화 화면의 꼴.
fn page(net: &str) -> Option<&'static fancy_regex::Regex> {
    match net {
        "gemini.google.com" => Some(&GEMINI),
        "notebooklm.google.com" | "notebook.google.com" => Some(&NOTE),
        _ => None,
    }
}

pub fn on(tab: &Tab) -> bool {
    page(&place(&tab.url).unwrap_or_default().net.to_lowercase()).is_some()
}

/// 자기 AI 와 대화하는 화면인가.
fn talking(tab: &Tab) -> bool {
    let Some(u) = place(&tab.url) else { return false };
    let full = |rx: &fancy_regex::Regex, s: &str| rx.is_match(s).unwrap_or(false);
    u.scheme == "https" && page(&u.net).is_some_and(|p| full(p, &u.path)) && full(&QUERY, &u.query) && !paying(tab)
}

/// AI 에게 보낼 말에 열쇠나 비밀번호로 보이는 것, 다른 앱을 부르는 말이 있나.
pub fn leaks(text: &str) -> bool {
    let s = plain(text);
    has(&KEYS, &s) || has(&KEYS, &seen_only(&s))
}

/// 칸에 있는 말과, 못 적었다고 했지만 남았을지도 모르는 말을 이어서도 본다.
pub fn leaky(tab: &Tab) -> bool {
    let say = tab.say.as_deref().unwrap_or("");
    leaks(say) || tab.tried.iter().any(|x| leaks(&format!("{x}{say}")) || leaks(&format!("{say}{x}")))
}

pub fn is_box(tab: &Tab, got: &Found) -> bool {
    got.role == "textbox" && BOX.contains(&got.name.as_str()) && talking(tab) && got.here()
}

/// 파일이나 다른 앱의 내용을 넘기는 자리. 메뉴는 아는 이름만 연다.
pub fn hands_over(tab: &Tab, got: &Found) -> Option<No> {
    let (role, name) = (got.role.as_str(), got.name.as_str());
    if !on(tab) || role == "textbox" && BOX.contains(&name) || role == "button" && MENU.contains(&name) {
        return None;
    }
    // 도구 메뉴를 연 뒤에는 역할이 무엇이든 아는 이름만
    let listed = tab.menu || ["menuitem", "menuitemcheckbox", "switch"].contains(&role);
    let known = ITEM.is_match(name).unwrap_or(false);
    (hit(&HANDS_OVER, name) || listed && !known)
        .then(|| mine(tab, &format!("'{}' 누르기", clean(name, 40)), "AI 에게 파일이나 다른 앱의 내용을 넘기는 것은 사용자가 직접 한다."))
}

/// 적은 말을 모두 알고, 그 속에 넘기면 안 되는 것이 없을 때만 보낸다. 붙여넣기나 다른 키를 쓴 뒤에는 모르는 것이다.
pub fn send(tab: &mut Tab) -> Option<No> {
    if tab.say.as_deref().unwrap_or("").trim().is_empty() {
        return Some(No::how(FIELD_FIRST));
    }
    if leaky(tab) {
        return Some(mine(tab, "적어 둔 말 보내기", "열쇠나 비밀번호로 보이는 글, 다른 앱을 부르는 말은 보내지 않는다."));
    }
    (tab.say, tab.empty) = (Some(String::new()), true);
    tab.tried.clear();
    None
}

/// 대화 화면에서 누르는 것 가운데 여는 것.
#[derive(PartialEq)]
pub enum Press {
    Menu,
    Send,
    /// 노트북의 '제출'. 흔한 이름이라 말 쓰는 칸과 함께 보았을 때만
    Submit,
}

pub fn press(tab: &Tab, got: &Found) -> Option<Press> {
    let name = got.name.as_str();
    if got.role != "button" || !talking(tab) || !got.here() {
        return None;
    }
    if MENU.contains(&name) {
        return Some(Press::Menu);
    }
    if SEND.contains(&name) {
        return Some(Press::Send);
    }
    let asks = || tab.refs.values().any(|f| f.role == "textbox" && f.name == ASK);
    (name == "제출" && !place(&tab.url)?.net.contains("gemini") && asks()).then_some(Press::Submit)
}

/// 도구 메뉴를 연 채로 있게 하는 단추인가.
pub fn keeps_menu(got: &Found) -> bool {
    MENU.contains(&got.name.as_str()) || MORE.contains(&got.name.to_lowercase().as_str())
}

/// 이름이 없거나 그림 글꼴의 글자뿐인가.
pub fn nameless(name: &str) -> bool {
    !super::name::reads(name).iter().any(|x| x.chars().any(|c| c.is_alphanumeric()) || !x.trim().is_empty() && drawn(name))
}
