//! 말 하나를 일(들)로 올린다(server/worker.py _capture_tasks). 바로 목록에 보이게 하고, 다듬는 것은 나누는 AI(plan)가 이어서 한다.
use super::ATT_MARK;
use crate::engines::Role;
use crate::permissions::levels;
use crate::prelude::*;
use crate::store::NewJob;
use crate::{agents, engines, own, route, rules, threads, work};

/// 일이 나온 말.
pub(super) struct From<'a> {
    /// 받은 글 전체(프로젝트 표시와 첨부까지)
    pub text: String,
    pub src: &'a str,
    pub want: Option<&'a str>,
    pub here: &'a Value,
    /// pieces 가 받은 글을 자른 것이 아니라, 대화 AI 가 앞 대화까지 읽고 풀어 쓴 줄들인가
    pub handed: bool,
}

impl From<'_> {
    /// 이 말에 고른 것.
    pub fn once(&self) -> work::Once<'_> {
        work::Once {
            want: self.want,
            effort: self.here["effort"].as_str(),
            level: levels::picked(&self.here["perm"]),
            by_job: truthy(&self.here["capped"]),
            ..Default::default()
        }
    }
}

/// 올린 일들. 대화 줄까지 다 적은 뒤 부른 쪽이 plan::queue 로 나누기에 세운다(먼저 세우면 나누기가 그 줄을 못 찾는다).
pub(super) struct Added {
    pub entry: i64,
    /// 화면에 줄 조각 [{id, raw, title, cat, pick?}]
    pub parts: Vec<Value>,
}

pub(super) fn add(app: &A, from: &From, pieces: &[String]) -> Added {
    let s = &app.store;
    let sense = from.handed.then(|| pieces.join("\n").replace(own::TAG, ""));
    let found = (!from.text.contains(ATT_MARK)).then(|| threads::find::recent::attach(&from.text)).flatten();
    let (pictures, found) = found.unzip();
    let entry = s.add_entry(&(from.text.clone() + pictures.as_deref().unwrap_or("")), from.src, sense.as_deref());
    if truthy(&from.here["capped"]) {
        s.set(&format!("reqcap:entry:{entry}"), true);
    }
    agents::shape::keep(s, entry, &from.here["shape"]);
    let who = engines::chain(app, Role::Work, from.want).first().map(|(e, _)| e.label()).unwrap_or("AI".into());
    let topic = place_name(s, from.here);
    let mut jobs = vec![];
    let parts = pieces
        .iter()
        .map(|raw| {
            let (raw, fix) = raw.strip_prefix(own::TAG).map_or((raw.as_str(), false), |r| (r, true));
            let id = s.add_job(NewJob {
                entry: Some(entry),
                raw: raw.into(),
                title: rules::tidy(raw),
                cat: rules::cat(raw),
                plan: rules::default_plan(&who),
                want: from.want.map(String::from),
                ..Default::default()
            });
            s.note_quiet(id, "요청 접수 · 바로 준비 중");
            if let Some(say) = &found {
                s.note_quiet(id, say);
            }
            if let Some(t) = from.here["thread"].as_i64() {
                threads::attach(s, "job", id, t);
            }
            if let Some(p) = &topic {
                s.update_job_quiet(id, json!({"topic": p}));
            }
            if let Some(level) = from.here["perm"].as_str() {
                s.set(&format!("reqperm:job:{id}"), level);
            }
            if let Some(effort) = from.here["effort"].as_str() {
                s.update_job_quiet(id, json!({"effort": effort}));
            }
            if let Some(site) = from.here["site"].as_str() {
                crate::site::mode::choose(s, id, site);
            }
            if fix {
                own::mark(s, id);
            }
            jobs.push((id, raw));
            let pick = prepick(app, id);
            let j = s.job(id).unwrap_or_default();
            let mut part = json!({"id": id, "raw": j.s("raw"), "title": j.s("title"), "cat": j.s("cat")});
            if let Some(p) = pick {
                part["pick"] = p;
            }
            part
        })
        .collect();
    crate::workfolders::give(app, entry, &jobs, from.here, from.handed);
    s.changed();
    Added { entry, parts }
}

/// 보고 있던 자리의 프로젝트 이름.
fn place_name(s: &Store, here: &Value) -> Option<String> {
    let of_thread = |t: i64| s.one("SELECT project FROM threads WHERE id=?", [t]).and_then(|r| r.os("project").map(String::from));
    here["thread"].as_i64().and_then(of_thread).or_else(|| here["project"].as_str().map(String::from))
}

/// 맡을 AI 를 미리 정해 적어 둔다. 시작할 때 다시 고르므로 못 고르면 그냥 둔다.
pub(super) fn prepick(app: &A, id: i64) -> Option<Value> {
    let j = app.store.job(id)?;
    let text = j.s("raw").split(ATT_MARK).next().unwrap_or("").to_string();
    let want = route::Want {
        cat: j.s("cat").into(),
        text,
        size: j.s("size").into(),
        engine: j.os("want").map(String::from),
        effort: j.os("effort").map(String::from),
        need: j.json("need"),
        ..Default::default()
    };
    let pick = work::front(app, &j, &work::based(app, &j, want))?;
    let pick = serde_json::to_value(pick).ok()?;
    app.store.update_job_quiet(id, json!({"pick": pick}));
    let keys = ["engine", "label", "why", "by", "need", "model"];
    Some(Value::Object(keys.iter().filter(|k| truthy(&pick[**k])).map(|k| (k.to_string(), pick[*k].clone())).collect()))
}
