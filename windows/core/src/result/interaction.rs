//! 이미 결과로 허용된 HTML의 여는 방식을 표시한다. 실행하거나 접근 권한을 바꾸지 않는다.
use super::files::Found;
use regex::bytes::Regex;
use serde_json::Value;
use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom};
use std::path::PathBuf;
use std::sync::{LazyLock, Mutex};
use std::time::SystemTime;

type Hint = Option<&'static str>;
type Cache = HashMap<PathBuf, (SystemTime, u64, Hint)>;
static CACHE: LazyLock<Mutex<Cache>> = LazyLock::new(|| Mutex::new(HashMap::new()));

pub(crate) fn mark(f: &Found, out: &mut Value) {
    if f.kind == "html" {
        if let Some(hint) = inspect(f) {
            out["interaction"] = hint.into();
        }
    }
}

fn inspect(f: &Found) -> Hint {
    const EDGE: u64 = 64 * 1024;
    let meta = f.path.symlink_metadata().ok().filter(|m| m.is_file())?;
    let (time, size) = (meta.modified().ok()?, meta.len());
    if let Some((ts, len, hint)) = CACHE.lock().ok()?.get(&f.path) {
        if *ts == time && *len == size {
            return *hint;
        }
    }
    let mut file = std::fs::File::open(&f.path).ok()?;
    let mut buf = Vec::with_capacity(size.min(EDGE * 2) as usize + 1);
    if size > EDGE * 2 {
        std::io::Read::by_ref(&mut file).take(EDGE).read_to_end(&mut buf).ok()?;
        buf.push(0);
        file.seek(SeekFrom::End(-(EDGE as i64))).ok()?;
    }
    file.take(2 * EDGE).read_to_end(&mut buf).ok()?;
    let hint = detect(&buf);
    let mut cache = CACHE.lock().ok()?;
    if cache.len() >= 192 {
        cache.clear();
    }
    cache.insert(f.path.clone(), (time, size, hint));
    hint
}

// 글에 적힌 파일명·주제만 보고 재생을 약속하지 않는다. 근거가 모호하면 '웹페이지 열기'.
fn detect(data: &[u8]) -> Hint {
    static EVENT: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"(?i-u)(?:\bon(?:click|submit|input|change|pointerdown|touchstart)\s*=|\.addeventlistener\s*\(\s*["'](?:click|submit|input|change|pointerdown|touchstart|keydown)["'])"#).unwrap()
    });
    static WIDGET: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#"(?i-u)<(?:details|select|textarea)\b|<input\b[^>]*\btype\s*=\s*['"]?(?:range|color|checkbox|radio)\b"#).unwrap());
    static AUDIO: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i-u)<audio\b[^>]*\scontrols\b").unwrap());
    static PLAY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i-u)\.play\s*\(|\bcreate(?:bufferSource|oscillator)\s*\(").unwrap());
    static SOUND: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i-u)(?:\bnew\s+Audio\s*\(|<audio\b|data:audio/|\b(?:webkit)?AudioContext\b)").unwrap());
    static COMMENT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s-u)<!--.*?-->").unwrap());
    let html = COMMENT.replace_all(data, &b""[..]);
    let event = EVENT.is_match(&html);
    if AUDIO.is_match(&html) || event && PLAY.is_match(&html) && SOUND.is_match(&html) {
        Some("listen")
    } else if event || WIDGET.is_match(&html) {
        Some("try")
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn show_only_actions_present_in_the_file() {
        assert_eq!(detect(br#"<h1>Music</h1><button>play</button><!-- <audio controls> -->"#), None);
        assert_eq!(detect(b"<a href='#more'>read</a>"), None);
        assert_eq!(detect(b"<details><summary>Info</summary></details>"), Some("try"));
        assert_eq!(detect(b"<input type='radio'>"), Some("try"));
        assert_eq!(detect(b"<script>el.addEventListener( 'input', sync)</script>"), Some("try"));
        assert_eq!(detect(b"<script>go.onclick=()=>video.play()</script>"), Some("try"));
        assert_eq!(detect(b"<audio src='data:audio/wav;base64,...' controls></audio>"), Some("listen"));
        assert_eq!(detect(b"<script>go.onclick=()=>new Audio(uri).play()</script>"), Some("listen"));
        assert_eq!(detect(b"<script>const ctx=new AudioContext();go.onclick=()=>ctx.createOscillator().start()</script>"), Some("listen"));
    }
}
