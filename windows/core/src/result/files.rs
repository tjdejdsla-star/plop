//! 결과 파일 찾기와 내주기(server/worker.py 의 result_path_*, server/server.py 의 _result_file·_media_file).
//! 내주는 것은 AI 가 결과로 적은 것 가운데 작업 폴더 안에 정말 있는 파일뿐이다. plop 의 자료와 비밀로 보이는 이름은 내주지 않는다.
use super::plain::{grp, has, rx};
use crate::http::{bad, Blob, FileReply, Reply, Res};
use crate::util::{ext, from_url, nfc, url_part};
use crate::{conf, paths};
use parking_lot::Mutex;
use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};
use std::sync::LazyLock;
use std::time::{Duration, Instant};

const MB: u64 = 1024 * 1024;

/// 화면이 어떻게 보일지: image text html pdf video audio file
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub path: PathBuf,
    pub kind: &'static str,
    pub ctype: &'static str,
}

const KINDS: &[(&str, &str, &str)] = &[
    ("png", "image", "image/png"),
    ("jpg jpeg", "image", "image/jpeg"),
    ("gif", "image", "image/gif"),
    ("webp", "image", "image/webp"),
    ("svg", "image", "image/svg+xml"),
    ("bmp", "image", "image/bmp"),
    ("avif", "image", "image/avif"),
    ("md txt csv json py js ts css sh ps1 bat sql yml yaml toml xml", "text", "text/plain; charset=utf-8"),
    ("html htm", "html", "text/plain; charset=utf-8"),
    ("pdf", "pdf", "application/pdf"),
    ("mp4", "video", "video/mp4"),
    ("mov", "video", "video/quicktime"),
    ("m4v", "video", "video/x-m4v"),
    ("webm", "video", "video/webm"),
    ("mp3", "audio", "audio/mpeg"),
    ("m4a", "audio", "audio/mp4"),
    ("wav", "audio", "audio/wav"),
    ("aac", "audio", "audio/aac"),
    ("ogg oga", "audio", "audio/ogg"),
    ("opus", "audio", "audio/opus"),
    ("flac", "audio", "audio/flac"),
    ("aiff aif", "audio", "audio/aiff"),
    ("caf", "audio", "audio/x-caf"),
    ("hwp", "file", "application/x-hwp"),
    ("hwpx", "file", "application/vnd.hancom.hwpx"),
    ("xlsx", "file", "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"),
    ("docx", "file", "application/vnd.openxmlformats-officedocument.wordprocessingml.document"),
    ("pptx", "file", "application/vnd.openxmlformats-officedocument.presentationml.presentation"),
    ("xls", "file", "application/vnd.ms-excel"),
    ("doc", "file", "application/msword"),
    ("ppt", "file", "application/vnd.ms-powerpoint"),
    ("zip", "file", "application/zip"),
];

rx!(SECRET, r"(?i)(^|[/\\])(\.env|secrets?|credentials?)([/\\]|$)|\.key$|token|oauth");
rx!(LINKED, r"\]\(\s*<?([^)>]+?)>?\s*\)");
rx!(WINDOWS_PLACE, r"^/?[A-Za-z]:[\\/]");
rx!(LOG, r"작업[ _-]?기록[^/\\]*\.(md|txt)$");

pub fn kind_of(p: &Path) -> Option<(&'static str, &'static str)> {
    let e = ext(p);
    KINDS.iter().find(|k| k.0.split(' ').any(|x| x == e)).map(|k| (k.1, k.2))
}

// ---------------------------------------------------------------- 적힌 글 → 진짜 자리
/// '파일:' 줄의 값에서 자리만 꺼낸다: 링크 [이름](주소), <주소>, `주소`, file://, %XX, ~ 를 푼다.
pub fn unwrap(raw: &str) -> String {
    const QUOTES: [char; 6] = ['`', '"', '\'', ' ', '<', '>'];
    const ENDS: [char; 5] = ['.', ',', ';', ':', '*'];
    let s = raw.trim().trim_matches('*').trim_end_matches(ENDS).trim_matches(QUOTES);
    let s = match LINKED.captures(s) {
        Ok(Some(c)) => grp(&c, 1),
        _ => s,
    };
    let s = s.trim().trim_matches(QUOTES);
    let low = s.to_lowercase();
    let s = if low.starts_with("file://") { s[7..].strip_prefix("localhost").unwrap_or(&s[7..]) } else { s };
    let s = if s.contains('%') { from_url(s) } else { s.to_string() };
    // file:///C:/… 는 빗금 하나가 앞에 남는다
    let s = if has(&WINDOWS_PLACE, &s) { s.trim_start_matches('/').to_string() } else { s };
    let s = match s.strip_prefix('~') {
        Some(rest) => conf::home().join(rest.trim_start_matches(['/', '\\'])).to_string_lossy().into_owned(),
        None => s,
    };
    s.trim_end_matches(['.', ',', ';', ':', ')']).to_string()
}

/// 작업 폴더 기준의 온전한 자리. 이 PC 디스크의 여느 자리가 아니면 None. 윈도우 밖에서도 \ 를 폴더 나눔으로 읽는다.
pub fn full(place: &str) -> Option<PathBuf> {
    in_dir(&conf::work_dir(), place)
}

/// 도구 기록의 상대 경로는 도구를 실행한 폴더에서부터 읽는다.
pub(crate) fn in_dir(dir: &Path, place: &str) -> Option<PathBuf> {
    let p = if cfg!(windows) { place.to_string() } else { place.replace('\\', "/") };
    paths::plain(place).then(|| dir.join(p))
}

/// 링크를 풀고 군더더기(`\\?\`)를 뗀 진짜 자리. 없는 파일이면 None.
pub fn real(p: &Path) -> Option<PathBuf> {
    let r = std::fs::canonicalize(p).ok()?;
    let s = r.to_string_lossy();
    match s.strip_prefix(r"\\?\") {
        Some(rest) if !rest.starts_with("UNC") => Some(PathBuf::from(rest)),
        _ => Some(r),
    }
}

/// 작업 폴더나 자료 폴더처럼 파일마다 되묻는 자리의 진짜 자리. 상태 하나에 수백 번 물으므로 몇 초 동안은 푼 것을 다시 쓴다.
fn root(p: PathBuf) -> Option<PathBuf> {
    const FRESH: Duration = Duration::from_secs(5);
    static KEPT: LazyLock<Mutex<HashMap<PathBuf, (Instant, PathBuf)>>> = LazyLock::new(Mutex::default);
    if let Some((at, r)) = KEPT.lock().get(&p) {
        if at.elapsed() < FRESH {
            return Some(r.clone());
        }
    }
    let r = real(&p)?;
    KEPT.lock().insert(p, (Instant::now(), r.clone()));
    Some(r)
}

/// 작업 폴더 안이면 그 안에서의 자리(나눔은 /), 밖이면 그대로.
pub fn relative(p: &Path) -> String {
    let text = p.to_string_lossy().into_owned();
    let inside = |root: &Path, p: &Path| p.strip_prefix(root).ok().map(|r| r.components().filter_map(part).collect::<Vec<_>>().join("/"));
    let work = conf::work_dir();
    let Some(at) = full(&text) else { return text };
    let real_in = || inside(&root(work.clone())?, &real(&at)?);
    inside(&work, &at).or_else(real_in).unwrap_or(text)
}

fn part(c: Component) -> Option<String> {
    match c {
        Component::Normal(s) => Some(s.to_string_lossy().into_owned()),
        Component::ParentDir => Some("..".into()),
        _ => None,
    }
}

/// 적힌 자리에 있으면 그것. 없으면 결과를 두는 폴더에서 같은 이름을 찾는다(하나뿐일 때만).
pub fn find(place: &str) -> Option<PathBuf> {
    if place.is_empty() || place == "없음" {
        return None;
    }
    let p = full(place)?;
    if p.exists() {
        return Some(p);
    }
    let name = place.rsplit(['/', '\\']).next().filter(|n| n.contains('.'))?;
    let mut hits: Vec<PathBuf> = [conf::drafts_dir(), conf::workshop_dir()].iter().map(|d| d.join(name)).filter(|p| p.is_file()).collect();
    hits.dedup();
    (hits.len() == 1).then(|| hits.remove(0))
}

// ---------------------------------------------------------------- 내줘도 되는 파일인가
/// 결과로 보일 수 있는 파일. 작업 폴더 밖, plop 의 자료, 비밀로 보이는 이름, 너무 크거나 빈 것은 아니다.
pub fn look(place: &str) -> Option<Found> {
    fits(workspace_path(place)?)
}

/// 결과와 같은 범위에서만 작업 설정을 확인한다. 내려받을 수 있는 파일 종류는 늘리지 않는다.
pub(crate) fn workspace_path(place: &str) -> Option<PathBuf> {
    if place.is_empty() || has(&SECRET, place) {
        return None;
    }
    let p = real(&full(place)?)?;
    let inner = p.strip_prefix(root(conf::work_dir())?).ok()?;
    let hidden = inner.components().any(|c| c.as_os_str().to_string_lossy().starts_with('.'));
    if hidden || has(&SECRET, &inner.to_string_lossy()) || ours(&p) {
        return None;
    }
    Some(p)
}

/// 일의 결과로 보일 수 있는 파일. 작업 폴더 밖이라도 찾아 주는 폴더(문서, 다운로드 …)에 있는 그림·영상·소리·문서면 보인다.
pub fn seen(place: &str) -> Option<Found> {
    look(place).or_else(|| {
        let p = real(&full(place).filter(|_| !has(&SECRET, place))?)?;
        let free = crate::threads::find::allowed(&p) && !ours(&p);
        fits(p).filter(|f| free && !["text", "html"].contains(&f.kind))
    })
}

fn ours(p: &Path) -> bool {
    root(conf::data()).is_some_and(|d| p.starts_with(d))
}

/// 열어 보일 수 있는 종류와 크기인가. 어디에 있는 파일인지는 부르는 쪽이 정한다.
pub(crate) fn fits(p: PathBuf) -> Option<Found> {
    let (kind, ctype) = kind_of(&p)?;
    let meta = std::fs::metadata(&p).ok().filter(|m| m.is_file())?;
    let limit = match kind {
        "video" => 100 * MB,
        "audio" => 50 * MB,
        _ => 20 * MB,
    };
    if meta.len() == 0 || meta.len() > limit || (kind == "image" && !is_picture(&p)) {
        return None;
    }
    Some(Found { path: p, kind, ctype })
}

/// 이름만 그림인 것이 아니라 정말 그림인지 머리글로 본다.
fn is_picture(p: &Path) -> bool {
    use std::io::Read;
    let mut b = Vec::new();
    if std::fs::File::open(p).and_then(|f| f.take(4096).read_to_end(&mut b)).is_err() {
        return false;
    }
    match ext(p).as_str() {
        "png" => b.starts_with(b"\x89PNG"),
        "jpg" | "jpeg" => b.starts_with(b"\xff\xd8"),
        "gif" => b.starts_with(b"GIF87a") || b.starts_with(b"GIF89a"),
        "webp" => b.starts_with(b"RIFF") && b.get(8..12) == Some(b"WEBP"),
        "svg" => String::from_utf8_lossy(&b).to_lowercase().contains("<svg"),
        _ => !b.is_empty(),
    }
}

/// 보여 줄 이름. Mac 은 한글을 자모로 풀어 적어 두기도 한다.
pub fn name(p: &Path) -> String {
    p.file_name().map(|n| nfc(&n.to_string_lossy()).into_owned()).unwrap_or_default()
}

/// 고친 때(초). 모르면 0.
pub fn stamp(p: &Path) -> u64 {
    std::fs::metadata(p).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0)
}

// ---------------------------------------------------------------- 내주기
/// 눌러 보는 페이지가 많아 그 페이지 안의 스크립트만 돌게 한다. plop 의 쿠키와 주소에는 닿지 못하고, 바깥으로 보내지도 못한다.
pub const PAGE_CSP: &str = "sandbox allow-scripts; default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline' https://cdn.jsdelivr.net https://fonts.googleapis.com; font-src data: https://cdn.jsdelivr.net https://fonts.gstatic.com; img-src data: blob:; media-src data: blob:; base-uri 'none'; form-action 'none'";
pub const MEDIA_CSP: &str = "sandbox; default-src 'none'; style-src 'unsafe-inline'; img-src 'self' data: blob:; media-src 'self' data: blob:";
pub const PICTURE_CSP: &str = "sandbox; default-src 'none'; style-src 'unsafe-inline'; img-src data:; font-src data:";

/// 파일 하나를 내준다. save 면 내려받기로.
pub fn send(f: &Found, save: bool) -> Res {
    if !f.path.is_file() {
        return bad(404, "파일을 열지 못했어요.");
    }
    let (rule, ctype) = match f.kind {
        "html" => (PAGE_CSP, "text/html; charset=utf-8"),
        "image" => (PICTURE_CSP, f.ctype),
        _ => (MEDIA_CSP, f.ctype),
    };
    let mut headers = guarded(rule);
    if save || f.kind == "file" {
        headers.push(("content-disposition", format!("attachment; filename*=UTF-8''{}", url_part(&name(&f.path)))));
    } else if f.kind == "text" {
        if let Some(t) = wide(&f.path) {
            return Ok(Reply::Bytes(Blob { ctype: ctype.into(), body: t.into(), headers }));
        }
    } else if f.kind == "html" {
        if let Some(t) = super::whole::page(&f.path) {
            return Ok(Reply::Bytes(Blob { ctype: ctype.into(), body: t.into(), headers }));
        }
    }
    Ok(Reply::File(FileReply { path: f.path.clone(), ctype: ctype.into(), headers }))
}

/// 결과를 내줄 때 늘 붙이는 머리말.
pub fn guarded(rule: &str) -> Vec<(&'static str, String)> {
    vec![("cache-control", "no-store".into()), ("referrer-policy", "no-referrer".into()), ("content-security-policy", rule.into())]
}

/// AI 가 과정을 적어 둔 파일인가(…작업기록.md). 결과물이 아니라 과정의 작업 기록에서 읽는다.
pub fn is_log(name: &str) -> bool {
    has(&LOG, name)
}

/// 글 파일을 읽는다(앞의 limit 바이트).
pub fn text_of(p: &Path, limit: u64) -> String {
    use std::io::Read;
    let mut b = vec![];
    let _ = std::fs::File::open(p).and_then(|f| f.take(limit).read_to_end(&mut b));
    unwide(&b).unwrap_or_else(|| String::from_utf8_lossy(b.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&b)).into_owned())
}

/// 윈도우에서는 메모장과 PowerShell 이 글을 UTF-16 으로 적어 두기도 한다. 그런 파일이면 풀어 준 글.
fn wide(p: &Path) -> Option<String> {
    use std::io::Read;
    let mut b = [0; 2];
    std::fs::File::open(p).and_then(|mut f| f.read_exact(&mut b)).ok()?;
    unwide(&b).and_then(|_| unwide(&std::fs::read(p).ok()?))
}

fn unwide(b: &[u8]) -> Option<String> {
    let read: fn([u8; 2]) -> u16 = match b.get(..2)? {
        b"\xff\xfe" => u16::from_le_bytes,
        b"\xfe\xff" => u16::from_be_bytes,
        _ => return None,
    };
    let units: Vec<u16> = b[2..].chunks_exact(2).map(|c| read([c[0], c[1]])).collect();
    Some(String::from_utf16_lossy(&units))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use serde_json::json;

    /// 새로 만든 작업 폴더.
    pub struct Room(pub PathBuf);

    impl std::ops::Deref for Room {
        type Target = PathBuf;
        fn deref(&self) -> &PathBuf {
            &self.0
        }
    }

    impl Room {
        /// 이 폴더를 자료로 쓰는 plop 하나.
        pub fn app(&self) -> crate::app::A {
            static RT: std::sync::LazyLock<tokio::runtime::Runtime> = std::sync::LazyLock::new(|| tokio::runtime::Runtime::new().unwrap());
            crate::app::App::new(RT.handle().clone()).unwrap()
        }
    }

    pub fn room() -> Room {
        crate::temp::data("result");
        let d = crate::temp::folder("result");
        std::fs::create_dir_all(d.join("work/작업실/drafts")).unwrap();
        std::fs::create_dir_all(d.join("work/.git")).unwrap();
        conf::save(json!({"work_dir": d.join("work").to_string_lossy()})).unwrap();
        Room(d.join("work"))
    }

    #[test]
    fn text_saved_by_powershell_is_readable() {
        let work = room();
        let p = work.join("a.txt");
        let wide: Vec<u8> = [0xff, 0xfe].into_iter().chain("한글 결과".encode_utf16().flat_map(u16::to_le_bytes)).collect();
        std::fs::write(&p, wide).unwrap();
        assert_eq!(text_of(&p, 1000), "한글 결과");
        assert!(matches!(send(&look("a.txt").unwrap(), false), Ok(Reply::Bytes(b)) if b.body == "한글 결과".as_bytes()));
        std::fs::write(&p, "\u{feff}그냥 글").unwrap();
        assert_eq!(text_of(&p, 1000), "그냥 글");
        assert!(matches!(send(&look("a.txt").unwrap(), false), Ok(Reply::File(_))));
    }

    #[test]
    fn a_place_is_read_however_it_is_written() {
        assert_eq!(unwrap("[보고서](file:///C:/Users/kim/a%20b.md)"), "C:/Users/kim/a b.md");
        assert_eq!(unwrap("`작업실/drafts/a.md`."), "작업실/drafts/a.md");
        assert_eq!(unwrap("<drafts/a.md>"), "drafts/a.md");
        assert_eq!(unwrap(r"**C:\Work\a.md**"), r"C:\Work\a.md");
        assert_eq!(unwrap("file://localhost/tmp/a.md"), "/tmp/a.md");
        assert_eq!(unwrap("50%.md"), "50%.md");
    }
}
