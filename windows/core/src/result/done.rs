//! 끝난 일을 화면에 보일 모양으로(server/server.py 의 done 다듬기, server/nextact.py·readable.py 의 full_state).
//! 상태의 done[] 과 GET /jobs/N 이 같은 것을 쓴다: 결과 파일과 보일 것, 다음에 누를 단추, 기획인가.
use super::changes;
use super::dress::title_all;
use super::next::{for_failed, Done};
use super::shots::{self, Pair};
use super::show;
use super::used;
use super::words::Level;
use crate::app::A;
use crate::store::{Row, Store};
use crate::threads::{finish, process, stopped};
use crate::turn::close::Closed;
use crate::util::*;
use serde_json::{json, Map, Value};
use std::collections::HashMap;

/// 단추를 고를 때 보는 결과 글의 끝부분
const TAIL: usize = 4000;
/// 지난 카드에 남기는 단추. 보기만 하고 일을 새로 시키지 않는다
const VIEW_ONLY: [&str; 3] = ["open", "share", "link"];
/// 옛 plop 이 제 앱을 새로 깔던 뒤처리 일. 내 차례에 올리지 않는다
const OLD_DELIVERY: &str = "plop_delivery";

pub fn state(app: &A, out: &mut Map<String, Value>) {
    out.insert("report_level".into(), json!(Level::now().id()));
    for j in list(out, "jobs") {
        if j["status"] == "failed" || j["failed"] == true {
            j["next"] = json!(for_failed(st(&j["error"])));
            if let Some(row) = app.store.job(int(&j["id"])) {
                stopped::decorate(&app.store, &row, j);
            }
        } else if let Some(u) = (j["status"] == "running").then(|| app.store.job(int(&j["id"]))).flatten().and_then(|j| used::so_far(&app.store, &j)) {
            j["used"] = u;
        }
    }
    let done = list(out, "done");
    let ids: Vec<i64> = done.iter().filter_map(|d| d["id"].as_i64()).collect();
    let jobs = jobs(&app.store, &ids);
    let (pairs, checks, sums) = (shots::current(&app.store, &ids), open_checks(&app.store, &ids), changes::sums(&app.store, &ids));
    let (ends, wide) = (used::ends(&app.store, &join(&ids)), crate::permissions::kept::counts(&app.store, &join(&ids)));
    let passed = Closed::read(&app.store);
    let mut met: HashMap<i64, usize> = HashMap::new();
    for d in done {
        let Some(j) = d["id"].as_i64().and_then(|id| jobs.get(&id)) else { continue };
        let one = One { j, pairs: pairs.get(&j.i("id")).map(Vec::as_slice).unwrap_or(&[]), check: checks.get(&j.i("id")).copied() };
        let (title, path, summary) = (st(&d["title"]).to_string(), st(&d["path"]).to_string(), st(&d["summary"]).to_string());
        d["plan"] = json!(one.put(d, &title, &path, &summary));
        skim(&passed, j, d);
        if let Some(x) = sums.get(&j.i("id")) {
            d["x"] = x.clone();
        }
        if let Some(n) = wide.get(&j.i("id")) {
            d["super"] = json!(n);
        }
        stopped::decorate(&app.store, j, d);
        d["place"] = json!(if j.s("kind") == OLD_DELIVERY { "log" } else { "new" });
        // 같은 일의 끝난 카드는 새것부터 온다. 뒤에 또 나온 것과 이어서 하는 중인 것은 지난 카드다
        let nth = met.entry(j.i("id")).or_default();
        let round = ends.get(&j.i("id")).and_then(|e| used::window(e, *nth));
        if let Some(u) = round.and_then(|(since, until)| used::between(&app.store, j.i("id"), since, until)) {
            d["used"] = u;
        }
        *nth += 1;
        if *nth > 1 {
            close(d, "newer", "새 결과가 나왔어요");
        } else if matches!(j.s("status"), "planning" | "queued" | "running") {
            close(d, "again", "이어서 하는 중이에요");
        }
    }
}

/// 지난 카드로 만든다. 지난 결과에 대고 다음 일을 시키지 않게 보는 단추만 남긴다.
fn close(d: &mut Value, why: &str, text: &str) {
    d["closed"] = json!({"why": why, "text": text});
    let Some(next) = d["next"].as_array_mut() else { return };
    next.retain(|b| VIEW_ONLY.contains(&st(&b["do"])));
    for b in next.iter_mut().filter_map(Value::as_object_mut) {
        b.shift_remove("primary");
    }
}

/// 넘어간 결과에는 권하던 일을 다시 내지 않는다.
fn skim(passed: &Closed, j: &Row, d: &mut Value) {
    if let Some(next) = d["next"].as_array_mut() {
        passed.skim(j.i("id"), j.f("finished"), next);
    }
}

fn list<'a>(out: &'a mut Map<String, Value>, key: &str) -> &'a mut [Value] {
    out.get_mut(key).and_then(Value::as_array_mut).map(Vec::as_mut_slice).unwrap_or(&mut [])
}

/// GET /jobs/N 에 결과의 칸을 더한다(file, thumb, shots, show, log, next, report 의 나머지 칸과 card, process, used).
/// three(cards=3)면 card 가 대화 속의 결과 카드와 같은 것이다.
pub fn job(app: &A, j: &Row, d: &mut Value, three: bool) {
    outcome(app, j, d);
    finish::for_job(app, j, d, three);
}

fn outcome(app: &A, j: &Row, d: &mut Value) {
    match j.s("status") {
        "failed" => d["next"] = json!(for_failed(j.s("error"))),
        "done" => result(app, j, d),
        _ => {
            if let Some(u) = used::so_far(&app.store, j) {
                d["used"] = u;
            }
            return;
        }
    }
    let (s, id, rep) = (&app.store, j.i("id"), report(j));
    stopped::decorate(s, j, d);
    let list = |v: &Value| v.as_array().cloned().unwrap_or_default();
    let card = process::card(j, &rep, &list(&d["show"]), &list(&d["next"]));
    if truthy(&card) {
        d["card"] = card;
    }
    let ends = used::ends(s, &id.to_string()).remove(&id).unwrap_or_default();
    let (since, until) = used::window(&ends, 0).unwrap_or((0.0, now()));
    d["process"] = process::process(s, j, &rep, since, until);
    if let Some(u) = used::between(s, id, since, until) {
        d["used"] = u;
    }
}

fn result(app: &A, j: &Row, d: &mut Value) {
    let id = j.i("id");
    let pairs = shots::current(&app.store, &[id]).remove(&id).unwrap_or_default();
    let one = One { j, pairs: &pairs, check: open_checks(&app.store, &[id]).remove(&id) };
    one.put(d, j.s("title"), j.s("path"), j.s("summary"));
    if let Some(next) = d["next"].as_array_mut() {
        next.extend(crate::site::buttons(app, id));
    }
    if let Some(x) = changes::sums(&app.store, &[id]).remove(&id) {
        d["x"] = x;
    }
    crate::gitpr::decorate(app, id, d);
    crate::ship::decorate(app, id, d);
    crate::drafts::for_job(app, j, d);
    skim(&Closed::read(&app.store), j, d);
    let rep = report(j);
    if d["report"].is_object() {
        for k in ["said_blocks", "judge"] {
            if truthy(&rep[k]) {
                d["report"][k] = rep[k].clone();
            }
        }
        for k in ["said", "said_blocks"] {
            d["report"].get_mut(k).into_iter().for_each(|v| title_all(&app.store, v));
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
    let mut rep = match j.v("report") {
        Value::String(s) => parse(s),
        v => v.clone(),
    };
    super::next::filter_retry(j, &mut rep);
    rep
}

fn jobs(s: &Store, ids: &[i64]) -> HashMap<i64, Row> {
    // 결과 글은 길어서 끝부분만 가져온다
    let sql = format!(
        "SELECT id,kind,status,error,finished,plan,summary,report,rate,substr(result_text,-{TAIL}) AS result_text FROM jobs WHERE id IN ({})",
        join(ids)
    );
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
        job(&app, &app.store.job(id).unwrap(), &mut v, false);
        assert_eq!(v["next"], one["next"]);
        assert_eq!(v["report"]["said_blocks"][0]["text"], "다 썼어요.");
    }

    #[test]
    fn results_can_be_turned_back_to_the_first() {
        let work = room();
        let app = work.app();
        std::fs::write(work.join("작업실/drafts/글.md"), "# 글").unwrap();
        for n in 0..65 {
            let id = app.store.add_job(NewJob { title: format!("글 {n}"), status: "running".into(), ..Default::default() });
            app.store.finish_job(id, Finish { path: Some("작업실/drafts/글.md".into()), ..Default::default() });
        }
        let mut seen = crate::state::full(&app)["done"].as_array().unwrap().clone();
        let mut pages = vec![];
        loop {
            let page = crate::state::older(&app, int(&seen.last().unwrap()["done_id"]));
            seen.extend(page["done"].as_array().unwrap().iter().cloned());
            pages.push((page["done"].as_array().unwrap().len(), page["more"] == true));
            if page["more"] != true {
                break;
            }
        }
        assert_eq!(pages, [(30, true), (5, false)]);
        let titles: Vec<String> = seen.iter().map(|d| st(&d["title"]).to_string()).collect();
        assert_eq!(titles, (0..65).rev().map(|n| format!("글 {n}")).collect::<Vec<_>>());
        assert_eq!(seen[64]["file"]["name"], "글.md", "앞의 것에도 결과 파일이 붙는다");
        assert_eq!(crate::state::older(&app, 0)["done"], json!([]));
    }

    #[test]
    fn an_older_card_of_the_same_job_only_opens() {
        let app = room().app();
        let id = app.store.add_job(NewJob { title: "안내문 쓰기".into(), status: "running".into(), ..Default::default() });
        app.store.finish_job(id, Finish { summary: Some("첫 판을 썼어요.".into()), ..Default::default() });
        app.store.update_job(id, json!({"status": "running"}));
        app.store.finish_job(id, Finish { summary: Some("다시 썼어요. https://example.com/a".into()), ..Default::default() });
        let view = || {
            let mut out = crate::state::full(&app);
            state(&app, &mut out);
            out["done"].clone()
        };
        let now = view();
        assert_eq!((&now[0]["closed"], &now[1]["closed"]["why"]), (&Value::Null, &json!("newer")));
        app.store.update_job(id, json!({"status": "running"}));
        let now = view();
        assert_eq!(now[0]["closed"]["text"], "이어서 하는 중이에요");
        assert!(now[0]["next"].as_array().unwrap().iter().all(|b| b["do"] == "link" && b["primary"].is_null()));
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
