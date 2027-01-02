//! 기억을 화면에서 읽고 고치는 주소(server/memsheet.py install)와 겹친 기억 정리.
use super::words::{close, norm, same_frame};
use super::{book, sheet, Memory};
use crate::prelude::*;
use crate::workfolders;
use std::collections::HashSet;
use std::path::PathBuf;

/// 기억이 이만큼 모이고 겹친 것이 있으면 정리를 권한다.
const CROWDED: usize = 60;
/// 권할지 다시 세어 보는 사이(초).
const LOOK: f64 = 600.0;
const NO_SHEET: &str = "그런 기억 한 장은 없어요.";
const STALE: &str = "다른 곳에서 먼저 바뀌었어요. 다시 열어 주세요.";

pub(super) fn routes(r: &mut Router) {
    r.get("/memory", list);
    r.get("/memory/tidy", |app, _| Ok(plan(app).show().into()));
    r.post("/memory/tidy", tidy);
    r.post("/memory/tidy/undo", untidy);
    r.get("/memory/{s}", |app, rq| Ok(open(app, rq.s(0))?.into()));
    r.post("/memory/{s}", save);
}

fn when(p: &std::path::Path) -> Value {
    sheet::when(p).map_or(Value::Null, |t| json!(t as i64))
}

fn list(app: &A, _: &Rq) -> Res {
    let s = &app.store;
    let me = book::read(app); // 나.md 가 바뀌었으면 여기서 받아들인다
    let mut out = vec![json!({"id": "me", "title": "나", "kind": "me", "n": me.items.len(), "updated": when(&sheet::me_path(s))})];
    let mut seen = HashSet::new();
    for name in sheet::projects(s) {
        let p = sheet::project_path(s, &name);
        let text = std::fs::read_to_string(&p).unwrap_or_default();
        out.push(json!({"id": sheet::sid(&name), "title": name, "kind": "project", "n": sheet::count(&text), "updated": when(&p)}));
        seen.insert(p);
    }
    for p in sheet::files(s).into_iter().filter(|p| !seen.contains(p)) {
        let text = std::fs::read_to_string(&p).unwrap_or_default();
        let id = sheet::sid(&sheet::stem(&p));
        out.push(json!({"id": id, "title": sheet::title(&p, &text), "kind": "project", "n": sheet::count(&text), "updated": when(&p), "old": true}));
    }
    Ok(json!({"sheets": out, "dir": workfolders::short(&s.dir.join("memory"))}).into())
}

/// 번호가 가리키는 프로젝트 한 장(이름, 자리).
fn find(s: &Store, id: &str) -> Result<(String, PathBuf), Bad> {
    if let Some(name) = sheet::projects(s).into_iter().find(|n| sheet::sid(n) == id) {
        let p = sheet::project_path(s, &name);
        return Ok((name, p));
    }
    let left = sheet::files(s).into_iter().find_map(|p| {
        let name = sheet::title(&p, &std::fs::read_to_string(&p).unwrap_or_default());
        (sheet::sid(&sheet::stem(&p)) == id || sheet::sid(&name) == id).then_some((name, p))
    });
    left.ok_or_else(|| Bad::new(404, NO_SHEET))
}

/// 한 장. 아직 파일이 없으면 적는 법만 든 글을 보인다.
fn open(app: &A, id: &str) -> Result<Value, Bad> {
    let s = &app.store;
    if id == "me" {
        let b = book::read(app);
        let p = sheet::me_path(s);
        let text = std::fs::read_to_string(&p).unwrap_or_else(|_| sheet::render_me(&b.items));
        let hint = "한 줄에 하나씩 \"- \" 로 적어요. ## 제목은 종류이고, 줄 끝에 (고정)을 붙이면 항상 AI에 전달돼요.";
        return Ok(
            json!({"id": "me", "title": "나", "kind": "me", "ver": sheet::ver(&text), "text": text, "n": b.items.len(), "updated": when(&p), "hint": hint}),
        );
    }
    let (name, p) = find(s, id)?;
    let text = std::fs::read_to_string(&p).unwrap_or_else(|_| sheet::blank(&name));
    let hint = format!("'{name}' 일과 대화에만 전달돼요. 자유롭게 적어요.");
    Ok(json!({"id": id, "title": name, "kind": "project", "ver": sheet::ver(&text), "n": sheet::count(&text), "text": text, "updated": when(&p), "hint": hint}))
}

/// 한 장을 통째로 저장한다. 열어 본 판(ver)과 지금 것이 다르면 409. 답은 읽기와 같고 뺀 줄(skipped)이 붙는다.
fn save(app: &A, rq: &Rq) -> Res {
    let d = rq.json()?;
    let Some(text) = d["text"].as_str() else { return bad(400, "text 가 필요해요.") };
    let text = text.replace("\r\n", "\n");
    if text.chars().count() > sheet::SHEET {
        return bad(400, format!("한 장은 {}자까지예요.", sheet::SHEET));
    }
    let (id, base) = (rq.s(0), d["ver"].as_str());
    let skipped = if id == "me" {
        book::replace(app, &text, base)
    } else {
        let (name, p) = find(&app.store, id)?;
        sheet::replace(app, &p, &name, &text, base)?
    };
    let Some(skipped) = skipped else { return bad(409, STALE) };
    let mut out = open(app, id)?;
    out["skipped"] = json!(skipped);
    Ok(out.into())
}

// ---------------------------------------------------------------- 겹친 기억 정리
/// 겹치는 줄의 묶음: 남길 글과, 치울 것(번호, 글).
struct Group {
    keep: String,
    drop: Vec<(i64, String)>,
}

struct Plan {
    n: usize,
    groups: Vec<Group>,
}

impl Plan {
    fn suggest(&self) -> bool {
        !self.groups.is_empty() && self.n >= CROWDED
    }

    fn say(&self) -> String {
        match self.groups.len() {
            0 => "중복된 기억이 없어요.".into(),
            n => format!("중복된 기억 {n}묶음을 하나로 합칠 수 있어요."),
        }
    }

    fn show(&self) -> Value {
        let groups: Vec<Value> = self.groups.iter().map(|g| json!({"keep": g.keep, "drop": g.drop.iter().map(|(_, t)| t).collect::<Vec<_>>()})).collect();
        json!({"n": self.n, "groups": groups, "suggest": self.suggest(), "say": self.say()})
    }
}

/// 같은 칸에서 거의 같은 줄을 묶는다. 고정한 것, 최근 것, 긴 것을 남긴다.
fn plan(app: &A) -> Plan {
    let items = book::read(app).items;
    let norms: Vec<String> = items.iter().map(|i| norm(&i.text)).collect();
    let (mut groups, mut used) = (vec![], HashSet::<usize>::new());
    for (i, a) in items.iter().enumerate() {
        if used.contains(&i) {
            continue;
        }
        let alike = |j: usize| items[j].kind == a.kind && (close(&norms[i], &norms[j]) || same_frame(&a.text, &items[j].text));
        let same: Vec<usize> = std::iter::once(i).chain((i + 1..items.len()).filter(|j| !used.contains(j) && alike(*j))).collect();
        let Some(best) = same.iter().copied().max_by(|x, y| {
            let key = |k: usize| (items[k].pin, items[k].at, items[k].text.chars().count());
            key(*x).partial_cmp(&key(*y)).unwrap_or(std::cmp::Ordering::Equal)
        }) else {
            continue;
        };
        used.extend(&same);
        let drop: Vec<(i64, String)> = same.iter().filter(|k| **k != best && !items[**k].pin).map(|k| (items[*k].id, items[*k].text.clone())).collect();
        if !drop.is_empty() {
            groups.push(Group { keep: items[best].text.clone(), drop });
        }
    }
    Plan { n: items.len(), groups }
}

fn tidy(app: &A, rq: &Rq) -> Res {
    let p = plan(app);
    if rq.json()?["apply"] != true {
        return Ok(p.show().into());
    }
    let ids: HashSet<i64> = p.groups.iter().flat_map(|g| g.drop.iter().map(|(id, _)| *id)).collect();
    if ids.is_empty() {
        return Ok(json!({"ok": true, "dropped": 0, "say": p.say()}).into());
    }
    let n = book::change(app, |b| (b.merge(&ids), true));
    Ok(json!({"ok": true, "dropped": n, "say": format!("중복된 기억 {n}개를 합쳤어요. '되돌리기'로 한 번에 되돌릴 수 있어요.")}).into())
}

fn untidy(app: &A, _: &Rq) -> Res {
    let back = book::change(app, |b| (b.undo("tidy"), true)).len();
    let say = if back > 0 { format!("{back}줄을 되돌렸어요.") } else { "되돌릴 정리가 없어요.".into() };
    Ok(json!({"ok": true, "back": back, "say": say}).into())
}

/// 상태에: 몇 개를 기억하는지, 정리를 권할지.
pub(super) fn state(app: &A, out: &mut Map<String, Value>) {
    let b = book::read(app);
    out.insert("me".into(), json!({"n": b.items.len(), "maybe": b.maybe.len(), "on": book::rules().on}));
    let mem = app.of::<Memory>();
    let kept = mem.hint.lock().as_ref().filter(|(at, _)| now() - at < LOOK).map(|(_, v)| v.clone());
    let hint = kept.unwrap_or_else(|| {
        let p = plan(app);
        let v = if p.suggest() { json!({"n": p.n, "groups": p.groups.len(), "say": p.say()}) } else { Value::Null };
        *mem.hint.lock() = Some((now(), v.clone()));
        v
    });
    if !hint.is_null() {
        out.insert("memory_tidy".into(), hint);
    }
}
