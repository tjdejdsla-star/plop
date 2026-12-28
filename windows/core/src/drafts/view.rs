//! 시안 묶음을 화면에 줄 모양으로 싣고(state.done[].drafts·from_drafts, mine[].drafts), 시안 파일을 내준다(server/drafts.py 의 view·decorate·draft_file).
use super::{Rec, PICK_TITLE};
use crate::prelude::*;
use crate::result::files::{self, Found};
use crate::result::{thumbs, viewable};
use std::collections::HashMap;

pub fn state(app: &A, out: &mut Map<String, Value>) {
    let recs = records(app, out);
    let closed = crate::turn::close::Closed::read(&app.store);
    // 상태 갱신마다 큰 결과 본문을 다시 읽지 않는다.
    let job_info =
        |id: i64| app.store.one("SELECT status,finished FROM jobs WHERE id=?", [id]).map(|j| (j.s("status").to_string(), j.f("finished"))).unwrap_or_default();
    if !recs.is_empty() {
        for d in list(out, "done") {
            let Some((id, rec)) = d["id"].as_i64().and_then(|id| Some((id, recs.get(&id)?))) else { continue };
            let path = st(&d["path"]).to_string();
            if rec.items.iter().any(|i| i.path == path) {
                let (status, fin) = job_info(id);
                let dismissed = closed.has(&format!("job:{id}"), fin.max(rec.at));
                // 같은 일의 끝난 줄은 판마다 하나라서, 어느 판인지는 결과 파일로 가른다
                if let Some(v) = view(id, rec, &status, dismissed) {
                    d["drafts"] = v;
                }
            } else if let Some(it) = rec.picked.as_ref().filter(|_| rec.last.as_ref() == Some(&path)).and_then(|k| rec.item(k)) {
                d["from_drafts"] = json!({"key": it.key, "name": it.name, "n": rec.items.len()});
            }
        }
    }
    if let Some(mine) = out.get_mut("mine").and_then(Value::as_array_mut) {
        mine.retain(|m| {
            if m["title"] != PICK_TITLE || m["done"] == true {
                return true;
            }
            let Some(id) = m["job"].as_i64() else { return true };
            let Some(rec) = recs.get(&id) else { return false };
            let (status, fin) = job_info(id);
            rec.mine.is_none_or(|n| m["id"] == format!("m{n}")) && rec.open(&status) && !closed.has(&format!("job:{id}"), fin.max(rec.at))
        });
        for m in mine {
            let rec = m["job"].as_i64().and_then(|id| recs.get(&id));
            if m["title"] == PICK_TITLE && rec.and_then(|r| r.mine).is_some_and(|id| m["id"] == format!("m{id}")) {
                m["drafts"] = json!(true);
            }
        }
    }
}

fn list<'a>(out: &'a mut Map<String, Value>, key: &str) -> impl Iterator<Item = &'a mut Value> {
    out.get_mut(key).and_then(Value::as_array_mut).into_iter().flatten()
}

/// 화면에 실린 일들이 낸 시안.
fn records(app: &A, out: &mut Map<String, Value>) -> HashMap<i64, Rec> {
    let mut ids: Vec<i64> = list(out, "done").filter_map(|d| d["id"].as_i64()).collect();
    ids.extend(list(out, "mine").filter_map(|m| m["job"].as_i64()));
    let keys: Vec<String> = ids.iter().map(|id| format!("'{}'", super::key(*id))).collect();
    if keys.is_empty() {
        return HashMap::new();
    }
    let rows = app.store.q(&format!("SELECT k,v FROM kv WHERE k IN ({})", keys.join(",")), []);
    let id = |k: &str| k.rsplit(':').next()?.parse().ok();
    rows.iter().filter_map(|r| Some((id(r.s("k"))?, Rec::from(r.json("v"))?))).collect()
}

/// 시안 묶음. 파일이 사라진 시안은 뺀다. 고를 것이 둘이 안 남았으면 None.
fn view(id: i64, rec: &Rec, status: &str, dismissed: bool) -> Option<Value> {
    let open = !dismissed && rec.open(status);
    let items: Vec<Value> = rec
        .items
        .iter()
        .filter_map(|i| {
            let f = files::look(&i.path)?;
            let url = format!("/jobs/{id}/draft/{}", i.key);
            let mut d = json!({"key": i.key, "name": i.name, "file": {"url": url, "kind": f.kind, "name": files::name(&f.path)}});
            crate::result::interaction::mark(&f, &mut d["file"]);
            if thumbs::can(&f) {
                d["thumb"] = json!(format!("{url}/thumb"));
            }
            if !i.desc.is_empty() {
                d["desc"] = json!(i.desc);
            }
            Some(d)
        })
        .collect();
    if items.len() < 2 && open {
        return None;
    }
    let state = if open {
        "open"
    } else if dismissed && rec.state == "open" {
        "closed"
    } else {
        &rec.state
    };
    let mut out = json!({"job": id, "round": rec.round.max(1), "state": state, "items": items});
    if !open {
        out["live"] = json!(false); // 이미 골랐거나 다시 만드는 중이라 보기만 한다
        if let Some(k) = &rec.picked {
            out["picked"] = json!(k);
        }
        if let Some(n) = &rec.note {
            out["note"] = json!(head(n, 200));
        }
    }
    if let Some(m) = rec.mine {
        out["mine"] = json!(format!("m{m}"));
    }
    Some(out)
}

/// 내 차례 카드의 보기. 시안마다 제 그림이 붙고 그 자리에서 고른다(고르는 카드의 acts 와 같은 꼴).
pub fn picks(id: i64, rec: &Value) -> Vec<Value> {
    let Some(rec) = Rec::from(rec.clone()) else { return vec![] };
    let one = |i: &super::Item| {
        let mut act = json!({"id": i.key, "label": i.name});
        if !i.desc.is_empty() {
            act["sub"] = json!(i.desc);
        }
        if let Some(f) = files::look(&i.path) {
            act["pic"] = crate::choice::pics::one(&f, &format!("/jobs/{id}/draft/{}", i.key), &i.name);
        }
        act["call"] = json!({"path": format!("/jobs/{id}/pick"), "body": {"key": i.key}});
        act
    };
    rec.items.iter().map(one).collect()
}

/// 앞 판의 시안도 볼 수 있다. 글자가 겹치면 새 판의 것.
fn found(app: &A, rq: &Rq) -> Option<Found> {
    let rec = Rec::of(&app.store, rq.n(0))?;
    let it = rec.all().find(|i| i.key.eq_ignore_ascii_case(rq.s(1)))?;
    files::look(&it.path)
}

pub fn file(app: &A, rq: &Rq) -> Res {
    match found(app, rq) {
        Some(f) => files::send(&viewable::of(rq, f), rq.q_on("download")),
        None => bad(404, "그 시안 파일을 찾지 못했어요."),
    }
}

pub fn thumb(app: &A, rq: &Rq) -> Res {
    let key = format!("{}-{}", rq.n(0), head(&rq.s(1).to_uppercase(), 1));
    match found(app, rq).and_then(|f| thumbs::of(&key, &f)) {
        Some(path) => files::send(&Found { path, kind: "image", ctype: "image/jpeg" }, false),
        None => bad(404, "미리 보기 그림을 만들 수 없어요."),
    }
}
