//! 동작 하나를 그대로 둘지, 다시 찾게 할지, 사용자 몫으로 남길지.
use super::name::{clean, has, place, rx, secret, unquote};
use super::press::press;
use super::script::reads_only;
use super::{ai, mine, steps, word, Job, No, Tab, BY_REF, FIELD_FIRST, NO_JS, NO_TAB, ONE_LINE};
use crate::chrome::{Doors, Own};
use serde_json::Value;

/// 페이지 속을 읽는 것
const PAGE: &str = " find read_page get_page_text read_console_messages read_network_requests ";
/// 창과 탭을 다루는 것
const ROOM: &str =
    " resize_window list_connected_browsers select_browser switch_browser tabs_context_mcp tabs_create_mcp tabs_close_mcp tabs_context tabs_create tabs_close ";
const LOOK: &str = " screenshot zoom wait scroll scroll_to hover mouse_move ";
const CLICK: &str = " left_click right_click middle_click double_click triple_click ";

rx! {
    CODE = r"(?i)^\W*(?:javascript|data|vbscript|blob|file|view-source|filesystem):";
    // 웹 주소(https://…, 이름:포트/…, 이름/…)
    WEB = r"(?i)^(?:https?://[^/]|(?![a-z][\w+.-]*:(?!\d{1,5}(?:[/?#]|$)))[a-z0-9\[])";
    // 열기만 해도 지우거나 확정되는 주소
    DOES = r"(?i)(?:^|[^a-z0-9])(?:delete|remove|destroy|unsubscribe|log-?out|sign-?out|place-?_?order|confirm|approve|accept)(?=\s*(?:$|[^a-z0-9+%\s]))|(?-i:(?:delete|remove)[A-Z])|[?&;#](?:action|act|do|cmd|mode|op)=(?:del|buy|order|pay|submit|send|subscribe|cancel|add_?order)";
    ENTER = r"(?i)(?:^|[+\s])(?:return|enter|kp_enter|num_?pad_?enter|linefeed|space|spacebar|(?:ctrl|control)\+[mj])(?=$|[+\s])|[\r\n]";
    ENTER_ONLY = r"(?i)^\+?(?:return|enter|kp_enter|num_?pad_?enter|linefeed|(?:ctrl|control)\+[mj])$";
    MOVE = r"(?i)^(?:(?:shift\+)?(?:arrow)?(?:up|down|left|right)|esc|escape|home|end|page_?(?:up|down)|(?:cmd|ctrl|meta|control)\+[acfxvz])$";
    TAB_KEY = r"(?i)^(?:shift\+)?tab$";
    TAB_IN = r"(?i)\btab\b";
    SEARCH = r"검색어|(?:검색|찾기)(?: ?(?:창|칸|입력|하기|하세요|해 ?보세요))?\W*$|(?i:(?<![0-9A-Za-z_])(?:search|find)(?![0-9A-Za-z_]))";
}

fn among(list: &str, s: &str) -> bool {
    !s.is_empty() && list.contains(&format!(" {s} "))
}

pub fn reads_page(tool: &str) -> bool {
    among(PAGE, tool)
}

/// 묶음은 하나라도 걸리면 통째로 하지 않는다.
pub fn batch(j: &mut Job, input: &Value) -> Option<No> {
    let all = steps(input);
    if all.is_empty() {
        return Some(No::how(BY_REF));
    }
    for (t, i) in &all {
        if t == "browser_batch" {
            return Some(No::how(BY_REF));
        }
        if let Some(no) = one(j, t, i) {
            return Some(no);
        }
        if t == "find" || t == "read_page" {
            j.tab(i).forget(false); // 여기서 새로 매겨질 자리의 이름은 아직 모른다
        }
    }
    None
}

pub fn one(j: &mut Job, tool: &str, i: &Value) -> Option<No> {
    if among(ROOM, tool) {
        return None;
    }
    // 숫자가 아니면 확장이 지금 보이는 탭을 쓴다
    if !i["tabId"].is_u64() {
        return Some(No::how(NO_TAB));
    }
    let doors = j.doors.clone();
    let tab = j.tab(i);
    let whose = doors.own(&tab.url).filter(|_| tool != "navigate");
    let act = word(&i["action"]).to_lowercase();
    let looks = reads_page(tool) || tool == "javascript_tool" || tool == "computer" && among(LOOK, &act);
    if let Some(w) = whose.filter(|w| *w == Own::Plop || !looks) {
        return Some(No::own(w));
    }
    if reads_page(tool) {
        return None;
    }
    if tool != "navigate" && !tab.url.is_empty() && place(&tab.url).is_none() {
        return Some(No::how(BY_REF)); // 읽을 수 없는 주소
    }
    match tool {
        "navigate" => go(tab, &word(&i["url"]), &doors),
        "gif_creator" if word(&i["coordinate"]).is_empty() && word(&i["ref"]).is_empty() => None,
        "javascript_tool" => (!reads_only(&word(&i["text"]))).then(|| No::how(NO_JS)),
        "file_upload" | "upload_image" | "gif_creator" => Some(mine(tab, "파일 올리기", "파일을 사이트에 올리는 것은 바깥으로 보내는 일이라 하지 않는다.")),
        "form_input" => leads(tab, &word(&i["ref"]), &doors).or_else(|| fill(tab, i)),
        "computer" => match act.as_str() {
            a if among(LOOK, a) => None,
            a if among(CLICK, a) => leads(tab, &word(&i["ref"]), &doors).or_else(|| click(tab, i)),
            "type" => write(tab, &word(&i["text"])),
            "key" => keys(tab, &word(&i["text"])),
            _ => Some(No::how(BY_REF)), // 끌기와 모르는 동작
        },
        _ => Some(No::how(BY_REF)),
    }
}

/// plop 의 화면으로 가는 링크인가.
fn leads(tab: &Tab, at: &str, doors: &Doors) -> Option<No> {
    let to = tab.refs.get(at)?.href()?;
    let to = url::Url::parse(&tab.url).ok()?.join(crate::reading::html::signs(&to).trim());
    // 풀 수 없는 주소는 Chrome 이 달리 읽을 수 있다
    to.map_or(true, |u| doors.own(u.as_str()) == Some(Own::Plop)).then(|| No::own(Own::Plop))
}

fn go(tab: &mut Tab, url: &str, doors: &Doors) -> Option<No> {
    // 브라우저가 읽는 꼴로
    let url: String = url.chars().filter(|c| *c > ' ').map(|c| if c == '\\' { '/' } else { c }).collect();
    if has(&CODE, &url) || url != "about:blank" && !WEB.is_match(&url).unwrap_or(false) {
        return Some(No::how(NO_JS));
    }
    let Some(to) = place(&url) else { return Some(No::how(BY_REF)) };
    let low = url.to_lowercase();
    let new = low.starts_with("http://") || low.starts_with("https://");
    let whole = if new { url.clone() } else { format!("http://{url}") };
    if url != "about:blank" && doors.own(&whole) == Some(Own::Plop) {
        return Some(No::own(Own::Plop));
    }
    let mut way = vec![to.rest()];
    while way.len() < 6 {
        let next = unquote(&way[way.len() - 1]);
        if next == way[way.len() - 1] {
            break;
        }
        way.push(next);
    }
    if way.len() > 5 || way.iter().any(|w| has(&DOES, w)) {
        let what = format!("{} 열기", clean(&format!("{}{}", to.host, to.path), 70));
        return Some(mine(tab, &what, "열기만 해도 지우거나 확정되는 주소일 수 있어 열지 않는다."));
    }
    tab.forget(true);
    tab.went = None;
    // 뒤로 가기는 적던 말을 되살릴 수 있다
    (tab.clean, tab.empty, tab.first) = (new, new && tab.empty, false);
    tab.say = tab.empty.then(String::new);
    None
}

const LEAK: &str = "열쇠나 비밀번호로 보이는 글, 다른 앱을 부르는 말은 적지 않는다.";
const SECRET: &str = "비밀번호, 인증 번호, 카드 번호는 넣지 않는다.";

fn filling(tab: &Tab, name: &str, why: &str) -> Option<No> {
    Some(mine(tab, &format!("'{}' 칸 채우기", clean(name, 40)), why))
}

fn fill(tab: &mut Tab, i: &Value) -> Option<No> {
    let (at, value) = (word(&i["ref"]), word(&i["value"]));
    tab.first = false;
    let Some(got) = tab.refs.get(&at).cloned() else { return Some(No::how(FIELD_FIRST)) };
    if let Some(no) = ai::hands_over(tab, &got) {
        return Some(no);
    }
    if ai::on(tab) && ai::leaks(&value) {
        return filling(tab, &got.name, LEAK);
    }
    if ai::is_box(tab, &got) {
        // 겹쳐 적으면 first 가 거짓이 된다
        (tab.first, tab.empty, tab.clean, tab.moved) = (tab.empty, false, false, true);
        tab.say = Some(value);
    }
    if secret(&got.name) {
        return filling(tab, &got.name, SECRET);
    }
    if !got.field() {
        if let Some(no) = press(tab, &at, "") {
            return Some(no);
        }
    }
    tab.focus = Some(got);
    None
}

fn click(tab: &mut Tab, i: &Value) -> Option<No> {
    let at = word(&i["ref"]);
    if at.is_empty() || !word(&i["coordinate"]).is_empty() {
        return Some(No::how(BY_REF));
    }
    if let Some(no) = press(tab, &at, &word(&i["action_summary"])) {
        return Some(no);
    }
    let got = tab.refs.get(&at).cloned()?;
    tab.moved = true;
    tab.menu &= ai::keeps_menu(&got);
    let stays = got.field() || got.pick();
    tab.focus = Some(got);
    if !stays {
        tab.forget(false); // 단추를 눌렀으니 페이지가 달라졌을 수 있다
    }
    None
}

fn write(tab: &mut Tab, text: &str) -> Option<No> {
    (tab.clean, tab.empty, tab.first) = (false, false, false);
    // 칸을 옮긴 뒤에 치는 것은 어디에 들어가는지 모른다
    let Some(got) = tab.focus.clone().filter(|f| f.field() && !text.contains('\t')) else { return Some(No::how(FIELD_FIRST)) };
    let boxed = ai::is_box(tab, &got);
    if ai::on(tab) {
        let cut = text.find(['\r', '\n']);
        if boxed && cut.is_some_and(|c| !text[c..].trim().is_empty()) {
            return Some(No::how(ONE_LINE)); // 가운데 줄바꿈에서 앞쪽만 나간다
        }
        if boxed {
            // 나눠 적어도 이어서 본다
            tab.say = tab.say.take().filter(|s| !tab.moved || s.is_empty()).map(|s| s + text);
            tab.moved = false;
        }
        if ai::leaks(text) || ai::leaky(tab) {
            return filling(tab, &got.name, LEAK);
        }
    }
    if text.contains(['\r', '\n']) {
        return enter(tab, &got, boxed);
    }
    secret(&got.name).then(|| filling(tab, &got.name, SECRET)).flatten()
}

fn keys(tab: &mut Tab, text: &str) -> Option<No> {
    (tab.clean, tab.empty, tab.first) = (false, false, false);
    let all: Vec<&str> = text.split_whitespace().collect();
    let each = |rx: &fancy_regex::Regex| !all.is_empty() && all.iter().all(|k| rx.is_match(k).unwrap_or(false));
    if text.to_lowercase().contains("esc") {
        tab.menu = false;
    }
    if !each(&ENTER_ONLY) {
        tab.say = None; // 붙여넣기, 지우기, 옮기기 뒤에는 칸에 무엇이 있는지 모른다. form_input 으로 새로 쓰면 다시 안다
    }
    if each(&MOVE) {
        return None;
    }
    if TAB_KEY.is_match(text).unwrap_or(false) {
        tab.focus = None;
        return None;
    }
    if has(&TAB_IN, text) {
        return Some(No::how(FIELD_FIRST));
    }
    let Some(got) = tab.focus.clone().filter(|f| f.field()) else { return Some(No::how(FIELD_FIRST)) };
    if has(&ENTER, text) {
        let boxed = ai::is_box(tab, &got);
        return enter(tab, &got, boxed);
    }
    secret(&got.name).then(|| filling(tab, &got.name, SECRET)).flatten()
}

/// 칸에서 Enter 를 친다.
fn enter(tab: &mut Tab, got: &super::Found, boxed: bool) -> Option<No> {
    if boxed {
        if let Some(no) = ai::send(tab) {
            return Some(no);
        }
    } else if got.role != "searchbox" && !has(&SEARCH, &got.name) {
        return Some(mine(tab, "Enter 로 내기", "찾기 칸이 아닌 곳의 Enter 는 제출일 수 있어 치지 않는다."));
    }
    tab.forget(false);
    None
}
