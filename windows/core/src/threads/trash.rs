//! 지우기와 되살리기(server/trash.py, cardinfo.py 줄 닫기 지킴). 지운 스레드와 프로젝트는 30일 동안 최근 삭제된 항목에 남는다.
use super::card::must;
use super::page::{marks, select};
use super::{projects, touched};
use crate::prelude::*;
use crate::{lastask, work};
use std::collections::HashSet;

const KEEP_DAYS: i64 = 30;
const KEEP: f64 = KEEP_DAYS as f64 * 86400.0;
/// 지울 때 그만둘 일
const OPEN: &str = "('planning','queued','running','failed')";
/// 지운 스레드
const GONE: &str = "deleted_at IS NOT NULL AND state='hidden'";

pub fn tables(s: &Store) {
    s.script("CREATE TABLE IF NOT EXISTS trash_projects(name TEXT PRIMARY KEY, row TEXT, deleted_at REAL, purged INTEGER DEFAULT 0);");
}

fn left(at: f64) -> i64 {
    (KEEP_DAYS - ((now() - at) / 86400.0).floor() as i64).max(0)
}

// ---------------------------------------------------------------- 지워도 되나
/// 이 스레드들에서 도는 일과 답을 기다리는 일.
fn busy(s: &Store, threads: &[i64]) -> (Vec<i64>, HashSet<i64>) {
    let tops: Vec<i64> = select(s, "SELECT ref FROM thread_items WHERE kind='job' AND thread IN ({ids})", threads).iter().map(|r| r.i("ref")).collect();
    let mut all = select(s, "SELECT id,status FROM jobs WHERE id IN ({ids})", &tops);
    all.extend(select(s, "SELECT id,status FROM jobs WHERE parent IN ({ids})", &tops));
    let run = all.iter().filter(|j| super::page::ACTIVE.contains(&j.s("status"))).map(|j| j.i("id")).collect();
    let ids: Vec<i64> = all.iter().map(|j| j.i("id")).collect();
    let wait = select(s, "SELECT job_id FROM asks WHERE status='pending' AND blocking=1 AND job_id IN ({ids})", &ids);
    (run, wait.iter().map(|r| r.i("job_id")).collect())
}

fn why_not(run: usize, wait: usize) -> String {
    match (run, wait) {
        (0, 0) => String::new(),
        (0, _) => "답이나 앱에 넣기를 기다리는 일이 있어 닫지 않았어요. 끝난 뒤 닫거나, 그래도 닫을 수 있어요.".into(),
        (n, _) => format!("AI 가 아직 하는 일이 {n}개 있어 닫지 않았어요. 끝난 뒤 닫거나, 멈추고 닫을 수 있어요."),
    }
}

/// 하는 일이 있으면 그래도 지울지(force) 먼저 묻는다. 멈추고 지웠으면 그 까닭을 준다.
fn guard(s: &Store, threads: &[i64], d: &Value) -> Result<Option<String>, Bad> {
    let (run, wait) = busy(s, threads);
    if run.is_empty() && wait.is_empty() {
        return Ok(None);
    }
    if !truthy(&d["force"]) {
        return bad(409, why_not(run.len(), wait.len()));
    }
    let given = head(&one_line(st(&d["why"])), 120);
    let n = run.iter().chain(&wait).collect::<HashSet<_>>().len();
    Ok(Some(if given.is_empty() { format!("하던 일 {n}개를 멈추고 닫았어요.") } else { given }))
}

fn leave_why(s: &Store, threads: &[i64], why: &Option<String>) {
    if let Some(why) = why {
        threads.iter().for_each(|t| {
            s.x("UPDATE threads SET deleted_why=? WHERE id=?", (why, t));
        });
    }
}

fn info(s: &Store, threads: &[i64], out: &mut Value) {
    let (run, wait) = busy(s, threads);
    out["busy"] = json!(run.len());
    out["waiting"] = json!(wait.len());
    out["can_close"] = json!(run.is_empty() && wait.is_empty());
    out["why"] = json!(why_not(run.len(), wait.len()));
}

/// 도는 일 수(딸린 미션은 세지 않는다).
fn running(s: &Store, threads: &[i64]) -> usize {
    let sql =
        "SELECT j.id FROM thread_items i JOIN jobs j ON j.id=i.ref WHERE i.kind='job' AND j.status IN ('planning','queued','running') AND i.thread IN ({ids})";
    select(s, sql, threads).len()
}

// ---------------------------------------------------------------- 스레드
/// 지운다: 하던 일을 멈추고 숨긴다. by 는 함께 지운 프로젝트. 멈춘 일 번호를 준다.
pub fn delete(app: &A, id: i64, by: Option<&str>, at: f64) -> Result<Value, Bad> {
    let s = &app.store;
    let t = must(s, id)?;
    let gone = t.b("deleted_at") && t.s("state") == "hidden";
    let (mut stopped, mut at) = (vec![], at);
    if gone {
        at = t.f("deleted_at");
    } else {
        let sql = format!("SELECT j.id FROM thread_items i JOIN jobs j ON j.id=i.ref WHERE i.kind='job' AND i.thread=? AND j.status IN {OPEN}");
        stopped = s.q(&sql, [id]).iter().map(|r| r.i("id")).collect();
        for j in &stopped {
            work::cancel(app, *j);
            s.cancel_asks_of(*j);
        }
        for j in s.q("SELECT j.* FROM thread_items i JOIN jobs j ON j.id=i.ref WHERE i.kind='job' AND i.thread=?", [id]) {
            lastask::forget(app, &j, "일을 지워서 내렸어요");
        }
        s.x("UPDATE threads SET deleted_was=?, deleted_at=?, deleted_by=?, purged=0, state='hidden' WHERE id=?", (t.os("state").unwrap_or("open"), at, by, id));
    }
    Ok(json!({"ok": true, "id": id, "title": t.s("title"), "stopped": stopped, "until": at + KEEP}))
}

/// 되살린다. 프로젝트까지 지웠으면 프로젝트도 함께 돌아온다.
pub fn restore(s: &Store, id: i64) -> Result<Value, Bad> {
    let t = must(s, id)?;
    let done = json!({"ok": true, "id": id, "project": t.v("project")});
    if !t.b("deleted_at") {
        return Ok(done);
    }
    if t.b("purged") {
        return bad(410, "30일이 지나 복원할 수 없어요.");
    }
    if let Some(p) = t.os("project").or(t.os("cand")) {
        revive_project(s, p);
    }
    s.x(
        "UPDATE threads SET state=?, deleted_at=NULL, deleted_was=NULL, deleted_by=NULL, deleted_why=NULL, purged=NULL, updated=MAX(IFNULL(updated,0),?) WHERE id=?",
        (t.os("deleted_was").unwrap_or("open"), now(), id),
    );
    Ok(done)
}

fn revive_project(s: &Store, name: &str) {
    let kept = s.one("SELECT row FROM trash_projects WHERE name=?", [name]);
    if let Some(row) = kept.map(|r| r.json("row")) {
        // 같은 이름을 새로 만들었으면 그대로 그곳으로 간다
        s.x(
            "INSERT OR IGNORE INTO projects(name,about,state,created,updated) VALUES(?,?,?,?,?)",
            (name, row["about"].as_str(), row["state"].as_str().unwrap_or("on"), row["created"].as_f64().unwrap_or_else(now), now()),
        );
        s.x("DELETE FROM trash_projects WHERE name=?", [name]);
    }
}

// ---------------------------------------------------------------- 프로젝트
/// (이름, 있는 프로젝트의 줄, 그 안의 스레드)
fn project_of(s: &Store, name: &str) -> (String, Option<Row>, Vec<Row>) {
    let row = projects::exact(s, name);
    let name = row.as_ref().map_or_else(|| head(&one_line(name), 40), |r| r.s("name").to_string());
    let threads = s.q("SELECT * FROM threads WHERE (project=?1 OR (project IS NULL AND cand=?1)) AND deleted_at IS NULL", [&name]);
    (name, row, threads)
}

fn shown(threads: &[Row]) -> Vec<i64> {
    threads.iter().filter(|t| t.s("state") != "hidden").map(|t| t.i("id")).collect()
}

fn delete_project(app: &A, name: &str) -> Result<Value, Bad> {
    let s = &app.store;
    let (name, row, threads) = project_of(s, name);
    if name.is_empty() {
        return bad(400, "이름이 비어 있어요.");
    }
    if row.is_none() && threads.is_empty() && s.n("SELECT COUNT(*) FROM jobs WHERE topic=?", [&name]) == 0 {
        return bad(404, "그런 프로젝트가 없어요.");
    }
    let at = now();
    let mut stopped: Vec<Value> = vec![];
    for t in &threads {
        stopped.extend(delete(app, t.i("id"), Some(&name), at)?["stopped"].as_array().cloned().unwrap_or_default());
    }
    // 스레드에 붙지 않은 일도 그만둔다
    let loose = s.q(&format!("SELECT id FROM jobs WHERE topic=? AND status IN {OPEN}"), [&name]);
    stopped.extend(loose.iter().map(|j| j.i("id")).filter(|id| work::cancel(app, *id)).map(Value::from));
    let row = row.map_or(json!({"name": name, "state": "on"}), |r| Value::Object(r.0));
    s.x("INSERT OR REPLACE INTO trash_projects(name,row,deleted_at,purged) VALUES(?,?,?,0)", (&name, row.to_string(), at));
    s.x("DELETE FROM projects WHERE name=?", [&name]);
    Ok(json!({"ok": true, "name": name, "threads": shown(&threads).len(), "stopped": stopped, "until": at + KEEP}))
}

fn restore_project(s: &Store, name: &str) -> Result<Value, Bad> {
    let name = head(&one_line(name), 40);
    let Some(p) = s.one("SELECT * FROM trash_projects WHERE name=?", [&name]) else {
        return match s.n("SELECT COUNT(*) FROM projects WHERE name=?", [&name]) {
            0 => bad(404, "최근 삭제된 항목에 없어요."),
            _ => Ok(json!({"ok": true, "name": name, "threads": 0})),
        };
    };
    if p.b("purged") {
        return bad(410, "30일이 지나 복원할 수 없어요.");
    }
    revive_project(s, &name);
    let threads = s.q("SELECT id FROM threads WHERE deleted_by=? AND deleted_at IS NOT NULL AND IFNULL(purged,0)=0", [&name]);
    for t in &threads {
        restore(s, t.i("id"))?;
    }
    Ok(json!({"ok": true, "name": name, "threads": threads.len()}))
}

// ---------------------------------------------------------------- 최근 삭제된 항목
fn listing(s: &Store) -> Value {
    reopen(s);
    let projects = s.q(
        "SELECT p.*, (SELECT COUNT(*) FROM threads t WHERE t.deleted_by=p.name AND t.deleted_at IS NOT NULL AND IFNULL(t.purged,0)=0 AND t.deleted_was!='hidden') AS n \
         FROM trash_projects p WHERE p.purged=0 ORDER BY p.deleted_at DESC",
        [],
    );
    let gone: HashSet<&str> = projects.iter().map(|p| p.s("name")).collect();
    let threads =
        s.q(&format!("SELECT * FROM threads WHERE {GONE} AND IFNULL(purged,0)=0 AND IFNULL(deleted_was,'')!='hidden' ORDER BY deleted_at DESC LIMIT 200"), []);
    let threads: Vec<Value> = threads
        .iter()
        .filter(|t| !gone.contains(t.s("deleted_by"))) // 프로젝트와 함께 지운 것은 프로젝트 한 칸으로 보인다
        .map(|t| {
            let home = t.os("project").or(t.os("cand")).unwrap_or("");
            let mut d = json!({
                "id": t.i("id"), "title": t.s("title"), "project": t.s("project"), "deleted_at": t.v("deleted_at"), "left_days": left(t.f("deleted_at")),
                "project_gone": gone.contains(home),
            });
            if t.b("deleted_why") {
                d["why"] = t.v("deleted_why").clone();
            }
            d
        })
        .collect();
    let projects: Vec<Value> = projects
        .iter()
        .map(|p| {
            let about = p.json("row")["about"].as_str().unwrap_or("").to_string();
            json!({"name": p.s("name"), "about": about, "threads": p.i("n"), "deleted_at": p.v("deleted_at"), "left_days": left(p.f("deleted_at"))})
        })
        .collect();
    json!({"days": KEEP_DAYS, "projects": projects, "threads": threads, "memos": memos(s), "purge": true, "addons": crate::addons::trash(s)})
}

/// 메모 조각이 지운 메모(표가 없으면 빈 목록).
fn memos(s: &Store) -> Vec<Value> {
    let rows = s.try_q("SELECT id,title,kind,deleted_at FROM trash_memos ORDER BY deleted_at DESC LIMIT 300", []).unwrap_or_default();
    rows.iter()
        .map(|m| json!({"id": m.i("id"), "title": m.os("title").unwrap_or("메모"), "kind": m.s("kind"), "deleted_at": m.v("deleted_at"), "left_days": left(m.f("deleted_at"))}))
        .collect()
}

/// 지운 스레드에 새 차례가 붙어 다시 열렸으면 지운 표시를 걷는다.
fn reopen(s: &Store) {
    s.x("UPDATE threads SET deleted_at=NULL, deleted_was=NULL, deleted_by=NULL WHERE deleted_at IS NOT NULL AND state!='hidden'", []);
}

/// 30일 지난 것을 아주 지운다. 화면이 여는 목록에서는 지우지 않는다.
pub fn sweep(s: &Store) {
    reopen(s);
    let old = now() - KEEP;
    for t in s.q(&format!("SELECT id FROM threads WHERE {GONE} AND (deleted_at<? OR IFNULL(purged,0)=1)"), [old]) {
        purge(s, t.i("id"));
    }
    s.x("DELETE FROM trash_projects WHERE deleted_at<? OR purged=1", [old]);
}

/// 스레드 하나를 아주 지운다: 묶인 말과, 끝난 일과 그 물음·결과. 아직 도는 일이 있으면 그 일과 스레드는 남긴다.
fn purge(s: &Store, id: i64) {
    crate::drafts::drop_all(&erase(s, id));
}

/// 기록에서 지우고, 지운 일을 돌려준다.
fn erase(s: &Store, id: i64) -> Vec<i64> {
    let _g = s.lock();
    let items = s.q("SELECT kind,ref FROM thread_items WHERE thread=?", [id]);
    let of = |kind: &str| items.iter().filter(|i| i.s("kind") == kind).map(|i| i.i("ref")).collect::<Vec<i64>>();
    let jobs = of("job");
    let kept: HashSet<i64> =
        select(s, "SELECT id FROM jobs WHERE id IN ({ids}) AND status IN ('planning','queued','running')", &jobs).iter().map(|r| r.i("id")).collect();
    let mut gone: Vec<i64> = jobs.into_iter().filter(|j| !kept.contains(j)).collect();
    gone.extend(select(s, "SELECT id FROM jobs WHERE parent IN ({ids})", &gone).iter().map(|r| r.i("id")));
    let drop = |sql: &str, ids: &[i64]| {
        for part in ids.chunks(500) {
            s.x(&sql.replace("{ids}", &marks(part.len())), rusqlite::params_from_iter(part));
        }
    };
    for sql in [
        "DELETE FROM asks WHERE job_id IN ({ids})",
        "DELETE FROM done WHERE job_id IN ({ids})",
        "DELETE FROM mine WHERE job_id IN ({ids}) AND title='시안 고르기'",
        "DELETE FROM thread_items WHERE kind='job' AND ref IN ({ids})",
        "DELETE FROM jobs WHERE id IN ({ids})",
    ] {
        drop(sql, &gone);
    }
    for j in &gone {
        s.x("DELETE FROM kv WHERE k IN (?,?)", (format!("drafts:{j}"), format!("drafts:want:{j}")));
    }
    drop("DELETE FROM talk WHERE id IN ({ids})", &of("talk"));
    s.x("DELETE FROM thread_items WHERE thread=? AND kind!='job'", [id]);
    if kept.is_empty() {
        s.x("DELETE FROM threads WHERE id=?", [id]);
    }
    gone
}

/// 최근 삭제된 항목에 있는 것만 아주 지운다.
fn r_purge(app: &A, rq: &Rq) -> Res {
    let (s, d) = (&app.store, rq.json()?);
    let (mut threads, mut projects, mut memos) = (vec![], 0, 0);
    let ids = |rows: Vec<Row>| rows.iter().map(|r| r.i("id")).collect::<Vec<i64>>();
    if d["all"] == true {
        threads = ids(s.q(&format!("SELECT id FROM threads WHERE {GONE}"), []));
        projects = s.x("DELETE FROM trash_projects", []);
        memos = s.try_x("DELETE FROM trash_memos", []).unwrap_or(0);
        crate::addons::purge(s, None);
    } else if let Some(m) = d["memo"].as_i64() {
        memos = s.try_x("DELETE FROM trash_memos WHERE id=?", [m]).unwrap_or(0);
        if memos == 0 {
            return bad(404, "최근 삭제된 항목에 없어요.");
        }
    } else if let Some(name) = d["project"].as_str() {
        projects = s.x("DELETE FROM trash_projects WHERE name=?", [head(&one_line(name), 40)]);
        if projects == 0 {
            return bad(404, "최근 삭제된 항목에 없어요.");
        }
        threads = ids(s.q(&format!("SELECT id FROM threads WHERE deleted_by=? AND {GONE}"), [head(&one_line(name), 40)]));
    } else {
        let Some(id) = d["thread"].as_i64() else { return bad(400, "무엇을 지울지 알려 주세요.") };
        let t = must(s, id)?;
        if !(t.b("deleted_at") && t.s("state") == "hidden") {
            return bad(400, "최근 삭제된 항목에 있는 스레드만 완전히 지울 수 있어요.");
        }
        threads.push(id);
    }
    threads.iter().for_each(|t| purge(s, *t));
    touched(app);
    Ok(json!({"ok": true, "threads": threads.len(), "projects": projects, "memos": memos}).into())
}

// ---------------------------------------------------------------- 주소
fn r_delete(app: &A, rq: &Rq) -> Res {
    let (id, d) = (rq.n(0), rq.json()?);
    let why = guard(&app.store, &[id], &d)?;
    let mut out = delete(app, id, None, now())?;
    leave_why(&app.store, &[id], &why);
    touched(app);
    if why.is_some() {
        out["why"] = json!(why);
    }
    Ok(out.into())
}

fn r_restore(app: &A, rq: &Rq) -> Res {
    let out = restore(&app.store, rq.n(0))?;
    touched(app);
    Ok(out.into())
}

fn r_info(app: &A, rq: &Rq) -> Res {
    let (s, id) = (&app.store, rq.n(0));
    let mut out = json!({"id": id, "title": must(s, id)?.s("title"), "running": running(s, &[id])});
    info(s, &[id], &mut out);
    Ok(out.into())
}

fn r_project_delete(app: &A, rq: &Rq) -> Res {
    let (s, d) = (&app.store, rq.json()?);
    let ids = shown(&project_of(s, st(&d["name"])).2);
    let why = guard(s, &ids, &d)?;
    let mut out = delete_project(app, st(&d["name"]))?;
    leave_why(s, &ids, &why);
    touched(app);
    if why.is_some() {
        out["why"] = json!(why);
    }
    Ok(out.into())
}

fn r_project_restore(app: &A, rq: &Rq) -> Res {
    let out = restore_project(&app.store, st(&rq.json()?["name"]))?;
    touched(app);
    Ok(out.into())
}

fn r_project_info(app: &A, rq: &Rq) -> Res {
    let s = &app.store;
    let (name, row, threads) = project_of(s, rq.q("name").unwrap_or(""));
    let ids = shown(&threads);
    let mut out = json!({"name": name, "threads": ids.len(), "running": running(s, &ids), "exists": row.is_some()});
    info(s, &ids, &mut out);
    Ok(out.into())
}

pub fn routes(r: &mut Router) {
    r.get("/trash", |app, _| Ok(listing(&app.store).into()));
    r.post("/trash/purge", r_purge);
    r.post("/threads/{n}/delete", r_delete);
    r.post("/threads/{n}/restore", r_restore);
    r.get("/threads/{n}/delete-info", r_info);
    r.post("/projects/delete", r_project_delete);
    r.post("/projects/restore", r_project_restore);
    r.get("/projects/delete-info", r_project_info);
}

/// 지운 스레드의 일과 말을 화면 상태에서 뺀다.
pub fn filter_state(s: &Store, out: &mut Map<String, Value>) {
    let threads: HashSet<i64> = s.q(&format!("SELECT id FROM threads WHERE {GONE}"), []).iter().map(|r| r.i("id")).collect();
    let names: HashSet<String> =
        s.q("SELECT name FROM trash_projects WHERE name NOT IN (SELECT name FROM projects)", []).iter().map(|r| r.s("name").to_string()).collect();
    if threads.is_empty() && names.is_empty() {
        return;
    }
    let jobs = "SELECT i.ref FROM thread_items i JOIN threads t ON t.id=i.thread WHERE i.kind='job' AND t.deleted_at IS NOT NULL AND t.state='hidden'";
    let jobs: HashSet<i64> = s.q(jobs, []).iter().map(|r| r.i("ref")).collect();
    let gone = |d: &Value| {
        let id = d["id"].as_i64().or(d["job"].as_i64());
        id.is_some_and(|i| jobs.contains(&i)) || d["topic"].as_str().is_some_and(|t| names.contains(t))
    };
    for k in ["jobs", "done", "mine"] {
        if let Some(list) = out.get_mut(k).and_then(Value::as_array_mut) {
            list.retain(|d| !gone(d));
        }
    }
    if let Some(list) = out.get_mut("talk").and_then(Value::as_array_mut) {
        list.retain(|d| !["thread", "line"].iter().any(|k| d[*k]["id"].as_i64().is_some_and(|t| threads.contains(&t))));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::memory_store;

    fn thread(s: &Store, project: &str, status: &str) -> (i64, i64) {
        projects::touch(s, project, "on", "");
        let t = crate::threads::open(s, Some(project), "표");
        let j = s.ins("INSERT INTO jobs(title,status,topic,created,plan,notes) VALUES('표',?,?,1,'[]','[]')", (status, project));
        crate::threads::attach(s, "job", j, t);
        (t, j)
    }

    #[test]
    fn work_in_progress_is_not_closed_by_accident() {
        let s = memory_store();
        let (t, _) = thread(&s, "여행", "running");
        assert_eq!(guard(&s, &[t], &json!({})).unwrap_err().code, 409);
        assert_eq!(guard(&s, &[t], &json!({"force": true})).unwrap().unwrap(), "하던 일 1개를 멈추고 닫았어요.");
        let (t, _) = thread(&s, "여행", "done");
        assert!(guard(&s, &[t], &json!({})).unwrap().is_none());
    }

    #[test]
    fn purging_leaves_nothing_but_running_work() {
        // 메모리 DB도 시안 폴더는 공용 경로를 본다. 같은 일 번호를 쓰는 다른 시험과 분리한다.
        let data = crate::temp::data("trash-purge");
        let s = memory_store();
        let (a, finished) = thread(&s, "여행", "done");
        let (b, j) = thread(&s, "여행", "running");
        let versions = data.join("versions");
        let kept = versions.join(j.to_string());
        let gone = versions.join(finished.to_string());
        std::fs::create_dir_all(&kept).unwrap();
        std::fs::write(kept.join("draft"), b"running").unwrap();
        // 가짜 휴지통이 있는 환경에서만 지울 사본도 만든다.
        if cfg!(target_os = "macos") {
            std::fs::create_dir_all(&gone).unwrap();
            std::fs::write(gone.join("draft"), b"finished").unwrap();
        }
        s.x("UPDATE threads SET state='hidden', deleted_at=1", []);
        sweep(&s);
        assert_eq!(s.q("SELECT id FROM threads", []).iter().map(|r| r.i("id")).collect::<Vec<_>>(), [b]);
        assert_eq!(s.q("SELECT id FROM jobs", []).iter().map(|r| r.i("id")).collect::<Vec<_>>(), [j]);
        assert_ne!(a, b);
        assert_eq!(std::fs::read(kept.join("draft")).unwrap(), b"running");
        if cfg!(target_os = "macos") {
            assert!(!gone.exists());
        }
    }

    #[test]
    fn a_deleted_thread_comes_back_with_its_project() {
        let s = memory_store();
        let (t, j) = thread(&s, "여행", "done");
        s.x("INSERT INTO trash_projects(name,row,deleted_at) VALUES('여행','{\"about\":\"제주\"}',?)", [now()]);
        s.x("DELETE FROM projects", []);
        s.x("UPDATE threads SET state='hidden', deleted_was='open', deleted_by='여행', deleted_at=?", [now()]);
        let mut state = Map::from_iter([("jobs".to_string(), json!([{"id": j}, {"id": 99}]))]);
        filter_state(&s, &mut state);
        assert_eq!(state["jobs"], json!([{"id": 99}]));
        assert_eq!(listing(&s)["projects"][0]["threads"], 1);
        assert_eq!(restore_project(&s, "여행").unwrap()["threads"], 1);
        assert_eq!(projects::find(&s, "여행").unwrap().s("about"), "제주");
        assert_eq!(must(&s, t).unwrap().s("state"), "open");
    }

    #[test]
    fn deleting_and_purging_a_draft_thread_leaves_no_orphan_mine_and_keeps_other_threads() {
        crate::temp::data("trash-drafts");
        let plop = crate::testing::Plop::new();
        let s = plop.store();
        let (t_draft, j_draft) = thread(s, "플롭", "done");
        let (t_other, j_other) = thread(s, "플롭", "done");
        let m_draft = s.add_mine(crate::drafts::PICK_TITLE, Some("표"), Some(j_draft), None);
        let m_other = s.add_mine(crate::drafts::PICK_TITLE, Some("남길 표"), Some(j_other), None);
        s.set(&format!("drafts:{j_draft}"), json!({"round": 2, "state": "open", "mine": m_draft, "items": []}));
        s.set(&format!("drafts:{j_other}"), json!({"round": 1, "state": "open", "mine": m_other, "items": []}));

        let res = plop.call("POST", &format!("/threads/{t_draft}/delete"), json!({})).unwrap();
        assert_eq!(res["ok"], true);
        let mut state = Map::from_iter([("mine".to_string(), Value::Array(s.mine_list()))]);
        filter_state(s, &mut state);
        let ids: Vec<&str> = state["mine"].as_array().unwrap().iter().filter_map(|m| m["id"].as_str()).collect();
        assert_eq!(ids, vec![format!("m{m_other}")], "지운 시안 스레드의 확인 줄은 숨기고 다른 스레드는 남긴다");

        let purged = plop.call("POST", "/trash/purge", json!({"thread": t_draft})).unwrap();
        assert_eq!(purged["threads"], 1);
        assert_eq!(s.n("SELECT COUNT(*) FROM mine WHERE job_id=?", [j_draft]), 0);
        assert!(s.get(&format!("drafts:{j_draft}")).is_null());
        assert_eq!(s.n("SELECT COUNT(*) FROM mine WHERE job_id=?", [j_other]), 1);
        assert!(must(s, t_other).is_ok());
    }
}
