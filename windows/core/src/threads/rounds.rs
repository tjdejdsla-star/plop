//! 일의 차례(server/talkreply.py, timeline_read.py History): 처음 맡김 + 끝난 뒤 이어 시킨 것마다 진행 줄 하나.
use super::flow;
use super::page::{kv_many, marks, select};
use super::text::{doing, plain, rx};
use super::who;
use crate::models;
use crate::state::ROUNDS;
use crate::store::{Row, Store};
use crate::util::*;
use crate::work::hold::Hold;
use serde_json::{json, Map, Value};
use std::collections::HashMap;

const ROUND_NOTE: &str = "결과를 놓고 한 대화에서 이어서 시켰어요";
const KEEP_JOBS: usize = 300;
/// 차례의 말에서 남기는 글자 수
const KEPT: usize = 600;
const KEEP_ROUNDS: usize = 20;

rx!(PLACE_TAG, r"\s*\(프로젝트:\s*[^)\n]{1,40}\)\s*$");
rx!(LEAD_NO, r"^\s*(?:플롭|plop|Plop|PLOP)\s*[-#]?\s*\d+\s*[:·]?\s*");
rx!(SENTENCE_END, r"[.!?]\s|\n");

/// 차례 하나. end 가 없으면 아직 하는 중이다.
#[derive(Clone, Debug, Default)]
pub struct Round {
    pub i: usize,
    pub start: f64,
    pub end: Option<f64>,
    /// 이 차례에 마지막으로 보탠 말의 때. 보탠 말이 없으면 start
    said: f64,
    pub text: String,
    /// 사람이 한 말이나 누른 시안 단추인가(아니면 plop 이 이어 하며 쓴 지시문)
    pub mine: bool,
    title: String,
    pub(super) sum: String,
}

/// 여러 일의 끝난 때와 돌린 기록을 한 번에 읽은 것.
#[derive(Default)]
pub struct History {
    records: Value,
    pub done: HashMap<i64, Vec<Row>>,
    runs: HashMap<i64, Vec<Row>>,
}

impl History {
    pub fn read(s: &Store, jobs: &[&Row]) -> History {
        let ids: Vec<i64> = jobs.iter().map(|j| j.i("id")).collect();
        let mut h = History { records: s.get(ROUNDS), ..History::default() };
        for r in select(s, "SELECT job_id,id,at,summary,path,fresh FROM done WHERE job_id IN ({ids}) ORDER BY job_id,at,id", &ids) {
            h.done.entry(r.i("job_id")).or_default().push(r);
        }
        let sql = "SELECT job_id,started,engine,model,kind FROM runs WHERE job_id IN ({ids}) AND kind!='gate' AND started IS NOT NULL ORDER BY job_id,started,id DESC";
        for r in select(s, sql, &ids) {
            h.runs.entry(r.i("job_id")).or_default().push(r);
        }
        h
    }

    /// 끝난 뒤 이어 시킨 것이 적혀 있는 일인가.
    pub fn kept(&self, job: i64) -> bool {
        truthy(&self.records[job.to_string()])
    }

    /// 그 차례에 AI 가 실제로 돌기 시작한 때부터 잰 초.
    pub fn took(&self, job: i64, start: f64, end: f64) -> i64 {
        let first = self.runs.get(&job).and_then(|r| r.iter().map(|r| r.f("started")).find(|at| *at >= start - 1.0)).filter(|at| *at <= end);
        ((end - first.unwrap_or(start)) as i64).max(0)
    }

    /// 그 차례에 일한 AI.
    fn worker(&self, job: i64, start: f64, end: f64) -> Option<&Row> {
        let work = |r: &&Row| ["work", "followup", "review", "mission"].contains(&r.s("kind")) && (start - 1.0..=end).contains(&r.f("started"));
        self.runs.get(&job)?.iter().rev().find(work)
    }

    /// 오래된 것부터 차례들. 앞 차례가 끝나기 전에 덧붙인 말은 같은 차례다.
    pub fn rounds(&self, j: &Row) -> Vec<Round> {
        let id = j.i("id");
        let ends = self.done.get(&id).map(Vec::as_slice).unwrap_or(&[]);
        let end_in = |from: f64, to: f64| ends.iter().find(|r| (from..to).contains(&r.f("at")));
        let mut out: Vec<Round> = vec![];
        for mut r in self.starts(j) {
            if let Some(prev) = out.last_mut() {
                let Some(e) = end_in(prev.start, r.start) else {
                    if r.mine {
                        prev.said = r.start; // 멈춘 일에 이어 시켰다. 진행 줄은 그 말 뒤로 온다
                    }
                    continue;
                };
                (prev.end, prev.sum) = (Some(e.f("at")), e.s("summary").into());
            }
            r.i = out.len() + 1;
            out.push(r);
        }
        if !["queued", "planning", "running", "waiting"].contains(&j.s("status")) {
            if let Some((last, e)) = out.last_mut().and_then(|l| end_in(l.start, f64::INFINITY).map(|e| (l, e))) {
                (last.end, last.sum) = (Some(e.f("at")), e.s("summary").into());
            }
        }
        out
    }

    fn starts(&self, j: &Row) -> Vec<Round> {
        let mut out = vec![Round { start: j.f("created"), said: j.f("created"), ..Round::default() }];
        for r in self.records[j.i("id").to_string()].as_array().into_iter().flatten().filter(|r| truthy(&r["at"])) {
            let button = crate::drafts::pressed(st(&r["text"])); // 단추로 시킨 것도 사람이 시킨 것이다
            let mine = button.is_some() || r["mine"] == true; // 표시가 없는 옛 차례는 plop 이 쓴 지시문이다
            let text = button.unwrap_or_else(|| st(&r["text"]).into());
            let at = num(&r["at"]);
            out.push(Round { start: at, said: at, text, title: st(&r["title"]).into(), mine, ..Round::default() });
        }
        let notes = j.json("notes");
        for n in notes.as_array().into_iter().flatten().filter(|n| st(&n["t"]).starts_with(ROUND_NOTE)) {
            // 기록을 두기 전에 이어 시킨 것은 진행 기록에서 찾는다
            let at = num(&n["at"]);
            if at > 0.0 && !out.iter().any(|r| (r.start - at).abs() < 30.0) {
                let text = st(&n["t"]).split_once(':').map_or(st(&n["t"]), |(_, t)| t).trim();
                out.push(Round { start: at, said: at, text: text.into(), ..Round::default() });
            }
        }
        out.sort_by(|a, b| a.start.total_cmp(&b.start));
        out
    }
}

/// 끝난 일에 이어 시킨 차례를 {일: [{at, text, title}]} 로 적는다. 이름은 그 말의 앞부분.
/// 이번 차례에 사람이 화면에서 적어 보낸 말. plop 이 지은 지시문이면 빈 글. 기록은 잘려 있어 잘렸을 수 있는 마지막 낱말은 뺀다.
pub fn typed(s: &Store, j: &Row) -> String {
    let all = s.get(ROUNDS);
    let Some(r) = all[j.i("id").to_string()].as_array().and_then(|l| l.last()).filter(|r| r["mine"] == true) else { return String::new() };
    let text = st(&r["text"]);
    if !j.s("followup").contains(text.trim()) {
        return String::new();
    }
    if text.chars().count() < KEPT { text } else { text.rsplit_once(char::is_whitespace).map_or("", |x| x.0) }.into()
}

pub fn add_round(s: &Store, job: i64, text: &str, mine: bool) {
    let start = now();
    let marks = crate::result::shots::at_turn(s, job, start);
    let _g = s.lock();
    let mut all = match s.get(ROUNDS) {
        Value::Object(m) => m,
        _ => Map::new(),
    };
    let list = all.entry(job.to_string()).or_insert(json!([]));
    if let Some(list) = list.as_array_mut() {
        let mut round = json!({"at": start, "text": head(text, KEPT), "title": short_title(text), "mine": mine});
        if let Some(prior) = list.last_mut().and_then(Value::as_object_mut) {
            prior.remove("shots");
        }
        if let Some(marks) = marks {
            round["shots"] = marks;
        }
        list.push(round);
        let from = list.len().saturating_sub(KEEP_ROUNDS);
        list.drain(..from);
    }
    if all.len() > KEEP_JOBS {
        let newest = |v: &Value| v.as_array().and_then(|a| a.last()).map_or(0.0, |r| num(&r["at"]));
        let oldest = all.iter().min_by(|a, b| newest(a.1).total_cmp(&newest(b.1))).map(|(k, _)| k.clone());
        if let Some(k) = oldest {
            all.shift_remove(&k);
        }
    }
    s.set(ROUNDS, Value::Object(all));
}

/// 맡긴 말에서 진행 줄 이름을 뽑는다: 첫 문장의 앞부분.
pub fn short_title(text: &str) -> String {
    let t = text.split("\n\n[").next().unwrap_or("").trim();
    let t = PLACE_TAG.replace(t, "");
    let t = LEAD_NO.replace(&t, "");
    let t = SENTENCE_END.split(t.trim()).next().unwrap_or("");
    plain(t.trim_end_matches([' ', '.']), Some(26))
}

/// 진행 줄과 그 줄이 놓일 때.
pub struct Step {
    pub start: f64,
    end: Option<f64>,
    said: f64,
    pub item: Value,
}

pub fn steps(s: &Store, h: &History, j: &Row) -> Vec<Step> {
    let title = flow::title(j);
    let rounds = h.rounds(j);
    let n = rounds.len();
    rounds.iter().filter_map(|r| step(s, h, j, r, r.i == n, &title).map(|item| Step { start: r.start, end: r.end, said: r.said, item })).collect()
}

/// 차례의 이름: 첫 차례는 일 이름, 뒤는 그 차례에 시킨 말.
pub fn name(r: &Round, title: &str) -> String {
    if r.i == 1 {
        return title.into();
    }
    let short = if r.title.is_empty() { short_title(&r.text) } else { r.title.clone() };
    if let Some(choice) = super::text::choice_title(&short) {
        choice.into()
    } else if short.is_empty() {
        title.into()
    } else {
        short
    }
}

fn step(s: &Store, h: &History, j: &Row, r: &Round, last: bool, title: &str) -> Option<Value> {
    let id = j.i("id");
    let mut out = json!({"kind": "step", "t": name(r, title), "job": id, "round": r.i, "born": j.f("created")});
    let (state, at) = match (r.end, j.s("status")) {
        (Some(end), _) => {
            out["took"] = json!(h.took(id, r.start, end));
            if !r.sum.is_empty() && !last {
                out["sum"] = json!(plain(r.sum.split(" · ").next().unwrap_or(""), Some(90)));
            }
            ("d", end)
        }
        (None, _) if !last => return None,
        (None, "running" | "planning") => {
            if let Some(now) = doing(j) {
                out["now"] = json!(now);
            }
            ("r", if r.i == 1 { j.of("started").unwrap_or(r.start) } else { r.start })
        }
        (None, "failed") => {
            out["failed"] = json!(true);
            ("d", j.of("finished").unwrap_or(r.start))
        }
        (None, "canceled") if j.b("summary") || j.b("path") => ("d", j.of("finished").unwrap_or(r.start)),
        (None, "queued") => {
            if let Some(h) = Hold::of(j) {
                out["now"] = json!(h.say(false));
            }
            ("w", r.start)
        }
        (None, "waiting") => ("m", r.start),
        _ => return None,
    };
    out["s"] = json!(state);
    out["at"] = json!(at);
    who_did(h, j, r, last, &mut out);
    if state != "d" {
        let plan = who::plan_steps(s, j);
        if !plan.is_empty() {
            out["plan"] = json!(plan);
        }
    }
    Some(out)
}

fn who_did(h: &History, j: &Row, r: &Round, last: bool, out: &mut Value) {
    let ai = models::family(j.s("engine"), j.s("model"));
    if ai != "tool" {
        out["ai"] = json!(ai);
    }
    if last {
        who::annotate(out, j, true);
        who::fill(out, &who::meta(j));
    } else if let Some(run) = h.worker(j.i("id"), r.start, r.end.unwrap_or(f64::INFINITY)) {
        let mut one = Row::default();
        one.set("engine", run.v("engine").clone());
        one.set("model", run.v("model").clone());
        who::annotate(out, &one, true);
        who::fill(out, &who::meta(&one));
    }
}

fn at_of(it: &Value) -> Option<f64> {
    it["at"].as_f64()
}

fn is_reply(it: &Value) -> bool {
    it["kind"] == "talk" && it["who"] != "me"
}

/// 진행 줄을 그 차례를 맡긴 자리 뒤에 끼운다. 첫 차례는 일 카드 뒤, 이어 시킨 차례는 그때까지의 마지막 말 뒤.
/// 하는 중에 바꾸거나 보탠 말이 있으면 그 말 뒤로 온다. 결과가 그것을 부탁한 말보다 위에 있으면 헷갈린다.
pub fn place(base: Vec<Value>, mut steps: Vec<Step>) -> Vec<Value> {
    steps.sort_by(|a, b| a.start.total_cmp(&b.start));
    let mut after: HashMap<usize, Vec<Value>> = HashMap::new();
    let mut tail = vec![];
    let mut ended: HashMap<i64, f64> = HashMap::new(); // 일 → 앞 차례가 끝난 때
    for st in steps {
        let job = int(&st.item["job"]);
        let told = after_told(&base, &st, ended.get(&job).copied());
        let more = (st.said > st.start).then(|| after_time(&base, st.said)).flatten();
        let own = || (st.item["round"] == 1).then(|| after_card(&base, &st)).flatten();
        ended.extend(st.end.map(|end| (job, end)));
        match told.max(more).or_else(own).or_else(|| after_time(&base, st.start)) {
            Some(i) => after.entry(i).or_default().push(st.item),
            None => tail.push(st.item),
        }
    }
    let mut out = vec![];
    for (i, it) in base.into_iter().enumerate() {
        out.push(it);
        out.extend(after.remove(&i).unwrap_or_default());
    }
    out.extend(tail);
    out
}

/// 대화 줄의 extra 에 적는, 이 말이 앞 일을 바꿨다는 표시. 그 일의 진행 줄과 결과가 이 말 아래로 온다.
pub fn changed(job: i64) -> Value {
    json!({"amends": job, "amended": now()})
}

/// 이 차례를 바꾼 마지막 말에 한 답의 자리. 앞 차례가 끝난 뒤부터 이 차례가 끝날 때까지 바꾼 것이 이 차례의 것이다.
fn after_told(base: &[Value], st: &Step, before: Option<f64>) -> Option<usize> {
    let changed = |it: &Value| it["amended"].as_f64().or(at_of(it)).unwrap_or(0.0);
    let here = |at: f64| before.is_none_or(|b| at > b) && st.end.is_none_or(|e| at <= e);
    base.iter().rposition(|it| it["amends"].is_i64() && it["amends"] == st.item["job"] && here(changed(it)))
}

/// 일 카드의 자리. 그 일을 맡긴 내 말이 카드 뒤에 있으면 그 말과 답 뒤.
fn after_card(base: &[Value], st: &Step) -> Option<usize> {
    let norm = |t: &str| head(&PLACE_TAG.replace(t.split("\n\n[").next().unwrap_or(""), "").split_whitespace().collect::<String>(), 200);
    let idx = base.iter().position(|it| it["kind"] == "job" && it["id"] == st.item["job"])?;
    let (ask, at) = (norm(st_of(&base[idx], "ask")), at_of(&base[idx]).unwrap_or(st.start));
    let mine = |it: &Value| {
        let near = at_of(it).is_some_and(|a| (at - 180.0..=at + 5.0).contains(&a));
        it["kind"] == "talk" && it["who"] == "me" && (near || (!ask.is_empty() && norm(st_of(it, "text")) == ask))
    };
    let own = base.iter().enumerate().filter(|(_, it)| mine(it)).min_by(|a, b| {
        let gap = |it: &Value| (at_of(it).unwrap_or(0.0) - at).abs();
        gap(a.1).total_cmp(&gap(b.1))
    });
    let Some((mut i, said)) = own.filter(|(i, _)| *i > idx) else { return Some(idx) };
    let said_at = at_of(said).unwrap_or(at);
    while base.get(i + 1).is_some_and(|n| is_reply(n) && (at_of(n).unwrap_or(0.0) - said_at).abs() <= 5.0) {
        i += 1;
    }
    Some(i)
}

fn after_time(base: &[Value], start: f64) -> Option<usize> {
    let mut i = base.iter().rposition(|it| at_of(it).is_some_and(|a| a <= start + 2.0))?;
    while base.get(i + 1).is_some_and(|n| is_reply(n) && at_of(n).unwrap_or(0.0) <= start + 2.0) {
        i += 1;
    }
    Some(i)
}

fn st_of<'a>(v: &'a Value, k: &str) -> &'a str {
    st(&v[k])
}

/// 여러 일의 kv 를 한 번에(열쇠 앞부분 + 번호).
pub fn kv_of(s: &Store, prefix: &str, ids: impl Iterator<Item = i64>) -> HashMap<String, Value> {
    kv_many(s, &ids.map(|i| format!("{prefix}{i}")).collect::<Vec<_>>())
}

/// 일과 그 일의 미션이 돌린 기록.
pub fn family_runs(s: &Store, job: i64, since: f64, until: f64) -> Vec<Row> {
    let mut ids = vec![job];
    ids.extend(s.q("SELECT id FROM jobs WHERE parent=?", [job]).iter().map(|r| r.i("id")));
    let sql = format!("SELECT * FROM runs WHERE job_id IN ({}) AND finished>{since} AND finished<={} ORDER BY id", marks(ids.len()), until + 5.0);
    s.q(&sql, rusqlite::params_from_iter(&ids))
}

/// 실제로 돈 시간(초)을 모두 더한 것.
pub fn spent_sec(runs: &[Row]) -> f64 {
    let one = |r: &Row| if r.f("duration_ms") > 0.0 { r.f("duration_ms") / 1000.0 } else { (r.f("finished") - r.f("started")).max(0.0) };
    runs.iter().map(one).sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::memory_store;

    fn job(s: &Store, status: &str) -> Row {
        let id = s.ins("INSERT INTO jobs(title,status,created,plan,notes) VALUES('표 만들기',?,100,'[]','[]')", [status]);
        s.job(id).unwrap()
    }

    #[test]
    fn each_followup_is_its_own_round() {
        let s = memory_store();
        let j = job(&s, "running");
        let id = j.i("id");
        s.x("INSERT INTO done(job_id,title,at,summary) VALUES(?,'표',200,'만들었어요')", [id]);
        s.set(ROUNDS, json!({id.to_string(): [{"at": 300.0, "text": "색을 바꿔 줘. 파랑으로"}]}));
        let h = History::read(&s, &[&j]);
        let r = h.rounds(&j);
        assert_eq!(r.iter().map(|r| (r.i, r.end)).collect::<Vec<_>>(), [(1, Some(200.0)), (2, None)]);
        let steps = steps(&s, &h, &j);
        assert_eq!((&steps[0].item["s"], &steps[0].item["sum"]), (&json!("d"), &json!("만들었어요")));
        assert_eq!((&steps[1].item["s"], &steps[1].item["t"]), (&json!("r"), &json!("색을 바꿔 줘")));
    }

    #[test]
    fn a_stored_choice_round_does_not_show_the_prompt() {
        let s = memory_store();
        let j = job(&s, "running");
        let id = j.i("id");
        s.x("INSERT INTO done(job_id,title,at,summary) VALUES(?,'표',200,'만들었어요')", [id]);
        let text = "작업 중에 물었던 '어떤 색으로 할까요?'에 사용자가 '파랑'을 골랐어요.";
        s.set(ROUNDS, json!({id.to_string(): [{"at": 300.0, "text": text, "title": short_title(text)}]}));
        let line = steps(&s, &History::read(&s, &[&j]), &j);
        assert_eq!(line[1].item["t"], "답에 맞춰 이어 하기");
    }

    #[test]
    fn a_job_that_waits_has_a_line_too() {
        let s = memory_store();
        for (status, want) in [("queued", "w"), ("waiting", "m")] {
            let j = job(&s, status);
            let line = steps(&s, &History::read(&s, &[&j]), &j);
            assert_eq!(line.iter().map(|x| &x.item["s"]).collect::<Vec<_>>(), [want], "{status}");
        }
    }

    #[test]
    fn a_word_added_before_the_end_stays_in_the_round() {
        let s = memory_store();
        let j = job(&s, "running");
        s.set(ROUNDS, json!({j.i("id").to_string(): [{"at": 150.0, "text": "하나 더"}]}));
        assert_eq!(History::read(&s, &[&j]).rounds(&j).len(), 1);
    }

    fn line(round: i64, start: f64, end: Option<f64>) -> Step {
        Step { start, end, said: start, item: json!({"kind": "step", "round": round, "job": 1}) }
    }

    fn rounds_in(base: &[Value], steps: Vec<Step>) -> Vec<Option<i64>> {
        place(base.to_vec(), steps).iter().map(|it| it["round"].as_i64()).collect()
    }

    #[test]
    fn progress_sits_under_the_words_that_asked_for_it() {
        let base = vec![
            json!({"kind": "job", "id": 1, "at": 10.0, "ask": "표 만들어 줘"}),
            json!({"kind": "talk", "id": 5, "who": "me", "at": 10.0, "text": "표 만들어 줘"}),
            json!({"kind": "talk", "id": 6, "who": "plop", "at": 10.1, "text": "만들게요"}),
            json!({"kind": "talk", "id": 7, "who": "me", "at": 50.0, "text": "색은?"}),
        ];
        let out = place(base, vec![line(1, 10.0, None)]);
        assert_eq!(out[3]["kind"], "step");
    }

    #[test]
    fn progress_goes_under_the_words_that_changed_it_on_the_way() {
        let base = vec![
            json!({"kind": "talk", "id": 5, "who": "me", "at": 10.0, "text": "표 만들어 줘"}),
            json!({"kind": "talk", "id": 6, "who": "plop", "at": 10.1, "text": "만들게요"}),
            json!({"kind": "talk", "id": 7, "who": "me", "at": 50.0, "text": "두 줄로 줄여 줘"}),
            json!({"kind": "talk", "id": 8, "who": "plop", "at": 50.1, "text": "두 줄로 줄일게요", "amends": 1}),
            json!({"kind": "talk", "id": 9, "who": "me", "at": 60.0, "text": "고마워"}),
        ];
        let kinds = |steps| rounds_in(&base, steps);
        assert_eq!(kinds(vec![line(1, 10.0, None)]), [None, None, None, None, Some(1), None]);
        assert_eq!(kinds(vec![line(1, 10.0, Some(40.0)), line(2, 45.0, None)]), [None, None, Some(1), None, None, Some(2), None], "그때 하던 차례만 옮긴다");
        assert_eq!(
            kinds(vec![line(1, 10.0, Some(55.0)), line(2, 70.0, None)]),
            [None, None, None, None, Some(1), None, Some(2)],
            "뒤에 또 이어 시켜도 그 자리다"
        );
        assert_eq!(kinds(vec![line(1, 55.0, None)])[4], Some(1), "그 뒤에 시작한 차례도 그 말 다음이다");
    }

    #[test]
    fn only_the_last_change_moves_the_line_and_a_late_one_belongs_to_the_next_round() {
        let words = |at: f64, amended: f64| json!({"kind": "talk", "who": "plop", "at": at, "text": "네", "amends": 1, "amended": amended});
        let base = [json!({"kind": "job", "id": 1, "at": 10.0}), words(20.0, 21.0), words(30.0, 31.0), words(50.0, 56.0)];
        assert_eq!(rounds_in(&base, vec![line(1, 10.0, None)]), [None, None, None, None, Some(1)]);
        // 말하는 사이에 앞 차례가 끝났으면 그 말은 다음 차례를 시킨 것이다
        assert_eq!(rounds_in(&base, vec![line(1, 10.0, Some(52.0)), line(2, 55.0, None)]), [None, None, None, Some(1), None, Some(2)]);
    }

    #[test]
    fn a_stopped_job_goes_on_under_the_words_that_sent_it_on() {
        let s = memory_store();
        let j = job(&s, "queued");
        let id = j.i("id");
        s.x("INSERT INTO done(job_id,title,at,summary) VALUES(?,'표',200,'만들었어요')", [id]);
        let asked = |at: f64, mine: bool| json!({"at": at, "text": "색을 바꿔 줘", "mine": mine});
        let base = [
            json!({"kind": "job", "id": id, "at": 100.0}),
            json!({"kind": "talk", "who": "me", "at": 300.0}),
            json!({"kind": "talk", "who": "me", "at": 400.0}),
        ];
        let after = |mine: bool| {
            s.set(ROUNDS, json!({id.to_string(): [asked(300.0, true), asked(400.0, mine)]}));
            rounds_in(&base, steps(&s, &History::read(&s, &[&j]), &j))
        };
        assert_eq!(after(true), [None, Some(1), None, None, Some(2)]);
        assert_eq!(after(false), [None, Some(1), None, Some(2), None], "plop 이 스스로 이어 하는 것은 자리를 옮기지 않는다");
    }

    #[test]
    fn rounds_keep_what_was_asked() {
        let s = memory_store();
        add_round(&s, 3, "plop #12: 글씨를 키워 줘. 많이 (프로젝트: 여행)", true);
        assert_eq!(s.get(ROUNDS)["3"][0]["title"], "글씨를 키워 줘");
    }
}
