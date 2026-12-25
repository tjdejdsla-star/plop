//! 답을 기다리는 동안 AI 가 정말 하는 일을 한 줄로 알린다(server/doing.py): 생각하는 중, ‘내일 서울 날씨’ 검색 중, 사진 보는 중.
//!
//! `doing` 사건 {reply_id, do, say}. say 는 화면이 그대로 보일 글이라 여기서만 짓는다. 저장하지 않고 흘려보낸다.
//! 글이 HOLD 보다 빨리 바뀌지 않게 여기서 늦추니, 화면은 받는 대로 바꾸면 된다.
use super::drop;
use crate::connectors;
use crate::engines::Event;
use crate::prelude::*;
use crate::store::scrub;
use parking_lot::{Condvar, Mutex};
use regex::Regex;
use std::collections::{HashSet, VecDeque};
use std::path::Path;
use std::sync::{Arc, LazyLock};
use std::time::{Duration, Instant};

/// 글 하나를 적어도 이만큼은 보인다(초).
const HOLD: f64 = 0.9;
/// 찾는 말과 파일 이름의 너비. 한글 한 자가 2.
const LINE: usize = 28;
/// 한꺼번에 여럿을 찾으면 이만큼까지 차례로 보인다.
const MOST: usize = 3;

/// (무엇을, 보일 글)
type Say = (&'static str, String);
/// 아직 아무 도구도 부르지 않았을 때: 이만큼(초) 이어지면 이렇게.
type Step = (f64, String);

macro_rules! rx {
    ($($name:ident = $pat:expr;)*) => { $(static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new($pat).expect("고정 정규식"));)* };
}

rx! {
    // AI 가 찾는 말에 덧붙이는 기호와 오늘 날짜
    NOISE = r#"\b(?:site|inurl|intitle|filetype|after|before):\S*|["“”‘’]|\bOR\b|20\d\d년\s*\d{1,2}월(?:\s*\d{1,2}일)?|20\d\d[-./]\d{1,2}[-./]\d{1,2}"#;
    HOST = r"(?i)^(?:https?://)?(?:[^@/\s]+@)?(?:www\.)?([^/:\s?#]+\.[^/:\s?#]+)";
    LINK = r"https?://\S+";
    NAMED = r"[가-힣]{2}";
}

fn think() -> Vec<Step> {
    [(0.0, "생각하는 중"), (5.0, "고민하는 중"), (14.0, "더 깊이 생각하는 중")].map(|(at, say)| (at, say.into())).into()
}

fn sort() -> Say {
    ("sort", "내용 정리하는 중".into())
}

/// 한 줄에 들어갈 만큼. 되도록 낱말이 끝나는 데서 자른다.
fn short(text: &str) -> String {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut wide = 0;
    let Some((end, _)) = text.char_indices().find(|(_, c)| {
        wide += if *c >= '\u{1100}' { 2 } else { 1 };
        wide > LINE
    }) else {
        return text;
    };
    let cut = &text[..end];
    let word = cut.rfind(' ').filter(|at| *at > end / 2).map_or(cut, |at| &cut[..at]);
    format!("{}…", word.trim_end_matches([' ', ',', '.', '·']))
}

/// 도구에 준 값 가운데 이 이름의 글. 이름의 크고 작은 글자는 AI 마다 다르다.
fn given(input: &Value, names: &[&str]) -> String {
    let of = |name: &&str| input.as_object()?.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| st(v).trim().to_string());
    names.iter().filter_map(of).find(|v| !v.is_empty()).unwrap_or_default()
}

fn file(path: &str) -> Say {
    let name = Path::new(path.rsplit(['/', '\\']).next().unwrap_or(""));
    let part = |p: Option<&std::ffi::OsStr>| p.unwrap_or_default().to_string_lossy().into_owned();
    let (stem, ext) = (part(name.file_stem()), part(name.extension()).to_lowercase());
    match ext.as_str() {
        "jpg" | "jpeg" | "png" | "gif" | "webp" | "heic" | "heif" | "bmp" | "tif" | "tiff" | "svg" => ("photo", "사진 보는 중".into()),
        "mp4" | "mov" | "m4v" | "webm" | "mkv" | "avi" => ("video", "영상 보는 중".into()),
        _ if stem.ends_with("-영상기록") => ("video", "영상 보는 중".into()),
        "mp3" | "m4a" | "wav" | "aac" | "flac" | "ogg" => ("sound", "소리 듣는 중".into()),
        "pdf" | "hwp" | "hwpx" | "doc" | "docx" | "xls" | "xlsx" | "csv" | "ppt" | "pptx" | "pages" | "numbers" | "key" | "txt" | "md" | "html" => {
            // 첨부는 받은 때로, plop 과 AI 가 쓰는 파일은 저희끼리 아는 이름으로 되어 있다. 사람이 붙인 이름만 보인다
            ("file", if NAMED.is_match(&stem) { format!("‘{}’ 읽는 중", short(&stem)) } else { "문서 읽는 중".into() })
        }
        _ => ("file", "파일 읽는 중".into()),
    }
}

fn page(url: &str) -> Say {
    let host = HOST.captures(url).map(|c| short(&c[1].to_lowercase()));
    ("page", host.map_or("웹 페이지 읽는 중".into(), |h| format!("{h} 읽는 중")))
}

/// 부른 도구 → 알릴 말. 사람에게 알릴 일이 아니면 None(AI 가 제 할 일을 적는 것 따위).
fn of_tool(name: &str, input: &Value) -> Option<Say> {
    Some(match name.to_lowercase().as_str() {
        "websearch" | "search_web" | "web_search" | "google_web_search" => {
            let words = short(&scrub(&NOISE.replace_all(&given(input, &["query", "q"]), " "), 0));
            ("web", if words.is_empty() { "인터넷 검색 중".into() } else { format!("‘{words}’ 검색 중") })
        }
        "webfetch" | "web_fetch" | "fetch" | "read_url_content" | "open_page" => page(&given(input, &["url", "uri"])),
        "read" | "read_file" | "view_file" | "notebookread" => file(&given(input, &["file_path", "path", "absolutepath", "notebook_path"])),
        "glob" | "grep" | "ls" | "search" | "find_by_name" | "grep_search" | "list_dir" | "list_directory" => ("find", "파일 찾는 중".into()),
        "bash" | "run_command" | "command_execution" | "execute" | "shell" | "exec" => ("run", "컴퓨터에서 확인하는 중".into()),
        low if low.starts_with("mcp__") => ("link", format!("{} 보는 중", connectors::label_of(name)?)),
        _ => return None,
    })
}

fn first(said: &str) -> Vec<Step> {
    if drop::has_video(said) {
        return vec![(0.0, "영상 보는 중".into())];
    }
    let mut steps = think();
    if let Some(link) = LINK.find(said) {
        steps[0].1 = page(link.as_str()).1;
    }
    steps
}

pub(super) fn tell(s: &Store, reply: i64, what: &str, say: &str) {
    s.emit("doing", json!({"reply_id": reply, "do": what, "say": say}));
}

#[derive(Default)]
struct Turns {
    next: VecDeque<Say>,
    over: bool,
}

/// 답 하나를 만드는 동안의 하는 일. AI 의 소식을 on 에 보이고, 글이 보이기 시작하면 write, 넘기기로 했으면 hand 를 부른다. 사라지면 알리기도 끝난다.
pub(super) struct Doing {
    turns: Arc<(Mutex<Turns>, Condvar)>,
    calls: HashSet<String>,
    writing: bool,
    /// 마지막으로 알린 것이 정리하는 중
    sorting: bool,
}

impl Doing {
    pub fn new(app: &A, reply: i64, said: &str) -> Doing {
        let steps = first(said);
        let turns = Arc::<(Mutex<Turns>, Condvar)>::default();
        let (a, seen) = (app.clone(), turns.clone());
        App::thread("하는 일 알리기", move || show(&a.store, reply, steps.into(), &seen));
        Doing { turns, calls: HashSet::new(), writing: false, sorting: false }
    }

    pub fn on(&mut self, ev: &Event) {
        match ev {
            Event::Tool { id, name, input } => {
                let Some(say) = of_tool(name, input) else { return };
                self.calls.insert(id.clone());
                self.then(say);
            }
            Event::ToolEnd { id, .. } if self.calls.remove(id) && self.calls.is_empty() => {
                self.then(sort());
                self.sorting = true;
            }
            // "찾아볼게요."라고 쓰고, 찾아보고, 이어 쓴다
            Event::Delta(_) if self.sorting && self.writing => self.write(),
            _ => {}
        }
    }

    pub fn write(&mut self) {
        self.writing = true;
        self.only(("write", "답하는 중".into()));
    }

    /// 넘기는 줄이 나왔다. 예약과 적어 두기가 아니면 일로 간다.
    pub fn hand(&mut self, text: &str) {
        let say = match text.trim_start() {
            t if t.starts_with("[예약]") => "예약하는 중",
            t if t.starts_with("[적어 두기]") => "적어 두는 중",
            _ => "맡길 일 정리하는 중",
        };
        self.only(("hand", say.into()));
    }

    fn then(&mut self, say: Say) {
        self.sorting = false;
        let mut t = self.turns.0.lock();
        t.next.retain(|(what, _)| !["sort", "write"].contains(what)); // 정리하거나 답하려다 더 찾는다
        t.next.push_back(say);
        if t.next.len() > MOST {
            t.next.pop_front();
        }
        self.turns.1.notify_all();
    }

    fn only(&mut self, say: Say) {
        self.turns.0.lock().next.clear();
        self.then(say);
    }
}

impl Drop for Doing {
    fn drop(&mut self) {
        self.turns.0.lock().over = true;
        self.turns.1.notify_all();
    }
}

fn show(s: &Store, reply: i64, mut steps: VecDeque<Step>, seen: &(Mutex<Turns>, Condvar)) {
    let (since, mut shown) = (Instant::now(), None);
    let mut t = seen.0.lock();
    while !t.over {
        let left = steps.front().map(|(at, _)| at - since.elapsed().as_secs_f64());
        let say = if let Some(say) = t.next.pop_front() {
            steps.clear();
            say
        } else if left.is_some_and(|l| l <= 0.0) {
            ("think", steps.pop_front().unwrap_or_default().1)
        } else {
            seen.1.wait_for(&mut t, Duration::from_secs_f64(left.unwrap_or(3600.0)));
            continue;
        };
        if shown.as_ref() == Some(&say) {
            continue;
        }
        tell(s, reply, say.0, &say.1);
        shown = Some(say);
        seen.1.wait_while_for(&mut t, |t| !t.over, Duration::from_secs_f64(HOLD));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::without_english;

    fn said(name: &str, input: Value) -> String {
        of_tool(name, &input).map(|s| s.1).unwrap_or_default()
    }

    #[test]
    fn every_tool_is_told_in_words_people_know() {
        for (name, input, say) in [
            ("WebSearch", json!({"query": "내일 서울 날씨"}), "‘내일 서울 날씨’ 검색 중"),
            ("search_web", json!({"Query": "내일 서울 날씨"}), "‘내일 서울 날씨’ 검색 중"),
            ("WebSearch", json!({"query": "부산 내일 날씨 2026년 12월 26일"}), "‘부산 내일 날씨’ 검색 중"),
            ("WebSearch", json!({"query": "2026년 봄 전시"}), "‘2026년 봄 전시’ 검색 중"),
            ("web_search", json!({"query": null}), "인터넷 검색 중"),
            ("WebSearch", json!({"query": "site:kma.go.kr \"서울\" 이번 주말 미세먼지와 황사 예보 자세히"}), "‘서울 이번 주말 미세먼지와…’ 검색 중"),
            ("WebFetch", json!({"url": "https://www.kma.go.kr/a?b=1"}), "kma.go.kr 읽는 중"),
            ("Read", json!({"file_path": r"C:\\x\\첨부\\101010-1.jpg"}), "사진 보는 중"),
            ("view_file", json!({"AbsolutePath": "/x/첨부/101010-1-영상기록.md"}), "영상 보는 중"),
            ("Read", json!({"file_path": r"C:\\x\\여름 캠프 계획.pdf"}), "‘여름 캠프 계획’ 읽는 중"),
            ("Read", json!({"file_path": "/x/첨부/101010-1.pdf"}), "문서 읽는 중"),
            ("Read", json!({"file_path": "/x/a3f9.json"}), "파일 읽는 중"),
            ("Grep", json!({"pattern": "x"}), "파일 찾는 중"),
            ("mcp__claude_ai_Google_Calendar__list_events", json!({}), "캘린더 보는 중"),
            ("TodoWrite", json!({}), ""),
        ] {
            assert_eq!(said(name, input), say, "{name}");
        }
        assert!(!said("WebSearch", json!({"query": "sk-ant-abcdefghijklmnop1234"})).contains("sk-ant"));
    }

    #[test]
    fn a_thrown_link_is_told_from_the_start() {
        assert_eq!(first("https://www.example.com/a 이거 어때")[0].1, "example.com 읽는 중");
        assert_eq!(first("https://youtu.be/abc 재미있더라")[0].1, "영상 보는 중");
        assert_eq!(first("이 문장 어때").len(), 3);
    }

    #[test]
    fn what_people_see_has_english() {
        let all = crate::testing::korean_in(include_str!("doing.rs").split("#[cfg(test)]").next().unwrap());
        let mut told: Vec<String> = all.into_iter().filter(|s| s.ends_with(" 중") && s != "3 보는 중").collect();
        told.extend(connectors::KINDS.iter().map(|k| format!("{} 보는 중", k.label)));
        assert_eq!(without_english(told), [""; 0]);
    }
}
