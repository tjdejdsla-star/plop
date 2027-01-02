//! 큰 일은 시작하기 전에 계획을 다른 AI 와 한 번 함께 본다(server/worker.py 의 _council_run·_plan_council).
//! 그동안 같은 글의 다른 일은 먼저 시작하고, 함께 보지 못하면 처음 계획 그대로 시작한다.
use super::lane::Lane;
use super::{named, plan};
use crate::engines::{self, Req, Role, E};
use crate::prelude::*;
use crate::work::{self, missions};
use crate::{prompts, route};
use parking_lot::Mutex;
use regex::Regex;
use std::collections::{BTreeSet, HashMap};
use std::sync::LazyLock;
use std::time::Duration;

/// 한꺼번에 함께 보는 계획의 수
const MOST: usize = 4;
/// 읽고 고쳐 적는 데 주는 시간(초)
const LIMIT: i64 = 150;
/// 함께 보며 고칠 수 있는 칸. 원문과 분류는 처음 계획 그대로다
const PARTS: [&str; 9] = ["title", "body", "plan", "size", "need", "level", "uses", "missions", "checks"];

static ASKED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(같이|함께)\s*논의|서로\s*검토|교차\s*(검토|확인)|다른\s*AI\s*(도|가|한테|에게)?\s*(한\s*번\s*)?(더\s*)?(검토|확인)").unwrap()
});

/// 계획과 결과를 다른 AI 에게 보일 일이고, 볼 만한 AI 가 둘은 있나.
pub(super) fn wanted(app: &A, it: &Value, said: &str) -> bool {
    let able = || {
        engines::chain(app, Role::Work, None)
            .iter()
            .filter(|(e, m)| route::level(e, m) >= work::BIG)
            .map(|(e, _)| e.name().to_string())
            .collect::<BTreeSet<_>>()
    };
    matters(&conf::get()["route"], it, said) && able().len() >= 2
}

/// 큰 일, 위험하거나 어렵거나 손맛이 중요한 일, 함께 봐 달라고 한 일(설정 route.council). 아끼는 중이면 큰 일만.
fn matters(route: &Value, it: &Value, said: &str) -> bool {
    let careful = it["risk"] == "high" || it["risk"] == true || it["level"] == "hard" || it["feel"] == true;
    match st(&route["council"]) {
        "off" => false,
        "always" => true,
        _ => ASKED.is_match(said) || it["size"] == "heavy" || careful && route["save"] != "save",
    }
}

/// 받은 글과 그 가운데 이 일의 몫. 글 전체만 보이면 따로 나눈 일을 빠진 것으로 알고 이 계획에 더한다.
pub(super) struct Share {
    pub text: String,
    pub own: String,
    /// 같은 글에서 따로 맡긴 일들
    pub others: Vec<String>,
}

impl Share {
    pub(super) fn show(&self) -> String {
        let same = |a: &str, b: &str| a.split_whitespace().eq(b.split_whitespace());
        if self.others.is_empty() && same(&self.own, &self.text) {
            return self.text.clone();
        }
        let others: String = self.others.iter().map(|o| format!("\n- {}", one_line(o))).collect();
        let others = if others.is_empty() { others } else { format!("\n\n[이 글에서 이미 따로 맡긴 일 - 이 계획에 넣지 않는다]{others}") };
        format!(
            "{}\n\n[이 계획이 맡은 몫]\n{}{others}\n\n(계획에는 맡은 몫만 담는다. 글의 나머지는 사정과 조건을 읽는 데만 쓰고, 거기 든 다른 부탁은 빠진 것으로 보지 않는다. \
             제목, 지시문, 미션, 통과 기준에 다른 부탁이 섞여 있으면 뺀다.)",
            self.text, self.own
        )
    }
}

/// 함께 볼 계획 하나.
pub(super) struct Talk {
    pub it: Value,
    pub share: Share,
    /// 미션으로 나눠도 되나
    pub split: bool,
    /// 계획을 세운 AI 와 모델
    pub planner: (E, String),
}

/// 함께 보는 중인 일들. 아직 시작하지 않은 것은 Some.
#[derive(Default)]
pub struct Council {
    lane: Lane,
    open: Mutex<HashMap<i64, Option<Talk>>>,
}

pub(super) fn put(app: &A, job: i64, talk: Talk) {
    app.of::<Council>().open.lock().insert(job, Some(talk));
}

/// 함께 볼 계획이면 보기 시작한다. 다 보면 스스로 줄에 선다.
pub(super) fn begin(app: &A, job: i64) -> bool {
    let council = app.of::<Council>();
    let Some(talk) = council.open.lock().get_mut(&job).map(Option::take) else { return false };
    if let Some(talk) = talk {
        app.store.note_quiet(job, "다른 AI와 계획을 함께 검토하는 중");
        let end = End { app: app.clone(), job };
        council.lane.push("계획 함께 보기", MOST, move || talk.hold(&end.app, job));
    }
    true
}

/// 계획을 함께 보는 일이 있는 스레드와 그 일의 자리. 뒤에 온 일이 앞질러 시작하지 않게 한다.
pub fn threads(app: &A) -> HashMap<i64, f64> {
    let jobs: Vec<i64> = app.of::<Council>().open.lock().keys().copied().collect();
    let mut out = HashMap::new();
    for j in jobs.iter().filter_map(|id| app.store.job(*id)).filter(|j| j.s("status") == "planning") {
        if let Some(t) = crate::threads::of(&app.store, "job", j.i("id")) {
            let pos = out.entry(t).or_insert(j.f("pos"));
            *pos = pos.min(j.f("pos"));
        }
    }
    out
}

/// 보다가 잘못되어도 일은 줄에 선다.
struct End {
    app: A,
    job: i64,
}

impl Drop for End {
    fn drop(&mut self) {
        if let Some(j) = self.app.store.job(self.job) {
            plan::stand(&self.app, &j);
        }
        self.app.of::<Council>().open.lock().remove(&self.job);
        self.app.store.changed();
        work::kick(&self.app);
    }
}

impl Talk {
    fn hold(self, app: &A, id: i64) {
        let s = &app.store;
        let still = || s.job(id).filter(|j| j.s("status") == "planning");
        let Some(j) = still() else { return };
        let (it, seen) = self.look(app, &j);
        // 그사이 고친 글이 이긴다. 뒤에 덧붙은 말은 고친 계획에도 남긴다
        let who = self.planner.0.label();
        let wrote = plan::fields(app, &who, &self.it);
        let Some(tail) = still().and_then(|n| Some(n.s("body").strip_prefix(st(&wrote["body"]))?.to_string())) else { return };
        let mut f = plan::fields(app, &who, &it);
        f["body"] = json!(format!("{}{tail}", st(&f["body"])));
        for same in ["raw", "cat", "topic"] {
            f.as_object_mut().map(|f| f.remove(same));
        }
        s.update_job_quiet(id, f);
        plan::shape(app, id, &it, self.split, true);
        if !tail.is_empty() {
            missions::add_words(app, id, &tail);
        }
        s.update_job_quiet(id, json!({"council": {"plan": seen}}));
        let (by, changes) = (st(&seen["by"]), st(&seen["changes"]));
        if !by.is_empty() {
            let what = if changes.is_empty() { " (변경 없음).".into() } else { format!(": {changes}") };
            s.note_quiet(id, &format!("{} 계획을 함께 봤어요{what}", route::words::ga(by)));
        } else if let Some(why) = seen["skipped"].as_str() {
            s.note_quiet(id, why);
        }
    }

    /// 다른 AI 가 본 계획과, 누가 무엇을 고쳤는지. 답이 이상하면 처음 계획 그대로.
    fn look(&self, app: &A, j: &Row) -> (Value, Value) {
        let asked = ASKED.is_match(&self.share.text);
        let Some(c) = work::second(app, j, self.planner.0.name(), asked) else {
            return (self.it.clone(), json!({"skipped": "함께 볼 다른 큰 AI 가 없어서 계획은 혼자 세웠어요."}));
        };
        let other = Seat { app, ai: &c.engine, model: &c.pick.model, effort: if asked { "high" } else { "medium" } };
        let apart = (conf::get()["route"]["council_style"] == "both").then(|| self.apart(&other)).flatten();
        let mut seen = json!({"by": c.pick.label});
        if apart.is_some() {
            seen["style"] = json!("both");
        }
        let Some((new, changes)) = apart.or_else(|| self.check(&other)) else { return (self.it.clone(), Value::Null) };
        seen["changes"] = json!(head(changes.trim(), 300));
        (self.merge(&new), seen)
    }

    fn parts(&self, of: &Value) -> Value {
        PARTS.iter().filter(|k| !of[**k].is_null()).map(|k| (k.to_string(), of[*k].clone())).collect::<Map<_, _>>().into()
    }

    /// 계획을 보여 주고 고칠 곳을 고치게 한다.
    fn check(&self, other: &Seat) -> Option<(Value, String)> {
        let ask = prompts::read("council_plan.md").replace("{planner}", &self.planner.0.label());
        other.ask(&ask.replace("{plan}", &pretty(&self.parts(&self.it))).replace("{text}", &self.share.show()))
    }

    /// 계획을 보지 않고 따로 세우게 한 뒤, 처음 세운 AI 가 둘을 합친다.
    fn apart(&self, other: &Seat) -> Option<(Value, String)> {
        let mine = self.parts(&self.it);
        let keys = mine.as_object()?.keys().cloned().collect::<Vec<_>>().join(", ");
        let (theirs, _) = other.ask(&prompts::read("council_solo.md").replace("{keys}", &keys).replace("{text}", &self.share.show()))?;
        let (ai, model) = &self.planner;
        let ask = prompts::read("council_merge.md").replace("{a_name}", &ai.label()).replace("{b_name}", &other.ai.label());
        let ask = ask.replace("{a}", &pretty(&mine)).replace("{b}", &pretty(&self.parts(&theirs))).replace("{text}", &self.share.show());
        Seat { ai, model, ..*other }.ask(&ask)
    }

    /// 고친 칸만 옮긴다. 사람이 정한 AI 를 빠뜨렸으면 걸음은 처음 나눈 대로.
    fn merge(&self, new: &Value) -> Value {
        let mut out = self.it.clone();
        for k in PARTS.iter().filter(|k| !new[**k].is_null()) {
            out[*k] = new[*k].clone();
        }
        if out["checks"].as_array().is_none_or(Vec::is_empty) {
            out["checks"] = self.it["checks"].clone();
        }
        let who = |v: &Value| v["missions"].as_array().into_iter().flatten().filter_map(|m| m["who"].as_str().map(String::from)).collect::<BTreeSet<_>>();
        named::mark(std::slice::from_mut(&mut out), &self.share.text);
        if who(&out) != who(&self.it) {
            out["missions"] = self.it["missions"].clone();
        }
        out
    }
}

fn pretty(v: &Value) -> String {
    serde_json::to_string_pretty(v).unwrap_or_default()
}

/// 물어볼 AI.
#[derive(Clone, Copy)]
struct Seat<'a> {
    app: &'a A,
    ai: &'a E,
    model: &'a str,
    effort: &'a str,
}

impl Seat<'_> {
    /// → (계획, 무엇을 고쳤나). 제목이 없는 계획은 쓰지 않는다.
    fn ask(&self, prompt: &str) -> Option<(Value, String)> {
        let object = json!({"type": "object"});
        let limit = int(&conf::get()["timeouts"]["plan"]).max(LIMIT) as u64;
        let req = Req {
            model: self.model.into(),
            effort: self.effort.into(),
            schema: Some(json!({"type": "object", "properties": {"item": object, "changes": {"type": "string"}}, "required": ["item"]})),
            limit: Duration::from_secs(limit),
            ..Req::new(Role::Plan, prompt)
        };
        let out = engines::quiet(self.app, self.ai.as_ref(), &req);
        if !out.ok() {
            note!("계획 함께 보기를 {} 가 못 했어요: {}", self.ai.name(), head(&one_line(&out.why), 200));
            return None;
        }
        let said = out.data?;
        (!st(&said["item"]["title"]).trim().is_empty()).then(|| (said["item"].clone(), st(&said["changes"]).to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_work_that_matters_is_looked_at_together() {
        let m = |route: Value, it: Value, said: &str| matters(&route, &it, said);
        let (none, big, hard) = (json!({}), json!({"size": "heavy"}), json!({"level": "hard"}));
        assert!(m(none.clone(), big.clone(), "") && m(none.clone(), hard.clone(), "") && m(none.clone(), json!({"feel": true}), ""));
        assert!(!m(none.clone(), json!({"size": "light", "level": "normal"}), "표 만들어 줘"));
        assert!(m(none.clone(), none.clone(), "다른 AI도 한 번 더 검토해 줘") && m(none.clone(), none.clone(), "둘이 함께 논의해서 정해"));
        assert!(!m(json!({}), none, "친구랑 함께 볼 영화"));
        let save = json!({"save": "save"});
        assert!(m(save.clone(), big.clone(), "") && !m(save, hard, ""), "아끼는 중이면 큰 일만");
        assert!(!m(json!({"council": "off"}), big, "서로 검토해") && m(json!({"council": "always"}), json!({}), ""));
    }
}
