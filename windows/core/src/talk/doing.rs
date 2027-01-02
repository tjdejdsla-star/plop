//! 답을 기다리는 동안 AI 가 정말 하는 일을 화면에 한 줄로 알린다(server/doing.py): 생각하는 중, '내일 서울 날씨' 검색 중, 사진 보는 중.
//!
//!   event: doing {reply_id, do, say}
//!     say  그대로 보일 글. 웹과 앱이 같은 말을 쓰도록 여기서만 짓는다.
//!     do   think | web | page | file | photo | video | sound | find | link | run | sort | hand | write
//!
//! 저장하지 않고 흘려보낸다. 글은 HOLD 보다 빨리 바뀌지 않게 여기서 늦추니, 화면은 받는 대로 바꾸면 된다.
use super::{drop, marks, Turn};
use crate::engines::Event;
use crate::prelude::*;
use crate::store::scrub;
use regex::Regex;
use std::collections::{HashSet, VecDeque};
use std::path::Path;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::LazyLock;
use std::time::{Duration, Instant};

/// 글 하나를 적어도 이만큼은 보인다
const HOLD: Duration = Duration::from_millis(900);
/// 한 가지를 오래 할 때 같은 글을 다시 알리는 사이
const AGAIN: Duration = Duration::from_millis(if cfg!(test) { 100 } else { 2500 });
/// 찾는 말과 파일 이름의 너비(한글 한 자가 2)
const LINE: usize = 28;
/// 한꺼번에 여럿을 찾으면 이만큼까지 차례로 보인다
const NEXT: usize = 3;
/// 아직 아무 도구도 부르지 않았을 때: (이만큼 이어지면(초), 이렇게)
const THINK: [(u64, &str); 3] = [(0, "생각하는 중"), (5, "고민하는 중"), (14, "더 깊이 생각하는 중")];

type Line = (&'static str, String);
/// 지금 적힌 글 뒤에 이을 것(false) 또는 밀린 것을 모두 밀어낼 것(true).
type Word = (Line, bool);

macro_rules! rx {
    ($($name:ident = $pat:expr;)*) => { $(static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new($pat).unwrap());)* };
}

rx! {
    // AI 가 찾는 말에 덧붙이는 기호와 오늘 날짜
    NOISE = r#"\b(?:site|inurl|intitle|filetype|after|before):\S*|["“”‘’]|\bOR\b|20\d\d년\s*\d{1,2}월(?:\s*\d{1,2}일)?|20\d\d(?:-\d{1,2}-|\.\d{1,2}\.|/\d{1,2}/)\d{1,2}"#;
    HOST = r"(?i)^(?:https?://)?(?:[^@/\s]+@)?(?:www\.)?([^/:\s?#]+\.[^/:\s?#]+)";
    NAMED = r"[가-힣]{2}";
    // plop 이 결과 파일 앞에 붙이는 일 번호
    OURS = r"^플롭-\d+-";
}

/// 한 줄에 들어갈 만큼. 되도록 낱말이 끝나는 데서 자른다.
fn short(text: &str) -> String {
    let text = one_line(text);
    let wide = |c: char| matches!(c, '\u{1100}'..='\u{115f}' | '\u{2e80}'..='\u{a4cf}' | '\u{ac00}'..='\u{d7a3}' | '\u{f900}'..='\u{faff}' | '\u{ff00}'..='\u{ff60}' | '\u{1f300}'..='\u{1faff}');
    let mut left = LINE;
    for (i, c) in text.char_indices() {
        let w = if wide(c) { 2 } else { 1 };
        if w > left {
            let cut = &text[..i];
            let cut = cut.rfind(' ').filter(|at| *at > i / 2).map_or(cut, |at| &cut[..at]);
            return format!("{}…", cut.trim_end_matches([' ', ',', '.', '·']));
        }
        left -= w;
    }
    text
}

/// 파일을 사람이 부르는 말로: (어떤 것, 부를 이름). 주소와 확장자는 넣지 않는다.
pub fn thing(path: &str) -> (&'static str, String) {
    let p = Path::new(path);
    let part = |s: Option<&std::ffi::OsStr>| s.map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let (stem, ext) = (part(p.file_stem()), part(p.extension()).to_lowercase());
    let paper =
        ["pdf", "hwp", "hwpx", "doc", "docx", "xls", "xlsx", "csv", "ppt", "pptx", "pages", "numbers", "key", "txt", "md", "html"].contains(&ext.as_str());
    match ext.as_str() {
        "jpg" | "jpeg" | "png" | "gif" | "webp" | "heic" | "heif" | "bmp" | "tif" | "tiff" | "svg" => ("photo", "사진".into()),
        "mp4" | "mov" | "m4v" | "webm" | "mkv" | "avi" => ("video", "영상".into()),
        _ if stem.ends_with("-영상기록") => ("video", "영상".into()),
        "mp3" | "m4a" | "wav" | "aac" | "flac" | "ogg" => ("sound", "소리".into()),
        // 첨부는 받은 때로, plop 과 AI 가 쓰는 파일은 저희끼리 아는 이름으로 되어 있다. 사람이 붙인 이름만 보인다
        _ if paper && NAMED.is_match(&stem) => ("file", format!("‘{}’", short(&OURS.replace(&stem, "")))),
        "html" | "htm" => ("file", "웹 페이지".into()),
        _ if paper => ("file", "문서".into()),
        "rs" | "py" | "js" | "mjs" | "cjs" | "ts" | "tsx" | "jsx" | "css" | "swift" | "kt" | "java" | "go" | "c" | "cpp" | "sh" | "ps1" => {
            ("file", "코드".into())
        }
        _ => ("file", "파일".into()),
    }
}

fn file(path: &str) -> Line {
    match thing(path) {
        (what @ "sound", name) => (what, format!("{name} 듣는 중")),
        (what @ "file", name) => (what, format!("{name} 읽는 중")),
        (what, name) => (what, format!("{name} 보는 중")),
    }
}

fn page(url: &str) -> Line {
    let host = HOST.captures(url).map(|c| short(&c[1].to_lowercase()));
    ("page", host.map_or("웹 페이지 읽는 중".into(), |h| format!("{h} 읽는 중")))
}

/// 부른 도구를 사람의 말로. 알릴 일이 아니면 None(AI 가 제 할 일을 적는 것 따위).
fn of_tool(name: &str, input: &Value) -> Option<Line> {
    let given = |names: &[&str]| {
        let find = |n: &&str| input.as_object()?.iter().find(|(k, _)| k.eq_ignore_ascii_case(n)).map(|(_, v)| st(v).trim()).filter(|v| !v.is_empty());
        names.iter().find_map(find).unwrap_or("")
    };
    Some(match name.to_lowercase().as_str() {
        "websearch" | "search_web" | "web_search" | "google_web_search" => {
            let words = short(&scrub(&NOISE.replace_all(given(&["query", "q"]), " "), 0));
            ("web", if words.is_empty() { "인터넷 검색 중".into() } else { format!("‘{words}’ 검색 중") })
        }
        "webfetch" | "web_fetch" | "fetch" | "read_url_content" | "open_page" => page(given(&["url", "uri"])),
        "read" | "read_file" | "view_file" | "notebookread" => file(given(&["file_path", "path", "absolutepath", "notebook_path"])),
        "glob" | "grep" | "search" | "find_by_name" | "grep_search" => ("find", "파일 찾는 중".into()),
        "bash" | "run_command" | "command_execution" | "execute" | "shell" | "exec" => ("run", "컴퓨터에서 확인하는 중".into()),
        low => {
            let linked = low.starts_with("mcp__");
            let step = crate::permissions::step_for(name, input)?;
            (if linked { "link" } else { "find" }, crate::threads::text::going(step.strip_suffix('기')?))
        }
    })
}

/// 처음 적을 말들.
fn first(t: &Turn) -> VecDeque<(Duration, String)> {
    let (url, video) = drop::link(&t.text);
    let say = match url {
        _ if t.look => vec![(0, "다시 찾아보는 중".into())],
        _ if video => vec![(0, "영상 보는 중".into())],
        Some(url) => std::iter::once((0, page(url).1)).chain(THINK[1..].iter().map(|(at, s)| (*at, s.to_string()))).collect(),
        None => THINK.iter().map(|(at, s)| (*at, s.to_string())).collect(),
    };
    say.into_iter().map(|(at, s)| (Duration::from_secs(at), s)).collect()
}

pub(super) fn tell(app: &A, reply: i64, what: &str, say: &str) {
    app.store.emit("doing", json!({"reply_id": reply, "do": what, "say": say}));
}

/// 오래 걸리는 일을 하는 동안 같은 글을 되풀이해 알린다. 말풍선이 열리거나 화면이 다시 이어지면 앞서 보낸 글이 지워져 있다.
pub(super) fn keep<T>(app: &A, reply: i64, what: &str, say: &str, work: impl FnOnce() -> T) -> T {
    std::thread::scope(|on| {
        let (over, wait) = channel::<()>();
        on.spawn(move || loop {
            tell(app, reply, what, say);
            if wait.recv_timeout(AGAIN) != Err(RecvTimeoutError::Timeout) {
                return;
            }
        });
        let out = work();
        drop(over);
        out
    })
}

/// 답 하나를 만드는 동안의 하는 일. 버리면 알리기도 끝난다.
pub(super) struct Doing {
    tx: Sender<Word>,
    /// 아직 끝나지 않은 도구들
    calls: HashSet<String>,
    sorting: bool,
    writing: bool,
}

impl Doing {
    pub fn start(app: &A, t: &Turn) -> Doing {
        let (tx, rx) = channel();
        let (a, reply, steps) = (app.clone(), t.reply, first(t));
        App::thread("하는 일 알리기", move || show(rx, steps, |(what, say)| tell(&a, reply, what, say)));
        Doing { tx, calls: HashSet::new(), sorting: false, writing: false }
    }

    pub fn on(&mut self, ev: &Event) {
        match ev {
            Event::Tool { id, name, input } => {
                if let Some(line) = of_tool(name, input) {
                    self.calls.insert(id.clone());
                    self.say(line, false);
                }
            }
            Event::ToolEnd { id, .. } if self.calls.remove(id) && self.calls.is_empty() => {
                self.say(("sort", "내용 정리하는 중".into()), false);
                self.sorting = true;
            }
            Event::Delta(_) if self.sorting && self.writing => self.write(), // "찾아볼게요."라고 쓰고, 찾아보고, 이어 쓴다
            _ => {}
        }
    }

    /// 글이 보이기 시작했다.
    pub fn write(&mut self) {
        self.writing = true;
        self.say(("write", "답하는 중".into()), true);
    }

    /// 일로 넘기기로 했다. text 는 넘김 표시로 시작하는 글.
    pub fn hand(&mut self, text: &str) {
        let is = |mark: &str| text.contains(mark);
        let say = match () {
            _ if is(marks::WHEN) => "예약하는 중",
            _ if is(marks::KEEP) => "기록하는 중",
            _ if is(marks::ANSWER) && !is(marks::TASK) => "답을 살펴보는 중",
            _ => "맡길 일 정리하는 중",
        };
        self.say(("hand", say.into()), true);
    }

    fn say(&mut self, line: Line, alone: bool) {
        self.sorting = false;
        let _ = self.tx.send((line, alone));
    }
}

/// 받은 것을 HOLD 보다 빠르지 않게 하나씩 보인다. 보내는 쪽이 사라지면 곧장 끝난다.
fn show(rx: Receiver<Word>, mut steps: VecDeque<(Duration, String)>, tell: impl Fn(&Line)) {
    let start = Instant::now();
    let (mut next, mut shown, mut free): (VecDeque<Line>, Option<Line>, _) = (VecDeque::new(), None, start);
    loop {
        let due = if next.is_empty() { steps.front().map(|(at, _)| (start + *at).max(free)) } else { Some(free) };
        let got = match due {
            Some(at) => rx.recv_timeout(at.saturating_duration_since(Instant::now())),
            None => rx.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        match got {
            Ok((line, alone)) => {
                steps.clear();
                if alone {
                    next.clear();
                } else if next.len() == NEXT {
                    next.pop_front();
                }
                next.push_back(line);
            }
            Err(RecvTimeoutError::Disconnected) => return,
            Err(RecvTimeoutError::Timeout) => {
                let line = next.pop_front().or_else(|| Some(("think", steps.pop_front()?.1)));
                if line != shown {
                    line.iter().for_each(&tell);
                    (shown, free) = (line, Instant::now() + HOLD);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{korean_in, without_english};
    use parking_lot::Mutex;
    use std::sync::Arc;
    use std::thread::sleep;

    #[test]
    fn every_tool_is_told_in_plain_words() {
        let search = |q: &str| of_tool("WebSearch", &json!({"query": q})).unwrap().1;
        let read = |p: &str| of_tool("Read", &json!({"file_path": p})).unwrap().1;
        assert_eq!(search("내일 서울 날씨"), "‘내일 서울 날씨’ 검색 중");
        assert_eq!(search("부산 내일 날씨 2026년 12월 26일"), "‘부산 내일 날씨’ 검색 중");
        assert_eq!(search("미세먼지 2026-12-26"), "‘미세먼지’ 검색 중");
        assert_eq!(search("2026년 봄 전시"), "‘2026년 봄 전시’ 검색 중");
        assert_eq!(search("site:a.kr \"서울\" 이번 주말 미세먼지와 황사 예보 자세히"), "‘서울 이번 주말 미세먼지와…’ 검색 중");
        assert!(!search("sk-ant-abcdefghijklmnop1234").contains("abcdef"), "열쇠는 보이지 않는다");
        assert_eq!(of_tool("web_search", &json!({"query": null})).unwrap().1, "인터넷 검색 중");
        assert_eq!(of_tool("search_web", &json!({"Query": "환율"})).unwrap().1, "‘환율’ 검색 중");
        assert_eq!(of_tool("WebFetch", &json!({"url": "https://www.a.go.kr/a?b=1"})).unwrap(), ("page", "a.go.kr 읽는 중".into()));
        assert_eq!(read("/x/첨부/2026-01-02/101010-1.jpg"), "사진 보는 중");
        assert_eq!(of_tool("view_file", &json!({"AbsolutePath": "/x/첨부/101010-1-영상기록.md"})).unwrap().1, "영상 보는 중");
        assert_eq!(
            ["/x/여름 캠프 계획.pdf", "/x/첨부/101010-1.pdf", "/x/a3f9.json", "/x/02.html", "/x/a.rs", "/x/플롭-7-장보기.md"].map(read),
            ["‘여름 캠프 계획’ 읽는 중", "문서 읽는 중", "파일 읽는 중", "웹 페이지 읽는 중", "코드 읽는 중", "‘장보기’ 읽는 중"]
        );
        assert_eq!(of_tool("Grep", &json!({"pattern": "x"})).unwrap().1, "파일 찾는 중");
        assert_eq!(of_tool("mcp__claude_ai_Google_Calendar__list_events", &json!({})).unwrap().1, "일정 목록 보는 중");
        assert_eq!(of_tool("mcp__blog__listPosts", &json!({})).unwrap().1, "글 목록 보는 중");
        assert_eq!(of_tool("mcp__wiki__search-pages", &json!({})).unwrap().1, "페이지 찾는 중");
        assert_eq!(of_tool("list_dir", &json!({})).unwrap().1, "폴더 내용 보는 중");
        assert_eq!(of_tool("TodoWrite", &json!({})), None);
        let starts = |text: &str, look: bool| first(&Turn { text: text.into(), look, ..Default::default() })[0].1.clone();
        assert_eq!(starts("커피 원두 어떻게 보관해", false), "생각하는 중");
        assert_eq!(starts("https://www.example.com/a 이거 어때", false), "example.com 읽는 중");
        assert_eq!((starts("https://youtu.be/abcdefghijk", false), starts("서점 찾아 줘", true)), ("영상 보는 중".into(), "다시 찾아보는 중".into()));
    }

    #[test]
    fn live_service_actions_match_their_inputs() {
        for (tool, input, now) in [
            ("mcp__codex_apps__gmail_send_email", json!({}), "메일 보내는 중"),
            ("mcp__gmail__createDraft", json!({}), "메일 초안 저장하는 중"),
            ("mcp__claude_ai_Gmail__search_threads", json!({}), "메일 찾는 중"),
            ("mcp__google_calendar__create_event", json!({}), "일정 만드는 중"),
            ("mcp__google_calendar__create_event", json!({"attendees":["test@example.com"]}), "일정 초대 보내는 중"),
            ("mcp__calendar__rsvp", json!({"response":"declined"}), "초대 거절하는 중"),
            ("mcp__google_drive__share_file", json!({}), "파일 공유하는 중"),
        ] {
            assert_eq!(of_tool(tool, &input), Some(("link", now.into())), "{tool}");
        }
        assert!(of_tool("mcp__gmail__delete_and_list_messages", &json!({})).is_none());
    }

    #[test]
    fn what_people_see_has_english() {
        let calls = [
            ("WebSearch", "q", "a"),
            ("WebSearch", "q", ""),
            ("WebFetch", "url", "a.kr"),
            ("WebFetch", "url", ""),
            ("Bash", "command", "ls"),
            ("LS", "path", "/x"),
        ];
        let calls = calls.iter().map(|(tool, key, v)| of_tool(tool, &json!({*key: v})).unwrap().1);
        let links = ["Google_Calendar__list", "Gmail__search", "Google_Drive__read"].map(|t| of_tool(&format!("mcp__claude_ai_{t}"), &json!({})).unwrap().1);
        let files = ["a.pdf", "a.rs", "a.png", "a.mp4", "a.mp3"].map(|f| file(f).1);
        let code = include_str!("doing.rs").split("#[cfg(test)]").next().unwrap();
        let told = korean_in(code).into_iter().filter(|s| s.ends_with(" 중") && !s.contains('3'));
        let said: Vec<String> = calls.chain(links).chain(files).chain(told).collect();
        assert!(said.len() > 25);
        assert_eq!(without_english(said.iter().map(String::as_str)), [""; 0]);
    }

    /// 보낸 때대로 보내 보고, 보인 글들과 그 사이의 때를 준다.
    fn told(script: impl FnOnce(&mut Doing)) -> (Vec<String>, Vec<Duration>) {
        let (tx, rx) = channel();
        let list: Arc<Mutex<Vec<(Instant, String)>>> = Arc::default();
        let put = list.clone();
        let steps = first(&Turn::default());
        let at = std::thread::spawn(move || show(rx, steps, |(_, say)| put.lock().push((Instant::now(), say.clone()))));
        let mut d = Doing { tx, calls: HashSet::new(), sorting: false, writing: false };
        script(&mut d);
        drop(d);
        at.join().unwrap();
        let list = list.lock();
        (list.iter().map(|x| x.1.clone()).collect(), list.windows(2).map(|w| w[1].0 - w[0].0).collect())
    }

    fn call(id: &str, q: &str) -> Event {
        Event::Tool { id: id.into(), name: "WebSearch".into(), input: json!({"query": q}) }
    }

    fn end(id: &str) -> Event {
        Event::ToolEnd { id: id.into(), ok: true, text: String::new() }
    }

    #[test]
    fn several_searches_are_shown_one_after_another() {
        let (says, gaps) = told(|d| {
            sleep(Duration::from_millis(50));
            [call("a", "부산 날씨"), call("b", "제주 날씨"), end("a"), end("b")].iter().for_each(|e| d.on(e));
            sleep(HOLD * 3 + Duration::from_millis(300));
            d.write();
            d.on(&call("c", "대구 날씨"));
            d.on(&end("c"));
            d.on(&Event::Delta("이어서".into()));
            sleep(HOLD);
        });
        assert_eq!(says, ["생각하는 중", "‘부산 날씨’ 검색 중", "‘제주 날씨’ 검색 중", "내용 정리하는 중", "답하는 중"]);
        assert!(gaps.iter().all(|g| *g >= HOLD - Duration::from_millis(50)), "{gaps:?}");
    }

    #[test]
    fn an_answer_pushes_out_what_was_waiting() {
        let (says, _) = told(|d| {
            sleep(Duration::from_millis(50));
            d.on(&call("a", "서점 하나"));
            d.on(&call("b", "서점 둘"));
            d.hand("[예약] 화요일마다 알리기");
            sleep(HOLD + Duration::from_millis(200));
            d.on(&call("c", "끝난 뒤의 것"));
        });
        assert_eq!(says, ["생각하는 중", "예약하는 중"], "답이 끝난 뒤에는 알리지 않는다");
    }
}
