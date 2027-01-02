//! 결과 창의 '파일'에서 넣고, 이름 바꾸고, 치우고, 되살리고, 묶어 내려받는다(server/files.py 의 put·rename·trash·restore·zip·watch).
//! 치운 것은 작업 폴더의 정리대기 폴더로 옮긴다. 어디서 왔는지 적어 두고 그 자리로만 되살린다.
use super::browse::{asked, etag, is_secret, resolve, spot, Pen, Spot, FOLD, HIDE};
use super::files;
use crate::app::A;
use crate::conf;
use crate::http::*;
use crate::util::*;
use crate::{os, paths};
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};
use std::{fs, io};
use zip::write::{SimpleFileOptions, ZipWriter};

/// 치운 것과 온 자리: [{to, from, at}]
const TRASHED: &str = "files:trashed";
const REMEMBER: usize = 200;
const ZIP_MAX: u64 = 500 * 1024 * 1024;
const WAIT_MAX: f64 = 25.0;
const LOCKED: &str = "비밀 파일이라 열 수 없어요.";
const TAKEN: &str = "같은 이름이 이미 있어요.";

pub fn routes(r: &mut Router) {
    r.post("/files/put", put);
    r.post("/files/rename", rename);
    r.post("/files/trash", trash);
    r.post("/files/restore", restore);
    r.get("/files/zip", zip);
    r.get("/files/watch", watch);
}

fn failed(e: io::Error) -> Bad {
    Bad::new(500, format!("파일을 다루지 못했어요: {e}"))
}

fn exists(p: &Path) -> bool {
    p.symlink_metadata().is_ok()
}

/// 손댈 파일 하나. 바로 가기(링크)면 가리키는 것이 아니라 바로 가기 자신이다.
fn own(at: &Spot, top: &str) -> Result<PathBuf, Bad> {
    if at.rel.is_empty() {
        return bad(400, top);
    }
    if at.secret {
        return bad(403, LOCKED);
    }
    Ok(files::real(&at.root).unwrap_or_else(|| at.root.clone()).join(&at.rel))
}

fn named(v: &Value) -> Result<String, Bad> {
    let name = st(v).trim();
    if !paths::name(name) || name.chars().count() > 200 || HIDE.contains(&name) {
        return bad(400, "새 이름은 파일 이름 하나예요(경로 없이).");
    }
    Ok(name.to_string())
}

/// 같은 폴더에 둘 때의 자리(뿌리에서 센다).
fn beside(rel: &str, name: &str) -> String {
    match rel.rsplit_once('/') {
        Some((dir, _)) => format!("{dir}/{name}"),
        None => name.to_string(),
    }
}

/// 같은 이름이 있으면 "이름 (2).확장자".
fn free(p: PathBuf) -> PathBuf {
    let (stem, ext) =
        (p.file_stem().unwrap_or_default().to_string_lossy().into_owned(), p.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default());
    let mut out = p.clone();
    for n in 2.. {
        if !exists(&out) {
            break;
        }
        out = p.with_file_name(format!("{stem} ({n}){ext}"));
    }
    out
}

// ---------------------------------------------------------------- 넣기와 이름
fn put(app: &A, rq: &Rq) -> Res {
    let d = Value::Object(rq.body()?);
    let at = spot(app, st(&d["where"]), st(&d["path"]))?;
    if !at.path.is_dir() {
        return bad(400, "넣을 곳이 폴더가 아니에요.");
    }
    let Some(files) = d["files"].as_array().filter(|f| (1..=20).contains(&f.len())) else { return bad(400, "files 는 [{name, data}] 1~20개예요.") };
    // 모두 확인한 뒤에 쓴다. 하나가 틀려 반만 들어가는 일이 없게
    let mut got = vec![];
    for f in files {
        let name = named(&json!(st(&f["name"]).rsplit(['/', '\\']).next()))?;
        let Ok(data) = STANDARD.decode(st(&f["data"])) else { return bad(400, "파일 내용(base64)을 읽지 못했어요.") };
        if at.secret || is_secret(&format!("/{}/{name}", at.rel)) {
            return bad(403, "비밀 파일 이름으로는 넣지 않아요.");
        }
        got.push((name, data));
    }
    let pen = app.of::<Pen>();
    let _one = pen.0.lock();
    let mut saved = vec![];
    for (name, data) in got {
        let to = free(at.path.join(name));
        write_file(&to, &data).map_err(failed)?;
        saved.push(format!("{}/{}", at.rel, files::name(&to)).trim_start_matches('/').to_string());
    }
    Ok(json!({"ok": true, "saved": saved}).into())
}

fn rename(app: &A, rq: &Rq) -> Res {
    let d = Value::Object(rq.body()?);
    let at = spot(app, st(&d["where"]), st(&d["path"]))?;
    let from = own(&at, "맨 위 폴더는 이름을 바꿀 수 없어요.")?;
    let name = named(&d["to"])?;
    let (to, rel) = (from.with_file_name(&name), beside(&at.rel, &name));
    if is_secret(&format!("/{rel}")) {
        return bad(403, LOCKED);
    }
    let pen = app.of::<Pen>();
    let _one = pen.0.lock();
    // 크고 작은 글자만 바꾸는 것은 윈도우와 맥에서 같은 파일로 보인다
    let same = files::name(&from).to_lowercase() == name.to_lowercase() && fs::canonicalize(&to).ok() == fs::canonicalize(&from).ok();
    if exists(&to) && !same {
        return bad(409, TAKEN);
    }
    move_to(&from, &to).map_err(failed)?;
    Ok(json!({"ok": true, "path": rel}).into())
}

// ---------------------------------------------------------------- 치우기와 되살리기
/// 치운 것을 두는 폴더. 없으면 만든다.
fn bin() -> io::Result<PathBuf> {
    let c = conf::get();
    let dir = conf::work_dir().join(c["trash"].as_str().filter(|n| paths::name(n)).unwrap_or("_정리대기"));
    fs::create_dir_all(&dir)?;
    Ok(files::real(&dir).unwrap_or(dir))
}

/// 일 AI 도 치운 것을 같은 파일에 한 줄씩 적는다.
fn record(bin: &Path, from: &Path, to: &Path, why: &str) {
    use io::Write;
    let line = format!("{}\t{}\t-> {}\t({why})\n", fmt("%Y-%m-%d %H:%M", now()), from.display(), to.display());
    let done = fs::OpenOptions::new().create(true).append(true).open(bin.join("이동기록.txt")).and_then(|mut f| f.write_all(line.as_bytes()));
    if let Err(e) = done {
        crate::note!("이동 기록을 저장하지 못했어요: {e}");
    }
}

fn trash(app: &A, rq: &Rq) -> Res {
    let d = Value::Object(rq.body()?);
    let at = spot(app, st(&d["where"]), st(&d["path"]))?;
    let from = own(&at, "맨 위 폴더는 휴지통에 넣을 수 없어요.")?;
    let bin = bin().map_err(failed)?;
    if from.starts_with(&bin) || bin.starts_with(&from) {
        return bad(400, format!("이미 {} 안에 있어요.", files::name(&bin)));
    }
    let pen = app.of::<Pen>();
    let _one = pen.0.lock();
    let day = bin.join(format!("plop-파일-{}", fmt("%Y%m%d", now())));
    fs::create_dir_all(&day).map_err(failed)?;
    let to = free(day.join(files::name(&from)));
    if move_to(&from, &to).is_err() {
        // 드라이브가 다르면 옮길 수 없다
        os::trash(&from).map_err(|e| Bad::new(500, e))?;
        return Ok(
            json!({"ok": true, "from": from.to_string_lossy(), "to": null, "say": pc!("PC 의 휴지통으로 옮겼어요. 복원하려면 휴지통에서 꺼내 주세요.")}).into(),
        );
    }
    record(&bin, &from, &to, "plop 파일 휴지통");
    let mut list = app.store.get(TRASHED).as_array().cloned().unwrap_or_default();
    let row = json!({"from": from.to_string_lossy(), "to": to.to_string_lossy(), "at": now()});
    list.push(row.clone());
    list.drain(..list.len().saturating_sub(REMEMBER));
    app.store.set(TRASHED, json!(list));
    Ok(json!({"ok": true, "from": row["from"], "to": row["to"]}).into())
}

fn restore(app: &A, rq: &Rq) -> Res {
    let d = rq.json()?;
    let pen = app.of::<Pen>();
    let _one = pen.0.lock();
    let mut list = app.store.get(TRASHED).as_array().cloned().unwrap_or_default();
    let known = list.iter().position(|x| x["to"] == d["trashed"]).filter(|i| exists(Path::new(st(&list[*i]["to"]))));
    let Some(i) = known else { return bad(404, "정리대기 폴더에서 그 파일을 찾지 못했어요.") };
    let row = list.remove(i);
    if !d["to"].is_null() && d["to"] != row["from"] {
        return bad(400, "정리한 파일은 원래 위치로만 복원할 수 있어요.");
    }
    let (from, to) = (Path::new(st(&row["to"])), Path::new(st(&row["from"])));
    if exists(to) {
        return bad(409, "원래 위치에 같은 이름의 파일이 이미 있어요.");
    }
    to.parent().map_or(Ok(()), fs::create_dir_all).and_then(|()| move_to(from, to)).map_err(failed)?;
    record(&bin().map_err(failed)?, from, to, "plop 복원");
    app.store.set(TRASHED, json!(list));
    Ok(json!({"ok": true, "path": row["from"]}).into())
}

// ---------------------------------------------------------------- 묶어 내려받기
fn zip(app: &A, rq: &Rq) -> Res {
    let at = asked(app, rq)?;
    if at.secret {
        return bad(403, LOCKED);
    }
    let whole = if at.rel.is_empty() { files::name(&at.root) } else { files::name(Path::new(&at.rel)) };
    let mut items = vec![];
    if at.path.is_dir() {
        gather(&at.path, &at.rel, &whole, &mut items);
    } else {
        items.push((at.path.clone(), whole.clone()));
    }
    let size: u64 = items.iter().filter_map(|(p, _)| Some(fs::metadata(p).ok()?.len())).sum();
    if size > ZIP_MAX {
        return bad(413, "500MB 가 넘어서 zip 으로 내려받을 수 없어요.");
    }
    let dir = conf::data().join("files").join("zip");
    fs::create_dir_all(&dir).map_err(failed)?;
    sweep(&dir);
    let to = dir.join(format!("{}.zip", token(8)));
    pack(&to, &items).map_err(failed)?;
    let headers =
        vec![("cache-control", "no-store".into()), ("content-disposition", format!("attachment; filename*=UTF-8''{}", url_part(&format!("{whole}.zip"))))];
    Ok(Reply::File(FileReply { path: to, ctype: "application/zip".into(), headers }))
}

/// 폴더 안에서 담을 것(진짜 자리, 묶음 안의 이름). 비밀 파일, 바로 가기, 다시 만들 수 있는 큰 폴더는 뺀다.
fn gather(dir: &Path, rel: &str, name: &str, out: &mut Vec<(PathBuf, String)>) {
    let mut rows: Vec<_> = fs::read_dir(dir).into_iter().flatten().flatten().collect();
    rows.sort_by_key(fs::DirEntry::file_name);
    for e in rows {
        let file = e.file_name().to_string_lossy().into_owned();
        let (inner, inside) = (format!("{rel}/{file}"), format!("{name}/{file}"));
        let Ok(kind) = e.file_type() else { continue };
        if HIDE.contains(&file.as_str()) || is_secret(&inner) || kind.is_symlink() {
            continue;
        }
        if kind.is_file() {
            out.push((e.path(), inside));
        } else if !FOLD.contains(&file.as_str()) {
            gather(&e.path(), &inner, &inside, out);
        }
    }
}

/// 묶는 사이 사라지거나 잠긴 파일은 빼고 담는다.
fn pack(to: &Path, items: &[(PathBuf, String)]) -> io::Result<()> {
    let mut zip = ZipWriter::new(fs::File::create(to)?);
    for (path, name) in items {
        let Ok(mut f) = fs::File::open(path) else { continue };
        zip.start_file(name.as_str(), SimpleFileOptions::default())?;
        io::copy(&mut f, &mut zip)?;
    }
    zip.finish()?;
    Ok(())
}

/// 앞에 내려받고 남은 묶음을 치운다. 막 내려받는 중일 수 있어 한 시간은 둔다.
fn sweep(dir: &Path) {
    let old =
        |p: &Path| p.metadata().and_then(|m| m.modified()).is_ok_and(|t| SystemTime::now().duration_since(t).is_ok_and(|d| d > Duration::from_secs(3600)));
    for e in fs::read_dir(dir).into_iter().flatten().flatten().filter(|e| old(&e.path())) {
        let _ = fs::remove_file(e.path());
    }
}

// ---------------------------------------------------------------- 바뀌기를 기다리기
/// 그 파일이 바뀌면 곧바로, 아니면 기다린 끝에 답한다.
fn watch(app: &A, rq: &Rq) -> Res {
    let wait = match rq.q("wait").map(str::parse::<f64>) {
        None => WAIT_MAX,
        Some(Ok(w)) if w.is_finite() => w.clamp(0.0, WAIT_MAX),
        Some(_) => return bad(400, "wait 는 숫자예요."),
    };
    resolve(app, rq.q("where").unwrap_or(""))?;
    let (end, old) = (Instant::now() + Duration::from_secs_f64(wait), rq.q("etag").filter(|e| !e.is_empty()));
    loop {
        let tag = match asked(app, rq) {
            Ok(at) if at.secret => return bad(403, LOCKED),
            Ok(at) => etag(&at.path),
            Err(e) if e.code == 404 => None,
            Err(e) => return Err(e),
        };
        if tag.as_deref() != old {
            return Ok(json!({"changed": true, "etag": tag, "gone": tag.is_none()}).into());
        }
        if Instant::now() >= end {
            return Ok(json!({"changed": false, "etag": tag}).into());
        }
        std::thread::sleep(Duration::from_millis(500));
    }
}

#[cfg(test)]
mod tests {
    use super::super::files::tests::{room, Room};
    use super::*;
    use crate::testing::without_english;
    use std::io::Read;

    fn call(room: &Room, method: &str, uri: &str, body: Value) -> (u16, Value) {
        let raw = if body.is_null() { String::new() } else { body.to_string() };
        match handle(&room.app(), Rq::new(method, uri, Default::default(), raw.into(), Peer::Phone("t".into()))) {
            Reply::Json(v) => (200, v),
            Reply::Code(c, v) => (c, v),
            Reply::File(f) => (200, json!({"path": f.path, "headers": f.headers.iter().map(|(k, v)| json!([k, v])).collect::<Vec<_>>()})),
            _ => (0, Value::Null),
        }
    }

    #[test]
    fn files_go_in_without_covering_what_was_there() {
        let room = room();
        fs::write(room.join("a.txt"), "앞의 것").unwrap();
        let file = |name: &str, text: &str| json!({"name": name, "data": STANDARD.encode(text)});
        let put = |files: Value| call(&room, "POST", "/files/put", json!({"where": "", "path": "", "files": files}));
        assert_eq!(put(json!([file("a.txt", "새것"), file("폴더/b.txt", "비")])), (200, json!({"ok": true, "saved": ["a (2).txt", "b.txt"]})));
        assert_eq!(fs::read_to_string(room.join("a.txt")).unwrap(), "앞의 것");
        assert_eq!(fs::read_to_string(room.join("a (2).txt")).unwrap(), "새것");
        assert_eq!(put(json!([file("c.txt", "씨"), file(".env", "K=1")])).0, 403);
        assert!(!room.join("c.txt").exists());
        for bad in [json!([]), json!([{"name": "c.txt", "data": "%%"}]), json!([file(".git", "x")]), json!([file("CON", "x")]), json!("글")] {
            assert_eq!(put(bad.clone()).0, 400, "{bad}");
        }
        assert_eq!(call(&room, "POST", "/files/put", json!({"where": "", "path": ".git/hooks", "files": [file("a", "x")]})).0, 403);
    }

    #[test]
    fn a_name_changes_only_to_a_free_plain_name() {
        let room = room();
        fs::create_dir_all(room.join("글")).unwrap();
        fs::write(room.join("글/a.txt"), "글").unwrap();
        fs::write(room.join("글/b.txt"), "글").unwrap();
        let to = |path: &str, name: &str| call(&room, "POST", "/files/rename", json!({"where": "", "path": path, "to": name}));
        assert_eq!(to("글/a.txt", "b.txt").0, 409);
        assert_eq!(to("글/a.txt", "../c.txt").0, 400);
        assert_eq!(to("글/a.txt", ".env").0, 403);
        assert_eq!(to("", "새 폴더").0, 400);
        assert_eq!(to("글/a.txt", "가.txt"), (200, json!({"ok": true, "path": "글/가.txt"})));
        assert_eq!(to("글", "글감").0, 200);
        assert!(room.join("글감/가.txt").exists());
    }

    #[test]
    fn what_was_put_away_comes_back_to_where_it_was() {
        let room = room();
        fs::create_dir_all(room.join("글")).unwrap();
        fs::write(room.join("글/a.txt"), "글").unwrap();
        let away = call(&room, "POST", "/files/trash", json!({"where": "", "path": "글/a.txt"})).1;
        assert!(!room.join("글/a.txt").exists() && Path::new(st(&away["to"])).exists());
        assert!(fs::read_to_string(room.join("_정리대기/이동기록.txt")).unwrap().contains("a.txt"));
        let back = |to: Value| call(&room, "POST", "/files/restore", json!({"trashed": away["to"], "to": to}));
        assert_eq!(back(json!("/tmp/other.txt")).0, 400);
        fs::write(room.join("글/a.txt"), "새 글").unwrap();
        assert_eq!(back(away["from"].clone()).0, 409);
        fs::remove_file(room.join("글/a.txt")).unwrap();
        assert_eq!(back(away["from"].clone()).0, 200);
        assert_eq!(fs::read_to_string(room.join("글/a.txt")).unwrap(), "글");
        assert_eq!(back(away["from"].clone()).0, 404);
        assert_eq!(call(&room, "POST", "/files/restore", json!({"trashed": "/etc/hosts", "to": "/tmp/x"})).0, 404);
        assert_eq!(call(&room, "POST", "/files/trash", json!({"where": "", "path": ""})).0, 400);
        assert_eq!(call(&room, "POST", "/files/trash", json!({"where": "", "path": "_정리대기"})).0, 400);
    }

    #[test]
    fn a_folder_comes_down_in_one_file_without_secrets() {
        let room = room();
        for (path, text) in [("앱/src/a.js", "a"), ("앱/.env", "K=1"), ("앱/node_modules/x.js", "x"), ("앱/README.md", "읽기")] {
            write_file(&room.join(path), text.as_bytes()).unwrap();
        }
        let got = call(&room, "GET", "/files/zip?path=%EC%95%B1", Value::Null).1;
        assert!(got["headers"].to_string().contains("%EC%95%B1.zip"));
        let mut zip = zip::ZipArchive::new(fs::File::open(st(&got["path"])).unwrap()).unwrap();
        let mut names: Vec<String> = zip.file_names().map(|n| n.unwrap().into_owned()).collect();
        names.sort();
        assert_eq!(names, ["앱/README.md", "앱/src/a.js"]);
        let mut text = String::new();
        zip.by_name("앱/README.md").unwrap().read_to_string(&mut text).unwrap();
        assert_eq!(text, "읽기");
        assert_eq!(call(&room, "GET", "/files/zip?path=%EC%95%B1/.env", Value::Null).0, 403);
    }

    #[test]
    fn a_changed_file_is_told_at_once() {
        let room = room();
        fs::write(room.join("a.txt"), "글").unwrap();
        let tag = call(&room, "GET", "/files/read?path=a.txt", Value::Null).1["etag"].clone();
        let watch = |more: &str| call(&room, "GET", &format!("/files/watch?path=a.txt&{more}"), Value::Null);
        let held = format!("etag={}&wait=0", st(&tag));
        assert_eq!(watch(&held), (200, json!({"changed": false, "etag": tag})));
        assert_eq!(watch("wait=0").1["changed"], true);
        fs::remove_file(room.join("a.txt")).unwrap();
        assert_eq!(watch(&held).1["gone"], true);
        assert_eq!(watch("wait=오래").0, 400);
        assert_eq!(call(&room, "GET", "/files/watch?where=project:없음&path=a&wait=0", Value::Null).0, 404);
    }

    #[test]
    fn what_people_see_has_english() {
        let said = [
            LOCKED,
            TAKEN,
            "맨 위 폴더는 이름을 바꿀 수 없어요.",
            "새 이름은 파일 이름 하나예요(경로 없이).",
            "넣을 곳이 폴더가 아니에요.",
            "files 는 [{name, data}] 1~20개예요.",
            "파일 내용(base64)을 읽지 못했어요.",
            "비밀 파일 이름으로는 넣지 않아요.",
            "맨 위 폴더는 휴지통에 넣을 수 없어요.",
            "이미 old 안에 있어요.",
            pc!("PC 의 휴지통으로 옮겼어요. 복원하려면 휴지통에서 꺼내 주세요."),
            "정리대기 폴더에서 그 파일을 찾지 못했어요.",
            "정리한 파일은 원래 위치로만 복원할 수 있어요.",
            "원래 위치에 같은 이름의 파일이 이미 있어요.",
            "500MB 가 넘어서 zip 으로 내려받을 수 없어요.",
            "wait 는 숫자예요.",
            "파일을 다루지 못했어요: x",
        ];
        assert_eq!(without_english(said), [""; 0]);
    }
}
