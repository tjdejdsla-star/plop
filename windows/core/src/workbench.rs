//! 작업실(server/workbench.py): 프로젝트를 가로지르는 스레드 색인과, 기기끼리 함께 쓰는 쓰다 만 글(초안).
//! 데스크톱 화면은 `/desktop` 으로 색인만 받는다. 초안은 사람이 저장할 때만 적고 AI 에게 넘기지 않는다.
use crate::models;
use crate::prelude::*;
use crate::threads::inbox::{brief, Brief};
use crate::threads::page::{select, ACTIVE};
use crate::threads::text::plain;
use std::collections::HashMap;

const DRAFT: &str = "workbench:draft:";
const DRAFT_MAX: usize = 4000;
const VISIBLE: &str = "state!='hidden' AND archived_at IS NULL AND deleted_at IS NULL";

const JOBS: &str = "SELECT i.thread, j.id, j.status, j.engine, j.model, j.started, j.finished FROM thread_items i JOIN jobs j ON j.id=i.ref \
    WHERE i.kind='job' AND (j.status!='canceled' OR COALESCE(j.summary,'')!='' OR COALESCE(j.path,'')!='') ORDER BY j.id DESC";
const RUNS: &str =
    "SELECT job_id,engine,model FROM runs WHERE job_id IN ({ids}) AND kind IN ('work','followup','mission','quick','talk') ORDER BY started DESC,id DESC";

fn order(phase: &str) -> i64 {
    match phase {
        "me" => 0,
        "run" | "paused" => 1,
        "new" => 2,
        "wait" => 3,
        "done" => 4,
        _ => 5,
    }
}

/// 스레드마다 대표하는 일 하나: 하고 있는 것 먼저, 그 안에서 새것.
fn leading(s: &Store) -> HashMap<i64, Row> {
    let rank = |j: &Row| match j.s("status") {
        "running" | "planning" => 2,
        "queued" => 1,
        _ => 0,
    };
    let mut out: HashMap<i64, Row> = HashMap::new();
    for j in s.q(JOBS, []) {
        let t = j.i("thread");
        if out.get(&t).is_none_or(|old| rank(&j) > rank(old)) {
            out.insert(t, j);
        }
    }
    out
}

/// 그 일을 실제로 한 AI 와 모델 이름. 설정의 기본 모델을 실제 모델로 어림하지 않는다.
fn worker(j: &Row, run: Option<&Row>) -> (String, String) {
    if ["queued", "planning"].contains(&j.s("status")) {
        return Default::default();
    }
    let run = run.filter(|_| j.s("status") != "running");
    let engine = run.and_then(|r| r.os("engine")).unwrap_or(j.s("engine"));
    let named = run.and_then(|r| r.os("model"));
    let model = named.or((engine == j.s("engine")).then(|| j.s("model"))).filter(|m| models::valid_model(m));
    (engine.into(), model.map(models::codex_label).unwrap_or_default())
}

/// desktop 이면 하는 중인 일이 지금 무엇을 하는지 적고, 차례를 기다리는 것을 하는 중과 나눈다. 쓰다 만 말은 drafts 일 때만.
fn snapshot(s: &Store, desktop: bool, with_drafts: bool) -> Value {
    let b = brief(s);
    let jobs = leading(s);
    let ended: Vec<i64> = jobs.values().filter(|j| !ACTIVE.contains(&j.s("status"))).map(|j| j.i("id")).collect();
    let mut runs: HashMap<i64, Row> = HashMap::new();
    for r in select(s, RUNS, &ended) {
        runs.entry(r.i("job_id")).or_insert(r);
    }
    let drafts: HashMap<i64, Value> = if with_drafts { drafts(s) } else { HashMap::new() };
    let threads = s.q(&format!("SELECT id,project,title,pinned,updated FROM threads WHERE {VISIBLE}"), []);
    let mut items: Vec<Value> = threads
        .iter()
        .map(|t| {
            let j = jobs.get(&t.i("id"));
            let mut d = row(&b, t, j, desktop);
            let (engine, model) = j.map(|j| worker(j, runs.get(&j.i("id")))).unwrap_or_default();
            d["engine"] = json!(engine);
            d["model"] = json!(model);
            if with_drafts {
                let draft = drafts.get(&t.i("id")).cloned().unwrap_or_default();
                d["draft"] = json!(st(&draft["text"]));
                d["rev"] = json!(int(&draft["rev"]));
                // Mac 의 나무는 쓰다 만 말로는 줄의 차례를 바꾸지 않는다
                if !desktop {
                    d["updated"] = json!(num(&d["updated"]).max(num(&draft["at"])));
                }
            }
            d
        })
        .collect();
    items.sort_by(|a, b| {
        let k = |d: &Value| (d["pinned"] != true, order(st(&d["phase"])));
        k(a).cmp(&k(b)).then(num(&b["updated"]).total_cmp(&num(&a["updated"]))).then(int(&b["id"]).cmp(&int(&a["id"])))
    });
    let mut out = json!({"version": 1, "items": items});
    if desktop {
        out["turnCount"] = json!(b.count);
    }
    out
}

fn row(b: &Brief, t: &Row, j: Option<&Row>, desktop: bool) -> Value {
    let id = t.i("id");
    let find = |list: &[Value]| list.iter().find(|d| d["id"] == id).cloned();
    let status = j.map_or("", |j| j.s("status"));
    let (mut phase, detail) = match (find(&b.me), find(&b.new), find(&b.later)) {
        (Some(d), _, _) => ("me", d),
        (_, Some(d), _) => ("new", d),
        (_, _, Some(d)) => ("later", d),
        _ if ACTIVE.contains(&status) => ("run", Value::Null),
        _ => ("done", Value::Null),
    };
    if phase == "run" && b.paused.contains(&id) {
        phase = "paused";
    }
    let now = || find(&b.running).map(|d| st(&d["now"]).to_string()).unwrap_or_default();
    let sub = match (phase, status) {
        // 왜 아직인지(한도, 같은 스레드의 앞 일 …) 알면 그것을 보인다
        ("run", "queued") => Some(now()).filter(|why| !why.is_empty()).unwrap_or_else(|| "시작을 기다려요".into()),
        ("run", "planning") => "계획을 세우고 있어요".into(),
        ("run", _) if desktop => now(),
        ("run", _) => String::new(),
        _ => match st(&detail["need"]["sub"]) {
            "" => st(&detail["sub"]).to_string(),
            need => need.to_string(),
        },
    };
    let queued = phase == "run" && status == "queued";
    if queued && desktop {
        phase = "wait";
    }
    let moved = j.map_or(0.0, |j| j.of("finished").or(j.of("started")).unwrap_or(0.0));
    let mut d = json!({
        "id": id, "title": t.os("title").unwrap_or("제목 없는 대화"), "project": t.s("project"), "phase": phase, "sub": plain(&sub, Some(100)),
        "updated": t.f("updated").max(moved), "pinned": t.b("pinned"), "job": j.map(|j| j.i("id")), "need": detail["need"],
    });
    if queued && !desktop {
        d["queued"] = json!(true);
    }
    d
}

fn drafts(s: &Store) -> HashMap<i64, Value> {
    let rows = s.q("SELECT k,v FROM kv WHERE k LIKE 'workbench:draft:%'", []);
    rows.iter().filter_map(|r| Some((r.s("k").strip_prefix(DRAFT)?.parse().ok()?, r.json("v")))).collect()
}

/// 스레드·프로젝트·AI 마다 따로 정해 둔 허락 단계. 화면이 이름 옆에 보인다.
fn permission() -> Value {
    let c = conf::get();
    let table = |k: &str| if c[k].is_object() { c[k].clone() } else { json!({}) };
    let level = c["perm_level"].as_str().filter(|l| !l.is_empty()).unwrap_or("basic");
    json!({"level": level, "level_threads": table("perm_threads"), "level_projects": table("perm_projects"), "level_engines": table("perm_engines")})
}

/// 올려 둔 PR 을 그 스레드의 줄에 붙인다. 검사가 실패한 것은 카드가 내 차례로 올린다(gitpr/fix).
fn pulls(all: &mut Value, by: &HashMap<i64, Value>) {
    for d in all["items"].as_array_mut().into_iter().flatten() {
        let Some(pr) = by.get(&int(&d["id"])).filter(|p| !["merged", "closed"].contains(&st(&p["state"]))) else { continue };
        d["pr"] = json!({"number": pr["number"], "state": pr["state"], "checks": pr["checks"]});
    }
}

fn r_all(app: &A, rq: &Rq) -> Res {
    let mut all = snapshot(&app.store, rq.q("desktop") == Some("1"), true);
    let by = crate::site::pulls(app).into_iter().filter_map(|(job, pr)| Some((crate::threads::of(&app.store, "job", job)?, pr))).collect();
    pulls(&mut all, &by);
    Ok(all.into())
}

/// 데스크톱 화면이 켜질 때 한 번에 받는 색인: 스레드, 프로젝트, 허락 수준.
fn r_desktop(app: &A, _: &Rq) -> Res {
    let s = &app.store;
    let mut out = snapshot(s, true, false);
    let projects = s.q("SELECT name,about,pinned FROM projects WHERE state='on' ORDER BY IFNULL(pinned,0) DESC, updated DESC", []);
    out["projects"] = projects.iter().map(|p| json!({"name": p.s("name"), "about": p.v("about"), "pinned": p.v("pinned")})).collect();
    if crate::pieces::features().contains_key("workfolders") {
        out["workfolders"] = json!(1); // 폴더 찾기가 없는데 켜면 화면이 보내기 앞에 물어보다 멈춘다
    }
    out["permission"] = permission();
    out["assignmentLimit"] = json!(crate::threads::assign::MAX_TARGETS);
    Ok(out.into())
}

/// 초안 저장. 다른 기기가 먼저 고쳤으면(rev 가 다르면) 덮지 않고 알린다.
fn r_save(app: &A, rq: &Rq) -> Res {
    let (s, id, d) = (&app.store, rq.n(0), rq.json()?);
    let (Some(text), Some(rev)) = (d["text"].as_str(), d["rev"].as_i64()) else { return bad(400, "초안과 저장 버전을 확인해 주세요.") };
    if text.chars().count() > DRAFT_MAX || text.contains('\0') {
        return bad(400, "초안은 4,000자까지 저장할 수 있어요.");
    }
    let text = if text.trim().is_empty() { "" } else { text };
    let key = format!("{DRAFT}{id}");
    let record = {
        let _g = s.lock(); // 확인과 쓰기 사이에 다른 기기가 끼어들지 못하게
        if s.n(&format!("SELECT COUNT(*) FROM threads WHERE id=? AND {VISIBLE}"), [id]) == 0 {
            return bad(404, "대화를 찾지 못했어요. 보관 여부를 확인해 주세요.");
        }
        let old = match s.get(&key) {
            Value::Null => json!({"rev": 0, "text": "", "at": 0}),
            v => v,
        };
        if old["text"] == text {
            return Ok(old.into());
        }
        if old["rev"] != rev {
            return bad(409, "다른 기기에서 초안이 바뀌었어요. 작성한 글을 복사한 뒤 최신 초안을 확인해 주세요.");
        }
        let record = json!({"text": text, "rev": rev + 1, "at": now()});
        s.set(&key, record.clone());
        record
    };
    s.emit("workbench", json!({"id": id}));
    Ok(record.into())
}

pub const PIECE: Piece = Piece {
    name: "workbench",
    routes: |r| {
        r.get("/workbench", r_all);
        r.get("/desktop", r_desktop);
        r.post("/workbench/{n}/draft", r_save);
    },
    ..Piece::NONE
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::memory_store;

    #[test]
    fn threads_that_need_me_come_first() {
        let s = memory_store();
        for (title, status) in [("끝난 것", "done"), ("멈춘 것", "failed"), ("도는 것", "running"), ("기다리는 것", "queued")] {
            let t = crate::threads::open(&s, None, title);
            let j = s.ins("INSERT INTO jobs(title,status,created,plan,notes) VALUES('일',?,?,'[]','[]')", (status, now()));
            crate::threads::attach(&s, "job", j, t);
        }
        let v = snapshot(&s, true, true);
        let got: Vec<_> = v["items"].as_array().unwrap().iter().map(|d| (st(&d["title"]).to_string(), st(&d["phase"]).to_string())).collect();
        let want = [("멈춘 것", "me"), ("도는 것", "run"), ("기다리는 것", "wait"), ("끝난 것", "done")];
        assert_eq!(got, want.map(|(a, b)| (a.to_string(), b.to_string())));
        assert_eq!(v["turnCount"], 1);
        assert!(v["items"].as_array().unwrap().iter().all(|d| d["rev"] == 0) && snapshot(&s, true, false)["items"][0]["rev"].is_null());
        let queued = snapshot(&s, false, true)["items"].as_array().unwrap().iter().filter(|d| d["queued"] == true).count();
        assert_eq!(queued, 1);
        // 방의 미리보기 단추와 목록의 결과 그림이 이 번호로 선다
        assert!(snapshot(&s, false, true)["items"].as_array().unwrap().iter().all(|d| d["job"].is_i64()));
    }

    #[test]
    fn a_pull_request_is_shown_until_it_is_merged() {
        let row = |id: i64| json!({"id": id, "phase": "done", "sub": ""});
        let mut all = json!({"items": [row(1), row(2), row(3), {"id": 4, "phase": "run", "sub": "하는 중"}]});
        let pr = |state: &str, checks: &str| json!({"number": 7, "state": state, "checks": checks});
        let by = [(1, pr("open", "fail")), (2, pr("merged", "fail")), (3, pr("open", "pass")), (4, pr("open", "fail"))].into();
        pulls(&mut all, &by);
        let shown: Vec<_> = all["items"].as_array().unwrap().iter().map(|d| (d["pr"]["number"].as_i64(), st(&d["pr"]["checks"]))).collect();
        assert_eq!(shown, [(Some(7), "fail"), (None, ""), (Some(7), "pass"), (Some(7), "fail")]);
    }
}
