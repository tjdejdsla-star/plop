//! 받은 글을 AI 가 일 단위로 나누면 그대로 고쳐 줄에 세운다(server/worker.py _plan, _plan_one).
//! 카드는 규칙으로 나눠 이미 올렸다. AI 가 없거나 답이 이상하면 그 카드 그대로 줄에 선다.
use super::amend::{self, Amend, Order};
use super::{council, hand, named, plan_ask, route_line, tasks, Talks, ATT_MARK};
use crate::engines::{self, Req, Role, E};
use crate::prelude::*;
use crate::store::NewJob;
use crate::work::before;
use crate::work::missions;
use crate::work::trial;
use crate::{own, route, rules, threads, work};
use regex::Regex;
use std::sync::LazyLock;
use std::time::Duration;

/// 한꺼번에 나누는 글의 수.
const MOST: usize = 2;
const ITEMS: usize = 8;

/// 나누기 줄에 세운다. here 는 보고 있던 자리.
pub(super) fn queue(app: &A, entry: i64, here: Value) {
    let a = app.clone();
    app.of::<Talks>().plan.push("나누기", MOST, move || {
        // 나누다 잘못되어도 올린 일은 줄에 선다
        let _end = LineUp { app: &a, entry, here: &here };
        // 시험에서는 진짜 AI 를 부르지 않는다
        let list = if cfg!(test) { vec![] } else { route::small(&a, Role::Plan) };
        run(&a, entry, list);
    });
}

struct LineUp<'a> {
    app: &'a A,
    entry: i64,
    here: &'a Value,
}

impl Drop for LineUp<'_> {
    fn drop(&mut self) {
        line_up(self.app, self.entry, self.here);
    }
}

/// 켜질 때: 나누던 중에 꺼진 글은 규칙으로 나눈 그대로 줄에 세운다.
pub(super) fn recover(app: &A) {
    for r in app.store.q("SELECT DISTINCT IFNULL(entry_id,0) e FROM jobs WHERE status='planning'", []) {
        line_up(app, r.i("e"), &json!({}));
    }
}

fn planning(s: &Store, entry: i64) -> Vec<i64> {
    s.q("SELECT id FROM jobs WHERE IFNULL(entry_id,0)=? AND status='planning' ORDER BY pos, id", [entry]).iter().map(|r| r.i("id")).collect()
}

/// 나누기가 끝난 일들을 스레드에 넣고 줄에 세운다.
pub(super) fn line_up(app: &A, entry: i64, here: &Value) {
    let s = &app.store;
    let ids = planning(s, entry);
    for id in &ids {
        let Some(j) = s.job(*id) else { continue };
        let thread = seat(s, &j, here);
        attach_talk(s, *id, thread);
        if !council::begin(app, *id) {
            stand(app, &j);
        }
    }
    s.changed();
    if !ids.is_empty() {
        work::kick(app);
    }
}

/// 나누기를 마친 일을 줄에 세운다. 자리를 잡는 사이에 그만둔 일은 그만둔 채로 둔다.
pub(super) fn stand(app: &A, j: &Row) {
    let id = j.i("id");
    let body = j.os("body").unwrap_or(j.s("raw"));
    let next = if j.s("kind") == "project" {
        // 미션을 거느린 일은 스스로 돌지 않는다. 미션이 도는 동안 "하는 중"이다
        json!({"status": "running", "step": 2, "body": body, "started": now()})
    } else {
        tasks::prepick(app, id);
        json!({"status": "queued", "step": 1, "body": body})
    };
    app.store.update_job_if(id, "planning", next);
}

/// 앞 일을 바로잡은 말이라 그 일의 스레드로 이미 들어갔다. 줄에 세울 때 다시 옮기지 않는다.
pub(super) fn keep_seat(s: &Store, job: i64, thread: i64) {
    s.set(&format!("plan_place:{job}"), json!({"seat": thread}));
}

/// 일이 들어갈 스레드: 보고 있던 자리, 나누는 AI 가 이어진다고 적은 줄, 아니면 새 줄.
fn seat(s: &Store, j: &Row, here: &Value) -> i64 {
    let id = j.i("id");
    let key = format!("plan_place:{id}");
    let given = s.get(&key);
    s.del(&key);
    if let Some(t) = given["seat"].as_i64() {
        return t;
    }
    let mut at = here.clone();
    if at["thread"].is_null() {
        let line = given["line"].as_i64().or_else(|| st(&given["line"]).trim_start_matches('#').parse().ok());
        let open = line.and_then(|n| s.one("SELECT project FROM threads WHERE id=? AND state='open'", [n]));
        let topic = j.os("topic").and_then(|t| threads::project(s, t, false));
        if open.is_some_and(|t| topic.is_none() || t.os("project") == topic.as_deref()) {
            at = json!({"thread": line});
        }
    }
    let new = at["thread"].is_null();
    let thread = threads::place(s, id, &at);
    let title = head(&one_line(st(&given["line_title"])), 40);
    let new = new || here["new"] == "opened";
    if new && !title.is_empty() {
        s.x("UPDATE threads SET title=? WHERE id=?", (title, thread));
    }
    thread
}

/// 이 일을 맡겼다고 적은 대화 줄을 그 일의 스레드에 붙인다. 답 자리였으면 내 말도 함께.
pub(super) fn attach_talk(s: &Store, job: i64, thread: i64) {
    let Some(line) = route_line::line_of(s, job) else { return };
    if threads::of(s, "talk", line).is_some() {
        return;
    }
    let ex = s.talk_extra(line);
    if let Some(me) = ex["reply_to"].as_i64().filter(|_| truthy(&ex["ack"])) {
        threads::attach(s, "talk", me, thread);
    }
    threads::attach(s, "talk", line, thread);
}

/// 나누는 AI 에게 읽히지 않고 적힌 그대로 일 하나로 두는 글: 바깥에서 온 신호(남이 쓴 글이 AI 를 시켜 일을 늘리거나 고쳐 적지 못하게)와
/// 내 기능이 만드는 법까지 적어 맡긴 글.
const AS_WRITTEN: [&str; 2] = ["signal", "addon"];

/// 차례대로 물어보고, 쓸 만한 답이 오면 카드를 그대로 고친다.
pub(super) fn run(app: &A, entry: i64, list: Vec<(E, String)>) {
    let s = &app.store;
    let Some(e) = s.entry(entry) else { return };
    let cards = planning(s, entry);
    if cards.is_empty() || AS_WRITTEN.contains(&e.s("src")) {
        return;
    }
    for id in &cards {
        s.note_quiet(*id, "계획을 세우는 중");
    }
    s.changed();
    let words = |ids: &[i64]| ids.iter().filter_map(|id| s.job(*id)).map(|j| j.s("raw").to_string()).collect::<Vec<_>>();
    let said = words(&cards);
    for (eng, model) in list {
        let got = ask(app, &e, &eng, &model);
        if planning(s, entry) != cards || words(&cards) != said {
            return; // 나누는 사이에 사람이 거두거나 글을 고쳤다
        }
        if let Some((items, earlier)) = got {
            return Plan { app, entry: &e, cards, earlier, who: eng.label(), planner: (eng, model) }.apply(items);
        }
    }
}

/// 받은 글을 대화가 읽는 동안, 나눌 AI 를 미리 켜 둔다. 넘길 일이 나오면 켜지기를 기다리지 않는다.
pub(super) fn ready(app: &A) {
    if let Some((e, model)) = route::small(app, Role::Plan).first() {
        e.ready(app, &order(model, ""));
    }
}

/// 나누는 물음의 주문서.
fn order(model: &str, prompt: &str) -> Req {
    Req {
        model: model.into(),
        effort: "low".into(),
        schema: Some(json!({"type": "object", "properties": {"items": {"type": "array", "items": {"type": "object"}}}, "required": ["items"]})),
        limit: Duration::from_secs(int(&conf::get()["timeouts"]["plan"]).max(20) as u64),
        light: true,
        ..Req::new(Role::Plan, prompt)
    }
}

/// AI 하나에게 물어본다 → (일들, 이 글이 가리킬 수 있는 앞 일). 못 쓸 답이면 None.
fn ask(app: &A, entry: &Row, e: &E, model: &str) -> Option<(Vec<Value>, Vec<i64>)> {
    let (prompt, earlier) = plan_ask::build(&app.store, entry);
    let out = engines::quiet(app, e.as_ref(), &order(model, &prompt));
    if !out.ok() {
        note!("나누기를 {} 가 못 했어요: {}", e.name(), head(&one_line(&out.why), 200));
        return None;
    }
    let items = out.data?["items"].as_array()?.iter().filter(|i| !st(&i["title"]).trim().is_empty()).take(ITEMS).cloned().collect::<Vec<_>>();
    (!items.is_empty()).then_some((items, earlier))
}

/// 나눈 답을 카드에 옮기는 데 쓰는 것.
struct Plan<'a> {
    app: &'a A,
    entry: &'a Row,
    /// 이 글로 이미 올린 카드
    cards: Vec<i64>,
    earlier: Vec<i64>,
    /// 나눈 AI 의 이름
    who: String,
    planner: (E, String),
}

impl Plan<'_> {
    fn apply(self, mut items: Vec<Value>) {
        let s = &self.app.store;
        let said = self.entry.s("text").split(ATT_MARK).next().unwrap_or("");
        named::mark(&mut items, said);
        let own = own::on(s);
        // 메모의 버튼으로 맡긴 것은 plop 이야기여도 해 볼 일이다. 의견으로 옮기면 눌러도 아무것도 오지 않는다
        let pressed = said.contains("\n[참고 메모 ");
        let (notes, items): (Vec<Value>, Vec<Value>) = items.into_iter().partition(|i| i["feedback"] == true && !own && !pressed);
        // 첨부가 붙은 글이면 사람이 할 일도 첨부를 읽어야 하므로 일로 둔다
        let files = self.entry.s("text").contains(ATT_MARK);
        let (mine, items): (Vec<Value>, Vec<Value>) = items.into_iter().partition(|i| i["mine"] == true && !files);
        self.feedback(&notes, items.is_empty() && mine.is_empty());
        if !mine.is_empty() {
            let says: Vec<String> = mine.iter().map(|i| hand::keep(self.app, words(i))).collect();
            s.add_talk("hub", &says.join("\n"), true, json!({}));
        }
        let first = self.cards.first().and_then(|id| s.job(*id)).unwrap_or_default();
        let picks = named::owners(&items, first.os("want"), named::named(rules::strip_tag(said).0).as_deref());
        let ids: Vec<i64> =
            items.iter().zip(&picks).enumerate().map(|(n, (it, who))| self.card(self.cards.get(n).copied(), it, who.as_deref(), &first)).collect();
        let why = match (notes.is_empty(), mine.is_empty()) {
            (false, _) => "plop 피드백으로 옮겼어요.",
            (_, false) => "확인할 것으로 옮겼어요.",
            _ => "다른 일과 합쳐졌어요.",
        };
        for id in self.cards.iter().skip(items.len()) {
            s.update_job_quiet(*id, json!({"status": "canceled", "error": why}));
        }
        for (id, it) in ids.iter().zip(&items) {
            self.relate(*id, it);
        }
    }

    /// 앞 일을 바꾸는 말이면 앞 일을 고치고, 급하면 줄을 옮기고, 큰 일이면 미션으로 나눈다.
    fn relate(&self, id: i64, it: &Value) {
        let s = &self.app.store;
        let old = it["amends"].as_i64().filter(|n| self.earlier.contains(n));
        if let Some(old) = old {
            let j = s.job(id).unwrap_or_default();
            let text = format!("{}\n(원문: {})", j.s("body"), j.s("raw"));
            let yes = |k: &str| it[k] == true;
            amend::apply(self.app, &Amend { old, new: id, text, same: yes("same"), correct: yes("correct"), redo: yes("redo") });
        }
        let alone = s.job(id).is_some_and(|j| j.s("status") == "planning");
        if let Some(to) = Order::read(&it["order"], &self.earlier) {
            // 앞 일에 합쳐졌으면 합쳐진 그 일을 옮긴다
            let who = if alone { Some(id) } else { old };
            if let Some(who) = who {
                amend::reorder(self.app, who, to, &head(&one_line(st(&it["order_why"])), 120));
            }
        }
        if alone && old.is_none() {
            // plop 고치기는 나누면 같은 곳을 함께 고치게 된다. 한 AI 가 한 번에 한다
            let own = s.job(id).is_some_and(|j| j.b("want") || work::finish::on(&j) || own::marked(&j));
            let split = !own && self.splits(it);
            if !own && council::wanted(self.app, it, self.said()) {
                let talk = council::Talk { it: it.clone(), text: self.said().into(), split, planner: self.planner.clone() };
                return council::put(self.app, id, talk);
            }
            shape(self.app, id, it, split, false);
        }
    }

    /// 사람이 쓴 글. 첨부의 목록은 뺀다.
    fn said(&self) -> &str {
        self.entry.s("text").split(ATT_MARK).next().unwrap_or("")
    }

    /// 미션으로 나눠도 되는 일인가(설정 route.missions).
    fn splits(&self, it: &Value) -> bool {
        static SPLIT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"나눠서\s*(해|진행|처리|맡)|미션으로|여러\s*AI").unwrap());
        let c = conf::get();
        let how = st(&c["route"]["missions"]);
        how != "off" && (it["size"] == "heavy" || how == "always" || SPLIT.is_match(self.said()) || named::by_step(it))
    }

    /// plop 을 고쳐 달라는 말은 AI 가 손대지 않고 모아 둔다.
    fn feedback(&self, notes: &[Value], alone: bool) {
        if notes.is_empty() {
            return;
        }
        let s = &self.app.store;
        for (i, n) in notes.iter().enumerate() {
            let mut text = words(n).to_string();
            if alone && i + 1 == notes.len() {
                text.push_str(self.entry.s("text").split_once(ATT_MARK).map(|(_, a)| format!("{ATT_MARK}{a}")).unwrap_or_default().as_str());
            }
            s.add_feedback(&text, self.entry.s("src"));
        }
        let titles: Vec<String> = notes.iter().map(|n| format!("「{}」", head(st(&n["title"]).trim(), 40))).collect();
        s.add_talk("hub", &format!("{}\n{}", titles.join("\n"), hand::FEEDBACK), true, json!({}));
    }

    /// 일 하나를 카드에 적는다. 카드가 모자라면 새로 만든다.
    fn card(&self, id: Option<i64>, it: &Value, who: Option<&str>, first: &Row) -> i64 {
        let s = &self.app.store;
        let mut f = fields(self.app, &self.who, it);
        f["want"] = json!(who);
        let id = id.unwrap_or_else(|| {
            let id = s.add_job(NewJob {
                entry: Some(self.entry.i("id")),
                raw: st(&f["raw"]).into(),
                title: st(&f["title"]).into(),
                cat: st(&f["cat"]).into(),
                plan: f["plan"].clone(),
                ..Default::default()
            });
            if let Some(effort) = first.os("effort") {
                s.update_job_quiet(id, json!({"effort": effort}));
            }
            for kept in ["reqperm:job", "folder:job", "site:job"] {
                let v = s.get(&format!("{kept}:{}", first.i("id")));
                if !v.is_null() {
                    s.set(&format!("{kept}:{id}"), v);
                }
            }
            id
        });
        // 완주는 여러 안을 달라는 말이 없으면 하나를 끝까지 다듬는다
        let drafts = if s.job(id).is_some_and(|j| work::finish::on(&j)) { json!(0) } else { it["drafts"].clone() };
        crate::drafts::plan(s, id, &format!("{}\n{}", st(&f["raw"]), st(&f["title"])), &drafts);
        let fix = own::on(s) && (it["feedback"] == true || s.job(id).is_some_and(|j| own::marked(&j)));
        s.update_job_quiet(id, f);
        if fix {
            own::mark(s, id);
        }
        let place: Map<String, Value> =
            ["line", "line_title", "topic_about"].iter().filter(|k| truthy(&it[**k]) && it[**k] != "null").map(|k| (k.to_string(), it[*k].clone())).collect();
        if !place.is_empty() {
            s.set(&format!("plan_place:{id}"), Value::Object(place));
        }
        id
    }
}

/// 통과 기준을 적고, 시작해도 되는지 물을 것은 묻고, 미션으로 나눈다.
pub(super) fn shape(app: &A, id: i64, it: &Value, split: bool, review: bool) {
    let list = if split { missions::read(&it["missions"]) } else { vec![] };
    trial::plan(&app.store, id, it);
    before::ask(app, id, it, &list, review);
    if !list.is_empty() || review {
        missions::split(app, id, &list, review);
    }
}

/// 나누는 AI 가 적은 것을 jobs 의 칸으로.
pub(super) fn fields(app: &A, who: &str, it: &Value) -> Value {
    let raw = words(it);
    let one = |k: &str, of: &[&str]| Some(st(&it[k])).filter(|v| of.contains(v)).map(String::from);
    let steps: Vec<String> = it["plan"].as_array().into_iter().flatten().map(|p| head(st(p).trim(), 30)).filter(|p| !p.is_empty()).take(4).collect();
    let plan = if steps.len() >= 2 { json!(steps.iter().map(|t| json!({"t": t, "who": who, "s": "w"})).collect::<Vec<_>>()) } else { rules::default_plan(who) };
    let cat = Some(st(&it["cat"])).filter(|c| rules::cat_names().iter().any(|n| n == c)).map(String::from).unwrap_or_else(|| rules::cat(raw));
    let topic = topic(&app.store, st(&it["topic"]));
    let body = Some(st(&it["body"]).trim()).filter(|b| !b.is_empty()).unwrap_or(raw);
    json!({
        "raw": raw, "title": head(st(&it["title"]).trim(), 40), "cat": cat, "body": body, "plan": plan,
        "size": one("size", &["light", "heavy"]), "need": one("need", &NEEDS), "lvl": one("level", &["easy", "normal", "hard"]),
        "uses": uses(it), "topic": topic,
    })
}

/// 일의 종류(server/route.py NEEDS).
const NEEDS: [&str; 8] = ["research", "longread", "media", "code", "write", "files", "think", "simple"];

/// 받은 글에서 그 일을 말한 부분.
fn words(it: &Value) -> &str {
    Some(st(&it["raw"]).trim()).filter(|r| !r.is_empty()).unwrap_or(st(&it["title"]).trim())
}

/// 꼭 필요한 것(web·see·hear·long·hands)에 손맛(feel)·위험(risk) 표시를 덧붙인다.
fn uses(it: &Value) -> Option<String> {
    let asked = it["uses"].as_array().into_iter().flatten().map(st).filter(|u| ["web", "see", "hear", "long", "hands"].contains(u));
    let more = [("feel", it["feel"] == true), ("risk", it["risk"] == true || it["risk"] == "high")];
    let all: Vec<&str> = asked.chain(more.iter().filter(|(_, on)| *on).map(|(k, _)| *k)).collect();
    (!all.is_empty()).then(|| all.join(","))
}

/// 프로젝트 이름. 이미 있는 것이면 그 이름으로 맞춘다.
fn topic(s: &Store, name: &str) -> Option<String> {
    let name = one_line(name.trim_matches(['"', '\'', ' ']));
    if name.is_empty() || ["null", "none", "없음"].contains(&name.to_lowercase().as_str()) {
        return None;
    }
    threads::project(s, &name, false).or(Some(head(&name, 40)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_job_needs_is_kept_short() {
        assert_eq!(uses(&json!({"uses": ["web", "x", "see"], "risk": "high"})).as_deref(), Some("web,see,risk"));
        assert_eq!(uses(&json!({"uses": null})), None);
        assert_eq!(words(&json!({"raw": " ", "title": "표지"})), "표지");
    }

    #[test]
    fn a_job_stopped_while_it_is_being_lined_up_stays_stopped() {
        let app = engines::test_app();
        let read = |id| app.store.job(id).unwrap();
        for (kind, lined) in [("job", "queued"), ("project", "running")] {
            let new = || read(app.store.add_job(NewJob { title: "표지".into(), kind: Some(kind.into()), status: "planning".into(), ..Default::default() }));
            let (kept, dropped) = (new(), new());
            assert!(work::cancel(app, dropped.i("id")));
            stand(app, &kept);
            stand(app, &dropped);
            assert_eq!((read(kept.i("id")).s("status"), read(dropped.i("id")).s("status")), (lined, "canceled"));
        }
    }
}
