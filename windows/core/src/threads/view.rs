//! 스레드 화면 하나(GET /threads/N): 주고받은 말, 맡긴 일, 진행 줄, 답한 물음, 결과 카드를 시간 차례로.
//!
//! 파이썬 판은 여러 조각이 겹겹이 감싸 만들던 답이다(dispatch.thread_items → flow.flow_items → talkreply → roundlog → cardrole).
//! 여기서는 한 번 읽은 자료로 차례대로 만든다: 말과 일 → 답한 물음 끼우기 → 진행 줄 끼우기 → 결과 카드로 바꾸기.
use super::card::{card, must};
use super::page::{halted, marks, select, visible, Page};
use super::rounds::{self, History};
use super::text::{ask_text, bubble, plain, process, report};
use super::{finish, lay, results, who};
use crate::models;
use crate::prelude::*;
use crate::result::dress::dress;
use std::collections::{HashMap, HashSet};

fn r_one(app: &A, rq: &Rq) -> Res {
    let (s, id) = (&app.store, rq.n(0));
    let t = must(s, id)?;
    let page = Page::detail(s, id);
    let mut d = card(s, &page, &t);
    let items = events(s, &page, &t, items(s, &page, id));
    let jobs = page.jobs(id);
    let history = History::read(s, &jobs);
    let with_cards = rq.q("steps") == Some("3");
    let three = with_cards && rq.q("cards") == Some("3");
    let waits = matches!(rq.q("steps"), Some("2" | "3"));
    let halted = page.raw(id).iter().filter(|j| halted(j));
    let steps =
        jobs.iter().copied().chain(halted).flat_map(|j| rounds::steps(s, &history, j)).filter(|x| waits || !["w", "m"].contains(&st(&x.item["s"]))).collect();
    let mut items = rounds::place(items, steps);
    if with_cards {
        let how = results::How { process: three || rq.q("cards") == Some("2"), all: three };
        items = results::place(items, results::items(s, &page, &jobs, &history, how));
        let last = d["end"]["job"].clone();
        if !last.is_null() && items.iter().any(|i| i["kind"] == "result" && i["latest"] == true && i["job"] == last) {
            d["end"]["inline"] = json!(true); // 맺음 카드와 같은 결과가 이미 흐름 안에 있다
        }
    }
    if three {
        let need = st(&d["need"]["ref"]).to_string();
        items = lay::lay(&finish::Desk { app, page: &page, need: &need }, &history, items);
        d["cards"] = json!(3);
    }
    crate::talk::race::tag(s, &mut items);
    d["items"] = json!(items);
    d["origin"] = json!(origin(s, &t));
    d["links"] = crate::gitpr::links::of(s, id);
    Ok(d.into())
}

pub fn routes(r: &mut Router) {
    r.get("/threads/{n}", r_one);
}

/// 이 스레드가 일로 시작했나, 대화로 시작했나.
fn origin(s: &Store, t: &Row) -> Option<String> {
    t.os("origin")
        .map(String::from)
        .or_else(|| s.one(&format!("SELECT ({}) AS kind FROM threads WHERE id=?", super::FIRST_KIND), [t.i("id")])?.os("kind").map(String::from))
}

/// 말과 일을 시간 차례로 읽은 자료.
struct Timeline {
    rows: Vec<Row>,
    jobs: HashMap<i64, Row>,
    runs: HashMap<i64, Vec<Row>>,
    /// 옮겨 간 일이 지금 든 스레드
    home: HashMap<i64, i64>,
    threads: HashMap<i64, Row>,
}

/// plop 의 말이 가리키는 일들(일로 넘긴 말).
pub fn job_refs(extra: &Value) -> Vec<i64> {
    let mut out = vec![];
    for j in ["moved", "trace"].iter().flat_map(|k| extra[k]["jobs"].as_array().into_iter().flatten()) {
        let id = int(if j.is_object() { &j["id"] } else { j });
        if id > 0 && !out.contains(&id) {
            out.push(id);
        }
    }
    out
}

/// 다른 스레드로 옮겼다는 말이면 (옮긴 일, 간 스레드).
fn relocated(extra: &Value) -> Option<(i64, i64)> {
    let r = &extra["relocated"];
    Some((int(&r["job"]), int(&r["thread"]))).filter(|(_, t)| *t > 0)
}

impl Timeline {
    fn read(s: &Store, page: &Page, thread: i64) -> Timeline {
        let mut rows = s.q(
            "SELECT i.kind, i.ref, t.id, t.role, t.text, t.at, t.engine, t.done, t.failed, t.extra FROM thread_items i \
             LEFT JOIN talk t ON i.kind='talk' AND t.id=i.ref WHERE i.thread=? ORDER BY i.at,i.ref",
            [thread],
        );
        for r in &mut rows {
            let extra = if r.s("role") == "me" { Value::Null } else { r.json("extra") };
            r.set("extra", extra);
        }
        let mut jobs: HashMap<i64, Row> = page.raw(thread).iter().map(|j| (j.i("id"), j.clone())).collect();
        let told: Vec<i64> = rows.iter().flat_map(|r| job_refs(r.v("extra")).into_iter().chain(relocated(r.v("extra")).map(|x| x.0))).collect();
        let more: Vec<i64> = told.iter().copied().filter(|i| !jobs.contains_key(i)).collect();
        jobs.extend(select(s, "SELECT * FROM jobs WHERE id IN ({ids})", &more).into_iter().map(|j| (j.i("id"), j)));
        let mut runs: HashMap<i64, Vec<Row>> = HashMap::new();
        let ids: Vec<i64> = jobs.keys().copied().collect();
        for r in select(s, "SELECT job_id,kind,engine,model,started,ok FROM runs WHERE job_id IN ({ids}) ORDER BY job_id,started,id", &ids) {
            runs.entry(r.i("job_id")).or_default().push(r);
        }
        let home: HashMap<i64, i64> =
            select(s, "SELECT ref,thread FROM thread_items WHERE kind='job' AND ref IN ({ids})", &told).iter().map(|r| (r.i("ref"), r.i("thread"))).collect();
        let to: Vec<i64> = home.values().copied().chain(rows.iter().filter_map(|r| relocated(r.v("extra")).map(|x| x.1))).collect();
        let threads = select(s, "SELECT id,project,title FROM threads WHERE state!='hidden' AND id IN ({ids})", &to);
        Timeline { rows, jobs, runs, home, threads: threads.into_iter().map(|t| (t.i("id"), t)).collect() }
    }
}

/// 말풍선과 일 카드. 일로 넘긴 말은 말풍선 대신 그 일의 카드로, 다른 스레드로 간 일은 간 곳을 알리는 표시로 바꾼다.
pub fn items(s: &Store, page: &Page, thread: i64) -> Vec<Value> {
    let tl = Timeline::read(s, page, thread);
    let mut b = Items { tl: &tl, s, thread, out: vec![], shown: HashSet::new(), linked: HashSet::new() };
    for i in 0..tl.rows.len() {
        b.add(i);
    }
    let mut asked = String::new();
    for it in b.out.iter_mut().filter(|it| it["kind"] == "talk") {
        if it["who"] == "me" {
            asked = st(&it["text"]).to_string();
        } else {
            dress(it, &asked);
        }
    }
    b.out
}

struct Items<'a> {
    tl: &'a Timeline,
    s: &'a Store,
    thread: i64,
    out: Vec<Value>,
    shown: HashSet<i64>,
    linked: HashSet<(i64, i64)>,
}

impl Items<'_> {
    fn add(&mut self, i: usize) {
        let row = &self.tl.rows[i];
        if row.s("kind") == "job" {
            self.job(row.i("ref"));
            return;
        }
        if row.s("kind") != "talk" || row.v("id").is_null() {
            return;
        }
        let refs = job_refs(row.v("extra"));
        let away: Vec<i64> = refs.iter().copied().filter(|j| self.home_of(*j) != self.thread).collect();
        if !away.is_empty() && away.len() == refs.len() {
            self.drop_asked(i, &away);
        }
        let before = self.out.len();
        for job in &refs {
            if away.contains(job) {
                self.relay(*job, row)
            } else {
                self.job(*job)
            }
        }
        match relocated(row.v("extra")) {
            Some(mv) => self.moved(row, mv),
            None if away.is_empty() && self.out.len() == before => self.out.push(talk(row, self.tl)),
            None => {}
        }
    }

    fn home_of(&self, job: i64) -> i64 {
        self.tl.home.get(&job).copied().unwrap_or(self.thread)
    }

    fn job(&mut self, id: i64) {
        let Some(j) = self.tl.jobs.get(&id).filter(|j| visible(j) || halted(j)) else { return };
        if self.shown.insert(id) {
            self.out.push(job(self.s, j, self.tl.runs.get(&id).map(Vec::as_slice).unwrap_or(&[])));
        }
    }

    /// 통째로 다른 스레드로 간 부탁이면, 바로 앞의 같은 말도 함께 간 것으로 본다.
    fn drop_asked(&mut self, i: usize, away: &[i64]) {
        let Some(prev) = i.checked_sub(1).map(|k| &self.tl.rows[k]) else { return };
        let text = prev.s("text").trim();
        let same = away.iter().filter_map(|j| self.tl.jobs.get(j)).any(|j| j.s("raw").trim() == text);
        let last = self.out.last().is_some_and(|l| l["kind"] == "talk" && l["id"] == *prev.v("id"));
        if prev.s("role") == "me" && prev.i("id") + 1 == self.tl.rows[i].i("id") && last && !text.is_empty() && same {
            self.out.pop();
        }
    }

    fn relay(&mut self, job: i64, row: &Row) {
        let to = self.home_of(job);
        let told = self.tl.rows.iter().filter_map(|r| relocated(r.v("extra"))).any(|(j, t)| t == to && (j == job || j == 0));
        if self.tl.threads.contains_key(&to) && !told && self.linked.insert((job, to)) {
            self.out.push(json!({"kind": "relay", "relocated": {"thread": to}, "at": row.v("at")}));
        }
    }

    fn moved(&mut self, row: &Row, (job, to): (i64, i64)) {
        let there = to != self.thread && self.tl.threads.contains_key(&to) && (job == 0 || self.tl.home.get(&job) == Some(&to));
        if there && self.linked.insert((job, to)) {
            let mut it = talk(row, self.tl);
            it["relay"] = json!(true); // 말풍선이 아니라 간 곳을 여는 줄로 그린다
            self.out.push(it);
        }
    }
}

fn talk(r: &Row, tl: &Timeline) -> Value {
    let me = r.s("role") == "me";
    let mut it =
        json!({"kind": "talk", "id": r.i("id"), "who": if me { "me" } else { "plop" }, "text": bubble(r.s("text")), "at": r.v("at"), "done": r.b("done")});
    if !me && r.b("failed") {
        it["failed"] = json!(true);
    }
    if !me && r.b("engine") {
        it["ai"] = json!(models::family(r.s("engine"), ""));
        it["model"] = json!(models::label(r.s("engine"), ""));
    }
    let extra = r.v("extra");
    if let Some((_, to)) = relocated(extra) {
        let dest = tl.threads.get(&to);
        let project = dest.and_then(|d| d.os("project").map(|p| json!(p))).unwrap_or(extra["relocated"]["project"].clone());
        it["relocated"] = json!({"job": extra["relocated"]["job"], "thread": to, "project": project, "title": dest.map(|d| d.v("title"))});
        it["to_thread"] = json!(to);
        it["to_project"] = project;
    }
    if extra["note"] == true {
        it["note"] = json!(true); // 답이 아니라 있었던 일을 알리는 흐린 줄
    }
    if truthy(&extra["link_memo"]["id"]) {
        it["link_memo"] = extra["link_memo"].clone();
    }
    let media = media(extra);
    if !media.is_empty() {
        it["media"] = json!(media);
    }
    it
}

/// 답 아래에 띄운 파일. 찾아 준 답이면 찾은 것 가운데 그림과 영상, 소리.
fn media(extra: &Value) -> Vec<Value> {
    if let Some(m) = extra["media"].as_array() {
        return m.clone();
    }
    let found = extra["find"]["items"].as_array().into_iter().flatten();
    let seen = found.filter(|i| ["image", "video", "audio"].contains(&st(&i["kind"])) && st(&i["url"]).starts_with("/found/"));
    let caption = |i: &Value| [st(&i["name"]), st(&i["where"])].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · ");
    seen.take(6).map(|i| json!({"kind": i["kind"], "url": i["url"], "thumb": i["thumb"], "name": i["name"], "caption": head(&caption(i), 60)})).collect()
}

fn job(s: &Store, j: &Row, runs: &[Row]) -> Value {
    let rep = report(j);
    let summary = if truthy(&rep["head"]) { st(&rep["head"]) } else { j.s("summary") };
    let mut it = json!({
        "kind": "job", "id": j.i("id"), "title": j.s("title"), "status": j.s("status"), "at": j.v("created"),
        "summary": summary, "steps": who::run_steps(j, runs), "ask": ask_text(j.s("raw")),
    });
    who::fill(&mut it, &who::meta(j));
    let plan = who::plan_steps(s, j);
    if !plan.is_empty() {
        it["plan"] = json!(plan);
    }
    let done = process(j, 20);
    if let Some(now) = done.last() {
        if ["running", "planning"].contains(&j.s("status")) {
            it["now"] = json!(now);
        }
        it["process"] = json!(done);
    }
    if let Some(why) = crate::work::waits::of(s, j.i("id")).filter(|_| j.s("status") == "queued") {
        it["now"] = json!(why);
    }
    let changes: Vec<Value> =
        super::process::changes(&rep).take(3).map(|c| json!({"before": head(st(&c["before"]), 120), "after": head(st(&c["after"]), 160)})).collect();
    if !changes.is_empty() {
        it["changes"] = json!(changes);
    }
    if truthy(&rep["missed"]) {
        it["missed"] = json!(head(st(&rep["missed"]), 200));
    }
    it
}

/// 맡긴 때, 사람이 답한 물음, 다른 스레드로 간 표시를 시간 자리에 끼운다.
fn events(s: &Store, page: &Page, t: &Row, items: Vec<Value>) -> Vec<Value> {
    let mut add = answers(s, page, &page.jobs(t.i("id")));
    add.sort_by(|a, b| num(&a["at"]).total_cmp(&num(&b["at"])));
    let mut add = add.into_iter().peekable();
    let first = t.of("created").filter(|c| *c > 0.0).unwrap_or_else(|| items.iter().filter_map(|i| i["at"].as_f64()).fold(f64::INFINITY, f64::min));
    let mut out = vec![json!({"kind": "opened", "at": if first.is_finite() { first } else { 0.0 }})];
    for it in items {
        while let (Some(at), Some(a)) = (it["at"].as_f64(), add.peek()) {
            if num(&a["at"]) > at {
                break;
            }
            out.extend(add.next());
        }
        let to = int(&it["relocated"]["thread"]);
        let at = it["at"].clone();
        let title = if to > 0 && to != t.i("id") { super::card::row(s, to).map(|d| plain(d.s("title"), Some(40))) } else { None };
        out.push(it);
        if let Some(title) = title {
            out.push(json!({"kind": "moved", "to": {"id": to, "title": title}, "at": at}));
        }
    }
    out.extend(add);
    out
}

/// 사람이 고르거나 허락한 물음. 저절로 허용된 것은 뺀다.
fn answers(s: &Store, page: &Page, jobs: &[&Row]) -> Vec<Value> {
    let family = page.family(jobs);
    let by_person = |a: &Row| !a.s("note").contains("자동") && !a.s("note").contains("안전선") && a.f("decided") - a.f("created") >= 1.5;
    let sql = format!("SELECT * FROM asks WHERE +status IN ('allowed','denied') AND job_id IN ({}) ORDER BY id", marks(family.len()));
    let asks = if family.is_empty() { vec![] } else { s.q(&sql, rusqlite::params_from_iter(&family)) };
    let mut out: Vec<Value> = asks.iter().filter(|a| by_person(a)).map(answer).collect();
    out.extend(crate::choice::lines(s, &family));
    for j in jobs {
        let Some(rec) = page.drafts.get(&j.i("id")).filter(|r| truthy(&r["picked"]) && truthy(&r["picked_at"])) else { continue };
        let k = rec["picked"].as_str().map(String::from).unwrap_or_else(|| rec["picked"].to_string());
        let name = if k.chars().count() == 1 || k.chars().all(|c| c.is_ascii_digit()) { format!("{k}안") } else { k };
        out.push(json!({"kind": "answer", "t": format!("시안 고르기 · {name}"), "q": "시안 고르기", "pick": format!("{name} 할게요"), "at": num(&rec["picked_at"]), "ref": format!("job:{}", j.i("id"))}));
    }
    let own: Vec<i64> = jobs.iter().map(|j| j.i("id")).collect();
    for r in select(s, "SELECT * FROM mine WHERE status='done' AND kind='check' AND done_at IS NOT NULL AND job_id IN ({ids})", &own) {
        let q = plain(r.s("title"), Some(24));
        out.push(
            json!({"kind": "answer", "t": format!("{q} · 좋아요"), "q": q, "pick": "좋아요", "at": r.f("done_at"), "ref": format!("mine:m{}", r.i("id"))}),
        );
    }
    out
}

fn answer(a: &Row) -> Value {
    let more = a.json("more");
    let yes = a.s("status") == "allowed";
    let or = |v: &Value, d: &str| v.as_str().filter(|t| !t.is_empty()).unwrap_or(d).to_string();
    let (q, pick, t) = if truthy(&more["ship"]) || a.s("kind") == "올리기" {
        let q = plain(&or(&more["does"][0], a.s("what")), Some(28));
        let done = if yes { "올렸어요" } else { "나중에" };
        let t = format!("{} · {done}", if q.is_empty() { "올리기" } else { &q });
        (q, if yes { "올려 주세요".into() } else { "나중에 할게요".to_string() }, t)
    } else {
        let q = plain(&or(&more["say"], a.s("title")), Some(28));
        let pick = if yes { or(&more["yes_label"], "해도 돼요") } else { or(&more["no_label"], "하지 마세요") };
        let t = format!("{q} · {pick}");
        (q, pick, t)
    };
    json!({"kind": "answer", "t": t, "q": q, "pick": pick, "at": a.f("decided"), "ref": format!("ask:{}", a.i("id"))})
}
