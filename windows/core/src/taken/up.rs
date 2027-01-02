//! 큰 파일을 나눠 받는다: POST /upload {id?, name, type, size, at, data(base64)} → {id, got, done}
//! 첫 조각은 id 없이 온다. 답의 got 부터 이어 보내면 되어, 끊겨도 그 자리부터 간다. 다 보냈으면 /capture 의 files 에 {"up": id} 로 적는다.
use super::clean;
use crate::os;
use crate::prelude::*;
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use parking_lot::Mutex;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// 나눠 보내는 파일 하나의 끝
const MOST: i64 = 2 << 30;
/// 받고도 남겨 둘 디스크
const SPARE: u64 = 3 << 30;
/// 한 번에 실어 보내는 파일 하나의 끝. 바깥 길(터널)이 한 요청에 100MB 까지다
pub const AT_ONCE: u64 = 70 << 20;
const KEEP: Duration = Duration::from_secs(86400);

/// 같은 조각이 동시에 두 번 와도 한 번만 붙인다
static ONE: Mutex<()> = Mutex::new(());

/// 다 올라온 파일.
pub struct Up {
    pub path: PathBuf,
    pub name: String,
    pub kind: String,
}

fn dir() -> PathBuf {
    conf::attach_dir().join(".올리는-중")
}

/// 올리는 파일의 자리와 처음에 적어 둔 것.
fn known(id: &str) -> Option<(PathBuf, Value)> {
    let hex = id.strip_prefix("up-").filter(|h| h.len() == 24 && h.bytes().all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f')))?;
    let at = dir().join(format!("up-{hex}"));
    let meta = parse(&fs::read_to_string(at.with_extension("json")).ok()?);
    (at.is_file() && meta.is_object()).then_some((at, meta))
}

/// 하루가 지난 조각을 치운다. 다 받은 것은 이미 첨부 폴더에 이어져 있다.
fn sweep() {
    for e in fs::read_dir(dir()).into_iter().flatten().flatten() {
        let old = e.metadata().and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|d| d > KEEP));
        if old {
            let _ = fs::remove_file(e.path());
        }
    }
}

fn failed(e: io::Error) -> Bad {
    note!("올리는 파일을 적지 못했어요: {e}");
    Bad::new(500, "첨부를 저장하지 못했어요. 작업 폴더에 쓸 수 있는지 확인해 주세요.")
}

/// 첫 조각: 받을 자리를 만든다.
fn begin(d: &Value) -> Result<(String, PathBuf, Value), Bad> {
    let bytes = d["size"].as_i64().filter(|n| *n > 0).ok_or(Bad::new(400, "첨부 파일이 비어 있어요."))?;
    if bytes > MOST {
        return bad(413, "파일 하나는 2GB까지 첨부할 수 있어요.");
    }
    fs::create_dir_all(dir()).map_err(failed)?;
    sweep();
    if os::disk(&dir()).is_some_and(|(free, _)| free < bytes as u64 + SPARE) {
        return bad(507, "컴퓨터의 저장 공간이 부족해요. 공간을 비운 뒤 다시 보내 주세요.");
    }
    let id = format!("up-{}", token(24));
    let at = dir().join(&id);
    let meta = json!({"size": bytes, "name": clean(st(&d["name"]), 120), "type": head(st(&d["type"]), 100)});
    File::create(&at).map_err(failed)?;
    write_file(&at.with_extension("json"), meta.to_string().as_bytes()).map_err(failed)?;
    Ok((id, at, meta))
}

/// 조각 하나를 받는다. 자리가 맞지 않으면 쓰지 않고 받은 데까지만 알려 준다.
pub fn put(d: &Value) -> Result<Value, Bad> {
    let raw = STANDARD.decode(st(&d["data"])).or(bad(400, "파일 조각을 읽지 못했어요. 다시 보내 주세요."))?;
    let _one = ONE.lock();
    let (id, at, meta) = if d["id"].is_null() {
        begin(d)?
    } else {
        let id = st(&d["id"]);
        let (at, meta) = known(id).ok_or(Bad::new(404, "올리던 파일을 찾지 못했어요. 처음부터 다시 첨부해 주세요."))?;
        (id.to_string(), at, meta)
    };
    let mut got = at.metadata().map_err(failed)?.len() as i64;
    if !raw.is_empty() && d["at"].as_i64().unwrap_or(0) == got {
        if got + raw.len() as i64 > int(&meta["size"]) {
            return bad(400, "보낸 파일의 크기가 처음과 달라요. 다시 첨부해 주세요.");
        }
        OpenOptions::new().append(true).open(&at).and_then(|mut f| f.write_all(&raw)).map_err(failed)?;
        got += raw.len() as i64;
    }
    Ok(json!({"ok": true, "id": id, "got": got, "done": got == int(&meta["size"])}))
}

/// 보낸 말의 {"up": id} → 받아 둔 파일. 같은 말을 다시 보낼 수 있으니 옮기지 않는다.
pub fn claim(id: &Value) -> Result<Up, Bad> {
    let (path, meta) = known(st(id)).ok_or(Bad::new(404, "올린 파일을 찾지 못했어요. 다시 첨부해 주세요."))?;
    if path.metadata().map_or(0, |m| m.len() as i64) != int(&meta["size"]) {
        return bad(409, "파일을 아직 다 올리지 못했어요. 잠시 뒤 다시 보내 주세요.");
    }
    Ok(Up { path, name: st(&meta["name"]).into(), kind: st(&meta["type"]).into() })
}

/// 다른 컴퓨터로 넘기는 말: 여기에 올려 둔 파일은 그 컴퓨터에 없으니 내용을 실어 보낸다.
pub fn inline(files: &mut Value) -> Result<(), Bad> {
    for f in files.as_array_mut().into_iter().flatten().filter(|f| truthy(&f["up"])) {
        let up = claim(&f["up"])?;
        if up.path.metadata().is_ok_and(|m| m.len() > AT_ONCE) {
            return bad(413, pc!("다른 PC로는 파일 하나를 70MB까지 보낼 수 있어요."));
        }
        let raw = fs::read(&up.path).map_err(failed)?;
        let kind = if up.kind.is_empty() { "application/octet-stream" } else { &up.kind };
        *f = json!({"type": kind, "name": up.name, "data": STANDARD.encode(raw)});
    }
    Ok(())
}

/// 같은 파일을 다른 이름으로도 둔다. 이어 둘 수 없는 디스크면 베낀다.
pub fn place(from: &Path, to: &Path) -> io::Result<()> {
    fs::hard_link(from, to).or_else(|_| fs::copy(from, to).map(drop))
}

pub const PIECE: Piece = Piece {
    name: "anyfile",
    routes: |r| {
        r.post("/upload", |_, rq| Ok(put(&rq.json()?)?.into()));
    },
    ..Piece::NONE
};
