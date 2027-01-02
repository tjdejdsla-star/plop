//! 스레드 화면 하나(GET /threads/N): 주고받은 말, 맡긴 일, 진행 줄, 답한 물음, 결과 카드를 시간 차례로.
//!
//! 파이썬 판은 여러 조각이 겹겹이 감싸 만들던 답이다(dispatch.thread_items → flow.flow_items → talkreply → roundlog → cardrole).
//! 여기서는 한 번 읽은 자료로 차례대로 만든다: 말과 일 → 답한 물음 끼우기 → 진행 줄 끼우기 → 결과 카드로 바꾸기.
use super::card::{card, must};
use super::page::{marks, select, visible, Page};
use super::rounds::{self, History};
use super::text::{bubble, doing, plain, process, report, rx};
use super::{finish, handed, lay, results, who};
use crate::models;
use crate::permissions::START;
use crate::prelude::*;
use crate::result::{dress::dress, pics};
use crate::rich;
use crate::work::before;
use std::collections::{HashMap, HashSet};

rx!(OLD_CHANGE, r"^「.*」는 앞서 맡긴 「(.*)」를 바꾸는 말로 보여서, 앞 일을 고쳐서 진행해요\.$");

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
    let steps = jobs.iter().flat_map(|j| rounds::steps(s, &history, j)).filter(|x| waits || !["w", "m"].contains(&st(&x.item["s"]))).collect();
    let mut items = rounds::place(items, steps);
    if with_cards {
        let how = results::How { process: three || rq.q("cards") == Some("2"), all: three };
        items = results::place(items, results::items(s, &page, &t, &jobs, &history, how));
        let last = d["end"]["job"].clone();
        if !last.is_null() && items.iter().any(|i| i["kind"] == "result" && i["latest"] == true && i["job"] == last) {
            d["end"]["inline"] = json!(true); // 맺음 카드와 같은 결과가 이미 흐름 안에 있다
        }
    }
    if three {
        let need = st(&d["need"]["ref"]).to_string();
        items = lay::lay(&finish::Desk { app, page: &page, need: &need }, id, &history, items);
        d["cards"] = json!(3);
    }
    crate::talk::race::tag(s, &mut items);
    crate::result::passed::thread(s, &page, id, &mut items);
    crate::gitpr::tag(app, [&mut d]);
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
    /// 일 → 그 일을 맡긴 말의 답(답이 없으면 그 말)
    born: HashMap<i64, i64>,
}

/// 말과 그 말로 생긴 일은 이만큼(초) 안에서 앞서거니 뒤서거니 적힌다
const NEAR: f64 = 3.0;

/// plop 의 말이 가리키는 일들(일로 넘긴 말).
pub fn job_refs(extra: &Value) -> Vec<i64> {
    refs(extra, &["moved", "trace"])
}

/// 그 말로 생긴 일들. 대답한 뒤에 만든 것(then)까지.
pub fn born_of(extra: &Value) -> Vec<i64> {
    refs(extra, &["trace", "moved", "then"])
}

fn refs(extra: &Value, keys: &[&str]) -> Vec<i64> {
    let mut out = vec![];
    for j in keys.iter().flat_map(|k| extra[k]["jobs"].as_array().into_iter().flatten()) {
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
            "SELECT i.kind, i.ref, i.at AS put, t.id, t.role, t.text, t.at, t.engine, t.done, t.failed, t.extra FROM thread_items i \
             LEFT JOIN talk t ON i.kind='talk' AND t.id=i.ref WHERE i.thread=? ORDER BY i.at,i.ref",
            [thread],
        );
        for r in &mut rows {
            let all = r.json("extra");
            let extra = if r.s("role") == "me" { json!({"marks": all["marks"], "handed": all["handed"]}) } else { all }; // 내 말에 딸린 다른 것은 그리는 데 쓰지 않는다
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
        let threads = threads.into_iter().map(|t| (t.i("id"), t)).collect();
        Timeline { rows, jobs, runs, home, threads, born: HashMap::new() }.in_order()
    }

    /// 말하고 맡긴 차례로 세운다. 일은 맡기자마자, 말은 답이 끝난 뒤에 붙어서, 붙은 때로 세우면 일이 그 일을 맡긴 말보다 먼저 온다.
    /// 그 말로 생긴 일은 그 답 바로 뒤에 둔다: 답이 그 일을 가리키거나, 가리킴이 없으면 거의 같은 때의 말.
    fn in_order(mut self) -> Timeline {
        let talks: HashMap<i64, &Row> = self.rows.iter().filter(|r| !r.v("id").is_null()).map(|r| (r.i("id"), r)).collect();
        let bare = |t: &str| t.split("\n\n[").next().unwrap_or("").split_whitespace().collect::<String>();
        let answer = |(id, r): (&i64, &&Row)| {
            let me = talks.get(&r.v("extra")["reply_to"].as_i64().unwrap_or(id - 1))?;
            (r.s("role") != "me" && me.s("role") == "me").then_some((*id, *me))
        };
        let mut asked: Vec<(i64, &Row)> = talks.iter().filter_map(answer).collect();
        asked.sort_by_key(|a| a.0);
        let mut born: HashMap<i64, i64> = HashMap::new();
        for (id, me) in &asked {
            let (said, reply) = (bare(me.s("text")), talks[id]);
            // 뒤에 이어 시킨 말은 그 일을 만든 말이 아니다
            let made = |j: &Row| reply.f("at") - j.f("created") <= NEAR || (!said.is_empty() && said == bare(j.s("raw")));
            for job in born_of(reply.v("extra")).into_iter().filter(|j| self.jobs.get(j).is_some_and(made)) {
                born.entry(job).or_insert(*id);
            }
        }
        let mut mine: Vec<(f64, i64)> = talks.values().filter(|r| r.s("role") == "me").map(|r| (r.f("at"), r.i("id"))).collect();
        mine.sort_by(|a, b| a.0.total_cmp(&b.0));
        for j in self.rows.iter().filter(|r| r.s("kind") == "job").filter_map(|r| self.jobs.get(&r.i("ref"))) {
            let made = j.f("created");
            let next = mine.get(mine.partition_point(|m| m.0 < made)).filter(|m| made > 0.0 && m.0 - made <= NEAR);
            if let Some((_, me)) = next {
                born.entry(j.i("id")).or_insert(asked.iter().find(|a| a.1.i("id") == *me).map_or(*me, |a| a.0));
            }
        }
        let place = |r: &Row| {
            let first = |a: f64| if a > 0.0 { a } else { r.f("put") };
            match (r.s("kind") == "job", born.get(&r.i("ref"))) {
                (true, Some(said)) => (first(talks[said].f("at")), *said, 1),
                (true, None) => (first(self.jobs.get(&r.i("ref")).map_or(0.0, |j| j.f("created"))), i64::MAX, 1),
                _ => (first(r.f("at")), r.i("ref"), 0),
            }
        };
        let mut placed: Vec<_> = self.rows.iter().map(place).zip(0..).collect();
        placed.sort_by(|(a, i), (b, k)| a.0.total_cmp(&b.0).then((a.1, a.2, i).cmp(&(b.1, b.2, k))));
        self.rows = placed.into_iter().map(|(_, i): (_, usize)| self.rows[i].clone()).collect();
        self.born = born;
        self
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
            dress(s, it, &asked);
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
        let (away, here): (Vec<i64>, Vec<i64>) = job_refs(row.v("extra")).into_iter().partition(|j| self.home_of(*j) != self.thread);
        if !away.is_empty() && here.is_empty() {
            self.drop_asked(i, &away);
        }
        away.iter().for_each(|job| self.relay(*job, row));
        let before = self.out.len();
        here.iter().for_each(|job| self.job(*job));
        // "~할게요" 한 줄은 그 일보다 먼저
        if self.out.len() > before && here.iter().any(|j| self.tl.born.get(j) == Some(&row.i("id"))) {
            self.out.insert(before, talk(self.s, row, self.tl));
        }
        match relocated(row.v("extra")) {
            Some(mv) => self.moved(row, mv),
            None if away.is_empty() && self.out.len() == before => self.out.push(talk(self.s, row, self.tl)),
            None => {}
        }
    }

    fn home_of(&self, job: i64) -> i64 {
        self.tl.home.get(&job).copied().unwrap_or(self.thread)
    }

    fn job(&mut self, id: i64) {
        let Some(j) = self.tl.jobs.get(&id).filter(|j| visible(j)) else { return };
        if self.shown.insert(id) {
            let mut card = job(self.s, j, self.tl.runs.get(&id).map(Vec::as_slice).unwrap_or(&[]));
            if self.tl.born.contains_key(&id) {
                card["ask"] = json!(""); // 맡긴 말이 바로 위에 있다
            }
            self.out.push(card);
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

    /// 한 말에서 나온 일들인가. 같은 곳으로 갔으면 한 번만 알린다.
    fn kin(&self, a: i64, b: i64) -> bool {
        let [a, b] = [a, b].map(|j| (self.tl.jobs.get(&j).and_then(|j| j.oi("entry_id")), self.tl.born.get(&j)));
        a.0.is_some() && a.0 == b.0 || a.1.is_some() && a.1 == b.1
    }

    fn relay(&mut self, job: i64, row: &Row) {
        let to = self.home_of(job);
        let same = |(j, t): (i64, i64)| t == to && (j == job || j == 0 || self.kin(j, job) && self.home_of(j) == to);
        let told = self.tl.rows.iter().filter_map(|r| relocated(r.v("extra"))).chain(self.linked.iter().copied()).any(same);
        if self.tl.threads.contains_key(&to) && !told {
            self.linked.insert((job, to));
            self.out.push(json!({"kind": "relay", "relocated": {"thread": to}, "at": row.v("at")}));
        }
    }

    fn moved(&mut self, row: &Row, (job, to): (i64, i64)) {
        let there = to != self.thread && self.tl.threads.contains_key(&to) && (job == 0 || self.tl.home.get(&job) == Some(&to));
        let told = self.linked.iter().any(|(j, t)| *t == to && (*j == job || self.kin(*j, job)));
        if there && !told {
            self.linked.insert((job, to));
            let mut it = talk(self.s, row, self.tl);
            it["relay"] = json!(true); // 말풍선이 아니라 간 곳을 여는 줄로 그린다
            self.out.push(it);
        }
    }
}

fn talk(s: &Store, r: &Row, tl: &Timeline) -> Value {
    let me = r.s("role") == "me";
    let said = if me { handed::line(s, r) } else { handed::Said::own(bubble(r.s("text"))) };
    let it = json!({"kind": "talk", "id": r.i("id"), "who": if me { "me" } else { "plop" }, "at": r.v("at"), "done": r.b("done")});
    let mut it = said.on(it, "text", "parts");
    if !me && r.b("engine") {
        it["ai"] = json!(models::family(r.s("engine"), ""));
        it["model"] = json!(models::label(r.s("engine"), ""));
    }
    let extra = r.v("extra");
    if let Some((_, to)) = relocated(extra) {
        let dest = tl.threads.get(&to);
        let project = dest.and_then(|d| d.os("project").map(|p| json!(p))).unwrap_or(extra["relocated"]["project"].clone());
        let gone = &extra["relocated"];
        // 앞 일을 기다리는 동안에는 그것이 까닭이다
        let waits = gone["waits"] == true && tl.jobs.get(&int(&gone["job"])).is_some_and(|j| ["planning", "queued"].contains(&j.s("status")));
        let why = if waits { json!(handed::WAITS) } else { gone["why"].clone() };
        it["relocated"] = json!({"job": gone["job"], "thread": to, "project": project, "title": dest.map(|d| d.v("title")), "why": why});
        if waits {
            it["relocated"]["waits"] = json!(true);
        }
        it["to_thread"] = json!(to);
        it["to_project"] = project;
    }
    if me && truthy(&extra["marks"]) {
        it["marks"] = extra["marks"].clone(); // 결과 위에 찍은 곳: 둘레 사진과 함께 그린다
    }
    if truthy(&extra["amends"]) {
        it["amends"] = extra["amends"].clone(); // 이 말로 바꾼 앞 일
        it["amended"] = extra["amended"].clone();
    } else if let Some(job) = (!me).then(|| told_change(r, tl)).flatten() {
        it["amends"] = json!(job);
    }
    if extra["note"] == true {
        it["note"] = json!(true); // 답이 아니라 있었던 일을 알리는 흐린 줄
    }
    if truthy(&extra["link_memo"]["id"]) {
        it["link_memo"] = extra["link_memo"].clone();
    }
    if me {
        s.put_attached(&mut it, r);
    } else {
        answered(&mut it, r, extra);
    }
    it
}

/// 답에 딸린 것: 끝내지 못했는지, 답 아래에 띄울 파일, 카드에 끼울 사진(result::dress 가 끼운다).
pub(super) fn answered(it: &mut Value, r: &Row, extra: &Value) {
    if r.b("failed") {
        it["failed"] = json!(true);
    }
    if truthy(&extra["rich"]) {
        it[rich::FOUND] = extra["rich"].clone();
    }
    let media = media(extra);
    if !media.is_empty() {
        it["media"] = json!(media);
    }
}

/// 표시 없이 글로만 적어 둔 옛 줄이 바꾼 앞 일: 적힌 일, 이름이 같은 일, 이 스레드에 하나뿐인 일(이어 하며 이름이 바뀌기도 한다).
fn told_change(r: &Row, tl: &Timeline) -> Option<i64> {
    let name = OLD_CHANGE.captures(r.s("text"))?.get(1)?.as_str().to_string();
    if let Some(job) = r.v("extra")["job"].as_i64() {
        return Some(job);
    }
    let jobs: Vec<&Row> = tl.rows.iter().filter(|r| r.s("kind") == "job").filter_map(|r| tl.jobs.get(&r.i("ref"))).filter(|j| visible(j)).collect();
    let only = || jobs.first().filter(|_| jobs.len() == 1);
    jobs.iter().rev().find(|j| j.s("title") == name).or_else(only).map(|j| j.i("id"))
}

/// 답 아래에 띄운 파일. 찾아 준 답이면 찾은 것 가운데 그림과 영상, 소리.
fn media(extra: &Value) -> Vec<Value> {
    if let Some(m) = extra["media"].as_array() {
        let mut all = m.clone();
        pics::for_talk(&mut all);
        return all;
    }
    let found = extra["find"]["items"].as_array().into_iter().flatten();
    let seen = found.filter(|i| ["image", "video", "audio"].contains(&st(&i["kind"])) && st(&i["url"]).starts_with("/found/"));
    seen.take(6)
        .map(|i| {
            let mut one = [json!({"kind": i["kind"], "url": i["url"], "thumb": i["thumb"], "name": i["name"]})];
            pics::for_talk(&mut one);
            let [mut one] = one;
            let what = if one["kind"] == "image" { &one["title"] } else { &i["name"] };
            let under = [st(what), st(&i["where"])].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · ");
            one["caption"] = json!(head(&under, 60));
            one
        })
        .collect()
}

fn job(s: &Store, j: &Row, runs: &[Row]) -> Value {
    let rep = report(j);
    let summary = if truthy(&rep["head"]) { st(&rep["head"]) } else { j.s("summary") };
    let it = json!({
        "kind": "job", "id": j.i("id"), "title": j.s("title"), "status": j.s("status"), "at": j.v("created"),
        "summary": summary, "steps": who::run_steps(j, runs),
    });
    let mut it = handed::of_job(s, j).on(it, "ask", "ask_parts");
    who::fill(&mut it, &who::meta(j));
    let plan = who::plan_steps(s, j);
    if !plan.is_empty() {
        it["plan"] = json!(plan);
    }
    let done = process(j, 20);
    if let Some(now) = doing(j).filter(|_| ["running", "planning"].contains(&j.s("status"))) {
        it["now"] = json!(now);
    }
    if !done.is_empty() {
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
        let gone = handed::gone(s, &it, t.i("id"));
        out.push(it);
        out.extend(gone);
    }
    out.extend(add);
    out
}

/// 사람이 고르거나 허락한 물음. 저절로 허용된 것은 뺀다.
fn answers(s: &Store, page: &Page, jobs: &[&Row]) -> Vec<Value> {
    let family = page.family(jobs);
    let by_person =
        |a: &Row| a.s("note") != before::TOLD && !a.s("note").contains("자동") && !a.s("note").contains("안전선") && a.f("decided") - a.f("created") >= 1.5;
    let sql = format!("SELECT * FROM asks WHERE +status IN ('allowed','denied') AND job_id IN ({}) ORDER BY id", marks(family.len()));
    let asks = if family.is_empty() { vec![] } else { s.q(&sql, rusqlite::params_from_iter(&family)) };
    let mut out: Vec<Value> = asks.iter().filter(|a| by_person(a)).map(answer).collect();
    out.extend(crate::choice::lines(s, &family));
    for j in jobs {
        let Some(rec) = page.drafts.get(&j.i("id")).filter(|r| truthy(&r["picked"]) && truthy(&r["picked_at"])) else { continue };
        let (q, name, pick) = if rec["choices"].as_array().is_some_and(|keys| keys.len() > 1) {
            let Some(chosen) = crate::drafts::chosen(rec) else { continue };
            (chosen.what, chosen.name.clone(), chosen.name)
        } else {
            // 예전 판에는 이름 없이 고른 번호만 남아 있기도 하다.
            let k = rec["picked"].as_str().map(String::from).unwrap_or_else(|| rec["picked"].to_string());
            let name = if k.chars().count() == 1 || k.chars().all(|c| c.is_ascii_digit()) { format!("{k}안") } else { k };
            (crate::drafts::PICK_TITLE.to_string(), name.clone(), format!("{name} 할게요"))
        };
        let mut answer = json!({"kind": "answer", "t": format!("{q} · {name}"), "q": q, "pick": pick, "chose": name, "at": num(&rec["picked_at"]), "ref": format!("job:{}", j.i("id"))});
        if let Some(card) = crate::drafts::choice_card(j.i("id"), rec) {
            answer["draft_choice"] = card;
        }
        out.push(answer);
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
        let pick = if yes { crate::ship::please(&format!("{q} {}", a.s("what"))) } else { "나중에 할게요".into() };
        (q, pick, t)
    } else {
        let asked = if a.s("kind") == START { before::asking(a.s("frm")).0 } else { or(&more["say"], a.s("title")) };
        let q = plain(&asked, Some(28));
        let pick = if yes { or(&more["yes_label"], "해도 돼요") } else { or(&more["no_label"], "하지 마세요") };
        let t = format!("{q} · {pick}");
        (q, pick, t)
    };
    json!({"kind": "answer", "t": t, "q": q, "pick": pick, "at": a.f("decided"), "ref": format!("ask:{}", a.i("id"))})
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::memory_store;

    #[test]
    fn draft_answers_keep_each_topic_in_the_room_and_thread() {
        let s = memory_store();
        s.x("INSERT INTO threads(id,title,state,created,updated) VALUES(1,'시안','open',100,120)", []);
        s.x("INSERT INTO thread_items(thread,kind,ref,at) VALUES(1,'job',7,100)", []);
        s.x("INSERT INTO jobs(id,title,raw,status,created) VALUES(7,'시안','','done',100)", []);
        let j = s.job(7).unwrap();
        let room = || super::super::told::picked(&s, &[&j]);
        let thread = || answers(&s, &Page::detail(&s, 1), &[&j]);
        let mut rec = json!({"items":[
            {"key":"A","group":"잠금 화면","name":"가운데"},{"key":"B","group":"잠금 화면","name":"왼쪽"},
            {"key":"C","group":"모아보기","name":"날짜순"},{"key":"D","group":"모아보기","name":"제목순"}
        ],"choices":["B"]});
        s.set("drafts:7", rec.clone());
        assert!(room().is_empty() && thread().is_empty());
        rec["picked_at"] = json!(120);
        rec["picked"] = json!("D");
        rec["choices"] = json!(["B", "D"]);
        s.set("drafts:7", rec);
        let (r, t) = (room(), thread());
        assert_eq!(r[0]["what"], "주제마다 시안을 하나씩 골랐어요");
        assert_eq!(r[0]["pick"], "잠금 화면 · 왼쪽, 모아보기 · 제목순");
        assert_eq!(t[0]["q"], r[0]["what"]);
        assert_eq!(t[0]["chose"], r[0]["pick"]);
        assert!(t[0].get("draft_choice").is_none());
        assert!(r[0].get("draft_choice").is_none());
        s.set("drafts:7", json!({"items":[{"key":"A","name":"왼쪽"},{"key":"B","name":"오른쪽"}],"picked":"A","picked_at":135}));
        assert_eq!(room()[0]["what"], "시안 2개 가운데 하나를 골라 주세요");
        assert_eq!(thread()[0]["chose"], "A안");
        assert_eq!(thread()[0]["draft_choice"], json!({"title":"1번 왼쪽"}));
        assert_eq!(room()[0]["draft_choice"], thread()[0]["draft_choice"]);
        s.set("drafts:7", json!({"items":[{"key":"X","name":"포스터형"},{"key":"M","name":"정보형"}],"picked":"M","picked_at":146}));
        assert_eq!(thread()[0]["draft_choice"]["title"], "2번 정보형");
        s.set("drafts:7", json!({"items":[{"key":"A","name":"아직"}],"picked":"A"}));
        assert!(thread().is_empty() && room().is_empty());
    }

    #[test]
    fn my_words_come_before_the_job_they_made() {
        let s = memory_store();
        s.x("INSERT INTO threads(id,title,state,created,updated) VALUES(1,'표','open',100,120)", []);
        s.x("INSERT INTO jobs(id,title,raw,status,created) VALUES(7,'표 그리기','매출을 달마다 표로 그린다','done',101),(8,'혼자 생긴 일','','done',90)", []);
        let then = json!({"then": {"jobs": [{"id": 7}]}}).to_string();
        s.x("INSERT INTO talk(id,role,text,at,done,extra) VALUES(10,'me','표로 그려 줘',100,1,NULL),(11,'hub','표로 그려 볼게요.',100,1,?)", [then]);
        s.x("INSERT INTO thread_items(thread,kind,ref,at) VALUES(1,'job',7,101),(1,'job',8,90),(1,'talk',10,110),(1,'talk',11,110)", []);
        let got = items(&s, &Page::detail(&s, 1), 1);
        let line: Vec<_> = got.iter().map(|i| (st(&i["kind"]), i["id"].as_i64().unwrap())).collect();
        assert_eq!(line, [("job", 8), ("talk", 10), ("talk", 11), ("job", 7)]);
        assert_eq!(got[3]["ask"], "", "맡긴 말이 바로 위에 있으면 또 적지 않는다");
    }
}
