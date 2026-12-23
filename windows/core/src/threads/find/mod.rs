//! 찾기(server/find.py, history_search.py). AI 를 쓰지 않고 이 PC 의 파일과 plop 이 한 일·대화·기록에서 바로 찾는다.
//!
//! 찾아 준 파일은 서명한 표(/found/표)로만 연다. 찾아 준 적 없는 자리나 비밀 파일은 열리지 않는다.
mod files;
mod past;
mod query;

use crate::http::FileReply;
use crate::prelude::*;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use hmac::{Hmac, KeyInit, Mac};
use regex::Regex;
use sha2::Sha256;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

const MB: u64 = 1024 * 1024;
const QUERY_MAX: usize = 200;
/// 찾은 파일의 표에 서명하는 열쇠의 이름
const KEY: &str = "found.key";

/// 어디서도 찾지 않는 것: 비밀 파일, 숨은 폴더, 프로그램이 만든 찌꺼기. 자리 나눔은 / 로 바꿔서 본다.
static NEVER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)(^|/)(\.[^/]+|~\$[^/]*|\$[^/]+|node_modules|site-packages|venv|__pycache__|AppData|Library|thumbs|cache|caches|build|dist|desktop\.ini|Thumbs\.db)(/|$)|(^|/)(secrets?|credentials?|id_[rd]sa[^/]*)(/|$)|\.(key|pem|p12|pfx|kdbx)$|token|oauth",
    )
    .expect("고정 정규식")
});

fn slashed(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "/")
}

/// 찾는 폴더들(있는 것만). 바탕 화면과 문서가 OneDrive 로 옮겨진 PC 도 있다.
fn roots() -> Vec<PathBuf> {
    let home = conf::home();
    let set = conf::get();
    let given: Vec<PathBuf> = set["find"]["roots"].as_array().into_iter().flatten().map(|p| home.join(st(p).trim_start_matches(['~', '/', '\\']))).collect();
    let mut want = if given.is_empty() { vec![conf::work_dir()] } else { given };
    if want.len() == 1 {
        let clouds = std::env::var_os("OneDrive").map(PathBuf::from);
        for base in std::iter::once(home).chain(clouds) {
            want.extend(["Downloads", "Desktop", "Documents", "Pictures/Screenshots", "바탕 화면", "문서"].iter().map(|d| base.join(d)));
        }
    }
    let mut out: Vec<PathBuf> = vec![];
    for p in want.into_iter().filter_map(|p| p.canonicalize().ok()).filter(|p| p.is_dir()) {
        if !out.contains(&p) {
            out.push(p);
        }
    }
    out
}

/// 폴더를 사람이 알아볼 이름으로.
fn root_name(p: &Path) -> String {
    if conf::work_dir().canonicalize().is_ok_and(|w| w == p) {
        return "작업 폴더".into();
    }
    let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    match name.as_str() {
        "Downloads" => "다운로드".into(),
        "Desktop" => "바탕 화면".into(),
        "Documents" => "문서".into(),
        "Pictures" => "사진".into(),
        "Screenshots" => "스크린샷".into(),
        _ => name,
    }
}

/// 밖에 보여도 되는 파일인가: 찾는 폴더나 받은 첨부 안이고, 비밀 파일이 아니다.
pub fn allowed(path: &Path) -> bool {
    let Ok(p) = path.canonicalize() else { return false };
    let mut all = roots();
    all.extend(conf::attach_dir().canonicalize());
    all.iter().any(|r| p.strip_prefix(r).is_ok_and(|rel| !rel.as_os_str().is_empty() && !NEVER.is_match(&slashed(rel))))
}

// ---------------------------------------------------------------- 파일을 여는 표
fn sign(raw: &[u8]) -> Option<String> {
    let key = crate::os::secret_get(KEY).filter(|k| k.len() >= 16).or_else(|| {
        let made = token(32).into_bytes();
        crate::os::secret_set(KEY, &made).ok().map(|_| made)
    })?;
    let mut mac = Hmac::<Sha256>::new_from_slice(&key).ok()?;
    mac.update(raw);
    Some(mac.finalize().into_bytes().iter().take(10).map(|b| format!("{b:02x}")).collect())
}

fn ticket(path: &Path) -> Option<String> {
    let raw = path.to_str()?.as_bytes();
    Some(format!("{}.{}", URL_SAFE_NO_PAD.encode(raw), sign(raw)?))
}

/// 표를 진짜 자리로. 서명이 틀리거나 이제 찾아 주면 안 되는 자리면 None.
fn resolve(ticket: &str) -> Option<PathBuf> {
    let (b, sig) = ticket.rsplit_once('.')?;
    let raw = URL_SAFE_NO_PAD.decode(b).ok()?;
    if sign(&raw)? != sig {
        return None;
    }
    Some(PathBuf::from(String::from_utf8(raw).ok()?)).filter(|p| p.is_file() && allowed(p))
}

/// 그대로 보일 수 있는 것의 형식. 웹 문서와 svg 는 글로 보인다.
fn inline(ext: &str) -> Option<&'static str> {
    Some(match ext {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "bmp" => "image/bmp",
        "avif" => "image/avif",
        "pdf" => "application/pdf",
        "mp4" | "m4v" => "video/mp4",
        "mov" => "video/quicktime",
        "webm" => "video/webm",
        "mp3" => "audio/mpeg",
        "m4a" => "audio/mp4",
        "wav" => "audio/wav",
        "aac" => "audio/aac",
        "ogg" | "oga" => "audio/ogg",
        "opus" => "audio/opus",
        "flac" => "audio/flac",
        "md" | "txt" | "csv" | "json" | "html" | "htm" | "svg" => "text/plain; charset=utf-8",
        _ => return None,
    })
}

fn ext_of(p: &Path) -> String {
    p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}

fn found(rq: &Rq) -> Result<(PathBuf, String), Bad> {
    let Some(p) = resolve(rq.s(0)) else { return bad(404, "그 파일은 이제 열 수 없어요.") };
    let ext = ext_of(&p);
    let most = if ["mp4", "mov", "m4v", "webm"].contains(&ext.as_str()) { 100 * MB } else { 50 * MB };
    if p.metadata().map_or(0, |m| m.len()) > most {
        return bad(413, "파일이 커서 여기서는 열 수 없어요. PC 에서 열어 주세요.");
    }
    Ok((p, ext))
}

fn r_found(_: &A, rq: &Rq) -> Res {
    let (path, ext) = found(rq)?;
    let mut reply = FileReply { ctype: inline(&ext).unwrap_or("application/octet-stream").into(), ..Default::default() };
    reply.headers.push(("x-content-type-options", "nosniff".into()));
    if inline(&ext).is_none() {
        let name: String = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let name: String =
            name.bytes().map(|b| if b.is_ascii_alphanumeric() || b"._-".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
        reply.headers.push(("content-disposition", format!("attachment; filename*=UTF-8''{name}")));
    }
    reply.path = path;
    Ok(Reply::File(reply))
}

/// 작은 그림. 그림 파일은 그대로 주고 나머지는 화면이 종류 아이콘을 보인다.
fn r_thumb(_: &A, rq: &Rq) -> Res {
    let (path, ext) = found(rq)?;
    match inline(&ext).filter(|c| c.starts_with("image/")) {
        Some(ctype) => Ok(Reply::File(FileReply { path, ctype: ctype.into(), ..Default::default() })),
        None => bad(404, "미리 볼 수 없는 파일이에요."),
    }
}

/// 찾는다. 어디서(place: file, photo, plop, talk, note)인지 말하지 않았으면 말을 보고 고른다.
pub fn look(s: &Store, said: &str, place: &str, limit: usize) -> Value {
    let said = head(said.trim(), QUERY_MAX);
    let (place, q) = match place {
        "file" | "photo" | "plop" | "talk" | "note" | "outside" => (place.to_string(), said),
        _ => query::guess(&said),
    };
    let ask = query::read(&q);
    let mut out = match place.as_str() {
        "plop" => past::jobs(s, &ask, limit),
        "talk" => past::talk(s, &ask, limit),
        "note" => past::notes(s, &ask, limit),
        // 바깥 서비스를 이어 찾는 길은 이 판에 없다
        "outside" => json!({"items": [], "say": ""}),
        _ => files::find(&q, place == "photo", limit),
    };
    out["where"] = json!(place);
    out["q"] = json!(q);
    out
}

/// 자리를 아는 파일 하나를 찾은 파일과 같은 모양으로. 보여도 되는 파일이 아니면 None.
pub fn one(path: &Path) -> Option<Value> {
    files::one(path.canonicalize().ok().filter(|p| p.is_file() && allowed(p))?)
}

/// GET /find?q=찾을 말&where=file|photo|plop|talk|note&limit=12
fn r_find(app: &A, rq: &Rq) -> Res {
    let (s, limit) = (&app.store, rq.q_int("limit", 12, 1, 50) as usize);
    let place = rq.q("where").unwrap_or("");
    let mut out = look(s, rq.q("q").unwrap_or(""), place, limit);
    if place == "plop" {
        let ask = query::read(st(&out["q"]));
        out["talk"] = past::talk(s, &ask, 3)["items"].take();
        out["notes"] = past::notes(s, &ask, 3)["items"].take();
    }
    out["ok"] = json!(true);
    Ok(out.into())
}

pub fn routes(r: &mut Router) {
    r.get("/find", r_find);
    r.get("/found/{s}/thumb", r_thumb);
    r.get("/found/{s}", r_found);
}

/// 언제였는지: 오늘 14:05, 어제 09:10, 12월 3일, 2025년 1월 2일
fn day_text(at: f64) -> String {
    let today = midnight(now());
    match at {
        t if day(t) == day(now()) => format!("오늘 {}", hm(t)),
        t if t >= today - 86400.0 && t < today => format!("어제 {}", hm(t)),
        t if fmt("%Y", t) == fmt("%Y", now()) => fmt("%-m월 %-d일", t),
        t => fmt("%Y년 %-m월 %-d일", t),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secrets_and_leftovers_are_never_found() {
        for p in ["/a/.env", "/node_modules/a.js", "/AppData/Local/x.txt", "/a/id_rsa", "/a/server.pem", "/a/~$보고서.docx", "/token.txt"] {
            assert!(NEVER.is_match(p), "{p}");
        }
        for p in ["/여행/일정.xlsx", "/a/보고서.docx", "/building/표.csv"] {
            assert!(!NEVER.is_match(p), "{p}");
        }
    }

    #[test]
    fn a_forged_ticket_opens_nothing() {
        let raw = URL_SAFE_NO_PAD.encode("/etc/passwd");
        assert!(resolve(&format!("{raw}.0123456789abcdef0123")).is_none());
        assert!(resolve("없는 표").is_none());
    }
}
