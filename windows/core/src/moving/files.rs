//! 기록 곁의 파일: 기억, 내 기능, 하루 정리, 코드 일의 자리 기록. 다시 가져올 때 여기서 고친 것은 덮지 않는다.
use super::old::Old;
use super::packs;
use super::report::Line;
use super::tables::Seen;
use crate::prelude::*;
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

/// 통째로 옮기는 폴더와 화면의 말
const FOLDERS: [(&str, &str); 5] =
    [("memory", "기억 파일"), ("addons", "내 기능의 파일"), ("daily", "하루 정리"), ("prompts", "내가 고친 지시문"), ("locales", "내가 추가한 단어")];
const ALONE: [&str; 4] = ["i18n.json", "project_rules.json", "auto-allow.txt", "newapp.env"];
/// 새 plop 이 아는 자리의 상태(site/rec.rs). 다른 낱말이 하나라도 있으면 기록이 통째로 읽히지 않는다
const PLACES: [&str; 7] = ["open", "held", "merged", "empty", "dropped", "undone", "left"];
const DEEP: usize = 8;
/// 일의 번호로 이름 붙은 파일이 든 폴더
const NUMBERED: [&str; 4] = ["site", "handoff", "changes", "finish"];

/// 숨긴 것과 다시 만들어지는 것. 옮기지 않는다.
fn passing(name: &str) -> bool {
    name.starts_with('.') || name.contains(".bak") || name.contains(".tmp") || name == "__pycache__"
}

/// 옮긴 파일과 그때의 지문. 새 자료 폴더의 것이 이것과 다르면 여기서 고친 것이다.
pub struct Ledger {
    was: Map<String, Value>,
    pub now: Map<String, Value>,
    pub kept: Vec<String>,
    /// 따라가지 않은 바로 가기
    pub links: Vec<String>,
    /// 읽지 못한 파일
    pub shut: Vec<String>,
    pub dry: bool,
}

impl Ledger {
    pub fn new(was: &Value, dry: bool) -> Ledger {
        Ledger { was: was.as_object().cloned().unwrap_or_default(), now: Map::new(), kept: vec![], links: vec![], shut: vec![], dry }
    }

    /// 파일 하나를 새 자료 폴더의 rel 자리에 둔다. 두었으면(이미 같아도) 1.
    pub fn put(&mut self, rel: &str, body: &[u8]) -> Result<usize, String> {
        let mark = |b: &[u8]| json!(head(&sha256_hex(b), 16));
        let (at, new) = (conf::data().join(rel), mark(body));
        let here = fs::read(&at).ok().map(|b| mark(&b));
        let same = here.as_ref() == Some(&new);
        if !same && here.is_some() && self.was.get(rel) != here.as_ref() {
            self.kept.push(rel.into());
            return Ok(0);
        }
        self.now.insert(rel.into(), new);
        if self.dry || same {
            return Ok(1);
        }
        write_file(&at, body).map(|_| 1).map_err(|e| format!("{rel} 파일을 새 자료 폴더에 저장하지 못했어요: {e}"))
    }

    fn file(&mut self, from: &Path, rel: &str) -> Result<usize, String> {
        match fs::read(from) {
            Ok(b) => return self.put(rel, &b),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(_) => self.shut.push(rel.into()),
        }
        Ok(0)
    }

    /// 폴더를 통째로. 바로 가기와 skip 이 고른 이름은 뺀다.
    pub fn folder(&mut self, from: &Path, rel: &str, deep: usize, skip: fn(&str) -> bool) -> Result<usize, String> {
        let mut n = 0;
        for e in fs::read_dir(from).into_iter().flatten().flatten() {
            let (Ok(name), Ok(kind)) = (e.file_name().into_string(), e.file_type()) else { continue };
            let inside = format!("{rel}/{name}");
            if skip(&name) {
                continue;
            } else if kind.is_dir() && deep < DEEP {
                n += self.folder(&e.path(), &inside, deep + 1, skip)?;
            } else if kind.is_file() {
                n += self.file(&e.path(), &inside)?;
            } else {
                self.links.push(inside);
            }
        }
        Ok(n)
    }
}

/// 이 plop 에서 먼저 하던 일의 파일. 두면 번호가 같은 옛 일에 붙으므로 있던 기록과 함께 치운다.
/// 옮기기를 끝내지 못하면 제자리로 돌아온다.
#[derive(Default)]
pub struct Aside(Vec<(PathBuf, PathBuf)>);

impl Aside {
    pub fn take(shelf: Option<&Path>) -> Result<Aside, String> {
        let mut out = Aside::default();
        let Some(shelf) = shelf else { return Ok(out) };
        let why = |e| format!("여기서 진행하던 작업의 파일을 backups 폴더로 옮기지 못했어요: {e}. plop 을 종료하고 명령 창에서 다시 해 주세요.");
        fs::create_dir_all(shelf).map_err(why)?;
        for (at, to) in NUMBERED.map(|dir| (conf::data().join(dir), shelf.join(dir))) {
            if at.is_dir() {
                move_to(&at, &to).map_err(why)?;
                out.0.push((at, to));
            }
        }
        Ok(out)
    }

    /// 다 옮겼다. 치운 것은 backups 에 둔다.
    pub fn settle(mut self) {
        self.0.clear();
    }
}

impl Drop for Aside {
    fn drop(&mut self) {
        for (at, to) in &self.0 {
            let _ = fs::remove_dir_all(at); // 그사이 옛 폴더에서 옮겨 적은 것뿐이다
            let _ = move_to(to, at);
        }
    }
}

/// 기록 곁의 파일을 옮기고 센 것을 준다.
pub fn bring(old: &Old, seen: &Seen, to: &mut Ledger) -> Result<Vec<Line>, String> {
    let mut out = vec![];
    for (dir, what) in FOLDERS {
        out.push(Line::new(what, to.folder(&old.dir.join(dir), dir, 0, passing)?, ""));
    }
    for name in ALONE {
        to.file(&old.dir.join(name), name)?;
    }
    for ext in ["json", "md"] {
        for id in ids(&old.dir.join("handoff"), ext).into_iter().filter(|id| seen.is_stopped(*id)) {
            let rel = format!("handoff/{id}.{ext}");
            to.file(&old.dir.join(&rel), &rel)?;
        }
    }
    out.extend(packs::bring(old, to)?);
    let (mut places, all) = (0, ids(&old.dir.join("site"), "json"));
    let mut taken: HashSet<i64> = all.iter().copied().collect();
    for id in all {
        let Some(mut rec) = fs::read_to_string(old.dir.join(format!("site/{id}.json"))).ok().and_then(|s| place(&s, seen.is_stopped(id))) else { continue };
        // 나눈 일은 이제 자리 하나를 함께 쓴다. 미션이 따로 쓰던 자리는 나누기 앞의 일에 붙여야 결과 카드에 보인다
        let whole = old.n(&format!("SELECT IFNULL((SELECT parent FROM jobs WHERE id={id}),0)"));
        let job = if whole > 0 && truthy(&rec["sites"]) && taken.insert(whole) { whole } else { id };
        rec["job"] = json!(job);
        places += to.put(&format!("site/{job}.json"), rec.to_string().as_bytes())?;
    }
    out.push(Line::new("코드 작업의 폴더 기록", places, "브랜치와 원본은 원래 위치에 그대로 있어요."));
    Ok(out)
}

/// `<번호>.<ext>` 꼴의 파일이 있는 일의 번호.
fn ids(dir: &Path, ext: &str) -> Vec<i64> {
    let id = |e: fs::DirEntry| e.file_name().to_str()?.strip_suffix(ext)?.strip_suffix('.')?.parse().ok();
    let mut all: Vec<i64> = fs::read_dir(dir).into_iter().flatten().flatten().filter_map(id).collect();
    all.sort_unstable();
    all
}

/// 자리의 기록 한 장. 멈춘 채로 온 일의 자리는 옛 plop 이 아직 쓰고 있을 수 있어, 하루 뒤에 저절로 치우는 시계를 지금부터 다시 센다.
fn place(text: &str, stopped: bool) -> Option<Value> {
    let mut rec = parse(text);
    for s in rec["sites"].as_array_mut()?.iter_mut().filter(|s| s.is_object()) {
        if !PLACES.contains(&st(&s["state"])) {
            s["state"] = json!("left");
        }
        if stopped && s["state"] == "open" {
            s["opened"] = json!(now());
        }
    }
    // 옛 plop 이 제 코드를 고친 기록. 되돌릴 코드는 이제 없고, 들어갔다는 것만 남긴다
    rec["hub"] = rec["hub"].as_array().into_iter().flatten().filter(|h| h["state"] == "merged").cloned().collect();
    Some(rec)
}
