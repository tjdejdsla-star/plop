//! 지난 판의 사본. AI 가 같은 이름으로 덮어써도 앞에서 본 시안은 그때 모습으로 열린다.
//!   versions/<일>/<판>-<글자>/       낸 판의 시안
//!   versions/<일>/<글자>-<끝남>/     이어 시키기 앞에 카드에 실려 있던 시안
//!   versions/<일>/turn-<끝남>-<n>/   그 카드의 다른 파일
use super::view::tile;
use super::{Item, Rec};
use crate::prelude::*;
use crate::result::files::{self, Found};
use crate::result::shots;
use crate::result::{thumbs, whole};
use std::io::Read;
use std::path::{Path, PathBuf};

/// 자료 폴더에서 사본을 두는 자리
const KEPT: &str = "versions";

fn folder(job: i64) -> PathBuf {
    conf::data().join(KEPT).join(job.to_string())
}

/// 주소에 적힌 사본의 이름: A, 2-A, A-17, report-2, turn-17-0. 이 밖의 글은 파일 자리로 쓰지 않는다.
pub(super) fn slot(at: &str) -> Option<String> {
    let n = |s: &str| (1..=12).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit());
    let letter = |s: &str| s.len() == 1 && s.as_bytes()[0].is_ascii_alphabetic();
    match at.split('-').collect::<Vec<_>>()[..] {
        [k] if letter(k) => Some(k.to_uppercase()),
        [round, k] if n(round) && letter(k) => Some(format!("{round}-{}", k.to_uppercase())),
        [k, done] if letter(k) && n(done) => Some(format!("{}-{done}", k.to_uppercase())),
        ["report", round] if n(round) => Some(at.into()),
        ["turn", done, i] if n(done) && n(i) => Some(at.into()),
        _ => None,
    }
}

/// 한 번 담은 것은 다시 쓰지 않는다.
fn put(job: i64, slot: &str, f: &Found) -> bool {
    let to = folder(job).join(slot);
    if to.exists() {
        return true;
    }
    let part = to.with_file_name(format!(".{}", token(8)));
    let done = copy(f, &part).and_then(|()| move_to(&part, &to));
    if let Err(e) = &done {
        let _ = std::fs::remove_dir_all(&part);
        note!("시안의 사본을 남기지 못했어요: {e}");
    }
    done.is_ok()
}

/// 옆의 파일을 불러 쓰는 페이지는 그것까지 넣은 한 장으로 담는다.
fn page(f: &Found) -> Option<String> {
    (f.kind == "html").then(|| whole::page(&f.path)).flatten()
}

fn copy(f: &Found, dir: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let name = files::name(&f.path);
    match page(f) {
        Some(page) => write_file(&dir.join(&name), page.as_bytes())?,
        None => std::fs::copy(&f.path, dir.join(&name)).map(drop)?,
    }
    if let Some(shot) = thumbs::focused(f) {
        std::fs::copy(shot, dir.join(format!("{name}.focus.png")))?;
    }
    match thumbs::rendered(f) {
        Some(shot) => std::fs::copy(shot, dir.join(format!("{name}.preview.png"))).map(drop),
        None => Ok(()),
    }
}

/// 이름을 그대로 쓴 수정본을 사본과 비교한다. 큰 그림이나 영상은 한꺼번에 읽지 않는다.
fn changed(saved: &Path, f: &Found) -> std::io::Result<bool> {
    let mut old = std::fs::File::open(saved)?;
    let size = old.metadata()?.len();
    if let Some(html) = page(f) {
        return Ok(size != html.len() as u64 || std::fs::read(saved)? != html.as_bytes());
    }
    let mut new = std::fs::File::open(&f.path)?;
    if size != new.metadata()?.len() {
        return Ok(true);
    }
    let (mut a, mut b) = ([0; 8192], [0; 8192]);
    loop {
        let n = old.read(&mut a)?;
        if n == 0 {
            return Ok(false);
        }
        new.read_exact(&mut b[..n])?;
        if a[..n] != b[..n] {
            return Ok(true);
        }
    }
}

/// 담아 둔 파일. 나란히 담은 미리 보기 그림보다 이름이 짧다.
pub(super) fn get(job: i64, slot: &str) -> Option<Found> {
    let all = std::fs::read_dir(folder(job).join(slot)).ok()?.flatten().map(|e| e.path());
    files::fits(all.filter(|p| !files::name(p).starts_with('.')).min_by_key(|p| p.as_os_str().len())?)
}

/// 아주 지운 일의 사본을 휴지통으로.
pub fn drop_all(jobs: &[i64]) {
    for at in jobs.iter().map(|j| folder(*j)).filter(|p| p.is_dir()) {
        if let Err(e) = crate::os::trash(&at) {
            note!("지운 일의 시안 사본을 치우지 못했어요: {e}");
        }
    }
}

impl Rec {
    /// 처음 낸 파일이거나, 고쳐 달라는 말 뒤 같은 자리에 새 내용을 썼나.
    pub(super) fn fresh(&self, job: i64, path: &str) -> bool {
        let last = self.rounds().into_iter().rev().find_map(|(n, items)| items.iter().find(|i| i.path == path).map(|i| (n, i)));
        let Some((n, i)) = last else { return true };
        if !self.told {
            return false;
        }
        let saved = get(job, &format!("{n}-{}", i.key));
        saved.zip(files::look(path)).is_some_and(|(old, new)| changed(&old.path, &new).unwrap_or(false))
    }

    /// 앞 판부터 지금 판까지.
    fn rounds(&self) -> Vec<(i64, &[Item])> {
        let old = self.history.iter().map(|h| (h.round, &h.items[..]));
        old.chain([(self.round.max(1), &self.items[..])]).collect()
    }
}

/// 그 판의 시안 파일. 사본이 없으면 뒤 판이 같은 이름으로 다시 쓰지 않은 원본만 그 판의 것으로 친다.
fn of_round(job: i64, rounds: &[(i64, &[Item])], at: usize, it: &Item) -> Option<Found> {
    let again = rounds[at + 1..].iter().any(|(_, items)| items.iter().any(|i| i.path == it.path));
    get(job, &format!("{}-{}", rounds[at].0, it.key)).or_else(|| files::look(&it.path).filter(|_| !again))
}

/// 판마다 사본을 남긴다.
pub(super) fn keep(job: i64, rec: &Rec) {
    let rounds = rec.rounds();
    for (at, (round, items)) in rounds.iter().enumerate() {
        for it in *items {
            if let Some(f) = of_round(job, &rounds, at, it) {
                put(job, &format!("{round}-{}", it.key), &f);
            }
        }
    }
}

/// 결과 카드에서 다시 여는 지난 판, 새 판부터. shown 은 카드가 이미 보이는 시안이다.
pub(super) fn past(job: i64, rec: &Rec, shown: &Value) -> Vec<Value> {
    let rounds = rec.rounds();
    let on = |key: &str| shown["items"].as_array().into_iter().flatten().any(|i| i["key"] == key);
    let whole = |items: &[Item]| shown.is_object() && items.iter().all(|i| on(&i.key) && rec.all().filter(|o| o.key == i.key).count() == 1);
    let one = |(at, (round, items)): (usize, &(i64, &[Item]))| {
        if shown["round"] == *round || whole(items) {
            return None;
        }
        let url = |i: &Item| format!("/jobs/{job}/draft/{round}-{}", i.key);
        let items: Vec<Value> = items.iter().filter_map(|i| Some(tile(i, &url(i), &of_round(job, &rounds, at, i)?))).collect();
        (!items.is_empty()).then(|| json!({"round": round, "items": items}))
    };
    rounds.iter().enumerate().rev().filter_map(one).collect()
}

/// 이어 시키기 앞에, 카드에 실린 파일을 담아 두고 주소를 그 사본으로 바꾼다. 앞 차례의 카드가 새 차례의 파일을 열지 않게.
pub fn hold(s: &Store, j: &Row, done: i64, snap: &mut Map<String, Value>) {
    let id = j.i("id");
    let rec = Rec::of(s, id);
    if let Some(rec) = &rec {
        keep(id, rec);
    }
    let (rep, mut moved) = (j.json("report"), vec![]);
    let pairs = std::cell::LazyCell::new(|| shots::current(s, &[id]).remove(&id).unwrap_or_default());
    let source = |url: &str| {
        if url == format!("/jobs/{id}/file") {
            return files::seen(j.s("path"));
        }
        if let Some(n) = url.strip_prefix(&format!("/done/{id}/show/")) {
            return files::seen(st(&rep["show_files"][n.parse::<usize>().ok()?]["path"]));
        }
        if let Some(at) = url.strip_prefix(&format!("/done/{id}/shot/")) {
            return shots::find(&pairs, at);
        }
        super::view::find(id, rec.as_ref(), url.strip_prefix(&format!("/jobs/{id}/draft/"))?)
    };
    for (n, url) in addresses(snap).into_iter().enumerate() {
        let key = url.strip_prefix(&format!("/jobs/{id}/draft/")).filter(|k| k.len() == 1);
        let slot = key.map_or_else(|| format!("turn-{done}-{n}"), |k| format!("{k}-{done}"));
        if source(&url).is_some_and(|f| put(id, &slot, &f)) {
            let to = format!("/jobs/{id}/draft/{slot}");
            if url.ends_with("/file") {
                moved.push((format!("/done/{id}/thumb"), format!("{to}/thumb")));
            }
            moved.push((url, to));
        }
    }
    for k in PARTS {
        let Some(part) = snap.get_mut(k) else { continue };
        each(part, &mut |text| {
            let new = moved.iter().find_map(|(from, to)| Some((to, text.strip_prefix(from.as_str())?)));
            if let Some((to, rest)) = new.filter(|(_, r)| r.is_empty() || r.starts_with('?') || r.starts_with("/thumb")) {
                *text = format!("{to}{rest}");
            }
        });
    }
}

/// 카드에서 파일 주소가 있는 칸
const PARTS: [&str; 3] = ["drafts", "files", "show"];

fn addresses(snap: &Map<String, Value>) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    let drafts = snap.get("drafts").and_then(|d| d["items"].as_array()).into_iter().flatten().map(|i| &i["file"]);
    let rest = ["files", "show"].iter().filter_map(|k| snap.get(*k)?.as_array()).flatten();
    for f in drafts.chain(rest) {
        let photos = ["before", "after", "thumb"].into_iter().map(|k| &f[k]).chain(f["same_proof"].as_array().into_iter().flatten());
        let shots = photos.filter(|p| snap.contains_key("drafts") && st(p).contains("/shot/"));
        for url in std::iter::once(&f["url"]).chain(shots).filter_map(Value::as_str) {
            let base = url.split('?').next().unwrap_or(url).to_string();
            if !out.contains(&base) {
                out.push(base);
            }
        }
    }
    out
}

fn each(v: &mut Value, f: &mut impl FnMut(&mut String)) {
    match v {
        Value::String(s) => f(s),
        Value::Array(a) => a.iter_mut().for_each(|v| each(v, f)),
        Value::Object(o) => o.values_mut().for_each(|v| each(v, f)),
        _ => {}
    }
}

/// 사본을 남기기 전의 카드는 시안을 글자로만 가리킨다. 글자는 다시 쓰일 수 있어 그 판까지 적는다.
pub fn pin(card: &mut Value) {
    let (Some(job), Some(round)) = (card["drafts"]["job"].as_i64(), card["drafts"]["round"].as_i64()) else { return };
    // 예전에 저장한 카드의 자동 전후 사진도 다음 판에 덮어쓰는 일 번호 주소다.
    let only = card["drafts"]["main_is_draft"] == true && card["drafts"]["picked"].is_null();
    if only || card["drafts"]["live"] == false || card["drafts"]["state"] == "closed" {
        let photo = format!("/done/{job}/shot/");
        let legacy = format!("/done/{job}/shots/");
        let live = |v: &Value| st(v).starts_with(&photo) || st(v).starts_with(&legacy);
        if let Some(show) = card.get_mut("show").and_then(Value::as_array_mut) {
            show.retain_mut(|x| {
                if x["kind"] == "pair" && (only || live(&x["after"])) {
                    return false;
                }
                if let Some(item) = x.as_object_mut() {
                    for k in ["thumb", "before"] {
                        if item.get(k).is_some_and(live) {
                            item.shift_remove(k);
                        }
                    }
                    if let Some(also) = item.get_mut("same_proof").and_then(Value::as_array_mut) {
                        also.retain(|p| !live(p));
                    }
                }
                true
            });
        }
    }
    let from = format!("/jobs/{job}/draft/");
    for k in PARTS {
        let Some(part) = card.get_mut(k) else { continue };
        each(part, &mut |text| {
            let Some((key, rest)) = text.strip_prefix(&from).and_then(|r| r.split_at_checked(1)) else { return };
            if key.as_bytes()[0].is_ascii_alphabetic() && (rest.is_empty() || rest.starts_with(['/', '?'])) {
                *text = format!("{from}{round}-{key}{rest}");
            }
        });
    }
}
