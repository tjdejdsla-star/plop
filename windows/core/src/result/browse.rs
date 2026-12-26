//! 결과 창의 '파일': 그 스레드나 프로젝트가 일하는 폴더를 둘러보고, 글을 읽고 찾고 고친다
//! (server/files.py 의 listing·read·search·write, server/workwhere.py 의 resolve).
//! 일하는 폴더 밖으로는 나가지 못하고, 비밀로 보이는 파일은 이름만 자물쇠로 보인다.
use super::files;
use crate::app::A;
use crate::conf;
use crate::http::*;
use crate::project::rules;
use crate::store::Store;
use crate::util::*;
use crate::{os, paths, permissions, work};
use serde_json::{json, Value};
use std::hash::Hasher;
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, Instant};
use std::{fs, io};

pub(super) const HIDE: [&str; 4] = [".git", ".DS_Store", "Thumbs.db", "desktop.ini"];
/// 열어도 볼 것이 없는 큰 폴더. 이름만 보인다
pub(super) const FOLD: [&str; 12] =
    ["node_modules", "build", "dist", "target", ".next", ".venv", "venv", "__pycache__", ".gradle", ".pytest_cache", ".mypy_cache", ".tox"];
const LIST_MAX: usize = 2000;
const TEXT_MAX: u64 = 512 * 1024;
const SEARCH_LIMIT: Duration = Duration::from_secs(10);
/// 이름으로 찾은 파일은 이만큼만
const NAMES: usize = 40;
const SEARCH_BYTES: u64 = 2 * 1024 * 1024;
/// 고치기 앞의 판을 파일마다 이만큼 남긴다
const KEEP: usize = 3;

pub fn routes(r: &mut Router) {
    r.get("/files", |app, rq| list(&asked(app, rq)?));
    r.get("/files/read", |app, rq| read(&asked(app, rq)?));
    r.get("/files/raw", |app, rq| raw(&asked(app, rq)?));
    r.get("/files/search", |app, rq| search(&asked(app, rq)?, rq));
    r.post("/files/write", write);
}

pub(super) fn asked(app: &A, rq: &Rq) -> Result<Spot, Bad> {
    spot(app, rq.q("where").unwrap_or(""), rq.q("path").unwrap_or(""))
}

pub(super) struct Spot {
    pub root: PathBuf,
    /// 뿌리에서 센 자리(/ 로 나눈다)
    pub rel: String,
    pub path: PathBuf,
    /// 비밀로 보이는 파일인가. 바로 가기와 윈도우의 짧은 이름(ENV~1)도 가리키는 파일의 이름으로 본다
    pub secret: bool,
}

pub(super) fn spot(app: &A, place: &str, path: &str) -> Result<Spot, Bad> {
    let root = resolve(app, place)?;
    let root = fs::canonicalize(&root).ok().filter(|p| p.is_dir()).ok_or_else(|| Bad::new(404, "그 폴더가 없어요."))?;
    let rel = path.replace('\\', "/").trim_matches('/').to_string();
    // .git 안의 글을 고치면 다음 git 명령이 그것을 돌린다
    if !paths::plain(path) || Path::new(&rel).components().any(|c| !matches!(c, Component::Normal(n) if !n.eq_ignore_ascii_case(".git"))) {
        return Err(Bad::new(403, "그 경로는 볼 수 없어요."));
    }
    let path = fs::canonicalize(root.join(&rel)).map_err(|_| Bad::new(404, "그 파일이 없어요."))?;
    // 바로 가기(링크)로 바깥을 가리키는 것도 막는다
    let Ok(inner) = path.strip_prefix(&root) else { return Err(Bad::new(403, "그 경로는 볼 수 없어요.")) };
    let secret = is_secret(&format!("/{rel}")) || is_secret(&format!("/{}", inner.to_string_lossy()));
    Ok(Spot { root, rel, secret, path })
}

/// thread:번호, project:이름, site:일 번호. 비어 있으면 작업 폴더.
pub fn resolve(app: &A, place: &str) -> Result<PathBuf, Bad> {
    let s = &app.store;
    let (kind, val) = place.split_once(':').unwrap_or((place, ""));
    let of_project = |name: &str| rules::dir(s, name);
    match (kind, val.parse::<i64>()) {
        ("", _) => Ok(conf::work_dir()),
        ("site", Ok(id)) => s.job(id).map(|j| work::folder_of(app, &j)).ok_or_else(|| Bad::new(404, "그 일의 작업 자리가 없어요.")),
        ("thread", Ok(id)) => {
            let project = s.one("SELECT project FROM threads WHERE id=?", [id]).and_then(|t| t.os("project").map(String::from));
            Ok(last_job(s, id).map(|j| work::folder_of(app, &j)).or_else(|| of_project(&project?)).unwrap_or_else(conf::work_dir))
        }
        ("project", _) if !val.trim().is_empty() => rules::must(s, val.trim()),
        _ => Err(Bad::new(400, "where 는 site:번호, thread:번호, project:이름 중 하나예요.")),
    }
}

fn last_job(s: &Store, thread: i64) -> Option<crate::store::Row> {
    s.job(s.one("SELECT ref FROM thread_items WHERE kind='job' AND thread=? ORDER BY ref DESC LIMIT 1", [thread])?.i("ref"))
}

fn seconds(m: &fs::Metadata) -> Option<u64> {
    m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok().map(|d| d.as_secs())
}

fn list(at: &Spot) -> Res {
    if !at.path.is_dir() {
        return bad(400, "폴더가 아니에요.");
    }
    let Ok(dir) = fs::read_dir(&at.path) else { return bad(403, "폴더를 읽지 못했어요.") };
    let mut items: Vec<(bool, String, Value)> = dir.flatten().filter_map(|e| item(&at.rel, &e)).collect();
    items.sort_by(|a, b| (!a.0, &a.1).cmp(&(!b.0, &b.1)));
    let more = items.len().saturating_sub(LIST_MAX);
    let rows: Vec<Value> = items.into_iter().take(LIST_MAX).map(|i| i.2).collect();
    let mut out = json!({"root": at.root.file_name().map(|n| n.to_string_lossy()), "path": at.rel, "items": rows});
    if more > 0 {
        out["more"] = json!(more);
    }
    Ok(out.into())
}

/// (폴더인가, 줄 세울 이름, 한 줄)
fn item(rel: &str, e: &fs::DirEntry) -> Option<(bool, String, Value)> {
    let name = e.file_name().to_string_lossy().into_owned();
    if HIDE.contains(&name.as_str()) {
        return None;
    }
    let m = fs::metadata(e.path()).ok();
    let dir = m.as_ref().is_some_and(fs::Metadata::is_dir);
    let mut v = json!({"name": name, "dir": dir});
    if is_secret(&format!("{rel}/{name}")) {
        v["locked"] = json!(true);
    }
    if dir && FOLD.contains(&name.as_str()) {
        v["folded"] = json!(true);
    } else {
        v["size"] = json!(m.as_ref().filter(|_| !dir).map(fs::Metadata::len));
        v["mtime"] = json!(m.as_ref().and_then(seconds));
    }
    Some((dir, name.to_lowercase(), v))
}

fn read(at: &Spot) -> Res {
    if at.path.is_dir() {
        return bad(400, "폴더예요. GET /files 로 보세요.");
    }
    if at.secret {
        return bad(403, "비밀 파일이라 열 수 없어요.");
    }
    let Ok(m) = fs::metadata(&at.path) else { return bad(404, "그 파일이 없어요.") };
    let kind = files::kind_of(&at.path).map(|k| k.0).filter(|k| *k != "text" && *k != "html").unwrap_or("binary");
    let mut out = json!({"path": at.rel, "size": m.len(), "mtime": seconds(&m), "etag": etag(&at.path), "kind": kind, "text": null});
    if m.len() > TEXT_MAX {
        out["kind"] = json!(if kind == "binary" { "large" } else { kind });
    } else if let Some(text) = text(&at.path) {
        out["kind"] = json!("text");
        out["text"] = json!(text);
    }
    Ok(out.into())
}

/// 파일의 몸 그대로. 앱이 그림을 보이고 다른 앱으로 보낼 때 쓴다. 웹 화면으로 열리면 그 안의 스크립트가 돌 수 있어 그림과 소리만 바로 보인다.
fn raw(at: &Spot) -> Res {
    if at.secret {
        return bad(403, "비밀 파일이라 열 수 없어요.");
    }
    let seen = files::kind_of(&at.path).filter(|k| ["image", "video", "audio", "pdf"].contains(&k.0));
    let (kind, ctype) = seen.unwrap_or(("file", "application/octet-stream"));
    files::send(&files::Found { path: at.path.clone(), kind, ctype }, seen.is_none())
}

// ---------------------------------------------------------------- 찾기
fn search(at: &Spot, rq: &Rq) -> Res {
    let word = nfc(rq.q("q").unwrap_or("").trim()).to_lowercase();
    if word.is_empty() || word.chars().count() > 200 {
        return bad(400, if word.is_empty() { "찾을 말(q)이 비어 있어요." } else { "찾을 말이 너무 길어요." });
    }
    if at.secret {
        return bad(403, "비밀 파일이라 열 수 없어요.");
    }
    let max = rq.q_int("max", 200, 1, 1000) as usize;
    let (end, mut hits, mut names, mut left) = (Instant::now() + SEARCH_LIMIT, vec![], vec![], vec![(at.path.clone(), at.rel.clone())]);
    while let Some((path, rel)) = left.pop() {
        if hits.len() >= max || Instant::now() > end {
            return Ok(json!({"hits": hits, "names": names, "partial": true}).into());
        }
        if path.is_dir() {
            left.extend(inside(&path, &rel));
            continue;
        }
        if names.len() < NAMES && nfc(&files::name(&path)).to_lowercase().contains(&word) {
            names.push(json!(rel));
        }
        if let Some(text) = text(&path).filter(|_| !is_secret(&format!("/{rel}"))) {
            let found = text.lines().enumerate().filter_map(|(n, l)| Some((n + 1, l.to_lowercase().find(&word)?, l)));
            let room = max - hits.len();
            hits.extend(found.take(room).map(|(n, c, l)| json!({"path": rel, "line": n, "col": c + 1, "text": head(l, 300)})));
        }
    }
    Ok(json!({"hits": hits, "names": names, "partial": false}).into())
}

/// 폴더 안에서 찾아볼 것. 뒤에서부터 꺼내므로 이름을 거꾸로 세운다. 바로 가기(링크)는 따라가지 않는다.
fn inside(dir: &Path, rel: &str) -> Vec<(PathBuf, String)> {
    let mut out: Vec<(PathBuf, String)> = vec![];
    for e in fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let small = e.metadata().is_ok_and(|m| m.is_dir() || (m.is_file() && m.len() <= SEARCH_BYTES));
        if small && !name.starts_with('.') && !FOLD.contains(&name.as_str()) && !HIDE.contains(&name.as_str()) {
            out.push((e.path(), format!("{rel}/{name}").trim_start_matches('/').to_string()));
        }
    }
    out.sort_by(|a, b| b.1.cmp(&a.1));
    out
}

// ---------------------------------------------------------------- 고치기
/// 한 번에 하나씩 고친다.
#[derive(Default)]
pub(super) struct Pen(pub parking_lot::Mutex<()>);

/// 읽은 뒤로 바뀌지 않았을 때만 적는다. 앞의 판은 자료 폴더에 남긴다.
fn write(app: &A, rq: &Rq) -> Res {
    let d = Value::Object(rq.body()?);
    let at = spot(app, st(&d["where"]), st(&d["path"]))?;
    let Some(new) = d["text"].as_str() else { return bad(400, "text 는 글이에요.") };
    if at.path.is_dir() {
        return bad(400, "폴더에는 쓸 수 없어요.");
    }
    if at.secret {
        return bad(403, "비밀 파일이라 열 수 없어요.");
    }
    let pen = app.of::<Pen>();
    let _one = pen.0.lock();
    let tag = etag(&at.path);
    if d["etag"] != json!(tag) {
        return Ok(Reply::Code(409, json!({"ok": false, "etag": tag, "text": text(&at.path), "say": "다른 곳에서 먼저 바뀌었어요"})));
    }
    let Some(old) = fs::read(&at.path).ok().and_then(|b| String::from_utf8(b).ok()) else {
        return bad(400, "UTF-8 로 적힌 글이 아니라 여기서는 고칠 수 없어요.");
    };
    let saved = keep(&at.path).and_then(|_| write_file(&at.path, same_shape(&old, new).as_bytes()));
    if let Err(e) = saved {
        return bad(500, format!("파일을 저장하지 못했어요: {e}"));
    }
    Ok(json!({"ok": true, "path": at.rel, "etag": etag(&at.path)}).into())
}

/// 화면은 줄 끝을 하나로 바꿔 보낸다. 줄 끝(CRLF)과 맨 앞의 표시를 원래대로 돌려, 고친 줄만 바뀌게 한다.
fn same_shape(old: &str, new: &str) -> String {
    let body = new.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    let body = if old.contains("\r\n") { body.replace('\n', "\r\n") } else { body };
    if old.starts_with('\u{feff}') {
        format!("\u{feff}{body}")
    } else {
        body
    }
}

/// 고치기 앞의 판을 자료 폴더에 둔다. 오래된 것은 지운다.
fn keep(p: &Path) -> io::Result<()> {
    let dir = conf::data().join("files").join("prev");
    fs::create_dir_all(&dir)?;
    let mark = format!("{:x}-", hash(p.to_string_lossy().as_bytes()));
    fs::copy(p, dir.join(format!("{mark}{:.0}-{}", now() * 1000.0, files::name(p))))?;
    let mut mine: Vec<PathBuf> = fs::read_dir(&dir)?.flatten().map(|e| e.path()).filter(|x| files::name(x).starts_with(&mark)).collect();
    mine.sort();
    for old in mine.iter().rev().skip(KEEP) {
        let _ = fs::remove_file(old);
    }
    Ok(())
}

fn hash(b: &[u8]) -> u64 {
    let mut h = std::hash::DefaultHasher::new();
    h.write(b);
    h.finish()
}

/// 파일의 지문(크기, 때, 속). 읽은 뒤로 바뀌었는지 본다.
pub(super) fn etag(p: &Path) -> Option<String> {
    let m = fs::metadata(p).ok()?;
    let at = m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_nanos();
    let inner = if m.len() <= SEARCH_BYTES { hash(&fs::read(p).ok()?) } else { 0 };
    Some(format!("{}-{at}-{inner:x}", m.len()))
}

/// 고른 폴더 이름에 든 낱말까지 보면 그 안의 것이 모두 잠기므로, 폴더 안의 자리만 본다.
pub(super) fn is_secret(rel: &str) -> bool {
    permissions::words::secret(rel)
}

/// 글이면 그 글. 오래된 윈도우 프로그램이 남긴 한글(CP949)과 메모장의 UTF-16 도 읽는다.
fn text(p: &Path) -> Option<String> {
    let b = fs::read(p).ok()?;
    if b.starts_with(b"\xff\xfe") || b.starts_with(b"\xfe\xff") {
        return Some(files::text_of(p, TEXT_MAX));
    }
    if b.iter().take(8192).any(|c| *c == 0) {
        return None;
    }
    match String::from_utf8(b) {
        Ok(t) => Some(t.trim_start_matches('\u{feff}').to_string()),
        Err(e) => os::cp949(e.as_bytes()),
    }
}

#[cfg(test)]
mod tests {
    use super::super::files::tests::room;
    use super::*;
    use crate::store::NewJob;

    fn ask(app: &A, act: fn(&Spot) -> Res, place: &str, path: &str) -> Result<Value, u16> {
        match spot(app, place, path).and_then(|s| act(&s)) {
            Ok(Reply::Json(v)) => Ok(v),
            Ok(_) => Err(0),
            Err(e) => Err(e.code),
        }
    }

    #[test]
    fn a_thread_opens_the_folder_its_job_works_in() {
        let room = room();
        let app = room.app();
        let dir = room.join("내 앱");
        fs::create_dir_all(dir.join("src")).unwrap();
        fs::write(dir.join("src/main.rs"), "fn main() {}\n").unwrap();
        fs::write(dir.join(".env"), "KEY=1").unwrap();
        fs::write(room.join("밖.txt"), "밖").unwrap();
        let job = app.store.add_job(NewJob { title: "고치기".into(), status: "running".into(), ..Default::default() });
        app.store.set(&format!("folder:job:{job}"), json!({"path": dir}));
        let t = crate::threads::open(&app.store, None, "고치기");
        crate::threads::attach(&app.store, "job", job, t);
        let place = format!("thread:{t}");
        let got = ask(&app, list, &place, "").unwrap();
        let names: Vec<_> = got["items"].as_array().unwrap().iter().map(|i| (st(&i["name"]), i["dir"] == true, i["locked"] == true)).collect();
        assert_eq!(names, [("src", true, false), (".env", false, true)]);
        assert_eq!(ask(&app, read, &place, r"src\main.rs").unwrap()["text"], "fn main() {}\n");
        assert_eq!(ask(&app, read, &place, ".env"), Err(403));
        assert!(raw(&spot(&app, &place, ".env").unwrap_or_else(|_| panic!())).is_err());
        let Ok(Reply::File(f)) = raw(&spot(&app, &place, "src/main.rs").unwrap_or_else(|_| panic!())) else { panic!("몸을 주지 않았다") };
        assert!(f.headers.iter().any(|h| h.0 == "content-disposition"));
        assert_eq!(ask(&app, read, &place, "../밖.txt"), Err(403));
        assert_eq!(ask(&app, list, "project:모르는 것", ""), Err(404));
        for odd in [".env::$DATA", "src/main.rs:x", r"\\evil\share", "NUL", ".env."] {
            assert_eq!(ask(&app, read, &place, odd), Err(403), "{odd}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_link_does_not_open_a_secret_under_another_name() {
        let room = room();
        let app = room.app();
        fs::create_dir_all(room.join("secrets")).unwrap();
        fs::write(room.join(".env"), "KEY=1").unwrap();
        fs::write(room.join("secrets/a.md"), "KEY=1").unwrap();
        std::os::unix::fs::symlink(".env", room.join("메모.txt")).unwrap();
        std::os::unix::fs::symlink("secrets", room.join("자료")).unwrap();
        for path in ["메모.txt", "자료/a.md"] {
            assert_eq!(ask(&app, read, "", path), Err(403), "{path}");
        }
        let find = |at: &Spot| search(at, &Rq::new("GET", "/files/search?q=KEY", Default::default(), Default::default(), Peer::Phone("t".into())));
        for path in ["메모.txt", "자료"] {
            assert_eq!(ask(&app, find, "", path), Err(403), "{path}");
        }
    }

    #[test]
    fn a_file_is_found_and_changed_only_when_nobody_changed_it_first() {
        let room = room();
        let app = room.app();
        fs::create_dir_all(room.join("글")).unwrap();
        fs::write(room.join("글/안내.txt"), "첫 줄\r\n가을 모임\r\n").unwrap();
        let call = |method: &str, uri: &str, body: Value| {
            let rq = Rq::new(method, uri, Default::default(), body.to_string().into(), Peer::Phone("t".into()));
            match if method == "GET" { search(&asked(&app, &rq).unwrap(), &rq) } else { write(&app, &rq) } {
                Ok(Reply::Json(v)) => (200, v),
                Ok(Reply::Code(c, v)) => (c, v),
                Ok(_) => (0, Value::Null),
                Err(e) => (e.code, Value::Null),
            }
        };
        let hits = call("GET", "/files/search?q=%EA%B0%80%EC%9D%84", Value::Null).1;
        assert_eq!((&hits["hits"][0]["path"], &hits["hits"][0]["line"]), (&json!("글/안내.txt"), &json!(2)));
        assert_eq!(call("GET", "/files/search?q=%EC%95%88%EB%82%B4", Value::Null).1["names"], json!(["글/안내.txt"]));
        let tag = ask(&app, read, "", "글/안내.txt").unwrap()["etag"].clone();
        let body = |tag: &Value| json!({"where": "", "path": "글/안내.txt", "text": "첫 줄\n겨울 모임\n", "etag": tag});
        assert_eq!(call("POST", "/files/write", body(&tag)).0, 200);
        assert_eq!(fs::read_to_string(room.join("글/안내.txt")).unwrap(), "첫 줄\r\n겨울 모임\r\n");
        assert_eq!(call("POST", "/files/write", body(&tag)).0, 409);
        assert_eq!(fs::read_dir(conf::data().join("files/prev")).unwrap().count(), 1);
    }
}
