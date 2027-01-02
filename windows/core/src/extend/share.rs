//! 내 기능과 스킬을 파일 하나(.plop-addon, 곧 zip)로 보낸다. 받는 쪽은 붙이기로 그대로 받는다. 비밀 파일은 뺀다.
use super::{pack, review};
use crate::addons;
use crate::http::Blob;
use crate::prelude::*;
use std::io::{Cursor, Write};
use std::path::PathBuf;
use zip::write::{SimpleFileOptions, ZipWriter};

const MOST: u64 = 2 * 1024 * 1024;
/// 이 PC 의 사정이라 보내지 않는 칸
const OWN: [&str; 4] = ["source", "job", "at", "updated"];

/// 묶은 것 하나.
struct Parcel {
    name: String,
    data: Vec<u8>,
    commands: bool,
    skipped: Vec<String>,
}

/// 파일로 보내거나, check 면 무엇이 들어가는지만 알린다.
pub fn send(app: &A, id: &str, check: bool) -> Res {
    let (kind, name) = id.split_once(':').unwrap_or(("addon", id));
    let p = if kind == "addon" { addon(&app.store, name)? } else { folder(kind, name)? };
    if check {
        return Ok(json!({"id": id, "check": p.check(), "size": p.data.len()}).into());
    }
    let named = format!("attachment; filename*=UTF-8''{}", url_part(&format!("{}.plop-addon", p.name)));
    let headers = vec![("Content-Disposition", named), ("Cache-Control", "no-store".into())];
    Ok(Reply::Bytes(Blob { ctype: "application/zip".into(), body: p.data.into(), headers }))
}

/// 저장하거나 알리지 않고 한 번 해 본다. 명령이 든 기능은 폰에서 시험하지 않는다.
pub fn trial(app: &A, name: &str, from_phone: bool) -> Res {
    let p = addon(&app.store, name)?;
    let run = addons::trial(app, name, from_phone)?;
    Ok(json!({"id": name, "check": p.check(), "size": p.data.len(), "run": run}).into())
}

impl Parcel {
    fn check(&self) -> Value {
        json!({"name": true, "commands": self.commands, "skipped": self.skipped})
    }
}

fn addon(s: &Store, name: &str) -> Result<Parcel, Bad> {
    let a = addons::get(s, name).ok_or(Bad::new(404, "그런 기능이 없어요."))?;
    if let Some(why) = &a.error {
        return bad(400, format!("깨진 기능은 내보낼 수 없어요: {why}"));
    }
    let mut c = a.conf.clone();
    if let Some(c) = c.as_object_mut() {
        OWN.iter().for_each(|k| drop(c.shift_remove(*k)));
        c.insert("id".into(), json!(name));
    }
    let plain = serde_json::to_vec_pretty(&c).unwrap_or_default();
    let (data, skipped, _) = zipped(&a.dir, "", |inside| (inside == "addon.json").then(|| plain.clone()))?;
    Ok(Parcel { name: name.into(), data, commands: a.outside(), skipped })
}

fn folder(kind: &str, name: &str) -> Result<Parcel, Bad> {
    let dir: Option<PathBuf> = match kind {
        "skill" => pack::skills().into_iter().find(|s| s.name == name).map(|s| s.dir),
        "bundle" => pack::packs().into_iter().find(|p| p.name == name).map(|p| p.dir),
        _ => return bad(400, "스킬·패키지·내 기능만 내보낼 수 있어요."),
    };
    let dir = dir.ok_or(Bad::new(404, "파일로 내보낼 것이 없어요(MCP 이거나 아직 받지 않았어요)."))?;
    let (data, skipped, commands) = zipped(&dir, &format!("{name}/"), |_| None)?;
    Ok(Parcel { name: name.into(), data, commands, skipped })
}

/// 폴더를 묶는다 → (묶음, 뺀 비밀 파일, 명령이 들었나). swap 은 바꿔 넣을 내용.
fn zipped(dir: &std::path::Path, base: &str, swap: impl Fn(&str) -> Option<Vec<u8>>) -> Result<(Vec<u8>, Vec<String>, bool), Bad> {
    let broke = |e: std::io::Error| Bad::new(500, format!("묶지 못했어요: {e}"));
    let mut zip = ZipWriter::new(Cursor::new(vec![]));
    let (mut skipped, mut commands, mut size) = (vec![], false, 0);
    for (inside, file) in pack::files(dir).map_err(broke)? {
        let own = swap(&inside);
        if own.is_none() && review::secret_file(&inside) {
            skipped.push(inside);
            continue;
        }
        let data = own.map_or_else(|| std::fs::read(&file), Ok).map_err(broke)?;
        size += data.len() as u64;
        if size > MOST {
            return bad(400, "2MB 넘는 것은 한 파일로 내보내지 않아요.");
        }
        commands |= review::is_script(&file) || ["hooks/hooks.json", ".mcp.json", "mcp.json"].contains(&inside.as_str());
        zip.start_file(format!("{base}{inside}"), SimpleFileOptions::default()).map_err(|e| broke(e.into()))?;
        zip.write_all(&data).map_err(broke)?;
    }
    let data = zip.finish().map_err(|e| broke(e.into()))?.into_inner();
    Ok((data, skipped, commands))
}
