//! 통째 백업(server/backup.py): 내 자료를 압축 하나에 담아 자료 폴더의 backups 에 둔다. 최근 KEEP 개만 남기고 오래된 것은 휴지통으로.
//!
//! 키 보관소, 폰 연결 열쇠, AI 작업 찌꺼기는 담지 않는다. 설정 글에서는 비밀처럼 보이는 값을 뺀다.
mod restore;

pub use restore::swap;

use crate::app::VERSION;
use crate::http::FileReply;
use crate::os;
use crate::prelude::*;
use parking_lot::Mutex;
use regex::Regex;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::UNIX_EPOCH;
use zip::write::{SimpleFileOptions, ZipWriter};

const KEEP: usize = 5;
const DATA: &str = "plop.db";
const SETTINGS: [&str; 5] = ["config.json", "connectors.json", "detect.json", "i18n.json", "project_rules.json"];
const FOLDERS: [&str; 4] = ["memory", "addons", "drops", "daily"];
const LEFT_OUT: &str = "(뺌)";

/// 만드는 동안 잡고 있는 것. 두 번 누르면 기다리게 하지 않고 바로 알린다.
#[derive(Default)]
struct Making(Mutex<()>);

fn shelf() -> PathBuf {
    conf::data().join("backups")
}

/// 우리가 지은 이름만. 다른 파일을 내주지 않는다.
fn ours(name: &str) -> bool {
    let stamp = name.strip_prefix("plop-백업-").and_then(|n| n.strip_suffix(".zip"));
    stamp.is_some_and(|s| s.len() >= 15 && s.chars().all(|c| c.is_ascii_digit() || c == '-'))
}

/// 만들어 둔 백업(만든 때, 이름, 크기). 새것부터.
fn shelved(shelf: &Path) -> Vec<(f64, String, u64)> {
    let mut items: Vec<(f64, String, u64)> = fs::read_dir(shelf)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let (name, m) = (e.file_name().to_string_lossy().into_owned(), e.metadata().ok()?);
            let at = m.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_secs_f64();
            ours(&name).then_some((at, name, m.len()))
        })
        .collect();
    items.sort_by(|a, b| b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal));
    items
}

/// 가장 새 백업에 든 대화·일 기록을 to 로 꺼내고, 그 백업을 만든 때를 준다. 쓸 만한 백업이 없으면 None.
pub fn rescue(to: &Path) -> Option<f64> {
    rescue_from(&shelf(), &[DATA], to, |_| true)
}

/// 다른 자료 폴더의 백업에서 꺼낸다. names 는 압축 안에서 찾을 기록의 이름, fits 는 꺼낸 것이 쓸 만한지.
pub fn rescue_from(shelf: &Path, names: &[&str], to: &Path, fits: impl Fn(&Path) -> bool) -> Option<f64> {
    shelved(shelf).into_iter().find_map(|(at, name, _)| {
        let mut zip = zip::ZipArchive::new(File::open(shelf.join(name)).ok()?).ok()?;
        let inside = names.iter().find(|n| zip.index_for_name(n).is_some())?;
        io::copy(&mut zip.by_name(inside).ok()?, &mut File::create(to).ok()?).ok()?;
        fits(to).then_some(at)
    })
}

fn listing(app: &A) -> Value {
    let whys = fs::read_to_string(shelf().join("index.json")).map(|t| parse(&t)).unwrap_or_default();
    let items: Vec<Value> =
        shelved(&shelf()).into_iter().map(|(at, name, size)| json!({"size": size, "at": at as i64, "why": st(&whys[&name]["why"]), "name": name})).collect();
    json!({"items": items, "keep": KEEP, "busy": app.of::<Making>().0.is_locked(), "waiting": restore::is_waiting()})
}

/// 비밀을 적어 두는 칸의 이름인가.
pub fn secret_name(key: &str) -> bool {
    static NAME: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)token|secret|passw|api[_-]?key|apikey|cookie|auth|bearer|private|credential|(^|_)key$|^key").unwrap());
    NAME.is_match(key)
}

/// 생김새가 비밀 같은 글인가.
pub fn secret_text(s: &str) -> bool {
    static LOOKS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(sk-|sk_|xox[abp]-|ghp_|gho_|github_pat_|AIza|ya29\.|eyJ|[A-Za-z0-9+_=-]{40,}$)").unwrap());
    LOOKS.is_match(s.trim()) && !s.contains("__")
}

/// 이름이나 생김새가 비밀 같은 값을 뺀다. 구조는 그대로 둔다.
fn without_secrets(v: Value, key: &str) -> Value {
    match v {
        Value::Object(m) => Value::Object(m.into_iter().map(|(k, v)| (k.clone(), without_secrets(v, &k))).collect()),
        Value::Array(a) => Value::Array(a.into_iter().map(|x| without_secrets(x, key)).collect()),
        Value::String(s) if !s.is_empty() && (secret_name(key) || secret_text(&s)) => json!(LEFT_OUT),
        Value::Number(_) if secret_name(key) => json!(LEFT_OUT),
        v => v,
    }
}

struct Bag {
    zip: ZipWriter<File>,
    parts: Map<String, Value>,
}

impl Bag {
    fn text(&mut self, name: &str, text: &str) -> io::Result<()> {
        self.zip.start_file(name, SimpleFileOptions::default())?;
        self.zip.write_all(text.as_bytes())
    }

    fn file(&mut self, name: &str, from: &Path) -> io::Result<u64> {
        let mut f = File::open(from)?;
        self.zip.start_file(name, SimpleFileOptions::default().large_file(true))?;
        io::copy(&mut f, &mut self.zip)
    }

    /// 폴더 하나를 통째로. 숨긴 것과 바로 가기는 뺀다.
    fn folder(&mut self, dir: &Path, name: &str) -> io::Result<usize> {
        let mut n = 0;
        for e in fs::read_dir(dir).into_iter().flatten().flatten() {
            let (file, kind) = (e.file_name().to_string_lossy().into_owned(), e.file_type()?);
            let inside = format!("{name}/{file}");
            if file.starts_with('.') || file.contains(".bak") {
                continue;
            } else if kind.is_dir() {
                n += self.folder(&e.path(), &inside)?;
            } else if kind.is_file() {
                self.file(&inside, &e.path())?;
                n += 1;
            }
        }
        Ok(n)
    }
}

const TURN_OFF: &str = if cfg!(target_os = "macos") {
    "메뉴 막대의 plop 에서 끄기를 눌러"
} else {
    "작업 표시줄 오른쪽의 plop 아이콘에서 끄기를 눌러"
};

fn readme(why: &str) -> String {
    format!(
        "plop 전체 백업\r\n\r\n만든 때: {}\r\n이유: {why}\r\nplop 버전: {VERSION}\r\n\r\n\
         포함된 항목\r\n\
         - {DATA}: 대화, 작업, 스레드, 프로젝트, 예약, 메모 전체\r\n\
         - memory(기억), addons(내 기능), drops(보낸 파일), daily(하루 정리): 사용한 것만\r\n\
         - config.json 등: 설정. 키나 비밀번호 같은 값은 빼고 '{LEFT_OUT}' 으로 표시했어요\r\n\r\n\
         포함되지 않은 항목: 등록한 AI 키({}에 그대로 있어요), 폰 연결 키, AI 작업 임시 파일.\r\n\r\n\
         복원하는 방법\r\n\
         1. {TURN_OFF} plop 을 종료해요.\r\n\
         2. {} 안의 같은 이름 파일과 폴더를 이 압축 파일 안의 것으로 바꿔요. 설정(config.json)은 빠진 값이 있으니 그대로 두는 게 좋아요.\r\n\
         3. plop 을 다시 실행해요.\r\n",
        fmt("%Y-%m-%d %H:%M", now()),
        pc!("Windows 자격 증명 관리자"),
        conf::data().display()
    )
}

/// 임시 자리에서 다 만든 뒤에 제 이름으로 옮긴다. 만들다 만 압축이 목록에 보이지 않게.
fn bundle(why: &str, to: &Path) -> io::Result<Map<String, Value>> {
    let data = conf::data();
    let tmp = to.with_extension("part");
    let copy = to.with_extension("db");
    let _ = fs::remove_file(&copy);
    // 쓰는 중에도 온전한 한 벌. 따로 열어야 그동안 plop 이 멈추지 않는다
    let made = (|| {
        let db = rusqlite::Connection::open_with_flags(data.join(DATA), rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(io::Error::other)?;
        db.execute("VACUUM INTO ?1", [copy.to_string_lossy()]).map_err(io::Error::other)?;
        let mut b = Bag { zip: ZipWriter::new(File::create(&tmp)?), parts: Map::new() };
        let size = b.file(DATA, &copy)?;
        b.parts.insert(DATA.into(), json!(size));
        for name in SETTINGS {
            let Ok(text) = fs::read_to_string(data.join(name)) else { continue };
            b.text(name, &serde_json::to_string_pretty(&without_secrets(parse(&text), ""))?)?;
            b.parts.insert(name.into(), json!(1));
        }
        for name in FOLDERS {
            let n = b.folder(&data.join(name), name)?;
            if n > 0 {
                b.parts.insert(format!("{name}/"), json!(n));
            }
        }
        b.text("읽어보기.txt", &readme(why))?;
        b.zip.finish()?.sync_all()?;
        move_to(&tmp, to)?;
        Ok(b.parts)
    })();
    let _ = fs::remove_file(&copy);
    let _ = fs::remove_file(&tmp);
    made
}

/// 하나 만든다. 이미 만드는 중이면 409.
pub fn make(app: &A, why: &str) -> Result<Value, Bad> {
    let making = app.of::<Making>();
    let Some(_held) = making.0.try_lock() else { return bad(409, "백업을 만드는 중이에요. 조금 뒤에 다시 해 주세요.") };
    let why = match one_line(&head(why, 40)) {
        w if w.is_empty() => "직접 만든 것".to_string(),
        w => w,
    };
    let stamp = fmt("%Y%m%d-%H%M%S", now());
    let name = std::iter::once(format!("plop-백업-{stamp}.zip"))
        .chain((1..).map(|n| format!("plop-백업-{stamp}-{n}.zip")))
        .find(|n| !shelf().join(n).exists())
        .unwrap();
    let at = shelf().join(&name);
    let parts = fs::create_dir_all(shelf()).and_then(|_| bundle(&why, &at)).map_err(|e| {
        crate::note!("백업을 만들지 못했어요: {e}");
        Bad::new(500, "백업을 만들지 못했어요. 디스크에 남은 곳이 있는지 확인해 주세요.")
    })?;
    remember(app, &name, &why);
    let size = fs::metadata(&at).map(|m| m.len()).unwrap_or(0);
    Ok(json!({"ok": true, "name": name, "size": size, "at": now() as i64, "why": why, "parts": parts}))
}

/// 까닭을 적어 두고, 오래된 것은 휴지통으로 보낸다.
fn remember(app: &A, name: &str, why: &str) {
    let book = shelf().join("index.json");
    let mut whys = fs::read_to_string(&book).map(|t| parse(&t)).ok().filter(Value::is_object).unwrap_or(json!({}));
    whys[name] = json!({"why": why});
    for old in listing(app)["items"].as_array().into_iter().flatten().skip(KEEP).map(|x| st(&x["name"])) {
        if let Err(e) = os::trash(&shelf().join(old)) {
            crate::note!("오래된 백업을 정리하지 못했어요: {e}");
        }
        whys.as_object_mut().unwrap().shift_remove(old);
    }
    if let Err(e) = write_file(&book, whys.to_string().as_bytes()) {
        crate::note!("백업 목록을 저장하지 못했어요: {e}");
    }
}

/// 하루에 하나는 저절로. 아직 맡긴 일이 없으면 담을 것도 없다.
fn daily(app: &A) {
    let last = num(&listing(app)["items"][0]["at"]);
    if conf::get()["backup"]["daily"] == json!(false) || now() - last < 23.5 * 3600.0 || app.store.n("SELECT EXISTS(SELECT 1 FROM jobs)", []) == 0 {
        return;
    }
    if let Err(e) = make(app, "매일 자동 백업") {
        crate::note!("{}", e.msg);
    }
}

fn download(_: &A, rq: &Rq) -> Res {
    let (name, path) = (rq.s(0), shelf().join(rq.s(0)));
    if !ours(name) || !path.is_file() {
        return bad(404, "그런 백업이 없어요.");
    }
    Ok(Reply::File(FileReply { path, ctype: "application/zip".into(), headers: vec![("content-disposition", "attachment".into())] }))
}

pub const PIECE: Piece = Piece {
    name: "backup",
    routes: |r| {
        r.get("/backup", |app, _| Ok(listing(app).into()));
        r.post("/backup", |app, rq| Ok(make(app, rq.body()?.get("why").map(st).unwrap_or(""))?.into()));
        r.post("/backup/restore", restore::restore);
        r.get("/backup/{s}", download);
    },
    every: 3600,
    tick: |app| {
        let app = app.clone();
        App::thread("백업", move || daily(&app));
    },
    ..Piece::NONE
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secrets_are_left_out_but_the_shape_stays() {
        let v = without_secrets(json!({"engines": {"local": {"api_key": "abc", "url": "http://127.0.0.1:1234"}}, "a": ["sk-12345678", "말"], "n": 3}), "");
        assert_eq!(v, json!({"engines": {"local": {"api_key": LEFT_OUT, "url": "http://127.0.0.1:1234"}}, "a": [LEFT_OUT, "말"], "n": 3}));
    }

    #[test]
    fn only_our_own_backups_can_be_downloaded() {
        assert!(ours("plop-백업-20261223-170000.zip") && ours("plop-백업-20261223-170000-1.zip"));
        for name in ["config.json", "plop-백업-../../config.zip", "plop-백업-.zip", "index.json"] {
            assert!(!ours(name), "{name}");
        }
    }
}
