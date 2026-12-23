//! 끝난 일을 화면에 보일 모양으로(server/server.py 의 done 다듬기, server/nextact.py·readable.py 의 full_state).
//! 상태의 done[] 과 GET /jobs/N 이 같은 것을 쓴다: 결과 파일과 보일 것, 다음에 누를 단추, 기획인가.
use super::next::{for_failed, Done};
use super::shots::{self, Pair};
use super::show;
use super::words::Level;
use crate::app::A;
use crate::store::{Row, Store};
use crate::util::*;
use serde_json::{json, Map, Value};
use std::collections::HashMap;

/// 단추를 고를 때 보는 결과 글의 끝부분
const TAIL: usize = 4000;

pub fn state(app: &A, out: &mut Map<String, Value>) {
    out.insert("report_level".into(), json!(Level::now().id()));
    for j in list(out, "jobs").iter_mut().filter(|j| j["status"] == "failed" || j["failed"] == true) {
        j["next"] = json!(for_failed(st(&j["error"])));
    }
    let done = list(out, "done");
    let ids: Vec<i64> = done.iter().filter_map(|d| d["id"].as_i64()).collect();
    let jobs = jobs(&app.store, &ids);
    let (pairs, checks) = (shots::of(app, &ids), open_checks(&app.store, &ids));
    for d in done {
        let Some(j) = d["id"].as_i64().and_then(|id| jobs.get(&id)) else { continue };
        let one = One { j, pairs: pairs.get(&j.i("id")).map(Vec::as_slice).unwrap_or(&[]), check: checks.get(&j.i("id")).copied() };
        let (title, path, summary) = (st(&d["title"]).to_string(), st(&d["path"]).to_string(), st(&d["summary"]).to_string());
        d["plan"] = json!(one.put(d, &title, &path, &summary));
    }
}

fn list<'a>(out: &'a mut Map<String, Value>, key: &str) -> &'a mut [Value] {
    out.get_mut(key).and_then(Value::as_array_mut).map(Vec::as_mut_slice).unwrap_or(&mut [])
}

/// GET /jobs/N 에 결과의 칸을 더한다(file, thumb, shots, show, log, next, report 의 나머지 칸).
pub fn job(app: &A, j: &Row, d: &mut Value) {
    if j.s("status") == "failed" {
        d["next"] = json!(for_failed(j.s("error")));
    }
    if j.s("status") != "done" {
        return;
    }
    let id = j.i("id");
    let pairs = shots::of(app, &[id]).remove(&id).unwrap_or_default();
    let one = One { j, pairs: &pairs, check: open_checks(&app.store, &[id]).remove(&id) };
    one.put(d, j.s("title"), j.s("path"), j.s("summary"));
    let rep = report(j);
    if d["report"].is_object() {
        for k in ["said_blocks", "judge"] {
            if truthy(&rep[k]) {
                d["report"][k] = rep[k].clone();
            }
        }
    }
}

struct One<'a> {
    j: &'a Row,
    pairs: &'a [Pair],
    check: Option<i64>,
}

impl One<'_> {
    /// 보일 것과 단추를 싣고, 기획만 끝낸 일인지 돌려준다.
    fn put(&self, d: &mut Value, title: &str, path: &str, summary: &str) -> bool {
        let rep = report(self.j);
        let id = self.j.i("id");
        let shown = show::of(id, title, path, &rep, self.pairs);
        shown.put(d);
        if d["report"].is_object() && truthy(&rep["more"]) {
            d["report"]["more"] = rep["more"].clone();
        }
        let text = self.j.s("result_text");
        let from = text.char_indices().rev().nth(TAIL).map(|x| x.0).unwrap_or(0);
        let done = Done { id, title, summary, file: shown.kind, rate: self.j.i("rate"), report: &rep, text: &text[from..], mine: self.check };
        d["next"] = json!(done.buttons());
        done.is_plan()
    }
}

fn report(j: &Row) -> Value {
    match j.v("report") {
        Value::String(s) => parse(s),
        v => v.clone(),
    }
}

fn jobs(s: &Store, ids: &[i64]) -> HashMap<i64, Row> {
    // 결과 글은 길어서 끝부분만 가져온다
    let sql = format!("SELECT id,report,rate,substr(result_text,-{TAIL}) AS result_text FROM jobs WHERE id IN ({})", join(ids));
    s.q(&sql, []).into_iter().map(|r| (r.i("id"), r)).collect()
}

/// 그 일이 남긴, 아직 보지 않은 확인할 것(가장 새것).
fn open_checks(s: &Store, ids: &[i64]) -> HashMap<i64, i64> {
    let sql = format!("SELECT id,job_id FROM mine WHERE status='open' AND (kind='check' OR title='시안 고르기') AND job_id IN ({}) ORDER BY id", join(ids));
    s.q(&sql, []).iter().map(|r| (r.i("job_id"), r.i("id"))).collect()
}

fn join(ids: &[i64]) -> String {
    ids.iter().map(i64::to_string).collect::<Vec<_>>().join(",")
}

#[cfg(test)]
mod tests {
    use super::super::files::tests::room;
    use super::*;
    use crate::store::{Finish, NewJob};

    #[test]
    fn a_done_line_carries_its_result_and_buttons() {
        let work = room();
        let app = work.app();
        std::fs::write(work.join("작업실/drafts/글.md"), "# 글").unwrap();
        let id = app.store.add_job(NewJob { title: "안내문 쓰기".into(), status: "running".into(), ..Default::default() });
        let text = "다 썼어요.\n요약: 안내문을 다 썼어요.\n바뀐 것: 없음 → 안내문 한 장\n파일: 작업실/drafts/글.md\n다음: 짧게 줄이기 | 절반으로 줄여 줘";
        let d = super::super::digest(&app.store.job(id).unwrap(), text);
        app.store.update_job(id, json!({"report": d.report}));
        app.store.finish_job(id, Finish { path: d.fin.path, ..d.fin });
        let mut out = crate::state::full(&app);
        state(&app, &mut out);
        let one = &out["done"][0];
        assert_eq!(one["file"], json!({"url": format!("/jobs/{id}/file"), "kind": "text", "name": "글.md"}));
        assert_eq!(one["show"][0]["url"], format!("/done/{id}/doc"));
        assert_eq!((&one["next"][0]["label"], &one["plan"]), (&json!("짧게 줄이기"), &json!(false)));
        assert_eq!(out["report_level"], "easy");
        let mut v = json!({"report": {"head": "안내문을 다 썼어요."}});
        job(&app, &app.store.job(id).unwrap(), &mut v);
        assert_eq!(v["next"], one["next"]);
        assert_eq!(v["report"]["said_blocks"][0]["text"], "다 썼어요.");
    }

    #[test]
    fn a_stopped_job_offers_to_try_again() {
        let app = room().app();
        let id = app.store.add_job(NewJob { title: "조사".into(), status: "running".into(), ..Default::default() });
        app.store.update_job(id, json!({"status": "failed", "error": "한도에 닿았어요."}));
        let mut out = crate::state::full(&app);
        state(&app, &mut out);
        assert_eq!(out["jobs"][0]["next"][0]["label"], "다른 AI로 다시 하기");
    }
}
