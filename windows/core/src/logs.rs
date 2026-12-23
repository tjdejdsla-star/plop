//! 기록 한 파일(plop.log). 커지면 앞의 것을 plop.old.log 로 밀어 둔다.
use parking_lot::Mutex;
use std::io::Write;
use std::panic::PanicHookInfo;
use std::path::PathBuf;
use std::sync::Once;

static FILE: Mutex<Option<PathBuf>> = Mutex::new(None);
const MOST: u64 = 2_000_000;

pub fn open(path: PathBuf) {
    static HOOK: Once = Once::new();
    let _ = path.parent().map(std::fs::create_dir_all);
    *FILE.lock() = Some(path);
    HOOK.call_once(|| {
        let before = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |p| {
            line(&crash(p));
            before(p);
        }));
    });
}

/// 어디서 멈췄는지. 엮어 만든 말에는 다루던 글이 섞여 있어, 소스에 적힌 그대로의 말만 남긴다.
fn crash(p: &PanicHookInfo) -> String {
    let at = p.location().map(|l| format!("{}:{}", l.file(), l.line())).unwrap_or_default();
    let what = p.payload().downcast_ref::<&str>().copied().unwrap_or_default();
    format!("멈췄어요: {at} [{}] {what}", std::thread::current().name().unwrap_or("?"))
}

/// 한 줄 적는다. 어느 조각이 무엇을 적든 열쇠와 토큰은 여기서 가린다.
pub fn line(text: &str) {
    let text = crate::store::scrub(text, 0);
    let guard = FILE.lock();
    let stamp = crate::util::fmt("%m-%d %H:%M:%S", crate::util::now());
    if std::env::var_os("PLOP_LOG").is_some() || guard.is_none() {
        eprintln!("[plop] {stamp} {text}");
    }
    let Some(path) = guard.as_ref() else { return };
    if std::fs::metadata(path).map(|m| m.len() > MOST).unwrap_or(false) {
        let _ = std::fs::rename(path, path.with_extension("old.log"));
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(f, "{stamp} {text}");
    }
}

/// 그 말이 든 마지막 줄들. 기록의 끝 부분만 읽는다.
pub fn lines_with(word: &str, most: usize) -> Vec<String> {
    const END: usize = 400_000;
    let path = FILE.lock().clone();
    let all = path.and_then(|p| std::fs::read(p).ok()).unwrap_or_default();
    let end = String::from_utf8_lossy(&all[all.len().saturating_sub(END)..]);
    let hit: Vec<String> = end.lines().filter(|l| l.contains(word)).map(|l| crate::util::head(l.trim(), 240)).collect();
    hit[hit.len().saturating_sub(most)..].to_vec()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_crash_leaves_its_place_but_not_the_words_it_held() {
        static SEEN: Mutex<Vec<String>> = Mutex::new(vec![]);
        let me = std::thread::current().id();
        let before = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |p| {
            if std::thread::current().id() == me {
                SEEN.lock().push(crash(p));
            }
        }));
        let text = String::from("병원 예약");
        assert!(std::panic::catch_unwind(|| text[..1].to_string()).is_err());
        assert!(std::panic::catch_unwind(|| std::hint::black_box(None::<u8>).unwrap()).is_err());
        std::panic::set_hook(before);
        let seen = SEEN.lock();
        assert!(seen.iter().all(|l| l.contains("logs.rs:") && !l.contains("병원")), "{seen:?}");
        assert!(seen[1].contains("explicit panic"));
    }
}
