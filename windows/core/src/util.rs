//! 여기저기서 쓰는 작은 도구. 글자는 바이트가 아니라 글자 수로 센다(한글).
use chrono::{DateTime, Local, TimeZone};
use serde_json::Value;
use std::time::{SystemTime, UNIX_EPOCH};

/// 지금(초).
pub fn now() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0) + clock::moved()
}

/// 시계를 옮긴다. 보기 자료(examples/demo)만 쓴다: 지난 일을 그때의 시각으로 적고, 사진마다 같은 때를 보인다.
pub mod clock {
    use std::cell::Cell;
    use std::sync::atomic::{AtomicU64, Ordering};

    /// f64 의 비트. 0 은 옮기지 않은 것이다
    static ALL: AtomicU64 = AtomicU64::new(0);
    thread_local!(static HERE: Cell<f64> = const { Cell::new(0.0) });

    pub(super) fn moved() -> f64 {
        f64::from_bits(ALL.load(Ordering::Relaxed)) + HERE.get()
    }

    /// 모든 스레드의 지금을 이만큼(초) 옮긴다.
    pub fn move_all(sec: f64) {
        ALL.store(sec.to_bits(), Ordering::Relaxed);
    }

    /// 부른 스레드의 지금을 그때로 맞춘다.
    pub fn stand_at(at: f64) {
        HERE.set(HERE.get() + at - super::now());
    }

    /// 부른 스레드의 시계를 되돌린다.
    pub fn back() {
        HERE.set(0.0);
    }
}

/// 이 컴퓨터의 시각으로 쓴다. `fmt("%H:%M", at)`
pub fn fmt(pattern: &str, at: f64) -> String {
    match Local.timestamp_opt(at.floor() as i64, 0).earliest() {
        Some(t) => t.format(pattern).to_string(),
        None => String::new(),
    }
}

/// 이 컴퓨터의 시각으로 본 지금. chrono 에 바로 물으면 옮긴 시계(clock)를 모른다.
pub fn local_now() -> DateTime<Local> {
    Local.timestamp_opt(now() as i64, 0).earliest().unwrap_or_else(Local::now)
}

pub fn hm(at: f64) -> String {
    fmt("%H:%M", at)
}

/// 화면에 보일 시각: "오후 3:50". 앱이 적는 꼴과 같아야 한 화면에 두 꼴이 섞이지 않는다.
pub fn clock12(at: f64) -> String {
    let part = if fmt("%H", at).as_str() < "12" { "오전" } else { "오후" };
    format!("{part} {}", fmt("%-I:%M", at))
}

pub fn day(at: f64) -> String {
    fmt("%Y-%m-%d", at)
}

pub fn today() -> String {
    day(now())
}

/// 그날 0시(초).
pub fn midnight(at: f64) -> f64 {
    let t = Local.timestamp_opt(at as i64, 0).earliest().unwrap_or_else(Local::now);
    t.date_naive().and_hms_opt(0, 0, 0).and_then(|d| Local.from_local_datetime(&d).earliest()).map(|d| d.timestamp() as f64).unwrap_or(at)
}

/// 글자 n 개까지. 넘으면 뒤를 자르고 … 를 붙여 모두 n 개가 되게 한다.
pub fn cut(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        return s.to_string();
    }
    let mut out: String = s.chars().take(n.saturating_sub(1)).collect();
    out.truncate(out.trim_end().len());
    out.push('…');
    out
}

/// 앞에서 글자 n 개(… 없이).
pub fn head(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

/// n 글자 안에서 맺되 말 가운데서 끊지 않는다: 문장 끝까지, 그것이 너무 짧으면 낱말 끝에 줄임표.
pub fn clip(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        return s.into();
    }
    let cut = head(s, n);
    let half = cut.len() / 2;
    let end = [". ", "! ", "? "].iter().filter_map(|e| s.get(..cut.len() + 1).unwrap_or(&cut).rfind(e)).max();
    if let Some(i) = end.filter(|i| *i > half) {
        return cut[..=i].into();
    }
    let word = cut.rfind(' ').filter(|i| *i > half).map_or_else(|| head(s, n.saturating_sub(1)), |i| cut[..i].into());
    format!("{}…", word.trim_end_matches([' ', ',', '.', '·', ':', '(']))
}

/// AI 가 적은 한 줄: 코드 표시를 걷고, 길면 말이 끝나는 데서 맺는다.
pub fn plain(v: &Value, most: usize) -> String {
    clip(&one_line(&st(v).replace('`', "")), most)
}

/// 끝에서 n 글자.
pub fn tail(s: &str, n: usize) -> String {
    s.chars().skip(s.chars().count().saturating_sub(n)).collect()
}

/// 빈칸과 줄바꿈을 한 칸으로.
pub fn one_line(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// 파이썬의 참·거짓.
pub fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().map(|x| x != 0.0).unwrap_or(true),
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
    }
}

/// 값에서 글(글이 아니면 빈 글).
pub fn st(v: &Value) -> &str {
    v.as_str().unwrap_or("")
}

pub fn int(v: &Value) -> i64 {
    match v {
        Value::Number(n) => n.as_i64().or_else(|| n.as_f64().map(|x| x as i64)).unwrap_or(0),
        Value::Bool(b) => *b as i64,
        Value::String(s) => s.trim().parse().unwrap_or(0),
        _ => 0,
    }
}

pub fn num(v: &Value) -> f64 {
    match v {
        Value::Number(n) => n.as_f64().unwrap_or(0.0),
        Value::Bool(b) => *b as i64 as f64,
        Value::String(s) => s.trim().parse().unwrap_or(0.0),
        _ => 0.0,
    }
}

/// JSON 글을 푼다. 틀리면 Null.
pub fn parse(s: &str) -> Value {
    serde_json::from_str(s).unwrap_or(Value::Null)
}

/// 무작위 글자(16진수 n 글자).
pub fn token(n: usize) -> String {
    let mut b = vec![0u8; n.div_ceil(2)];
    let _ = getrandom::fill(&mut b);
    let mut s: String = b.iter().map(|x| format!("{x:02x}")).collect();
    s.truncate(n);
    s
}

pub fn sha256_hex(data: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(data).iter().map(|b| format!("{b:02x}")).collect()
}

/// 파일 이름의 끝(점 없이, 작은 글자로).
pub fn ext(p: impl AsRef<std::path::Path>) -> String {
    p.as_ref().extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}

/// 글자를 모아 쓴 꼴로. macOS 의 파일 이름은 한글이 자모로 풀려 있기도 해서, 이름과 말을 견줄 때는 먼저 모은다.
pub fn nfc(s: &str) -> std::borrow::Cow<'_, str> {
    icu_normalizer::ComposingNormalizerBorrowed::new_nfc().normalize(s)
}

/// 주소에 넣을 수 있게(%EA%B0%80 …).
pub fn url_part(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// 주소에 적힌 %XX 를 푼다. 글이 되지 않으면(이름에 정말 % 가 든 파일) 그대로 둔다.
pub fn from_url(s: &str) -> String {
    let b = s.as_bytes();
    let (mut out, mut i) = (Vec::with_capacity(b.len()), 0);
    while i < b.len() {
        let hex = (b[i] == b'%').then(|| b.get(i + 1..i + 3)).flatten().and_then(|h| std::str::from_utf8(h).ok());
        let byte = hex.filter(|h| !h.starts_with('+')).and_then(|h| u8::from_str_radix(h, 16).ok());
        out.push(byte.unwrap_or(b[i]));
        i += if byte.is_some() { 3 } else { 1 };
    }
    String::from_utf8(out).unwrap_or_else(|_| s.to_string())
}

/// 받침이 있나(한글이 아니면 숫자·영문 읽는 소리로 어림).
pub fn jong(word: &str) -> bool {
    match word.trim_end().chars().last() {
        Some(c) if ('가'..='힣').contains(&c) => !(c as u32 - 0xAC00).is_multiple_of(28),
        Some(c) => matches!(c.to_ascii_lowercase(), '0' | '1' | '3' | '6' | '7' | '8' | 'l' | 'm' | 'n'),
        None => false,
    }
}

/// 받침에 맞는 조사를 붙인다: `tie("달력", "을", "를")` 은 "달력을".
pub fn tie(word: &str, with: &str, without: &str) -> String {
    format!("{word}{}", if jong(word) { with } else { without })
}

/// 다 쓰면 지우는 폴더.
pub struct Room(pub std::path::PathBuf);

impl Room {
    /// 임시 자리에 빈 폴더 하나를 만든다.
    pub fn new(name: &str) -> std::io::Result<Room> {
        let at = std::env::temp_dir().join(format!("plop-{name}-{}", token(8)));
        std::fs::create_dir_all(&at).map(|()| Room(at))
    }
}

impl Drop for Room {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// 파일을 통째로 바꿔 쓴다(쓰다 꺼져도 앞의 것이 남는다).
pub fn write_file(path: &std::path::Path, data: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension(format!("tmp-{}", token(6)));
    let done = fill(&tmp, data).and_then(|()| move_to(&tmp, path));
    if done.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    done
}

/// 디스크까지 내려보낸다. 그러지 않고 이름부터 바꾸면, 갑자기 전원이 나갔을 때 빈 파일만 남기도 한다.
fn fill(tmp: &std::path::Path, data: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let mut f = std::fs::File::create(tmp)?;
    f.write_all(data)?;
    f.sync_all()
}

/// 파일이나 폴더를 옮긴다. 윈도우에서는 백신이나 다른 프로그램이 그 안의 파일을 잠깐 쥐고만 있어도
/// 거절되므로, 기다려서 풀릴 수 있는 까닭이면 조금씩 기다렸다 다시 한다.
pub fn move_to(from: &std::path::Path, to: &std::path::Path) -> std::io::Result<()> {
    use std::io::ErrorKind::{AlreadyExists, CrossesDevices, NotFound};
    for wait in [20u64, 60, 150, 300] {
        match std::fs::rename(from, to) {
            Err(e) if !matches!(e.kind(), NotFound | CrossesDevices | AlreadyExists) => {
                std::thread::sleep(std::time::Duration::from_millis(wait));
            }
            done => return done,
        }
    }
    std::fs::rename(from, to)
}

/// 한 줄 기록(자료 폴더의 plop.log). 받은 글 내용은 적지 않는다.
pub fn log(line: &str) {
    crate::logs::line(line);
}

#[macro_export]
macro_rules! note {
    ($($t:tt)*) => { $crate::util::log(&format!($($t)*)) };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_line_is_cut_where_its_words_end() {
        assert_eq!(clip("짧은 말", 10), "짧은 말");
        assert_eq!(clip("한 문장이에요. 둘째 문장은 길어요", 12), "한 문장이에요.");
        assert_eq!(clip("판 1.16 에서 달라진 것을 모아 적은 글", 14), "판 1.16 에서 달라진…");
        assert_eq!(clip("띄어쓰기없이이어지는말", 5), "띄어쓰기…");
        assert_eq!(plain(&serde_json::json!(" `npx`  를\n쓴다 "), 20), "npx 를 쓴다");
    }
    #[test]
    fn a_moved_clock_moves_only_the_thread_that_asked() {
        let real = now();
        clock::stand_at(1_700_000_000.0);
        assert!((now() - 1_700_000_000.0).abs() < 1.0);
        assert!(std::thread::spawn(now).join().unwrap() >= real);
        clock::back();
        assert!(now() >= real);
    }
    #[test]
    fn a_name_survives_the_trip_through_an_address() {
        assert_eq!(url_part("거실 PC/1"), "%EA%B1%B0%EC%8B%A4%20PC%2F1");
        for s in ["거실 PC/1", "100%", "100%ab.txt", "a+b", "%", "%+1", "~/x?y=1&z#w"] {
            assert_eq!(from_url(&url_part(s)), s);
        }
        for s in ["100%", "100%ab.txt", "%+1", "%zz", "%2"] {
            assert_eq!(from_url(s), s);
        }
    }

    #[test]
    fn a_word_gets_the_ending_that_fits() {
        assert_eq!([tie("달력", "을", "를"), tie("시트", "은", "는"), tie("Gmail", "이", "가")], ["달력을", "시트는", "Gmail이"]);
        let texts = [
            "Gmail을 이어 주세요.",
            "시트를 이어 주세요.",
            "Claude가 끝맺는 말 없이 멈춰서 한 번 더 물었어요.",
            "Gmail은 이미 이어져 있어요 (claude.ai). 일에서 그대로 써요.",
        ];
        let left: Vec<String> = crate::testing::without_english(texts).into_iter().filter(|t| !t.starts_with("Connect 시트")).collect();
        assert!(left.is_empty(), "{left:#?}");
    }

    #[test]
    fn a_folder_moves_once_the_file_inside_is_let_go() {
        let at = std::env::temp_dir().join(format!("plop-move-{}", token(6)));
        write_file(&at.join("가/글.txt"), "글".as_bytes()).unwrap();
        // 윈도우는 안의 파일이 열려 있으면 폴더를 옮기지 못하고, 다른 곳에서는 그냥 옮겨진다
        let held = std::fs::File::open(at.join("가/글.txt")).unwrap();
        let free = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(100));
            drop(held);
        });
        move_to(&at.join("가"), &at.join("나")).unwrap();
        free.join().unwrap();
        assert!(at.join("나/글.txt").is_file() && !at.join("가").exists());
        assert_eq!(move_to(&at.join("가"), &at.join("다")).unwrap_err().kind(), std::io::ErrorKind::NotFound);
        std::fs::remove_dir_all(at).unwrap();
    }

    #[test]
    fn cuts_by_letters() {
        assert_eq!(cut("가나다라마", 5), "가나다라마");
        assert_eq!(cut("가나다라마바", 5), "가나다라…");
        assert_eq!(one_line(" a\n b  c "), "a b c");
    }
    #[test]
    fn final_consonant() {
        assert!(jong("일"));
        assert!(!jong("메모"));
    }
}
