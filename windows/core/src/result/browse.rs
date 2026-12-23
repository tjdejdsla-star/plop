//! 결과 창의 '파일': 그 스레드나 프로젝트가 일하는 폴더를 둘러보고 글을 읽는다(server/files.py 의 listing·read, server/workwhere.py 의 resolve).
//! 보기만 한다. 일하는 폴더 밖으로는 나가지 못하고, 비밀로 보이는 파일은 이름만 자물쇠로 보인다.
use super::files;
use crate::app::A;
use crate::conf;
use crate::http::*;
use crate::store::Store;
use crate::util::*;
use crate::{os, permissions, work, workfolders};
use serde_json::{json, Value};
use std::fs;
use std::path::{Component, Path, PathBuf};

const HIDE: [&str; 4] = [".git", ".DS_Store", "Thumbs.db", "desktop.ini"];
/// 열어도 볼 것이 없는 큰 폴더. 이름만 보인다
const FOLD: [&str; 12] =
    ["node_modules", "build", "dist", "target", ".next", ".venv", "venv", "__pycache__", ".gradle", ".pytest_cache", ".mypy_cache", ".tox"];
const LIST_MAX: usize = 2000;
const TEXT_MAX: u64 = 512 * 1024;

pub fn routes(r: &mut Router) {
    r.get("/files", |app, rq| list(&asked(app, rq)?));
    r.get("/files/read", |app, rq| read(&asked(app, rq)?));
}

fn asked(app: &A, rq: &Rq) -> Result<Spot, Bad> {
    spot(app, rq.q("where").unwrap_or(""), rq.q("path").unwrap_or(""))
}

struct Spot {
    root: PathBuf,
    /// 뿌리에서 센 자리(/ 로 나눈다)
    rel: String,
    path: PathBuf,
}

fn spot(app: &A, place: &str, path: &str) -> Result<Spot, Bad> {
    let root = resolve(app, place)?;
    let root = fs::canonicalize(&root).ok().filter(|p| p.is_dir()).ok_or_else(|| Bad::new(404, "그 폴더가 없어요."))?;
    let rel = path.replace('\\', "/").trim_matches('/').to_string();
    if Path::new(&rel).components().any(|c| !matches!(c, Component::Normal(_))) {
        return Err(Bad::new(403, "그 경로는 볼 수 없어요."));
    }
    let path = fs::canonicalize(root.join(&rel)).map_err(|_| Bad::new(404, "그 파일이 없어요."))?;
    // 바로 가기(링크)로 바깥을 가리키는 것도 막는다
    if !path.starts_with(&root) {
        return Err(Bad::new(403, "그 경로는 볼 수 없어요."));
    }
    Ok(Spot { root, rel, path })
}

/// thread:번호, project:이름, site:일 번호. 비어 있으면 작업 폴더.
fn resolve(app: &A, place: &str) -> Result<PathBuf, Bad> {
    let s = &app.store;
    let (kind, val) = place.split_once(':').unwrap_or((place, ""));
    let of_project = |name: &str| workfolders::kept(s, name).map(PathBuf::from).filter(|p| p.is_dir());
    match (kind, val.parse::<i64>()) {
        ("", _) => Ok(conf::work_dir()),
        ("site", Ok(id)) => s.job(id).map(|j| work::folder_of(app, &j)).ok_or_else(|| Bad::new(404, "그 일의 작업 자리가 없어요.")),
        ("thread", Ok(id)) => {
            let project = s.one("SELECT project FROM threads WHERE id=?", [id]).and_then(|t| t.os("project").map(String::from));
            Ok(last_job(s, id).map(|j| work::folder_of(app, &j)).or_else(|| of_project(&project?)).unwrap_or_else(conf::work_dir))
        }
        ("project", _) if !val.trim().is_empty() => {
            let why = "그 프로젝트의 폴더를 아직 몰라요. 대화에서 ‘폴더 찾기’를 열고 이 프로젝트의 위치를 기억해 주세요.";
            of_project(val.trim()).ok_or_else(|| Bad::new(404, why))
        }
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
    if is_secret(&format!("/{}", at.rel)) {
        return bad(403, "비밀 파일이라 열 수 없어요.");
    }
    let Ok(m) = fs::metadata(&at.path) else { return bad(404, "그 파일이 없어요.") };
    let kind = files::kind_of(&at.path).map(|k| k.0).filter(|k| *k != "text" && *k != "html").unwrap_or("binary");
    let mut out = json!({"path": at.rel, "size": m.len(), "mtime": seconds(&m), "kind": kind, "text": null});
    if m.len() > TEXT_MAX {
        out["kind"] = json!(if kind == "binary" { "large" } else { kind });
    } else if let Some(text) = text(&at.path) {
        out["kind"] = json!("text");
        out["text"] = json!(text);
    }
    Ok(out.into())
}

/// 고른 폴더 이름에 든 낱말까지 보면 그 안의 것이 모두 잠기므로, 폴더 안의 자리만 본다.
fn is_secret(rel: &str) -> bool {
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
        assert_eq!(ask(&app, read, &place, "../밖.txt"), Err(403));
        assert_eq!(ask(&app, list, "project:모르는 것", ""), Err(404));
    }
}
