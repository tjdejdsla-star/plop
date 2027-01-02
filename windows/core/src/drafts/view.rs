//! 시안 묶음을 화면에 줄 모양으로 싣고(state.done[].drafts·from_drafts, mine[].drafts), 시안 파일을 내준다(server/drafts.py 의 view·decorate·draft_file).
use super::{kept, Item, Rec, PICK_TITLE};
use crate::prelude::*;
use crate::result::files::{self, Found};
use crate::result::{hwp, thumbs, viewable};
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
            if rec.matches(&path) {
                let (status, fin) = job_info(id);
                let dismissed = closed.has(&format!("job:{id}"), fin.max(rec.at));
                // 같은 일의 끝난 줄은 판마다 하나라서, 어느 판인지는 결과 파일로 가른다
                if let Some(mut v) = view(id, rec, &status, dismissed) {
                    clean(d, id, rec, &app.store);
                    // 기존 앱은 items 전체를 고를 수 있는 보기로 쓴다. 검토용 전체 목록은 따로 보낸다.
                    let groups = rec.groups();
                    if v["state"] == "open" && groups.len() > 1 {
                        if let Some(group) = groups.get(rec.choices.len()) {
                            let all = v["items"].take();
                            v["items"] = Value::Array(all.as_array().into_iter().flatten().filter(|i| st(&i["group"]) == *group).cloned().collect());
                            v["all_items"] = all;
                        }
                    }
                    d["drafts"] = v;
                }
            } else if let Some(from) = from_drafts(rec, &path) {
                d["from_drafts"] = from;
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
            rec.mine.is_none_or(|n| m["id"] == format!("m{n}"))
                && rec.open(&status)
                && !super::busy(&status)
                && !closed.has(&format!("job:{id}"), fin.max(rec.at))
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

/// 시안 묶음. 파일이 사라진 시안은 뺀다. 여럿 가운데 고를 것이 둘이 안 남았으면 None(하나만 새로 낸 판은 하나로도 고른다).
fn view(id: i64, rec: &Rec, status: &str, dismissed: bool) -> Option<Value> {
    let open = !dismissed && rec.open(status);
    // 이미 닫은 지난 판은 같은 작업에 명시적으로 연결한 시안만 한자리에 보여 준다.
    // 열려 있는 선택 질문과 서버에 저장된 선택 상태는 건드리지 않는다.
    let catalog = (!open && rec.picked.is_none()).then(|| super::groups::catalog(id, rec)).flatten();
    let items: Vec<Value> = catalog
        .as_deref()
        .unwrap_or(&rec.items)
        .iter()
        .filter_map(|i| {
            let kept = || kept::get(id, &format!("{}-{}", rec.round.max(1), i.key)).filter(|_| !open);
            Some(tile(i, &format!("/jobs/{id}/draft/{}", i.key), &files::look(&i.path).or_else(kept)?))
        })
        .collect();
    if open && items.len() < rec.items.len().min(2) {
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
    out["main_is_draft"] = json!(rec.main_is_draft());
    if !rec.choices.is_empty() {
        out["choices"] = json!(rec.choices);
    }
    if !open {
        out["live"] = json!(false); // 이미 골랐거나 다시 만드는 중이라 보기만 한다
        if let Some(k) = &rec.picked {
            out["picked"] = json!(k);
            if rec.choices.len() > 1 {
                out["selection"] = json!(rec.selection());
            }
        }
        // 말로 시킨 것은 스레드의 차례에 그대로 보인다
        if let Some(n) = rec.note.as_ref().filter(|_| !rec.told) {
            out["note"] = json!(head(n, 200));
        }
    }
    if let Some(m) = rec.mine {
        out["mine"] = json!(format!("m{m}"));
    }
    Some(out)
}

/// 시안 한 칸.
pub(super) fn tile(i: &Item, url: &str, f: &Found) -> Value {
    let mut d = json!({"key": i.key, "name": i.name, "file": {"url": url, "kind": f.kind, "name": files::name(&f.path)}});
    if !i.group.is_empty() {
        d["group"] = json!(i.group);
    }
    crate::result::interaction::mark(f, &mut d["file"]);
    if thumbs::can(f) {
        d["thumb"] = json!(format!("{url}/thumb"));
    }
    if !i.desc.is_empty() {
        d["desc"] = json!(i.desc);
    }
    d
}

/// 최종 결과에도 고른 주제를 모두 남긴다. 기존 앱에 필요한 마지막 키는 유지한다.
fn from_drafts(rec: &Rec, path: &str) -> Option<Value> {
    let it = rec.item(rec.picked.as_ref().filter(|_| rec.last.as_deref() == Some(path))?)?;
    let mut from = json!({"key": it.key, "name": it.name, "n": rec.items.len()});
    if rec.choices.len() > 1 {
        from["selection"] = json!(rec.selection());
    }
    Some(from)
}

/// GET /jobs/N 에 시안 묶음(drafts 또는 from_drafts)을 싣는다.
pub fn for_job(app: &A, j: &Row, d: &mut Value) {
    let id = j.i("id");
    let Some(rec) = Rec::of(&app.store, id) else { return };
    let path = j.s("path");
    if rec.matches(path) {
        let closed = crate::turn::close::Closed::read(&app.store);
        let dismissed = closed.has(&format!("job:{id}"), j.f("finished").max(rec.at));
        if let Some(v) = view(id, &rec, j.s("status"), dismissed) {
            clean(d, id, &rec, &app.store);
            d["drafts"] = v;
        }
    } else if let Some(from) = from_drafts(&rec, path) {
        d["from_drafts"] = from;
    }
}

/// 같은 파일의 대표 주소와 보여 줄 것 주소를 함께 거른다. 순번은 원래 보고서 기준이다.
fn clean(d: &mut Value, id: i64, rec: &Rec, s: &Store) {
    if d["explain"] == format!("/done/{id}/shots") && (rec.drafts_only() || !truthy(&d["shots"][0]["after"])) {
        if let Some(obj) = d.as_object_mut() {
            for key in ["shots", "explain", "thumb"] {
                obj.shift_remove(key);
            }
        }
    }
    let Some(show) = d.get_mut("show").and_then(Value::as_array_mut) else { return };
    let rep = if show.iter().any(|m| st(&m["url"]).contains("/show/")) {
        s.one("SELECT report FROM jobs WHERE id=?", [id]).map(|r| r.json("report")).unwrap_or_default()
    } else {
        Value::Null
    };
    separate(show, id, rec, &rep);
}

fn separate(show: &mut Vec<Value>, id: i64, rec: &Rec, rep: &Value) {
    let main = format!("/jobs/{id}/file");
    let prefix = format!("/done/{id}/show/");
    let draft = |path: &str| rec.items.iter().any(|i| i.path == path);
    let only = rec.drafts_only();
    show.retain_mut(|m| {
        if m["kind"] == "pair" && (only || !truthy(&m["after"])) {
            return false;
        }
        let url = st(&m["url"]);
        if url == main || url == format!("/done/{id}/doc") {
            return !draft(&rec.path);
        }
        let Some(n) = url.strip_prefix(&prefix).and_then(|p| p.trim_end_matches("/doc").parse::<usize>().ok()) else { return true };
        let path = st(&rep["show_files"][n]["path"]);
        let relative = files::seen(path).map(|f| files::relative(&f.path));
        if path == rec.path || relative.as_deref() == Some(&rec.path) {
            m["main"] = json!(true);
        }
        !draft(path) && !relative.as_deref().is_some_and(draft)
    });
}

/// 주제 메뉴가 없는 앱에서도 결과 카드에서 시안을 하나씩 연다.
fn with_drafts(mut files: Vec<Value>, drafts: &Value) -> Value {
    for it in drafts["items"].as_array().into_iter().flatten() {
        let mut f = it["file"].clone();
        let group = st(&it["group"]);
        let prefix = if group.is_empty() { String::new() } else { format!("{group} · ") };
        f["name"] = json!(format!("{prefix}{}안 · {}", st(&it["key"]), st(&f["name"])));
        f["draft_key"] = it["key"].clone();
        files.push(f);
    }
    Value::Array(files)
}

/// 고르기 카드를 닫은 뒤에도 결과 카드와 이전 차례에서 주제별 시안을 열 수 있다.
pub fn attach(s: &Store, j: &Row, card: &mut Map<String, Value>, list: &mut Vec<Value>) {
    let id = j.i("id");
    let Some(rec) = Rec::of(s, id) else { return };
    let v = rec.matches(j.s("path")).then(|| view(id, &rec, j.s("status"), true)).flatten();
    let past = kept::past(id, &rec, v.as_ref().unwrap_or(&Value::Null));
    if !past.is_empty() {
        card.insert("past_drafts".into(), json!(past));
    }
    let Some(mut v) = v else { return };
    if super::groups::resumable(s, j, &rec).is_some() {
        v["resume"] = json!(true);
    }
    let rep = j.json("report");
    separate(list, id, &rec, &rep);
    if let Some(show) = card.get_mut("show").and_then(Value::as_array_mut) {
        separate(show, id, &rec, &rep);
    }
    let path = if v["main_is_draft"] == true {
        card.shift_remove("preview");
        ""
    } else {
        j.s("path")
    };
    card.insert("files".into(), with_drafts(crate::threads::process::files(id, path, list), &v));
    card.insert("drafts".into(), v);
}

/// 이어서 만든 최종본이 대표 주소를 차지해도 앞 차례의 비교 문서는 그대로 연다.
pub fn snapshot(s: &Store, j: &Row, snap: &mut Map<String, Value>, list: &mut Vec<Value>) {
    attach(s, j, snap, list);
    snap.shift_remove("past_drafts");
    if let Some(d) = snap.get_mut("drafts").and_then(Value::as_object_mut) {
        d.shift_remove("resume");
    }
    let Some(drafts) = snap.get("drafts") else { return };
    let id = j.i("id");
    let mut files = vec![];
    if drafts["main_is_draft"] == false {
        if let Some(f) = files::seen(j.s("path")) {
            let url = format!("/jobs/{id}/draft/report-{}", drafts["round"]);
            files.push(json!({"url": url, "kind": f.kind, "name": files::name(&f.path)}));
            let main = format!("/jobs/{id}/file");
            let doc = format!("/done/{id}/doc");
            list.retain(|m| m["main"] != true && m["url"] != main && m["url"] != doc);
        }
    }
    snap.insert("files".into(), with_drafts(files, drafts));
}

/// 내 차례 카드의 보기. 시안마다 제 그림이 붙고 그 자리에서 고른다(고르는 카드의 acts 와 같은 꼴).
pub fn picks(id: i64, rec: &Value) -> Vec<Value> {
    let Some(rec) = Rec::from(rec.clone()) else { return vec![] };
    let one = |i: &Item| {
        let mut act = json!({"id": i.key, "label": i.name});
        if !i.group.is_empty() {
            act["group"] = json!(i.group);
        }
        if !i.desc.is_empty() {
            act["sub"] = json!(i.desc);
        }
        if let Some(f) = find(id, Some(&rec), &i.key) {
            act["pic"] = crate::choice::pics::one(&f, &format!("/jobs/{id}/draft/{}", i.key), &i.name);
            if thumbs::focused(&f).is_some() {
                act["pic"]["focus"] = json!(true);
            }
        }
        act["call"] = json!({"path": format!("/jobs/{id}/pick"), "body": {"key": i.key, "round": rec.round.max(1)}});
        act
    };
    rec.current().iter().map(one).collect()
}

/// 대화에 남는 답은 실제로 보였던 주제 안의 번호와 이름을 쓴다. 여러 주제의 선택은 원래 목록을 유지한다.
/// 파일이 사라져도 이름은 남긴다. 그림이 있으면 그때의 판에 묶인 주소만 돌려준다.
pub fn choice_card(id: i64, data: &Value) -> Option<Value> {
    if !truthy(&data["picked"]) || !truthy(&data["picked_at"]) || data["choices"].as_array().is_some_and(|v| v.len() > 1) {
        return None;
    }
    let rec = Rec::from(data.clone())?;
    let item = rec.item(rec.picked.as_deref()?)?;
    let n = rec.items.iter().filter(|it| it.group == item.group).position(|it| it.key == item.key)? + 1;
    let mut title = format!("{n}번");
    if !item.name.trim().is_empty() {
        title.push(' ');
        title.push_str(item.name.trim());
    }
    let mut card = json!({"title":title});
    let slot = format!("{}-{}", rec.round.max(1), item.key);
    if !item.path.is_empty() {
        if let Some(f) = find(id, Some(&rec), &slot).filter(thumbs::can) {
            card["kind"] = json!(if f.kind == "html" { "page" } else { f.kind });
            card["thumb"] = json!(format!("/jobs/{id}/draft/{slot}/thumb"));
            if thumbs::focused(&f).is_some() {
                card["focus"] = json!(true);
            }
        }
    }
    Some(card)
}

/// 주소에 적힌 시안. 남겨 둔 사본이 먼저고, 판 없이 글자만 적혔으면 새 판의 것부터 찾는다.
pub(super) fn find(id: i64, rec: Option<&Rec>, at: &str) -> Option<Found> {
    let at = kept::slot(at)?;
    if let Some(f) = kept::get(id, &at) {
        return Some(f);
    }
    let rec = rec?;
    let old = |round: i64| rec.history.iter().find(|h| h.round == round);
    if let Some(n) = at.strip_prefix("report-") {
        let round = n.parse::<i64>().ok()?;
        return files::seen(if round == rec.round.max(1) { &rec.path } else { &old(round)?.path });
    }
    let (round, key) = at.split_once('-').map_or((None, &*at), |(n, k)| (n.parse::<i64>().ok(), k));
    // 지난 글자만 적힌 옛 주소도 같은 이름으로 고친 파일 대신 당시의 사본을 연다.
    if round.is_none() && rec.item(key).is_none() {
        let h = rec.history.iter().rev().find(|h| h.items.iter().any(|i| i.key == key))?;
        if let Some(f) = kept::get(id, &format!("{}-{key}", h.round)) {
            return Some(f);
        }
    }
    let it = match round.filter(|n| *n != rec.round.max(1)) {
        Some(n) => old(n)?.items.iter().find(|i| i.key == key)?,
        None => rec.all().find(|i| i.key == key)?,
    };
    let rounds = || std::iter::once(rec.round.max(1)).chain(rec.history.iter().rev().map(|h| h.round));
    files::look(&it.path).or_else(|| rounds().find_map(|n| kept::get(id, &format!("{n}-{key}"))))
}

fn found(app: &A, rq: &Rq) -> Option<Found> {
    find(rq.n(0), Rec::of(&app.store, rq.n(0)).as_ref(), rq.s(1))
}

pub fn file(app: &A, rq: &Rq) -> Res {
    match found(app, rq) {
        Some(f) => hwp::asked(rq, &f.path).unwrap_or_else(|| files::send(&viewable::of(rq, f), rq.q_on("download"))),
        None => bad(404, "그 시안 파일을 찾지 못했어요."),
    }
}

pub fn thumb(app: &A, rq: &Rq) -> Res {
    let Some((f, at)) = found(app, rq).zip(kept::slot(rq.s(1))) else {
        return bad(404, "미리 보기 그림을 만들 수 없어요.");
    };
    let key = format!("{}-{at}", rq.n(0));
    // 전체 화면은 여백까지 원본의 비율을 보존한다. 예전 클라이언트에는 그대로 여백을 줄인 축소판을 준다.
    if rq.q_on("strip") {
        if let Some(path) = thumbs::strip(&key, &f) {
            return files::send(&Found { path, kind: "image", ctype: "image/png" }, false);
        }
    }
    let focus = rq.q_on("focus");
    if focus || rq.q_on("whole") {
        if let Some(path) = thumbs::draft_screen(&key, &f, focus) {
            return files::send(&Found { path, kind: "image", ctype: "image/png" }, false);
        }
    }
    let small = thumbs::of(&key, &f);
    match small {
        Some(path) => files::send(&Found { path, kind: "image", ctype: "image/jpeg" }, false),
        None => bad(404, "미리 보기 그림을 만들 수 없어요."),
    }
}
