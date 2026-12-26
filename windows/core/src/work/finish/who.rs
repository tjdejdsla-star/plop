//! 완주의 확인을 맡을 AI 고르기와, 대화에 남겨 둘 몫(server/finish.py 의 eyes·over·others·find_more).
use super::book::Shared;
use super::words;
use crate::app::A;
use crate::engines::{self, cage, Req, Role, E};
use crate::route;
use crate::store::Row;
use crate::usage;
use crate::util::*;
use crate::work::choose::{choose, soonest, Choice};
use crate::work::hold::Why;
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::time::Duration;

/// 기준은 하신 말씀까지 이만큼
const MOST: usize = 8;
/// 대화에 남겨 두는 몫(%). 확인과 고치기는 여기까지 오면 다른 AI 로 하거나 쉰다
const FIVE: f64 = 20.0;
const WEEK: f64 = 10.0;
const FIND: Duration = Duration::from_secs(150);

/// 결과를 직접 해 볼 AI 들.
pub struct Eyes {
    /// 부를 차례. 앞의 AI 가 못 보면 다음 AI 가 본다
    pub order: VecDeque<Choice>,
    /// 아무도 없으면 할 수 있게 되는 때와 까닭
    pub wake: Option<f64>,
    pub why: Why,
}

/// 이 일을 완주로 맡을 만한 AI 를 고르는 차례대로. skip 은 뺄 AI.
fn strong(app: &A, ask: &Row, mut skip: Vec<String>) -> Vec<Choice> {
    let mut out = vec![];
    while let Ok(c) = choose(app, ask, &skip) {
        skip.push(c.pick.engine.clone());
        if route::finishes(&c.pick.model) {
            out.push(c);
        }
    }
    out
}

/// 만든 AI(maker 는 그 종류)와 다른 회사가 먼저고, 이 판을 덜 본 AI 가 먼저다. 모자라면 만든 AI 의 새 대화가 맡는다.
/// saw 는 이 판을 이미 본 대화들, pushed 는 대화에 남겨 두던 몫도 쓰나.
pub fn eyes(app: &A, j: &Row, maker: &str, saw: &[String], pushed: bool) -> Eyes {
    let mut ask = j.clone();
    ask.set("kind", "review");
    ["followup", "want"].iter().for_each(|k| ask.set(k, Value::Null));
    let mut rows = strong(app, &ask, vec![]);
    if rows.iter().any(|c| cage::holds(c.engine.kind())) {
        rows.retain(|c| cage::holds(c.engine.kind())); // 가둔 채 직접 돌려 볼 수 있는 AI 먼저
    }
    let full: Vec<f64> = rows.iter().filter_map(|c| over(app, &c.engine)).collect();
    let why = if rows.is_empty() { Why::Eyes } else { Why::Share };
    rows.retain(|c| pushed || over(app, &c.engine).is_none());
    let times = |c: &Choice| saw.iter().filter(|w| w.split(':').next() == Some(&c.pick.engine)).count();
    rows.sort_by_key(|c| (c.engine.kind() == maker, times(c)));
    let want = route::Want::of_job(app, &ask);
    let wake = || full.into_iter().min_by(f64::total_cmp).or_else(|| route::asleep(app, &want)).or_else(|| soonest(app, &want).map(|s| s.1));
    let wake = if rows.is_empty() { wake() } else { None };
    let turns = if rows.len() == 1 { 3 } else { 2 };
    Eyes { order: std::iter::repeat_n(rows, turns).flatten().collect(), wake, why }
}

/// 확인과 고치기가 대화에 남겨 둘 몫까지 왔으면 그 한도가 새로 차는 때.
pub fn over(app: &A, e: &E) -> Option<f64> {
    let full = |w: &Value, keep: f64| Some(num(&w["reset"])).filter(|at| *at > now() && num(&w["pct"]) >= 100.0 - keep);
    if e.kind() == "claude_code" {
        let of = |kind: &str, keep: f64| full(&usage::limit(app, kind, e.name()), keep);
        return [of("five", FIVE), of("week", WEEK)].into_iter().flatten().max_by(f64::total_cmp);
    }
    let told = usage::told(app, e.name());
    let own = told["windows"].as_array().into_iter().flatten().filter(|w| !truthy(&w["group"]));
    own.filter_map(|w| full(w, WEEK)).max_by(f64::total_cmp)
}

/// 지금 이어받을 수 있는 다른 AI. 사용자가 AI 를 골랐으면 바꾸지 않는다.
pub fn others(app: &A, j: &Row, mine: &str) -> Vec<Choice> {
    if j.b("want") {
        return vec![];
    }
    let mut ask = j.clone();
    ["session_id", "followup"].iter().for_each(|k| ask.set(k, Value::Null));
    strong(app, &ask, vec![mine.into()])
}

/// 하신 말씀에서 빠진 기준과 끝낼 때를 다른 AI 가 찾는다. 못 찾거나 못 물었으면 있는 기준으로 한다. 기록의 more 줄에 적을 것을 돌려준다.
pub fn find_more(app: &A, b: &Shared, j: &Row, maker: &str) -> Value {
    let (room, says, ask, first) = {
        let b = b.lock();
        let room = MOST.saturating_sub(b.t.crits.len());
        let own = if j.b("parent") { j.os("body") } else { None };
        let said = format!("{}\n\n{}", j.s("title"), own.unwrap_or(j.s("raw")));
        let put = [("words", said.as_str()), ("crits", &words::crits(&b, None, false)), ("n", &room.to_string()), ("now", &fmt("%Y-%m-%d %H:%M", now()))];
        (room, b.t.says, words::say("more", &put), b.new_key(0).parse::<usize>().unwrap_or(1))
    };
    let mut out = json!({"add": [], "text": {}, "until": null, "says": says});
    if room == 0 {
        return out;
    }
    let shape = json!({"type": "object", "properties": {
        "add": {"type": "array", "items": {"type": "object", "properties": {"text": {"type": "string"}, "kind": {"type": "string", "enum": ["eye", "human"]}}, "required": ["text", "kind"]}},
        "until": {"type": ["string", "null"]}}, "required": ["add", "until"]});
    let got = eyes(app, j, maker, &[], true).order.into_iter().take(2).find_map(|c| {
        let model = route::with_effort(&c.engine, &route::eased(app, &c.engine, &c.pick.model)?.0, "medium");
        let req = Req {
            model,
            effort: "medium".into(),
            schema: Some(shape.clone()),
            limit: FIND,
            light: true,
            job: Some(j.i("id")),
            ..Req::new(Role::Plan, ask.as_str())
        };
        engines::quiet(app, c.engine.as_ref(), &req).data
    });
    let Some(got) = got else { return out };
    let texts = got["add"].as_array().into_iter().flatten().map(|x| (head(&one_line(st(&x["text"])), 180), x["kind"] == "human"));
    for (i, (text, human)) in texts.filter(|(t, _)| t.chars().count() >= 4).take(room).enumerate() {
        let k = (first + i).to_string();
        out["add"].as_array_mut().unwrap().push(json!([k, if human { "human" } else { "eye" }]));
        out["text"][k] = json!(text);
    }
    out["until"] = json!(crate::schedule::when::at(st(&got["until"])).filter(|at| *at > now() + 60.0));
    out
}
