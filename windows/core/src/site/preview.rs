//! 사람이 결정할 때 한 가지 변경을 짧게 보인다. 내용이 달라지면 전과 다른
//! 파일부터 보여 준다. 갱신할 때와 누를 때만 저장소를 읽는다.
use super::git::git;
use super::rec::{self, Rec, Site, State};
use super::{landed, Sites};
use crate::prelude::*;
use crate::store::scrub;
use crate::work::trial;
use std::path::{Component, Path};

const CHANGED: &str = "카드를 연 뒤 내용이 바뀌었어요. 달라진 부분을 다시 확인해 주세요.";
const SAMPLE: u64 = 128 * 1024;

// 원본 전체의 HEAD가 아니라 실제로 건드리는 파일만 대조한다. 작업 폴더 밖의
// 연결 파일을 따라가거나 파일 본문을 기록에 남기지 않는다.
fn version(root: &Path, name: &str) -> String {
    use sha2::{Digest, Sha256};
    let mut file = root.to_owned();
    for c in Path::new(name).components() {
        let Component::Normal(part) = c else { return "invalid".into() };
        file.push(part);
        let Ok(m) = file.symlink_metadata() else { return "absent".into() };
        if m.is_symlink() {
            return format!("link:{:?}", file.read_link().ok());
        }
    }
    if !file.is_file() {
        return "not-file".into();
    }
    let Ok(mut input) = std::fs::File::open(&file) else { return "absent".into() };
    let mut hash = Sha256::new();
    use std::io::Read;
    let mut buf = [0u8; 16384];
    loop {
        match input.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => hash.update(&buf[..n]),
            Err(_) => return "unreadable".into(),
        }
    }
    hash.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

struct File {
    to: String,
    from: String,
    old: String,
    new: String,
    repo: String,
    key: String,
    fingerprint: String,
}

fn files(s: &Site) -> Option<Vec<File>> {
    let g = git(&s.origin).at_home();
    let base = s.base_branch.as_deref().filter(|b| !b.is_empty()).unwrap_or("HEAD");
    let range = format!("{base}...refs/heads/{}", s.branch);
    let raw = g.text(&["diff", "--no-ext-diff", "--no-textconv", "--raw", "--no-abbrev", "-M", "-z", &range, "--"])?;
    let mut fields = raw.split_terminator('\0');
    let mut rows = vec![];
    while let Some(row) = fields.next() {
        let mut bits = row.split_whitespace().skip(2);
        let (old, new, status) = (bits.next()?, bits.next()?, bits.next()?);
        let from = fields.next()?;
        let to = if status.starts_with('R') { fields.next()? } else { from };
        let key = sha256_hex(json!([s.origin, base, from, to]).to_string().as_bytes());
        let first = version(&s.origin, from);
        let second = if to == from { String::new() } else { version(&s.origin, to) };
        let fingerprint = sha256_hex(json!([row, first, second]).to_string().as_bytes());
        rows.push(File { to: to.into(), from: from.into(), old: old.into(), new: new.into(), repo: s.name.clone(), key, fingerprint });
    }
    Some(rows)
}

fn excerpt(site: &Site, f: &File) -> (String, String) {
    if f.from != f.to {
        return (scrub(&f.from, 230), scrub(&f.to, 230));
    }
    let path = f.to.to_ascii_lowercase();
    if [".env", "credential", "private_key", "id_rsa", "secret", ".pem", ".p12", ".key", "password", "token"].iter().any(|k| path.contains(k)) {
        return (String::new(), "민감한 파일이라 내용은 숨겼어요.".into());
    }
    let g = git(&site.origin).at_home();
    let read = |oid: &str| -> Option<String> {
        if oid.bytes().all(|b| b == b'0') {
            return Some(String::new());
        }
        if g.word(&["cat-file", "-s", oid])?.parse::<u64>().ok()? > SAMPLE {
            return None;
        }
        let text = g.text(&["cat-file", "blob", oid])?;
        if text.contains(['\0', '\u{fffd}']) || text.contains("PRIVATE KEY-----") {
            return None;
        }
        Some(text)
    };
    let (Some(old), Some(new)) = (read(&f.old), read(&f.new)) else {
        return (String::new(), "변경 내용에서 파일을 열어 확인해 주세요.".into());
    };
    let a = old.lines().collect::<Vec<_>>();
    let b = new.lines().collect::<Vec<_>>();
    let skip = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let end = a[skip..].iter().rev().zip(b[skip..].iter().rev()).take_while(|(x, y)| x == y).count();
    let line = |rows: &[&str]| scrub(&one_line(&rows[skip..rows.len() - end].iter().take(2).copied().collect::<Vec<_>>().join(" ")), 140);
    match (line(&a), line(&b)) {
        (a, b) if a.is_empty() && b.is_empty() => (a, "공백이나 파일 속성 변경".into()),
        (a, b) if a.is_empty() => ("추가 전".into(), b),
        (a, b) if b.is_empty() => (a, "삭제".into()),
        both => both,
    }
}

pub(crate) fn unchecked(s: &Store, job: i64) -> String {
    std::iter::once(job)
        .chain(s.children(job).into_iter().map(|j| j.i("id")))
        .filter_map(|n| {
            let data = trial::decision(&s.get(&format!("verify:{n}")));
            let line = trial::line(&data)?;
            if data["state"] == "pass" {
                return None;
            }
            Some(if truthy(&line["note"]) { scrub(st(&line["note"]), 210) } else { st(&line["text"]).into() })
        })
        .next()
        .unwrap_or_default()
}

fn waiting(rec: &Rec) -> impl Iterator<Item = &Site> {
    rec.sites.iter().filter(|x| x.state == State::Held && !x.on_hub())
}

/// 이 표에서 impact만 카드로 나간다. 파일별 지문은 다음에 바뀐 부분을 가리는 데 쓴다.
pub(super) fn snapshot(s: &Store, rec: &Rec, prior: &Value) -> Value {
    let mut versions = Map::new();
    let mut sources = vec![];
    let mut sample = None;
    let mut changed = 0;
    for site in waiting(rec) {
        let Some(rows) = files(site) else { return Value::Null };
        for row in rows {
            let different = prior["versions"][&row.key] != row.fingerprint;
            sources.push(json!([row.key, row.old, row.new]));
            versions.insert(row.key.clone(), json!(row.fingerprint));
            if sample.is_none() || different && changed == 0 {
                sample = Some((site, row));
            }
            if different {
                changed += 1
            }
        }
    }
    let Some((site, f)) = sample else { return Value::Null };
    let unchecked = unchecked(s, rec.job);
    let stamp = sha256_hex(json!([versions, unchecked]).to_string().as_bytes());
    if prior["stamp"] == stamp {
        return prior.clone();
    }
    let (before, after) = excerpt(site, &f);
    let mut place = format!("{} · {}", f.repo, site.base_branch.as_deref().unwrap_or("원본"));
    if f.from == f.to {
        place.push_str(&format!(" · {}", f.to));
    }
    let target = scrub(&place, 360);
    let impact = json!({"target":target,"before":before,"after":after,"total":versions.len(),
        "changed":if prior["stamp"].is_string(){changed}else{0},
        "undo":"합친 뒤 결과에서 되돌릴 수 있어요.","unchecked":unchecked});
    json!({"stamp":stamp,"source":sha256_hex(json!([sources,unchecked]).to_string().as_bytes()),"versions":versions,"impact":impact})
}

pub(crate) fn saved(s: &Store, id: i64) -> Value {
    s.get(&format!("{}{id}", landed::KEY))["approval"].take()
}

pub(crate) fn matches(s: &Store, id: i64, stamp: &str) -> bool {
    if stamp.is_empty() {
        return true;
    }
    let old = saved(s, id);
    if stamp != st(&old["stamp"]) {
        return false;
    }
    let rec = rec::load(id);
    let fresh = snapshot(s, &rec, &old);
    if st(&fresh["stamp"]) == stamp {
        return true;
    }
    landed::keep(s, &rec);
    false
}

pub(crate) fn refresh(app: &A, id: i64) {
    app.of::<Sites>().on_job(id, || {
        let rec = rec::load(id);
        for x in waiting(&rec).filter(|x| x.standing()) {
            let _ = super::commit(x, id, &x.name);
        }
        landed::keep(&app.store, &rec);
        app.store.changed();
    })
}

// 같은 카드가 두 기기에서 오면 첫 결정이 끝난 뒤 두 번째의 판을 다시 대조한다.
pub(super) fn approve<T>(app: &A, id: i64, stamp: &str, apply: impl FnOnce() -> Result<T, Bad>) -> Result<T, Bad> {
    app.of::<Sites>().alone(format!("approval:{id}"), || {
        let s = &app.store;
        let old = saved(s, id);
        if !stamp.is_empty() && stamp != st(&old["stamp"]) {
            return bad(409, CHANGED);
        }
        let rec = rec::load(id);
        if waiting(&rec).any(|x| landed::code(x) == super::LAST.0) {
            return bad(409, "마지막 확인 카드에서 적용할 내용을 골라 주세요.");
        }
        if old.is_object() {
            if waiting(&rec).any(|x| x.standing() && git(&x.dir).at_home().text(&["status", "--porcelain"]).is_none_or(|v| !v.is_empty())) {
                refresh(app, id);
                return bad(409, CHANGED);
            }
            let new = snapshot(s, &rec, &old);
            // 버렸다 되살린 작업에서 사용자가 원본을 깨끗이 되돌린 뒤 직접 합치는 옛 명령도 받는다.
            let restored = stamp.is_empty()
                && new["source"].is_string()
                && old["source"] == new["source"]
                && waiting(&rec)
                    .all(|x| !x.standing() && matches!(landed::code(x), "kept" | "dirty") && git(&x.origin).at_home().ok(&["diff", "--quiet", "HEAD", "--"]));
            if new["stamp"] != old["stamp"] && !restored {
                landed::keep(s, &rec);
                s.changed();
                return bad(409, CHANGED);
            }
        }
        apply()
    })
}
