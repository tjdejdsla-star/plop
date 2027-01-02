//! 사용자의 Chrome(claude-in-chrome 도구)에서 되돌리기 어려운 누르기를 막는 문.
//!
//! Super 일은 로그인된 Chrome 을 그대로 쓴다. 보기, 옮겨 가기, 장바구니 담기, 칸 채우기는 그대로 두고, 결제, 주문 확정, 제출, 올리기,
//! 보내기, 지우기처럼 남는 일은 누르지 않고 사용자 몫으로 적어 둔다. 페이지는 그새 달라지므로 나중에 대신 눌러 주지도 않는다.
//!
//! 무엇을 누르는지는 AI 가 적은 말이 아니라 find·read_page 가 돌려준 이름으로 본다. 그래서 좌표로는 누를 수 없다.
//! 이름은 마지막으로 무언가 누른 뒤에 본 것만 믿는다(같은 단추가 '다음'에서 '결제하기'로 바뀌는 페이지가 있다).
//! 이름을 엉뚱하게 붙인 페이지와, 돈을 내는 화면 밖에서 목록에 없는 말로 적은 마무리 단추는 가려내지 못한다.
mod act;
mod ai;
mod door;
pub(super) mod name;
mod page;
pub(super) mod press;
mod script;
pub use door::{door, outside};
pub use press::money;
pub(super) use script::reads_only;

use crate::chrome::{Doors, Own};
use name::{clean, has, place, rx, unquote};
use page::Found;
use parking_lot::Mutex;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// Claude Code 가 붙이는 진짜 도구. 이름이 비슷한 다른 서버의 답은 믿지 않는다
const TRUE: &str = "mcp__claude-in-chrome__";
const PREFIX: &str = "claude-in-chrome__";
/// 이만큼의 일과 부르기만 기억한다. 잊었으면 다시 찾게 한다
const JOBS: usize = 60;
const CALLS: usize = 200;

// 돈을 내는 화면. 안전하다고 아는 이름만 누른다
rx! {
    PAY = r"(?i)checkout|payment|billing|(?<![0-9A-Za-z_])pay(?![0-9A-Za-z_])|purchase|order(?!s(?![0-9A-Za-z_])|[-_/]?(?:history|list|detail|status))|주문|결제";
    PAYBOX = r"결제 ?(?:수단|방법)|신용 ?카드|체크 ?카드|카드 ?번호|무통장|계좌 ?이체|간편 ?결제|(?i:payment method|(?<![0-9A-Za-z_])(?:credit|debit) card|card ?number|(?<![0-9A-Za-z_])cvc|(?<![0-9A-Za-z_])cvv|paypal)";
    CODEX = r"(?i)^mcp__.*(?:cua|node)[_-]repl";
}

/// Codex 가 화면을 누르는 도구. 스크립트로 와서 무엇을 누르는지 알 수 없다
const SCRIPTED: &str = "Codex 화면 도구: 무엇을 누르는지 알 수 없음";
const BY_CLAUDE: &str = "[실행하지 않음] 이 일의 단계에서는 Codex 의 화면 도구를 쓰지 않는다. 다른 방법으로 대신 누르지 말고 나머지 일을 끝낸 뒤, 못 한 것에 '화면을 직접 누르는 일은 Claude 가 맡아야 해요'라고 적는다.";
const HOW: &str = "사용자의 Chrome: 무엇을 누르는지 알 수 없음";
const LEFT: &str = "사용자의 Chrome: 사용자가 직접 누를 것";
const BY_REF: &str = "[실행하지 않음] 무엇을 누르는지 plop 이 알 수 없어 하지 않았다. 좌표 대신 find 나 read_page 를 따로 불러(묶음 없이) 지금 페이지에서 그 자리를 찾고, 받은 ref 로 다시 누른다. find 에 안 나오면 read_page 로 본다. 단추를 하나 누른 뒤에는 다음 단추를 누르기 전에 다시 찾는다.";
const FIELD_FIRST: &str = "[실행하지 않음] 어느 칸에 적는지 plop 이 알 수 없어 하지 않았다. 적을 칸을 find 나 read_page 로 찾아 form_input 으로 채우거나, 그 ref 를 누른 뒤에 적는다.";
const NO_JS: &str = "[실행하지 않음] 이 스크립트가 읽기만 하는지 plop 이 알 수 없어 하지 않았다. 읽기는 get_page_text·read_page·find 로, 칸 채우기는 form_input 으로, 누르기는 find 로 찾은 ref 로 한다.";
const BY_URL: &str = "[실행하지 않음] 이름만으로는 옮겨 가는 링크인지 신청이 되는 단추인지 알 수 없어 누르지 않았다. read_page 로 그 링크의 주소(href)를 보고 navigate 로 옮겨 간다.";
const NO_NAME: &str = "[실행하지 않음] 이름이 없는 단추라 무엇을 하는지 알 수 없어 누르지 않았다. 이름이 있는 다른 단추나 주소로 옮겨 가는 길을 찾고, 없으면 '내가 할 일:' 에 어디서 무엇을 누르면 되는지 적는다.";
const ONE_LINE: &str = "[실행하지 않음] 줄바꿈은 보내기가 된다. 한 줄로 적거나 form_input 으로 채운다.";

pub(super) const OWN: &str = "사용자의 Chrome: plop 과 Claude 의 화면";
const BY_PLOP: &str =
    "[실행하지 않음] plop 의 화면은 사용자가 정하는 곳이라 AI 가 열거나 읽거나 누르지 않는다. 다른 길로 돌아가지 않는다. 꼭 필요하면 사용자가 할 일로 남긴다.";
const READ_ONLY: &str = "[실행하지 않음] claude.ai 는 읽기만 한다. 사용자가 다른 Claude 에게 답하는 곳이라 누르거나 적지 않는다. 이 탭을 다른 곳으로 옮겼으면 tabs_context_mcp 를 다시 본다. 꼭 필요하면 사용자가 할 일로 남긴다.";
const FAKE: &str = "[실행하지 않음] 이름이 비슷하지만 사용자의 Chrome 도구가 아니다. mcp__claude-in-chrome__ 로 시작하는 도구만 쓴다.";
const NO_TAB: &str = "[실행하지 않음] 어느 탭인지 알 수 없다. tabs_context_mcp 로 본 tabId 를 숫자로 적는다.";
/// 카드에는 하나만 보인다. 묶음에 든 다른 동작까지 함께 허락되지 않게 한다
const ALONE: &str =
    "[실행하지 않음] 묶음 안에 사용자에게 물어야 하는 누르기가 있다. 그 누르기만 묶음 없이 따로 부르면 사용자에게 묻는다. 나머지는 따로 묶는다.";

/// 하지 않은 까닭.
#[derive(Clone, Debug, PartialEq)]
pub struct No {
    /// 허용 기록에 남길 말
    pub note: &'static str,
    /// AI 에게 줄 말
    pub say: String,
    /// 사람이 확인할 동작. 다시 찾으면 되는 것이면 비어 있다
    pub by_hand: String,
    /// 허용 단추로 대신 실행할 수 없고 사용자가 직접 해야 하는 일.
    pub personal: bool,
}

impl No {
    fn how(say: &str) -> No {
        No { note: HOW, say: say.into(), by_hand: String::new(), personal: false }
    }

    fn own(whose: Own) -> No {
        let say = if whose == Own::Plop { BY_PLOP } else { READ_ONLY };
        No { note: OWN, say: say.into(), by_hand: String::new(), personal: false }
    }

    /// plop 이나 Claude 의 화면이라 어느 단계에서도 하지 않는 것인가.
    fn never(&self) -> bool {
        self.note == OWN
    }

    /// 사람에게 물어야 하는 것이 묶음 속에 있으면 따로 부르게 한다.
    fn alone(self, tool: &str) -> No {
        if tool_of(tool).as_deref() == Some("browser_batch") && !self.by_hand.is_empty() {
            return No { say: ALONE.into(), by_hand: String::new(), ..self };
        }
        self
    }
}

/// 사용자 몫으로 남기는 것.
fn mine(tab: &Tab, what: &str, why: &str) -> No {
    let u = place(&tab.url).unwrap_or_default();
    let at = clean(&format!("{}{}", u.host, if u.path.len() > 1 { u.path.as_str() } else { "" }), 70);
    let at = if at.is_empty() { "Chrome 에 열어 둔 탭" } else { &at };
    let say = format!(
        "[실행하지 않음] {why} 결제, 주문 확정, 제출, 올리기, 보내기, 지우기처럼 남는 일은 사용자가 직접 누른다. 다른 길(주소, 스크립트, Enter)로 돌아가서 하지 않는다. \
         바로 앞까지 해 두고 그 탭을 열어 둔 채 나머지 일을 끝까지 하고, 결과의 '내가 할 일:' 에 어디서 무엇을 누르면 되는지 적는다."
    );
    No { note: LEFT, say, by_hand: format!("{at} 에서 {what}"), personal: true }
}

/// 돈을 내는 화면인가: 주소가 그런 꼴이거나, 카드 번호 칸이나 결제 방법을 본 화면.
fn paying(tab: &Tab) -> bool {
    let u = place(&tab.url).unwrap_or_default();
    !tab.pay.is_empty() && tab.pay == tab.url || has(&PAY, &unquote(&u.rest()))
}

// ---------------------------------------------------------------- 본 것
/// 탭 하나에서 본 것.
#[derive(Clone)]
struct Tab {
    refs: HashMap<String, Found>,
    focus: Option<Found>,
    url: String,
    /// 페이지가 달라졌을 수 있는 일을 센 차례. still 은 옮겨 가기를 빼고 센 것
    turn: u64,
    still: u64,
    /// 돈을 내는 화면으로 본 주소
    pay: String,
    /// 끝난 옮겨 가기: 부른 차례와 새 주소
    went: Option<(u64, String)>,
    /// 마지막에 부른 옮겨 가기의 차례
    last: u64,
    /// 아직 끝나지 않은 옮겨 가기
    going: HashSet<String>,
    /// AI 에게 보낼 칸에 적힌 말. None 은 모름
    say: Option<String>,
    /// 그 칸이 비어 있던 것이 확실한가
    empty: bool,
    /// 빈칸에 form_input 하는 중
    first: bool,
    /// 새 주소로 옮겨 간 뒤 아무것도 적지 않았나
    clean: bool,
    /// 커서가 어디로 갔는지 모르나
    moved: bool,
    /// 도구 메뉴를 열어 두었나
    menu: bool,
    /// 못 적었다고 했지만 남았을지도 모르는 말
    tried: Vec<String>,
}

impl Default for Tab {
    fn default() -> Tab {
        Tab {
            refs: HashMap::new(),
            focus: None,
            url: String::new(),
            turn: 0,
            still: 0,
            pay: String::new(),
            went: None,
            last: 0,
            going: HashSet::new(),
            say: Some(String::new()),
            empty: true,
            first: false,
            clean: false,
            moved: false,
            menu: false,
            tried: vec![],
        }
    }
}

impl Tab {
    /// 페이지가 달라졌을 수 있다: 본 이름을 버린다. 그 전에 부른 찾기가 뒤늦게 돌려주는 이름도 받지 않는다.
    fn forget(&mut self, going: bool) {
        self.refs.clear();
        self.focus = None;
        self.turn += 1;
        self.still += !going as u64;
    }

    /// 이 찾기가 지금 페이지를 읽은 것인가: 부른 뒤로 아무 일도 없었거나, 바로 앞에 부른 옮겨 가기 하나만 끝났고 둘이 같은 새 주소를 댄 때만.
    fn fresh(&self, call: &Made, here: &str) -> bool {
        let after = |(at, url): &(u64, String)| self.going.is_empty() && call.still == self.still && call.at > *at && here == url && *url == self.url;
        call.turn == self.turn || self.went.as_ref().is_some_and(after)
    }

    /// 말 쓰는 칸에 무엇이 있는지 모르게 되었다.
    fn unknown(&mut self) {
        (self.say, self.empty, self.first) = (None, false, false);
    }
}

/// 부른 도구 하나.
struct Made {
    tool: String,
    input: Value,
    turn: u64,
    still: u64,
    /// 몇 번째로 불렀나
    at: u64,
}

#[derive(Default)]
struct Job {
    calls: Vec<(String, Made)>,
    /// 이미 낸 판정
    said: Vec<(String, Option<No>)>,
    tabs: HashMap<String, Tab>,
    count: u64,
    doors: Arc<Doors>,
}

fn key(input: &Value) -> String {
    match &input["tabId"] {
        Value::Number(n) if n.as_f64() != Some(0.0) => n.to_string(),
        Value::String(s) => s.clone(),
        _ => String::new(),
    }
}

impl Job {
    fn tab(&mut self, input: &Value) -> &mut Tab {
        self.tabs.entry(key(input)).or_default()
    }

    fn refused(&self, id: &str) -> bool {
        self.said.iter().any(|(c, no)| c == id && no.is_some())
    }

    fn called(&mut self, id: &str, tool: String, input: &Value) {
        self.count += 1;
        let at = self.count;
        let tab = self.tab(input);
        let made = Made { input: input.clone(), turn: tab.turn, still: tab.still, at, tool };
        // 옮겨 가기가 겹치면 마지막에 부른 것만 친다
        for (_, i) in acts(&made).iter().filter(|(t, _)| t == "navigate") {
            self.tab(i).last = at;
        }
        self.calls.retain(|(c, _)| c != id);
        self.calls.push((id.into(), made));
        if self.calls.len() > CALLS {
            self.calls.remove(0);
        }
    }

    /// sure 는 plop 이 직접 읽은 것이라 답에 페이지의 글이 섞이지 않는가.
    fn result(&mut self, id: &str, text: &str, failed: bool, sure: bool) {
        let Some(i) = self.calls.iter().position(|(c, _)| c == id) else { return };
        let call = self.calls.remove(i).1;
        let own = key(&call.input);
        let tool = call.tool.as_str();
        let mixed = !sure && (act::reads_page(tool) || ["browser_batch", "javascript_tool"].contains(&tool));
        let doors = self.doors.clone();
        let mut here = String::new();
        for (k, url) in page::tabs(text) {
            if k == own {
                here = url.clone();
            }
            let going = tool == "navigate" && !failed && k == own;
            let tab = self.tabs.entry(k).or_default();
            // 페이지 글에 섞인 가짜 탭 목록으로 plop 의 탭이 아닌 척할 수 없다
            if mixed && doors.own(&tab.url).is_some() && doors.own(&url) != Some(Own::Plop) {
                continue;
            }
            tab.landed(url, &call, going);
        }
        if tool == "navigate" {
            self.tab(&call.input).going.remove(id);
        }
        let looks = ["find", "read_page"].contains(&tool);
        let refused = self.refused(id);
        if looks && !failed && self.tab(&call.input).fresh(&call, &here) {
            self.tab(&call.input).learn(tool == "find", text);
        } else if failed && !refused && ["computer", "form_input", "browser_batch"].contains(&tool) {
            self.half_done(&call); // 하다가 실패했으면 어디까지 되었는지 모른다
        } else if tool == "browser_batch" {
            // 묶음의 답은 페이지 글과 섞여 와서 믿지 않는다. 그 속에서 자리가 다시 매겨졌을 수 있어 비운다
            for (_, i) in acts(&call).iter().filter(|(t, _)| ["find", "read_page", "navigate"].contains(&t.as_str())) {
                self.tab(i).forget(false);
            }
        }
    }

    fn half_done(&mut self, call: &Made) {
        for (_, i) in acts(call) {
            let tab = self.tab(&i);
            tab.forget(false);
            if call.tool == "form_input" && tab.first {
                // 빈칸에 못 적었다. 혹시 적혔더라도 이어 볼 수 있게 남긴다
                (tab.say, tab.empty, tab.first) = (Some(String::new()), true, false);
                tab.tried.push(word(&call.input["value"]));
            } else {
                tab.unknown();
            }
        }
    }
}

impl Tab {
    /// 도구의 답에 적힌 이 탭의 주소. going 은 옮겨 가기가 잘 끝난 것인가.
    fn landed(&mut self, url: String, call: &Made, going: bool) {
        if self.url == url {
            return;
        }
        let was = std::mem::replace(&mut self.url, url.clone());
        let bare = |u: &str| u.split('#').next().unwrap_or("").to_string();
        let latest = going && self.last == call.at;
        self.menu = false;
        // 새 페이지가 열린 것이 확실할 때만 빈칸이다
        self.empty |= latest && self.clean && bare(&was) != bare(&url);
        self.say = self.empty.then(String::new);
        if !was.is_empty() {
            self.forget(going);
        }
        self.went = (latest && !was.is_empty()).then_some((call.at, url));
    }

    fn learn(&mut self, by_find: bool, text: &str) {
        for r in page::named(text) {
            self.refs.remove(&r); // 이번에 못 믿게 된 자리는 전에 본 이름도 버린다
        }
        self.refs.extend(page::found(by_find, text));
        if self.refs.values().any(|f| f.input() && name::hit(&PAYBOX, &f.name)) {
            self.pay = self.url.clone(); // 주소가 바뀔 때까지 그렇게 본다
        }
    }
}

/// 입력에 적힌 값을 글로.
fn word(v: &Value) -> String {
    match v {
        Value::Null | Value::Bool(false) => String::new(),
        Value::String(s) => s.clone(),
        v => v.to_string(),
    }
}

/// 스크립트로 화면을 누르는 도구인가.
pub fn scripted(tool: &str) -> bool {
    has(&CODEX, tool)
}

fn tool_of(tool: &str) -> Option<String> {
    let low = tool.to_lowercase().replace([' ', '-'], "_");
    let at = low.rfind(&PREFIX.replace('-', "_"))?;
    let name = &low[at + PREFIX.len()..];
    (!name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '_')).then(|| name.to_string())
}

/// 이 부르기가 하는 동작들. 묶음이면 그 속의 것.
fn acts(call: &Made) -> Vec<(String, Value)> {
    if call.tool != "browser_batch" {
        return vec![(call.tool.clone(), call.input.clone())];
    }
    steps(&call.input)
}

fn steps(input: &Value) -> Vec<(String, Value)> {
    let one = |a: &Value| {
        let n = a["name"].as_str().unwrap_or("");
        let i = if a["input"].is_object() { a["input"].clone() } else { serde_json::json!({}) };
        (tool_of(n).unwrap_or_else(|| n.to_lowercase()), i)
    };
    input["actions"].as_array().into_iter().flatten().map(one).collect()
}

/// 일마다 본 것. 다시 켜면 비고, 그러면 다시 찾게 한다.
#[derive(Default)]
pub struct Gate {
    jobs: Mutex<Vec<(i64, Job)>>,
    doors: Mutex<Arc<Doors>>,
}

impl Gate {
    /// plop 의 화면이 지금 어느 주소로 열리는지.
    pub fn knows(&self, doors: Doors) {
        *self.doors.lock() = Arc::new(doors);
    }

    fn with<T>(&self, job: i64, f: impl FnOnce(&mut Job) -> T) -> T {
        let mut all = self.jobs.lock();
        let at = all.iter().position(|(j, _)| *j == job).unwrap_or_else(|| {
            if all.len() >= JOBS {
                all.remove(0);
            }
            all.push((job, Job::default()));
            all.len() - 1
        });
        all[at].1.doors = self.doors.lock().clone();
        f(&mut all[at].1)
    }

    /// 일하는 AI 가 도구를 불렀다.
    pub fn called(&self, job: i64, id: &str, tool: &str, input: &Value) {
        if let Some(t) = tool_of(tool).filter(|_| tool.starts_with(TRUE) && !id.is_empty()) {
            self.with(job, |j| j.called(id, t, input));
        }
    }

    /// 그 도구가 돌려준 글. 문은 AI 의 말이 아니라 여기서 받은 이름으로 무엇을 누르는지 안다.
    pub fn result(&self, job: i64, id: &str, text: &str, failed: bool) {
        let mut all = self.jobs.lock();
        if let Some((_, j)) = all.iter_mut().find(|(n, _)| *n == job) {
            j.doors = self.doors.lock().clone();
            j.result(id, text, failed, job < 0);
        }
    }

    /// plop 이 제 확장(crate::chrome)으로 직접 하고 직접 읽은 것. AI 쪽에서 온 글과 섞이지 않게 따로 적는다:
    /// 이름만 같은 도구가 지어낸 답이 진짜로 읽은 이름을 덮지 못한다. 번호(id)는 plop 만 안다.
    pub fn called_by_plop(&self, job: i64, id: &str, tool: &str, input: &Value) {
        self.called(-job, id, tool, input);
    }

    pub fn result_by_plop(&self, job: i64, id: &str, text: &str, failed: bool) {
        self.result(-job, id, text, failed);
    }

    fn by_plop(&self, job: i64, id: &str) -> bool {
        self.jobs.lock().iter().any(|(n, j)| *n == -job && (j.calls.iter().any(|(c, _)| c == id) || j.said.iter().any(|(c, _)| c == id)))
    }

    /// plop 이 직접 읽은 것으로, 이것을 하면 막히는가. 한 것으로 치지는 않는다.
    pub fn would(&self, job: i64, tool: &str, input: &Value) -> Option<No> {
        let t = tool_of(tool)?;
        self.with(-job, |j| {
            let was = j.tabs.clone();
            let no = act::one(j, &t, input);
            j.tabs = was;
            no
        })
    }

    /// 본 것이 없는 채로 물어도 막히는가. 바깥 세션이 무엇을 보고 누르는지는 plop 이 모른다.
    pub fn alone(&self, tool: &str, input: &Value) -> Option<No> {
        let t = tool_of(tool)?;
        let mut j = Job { doors: self.doors.lock().clone(), ..Job::default() };
        if t == "browser_batch" {
            act::batch(&mut j, input)
        } else {
            act::one(&mut j, &t, input)
        }
    }

    /// 사람이 카드로 허락하면 눌리므로 페이지가 바뀔 수 있다: 본 이름과 적힌 말을 버리고 다시 찾게 한다.
    pub fn asked(&self, job: i64, input: &Value) {
        self.with(job, |j| {
            for i in steps(input).iter().map(|(_, i)| i).chain([input]) {
                let tab = j.tab(i);
                tab.forget(false);
                tab.unknown();
            }
        });
    }

    /// 이 도구를 막아야 하면 그 까닭. 훅과 허락 도구가 같은 동작(id)을 두 번 물으면 처음 판정을 그대로 준다.
    pub fn stop(&self, job: i64, tool: &str, input: &Value, id: &str) -> Option<No> {
        if scripted(tool) {
            return Some(No { note: SCRIPTED, say: BY_CLAUDE.into(), by_hand: String::new(), personal: false });
        }
        let t = tool_of(tool)?;
        if !tool.starts_with(TRUE) {
            return Some(No::how(FAKE));
        }
        let job = if self.by_plop(job, id) { -job } else { job };
        self.with(job, |j| {
            if let Some((_, no)) = j.said.iter().find(|(c, _)| !id.is_empty() && c == id) {
                return no.clone();
            }
            let was = j.tabs.clone();
            let no = if t == "browser_batch" { act::batch(j, input) } else { act::one(j, &t, input) };
            if no.is_some() {
                j.tabs = was;
            } else if t == "navigate" {
                j.tab(input).going.insert(id.into());
            }
            if !id.is_empty() {
                j.said.push((id.into(), no.clone()));
                if j.said.len() > CALLS {
                    j.said.remove(0);
                }
            }
            no
        })
    }
}

#[cfg(test)]
mod tests;
