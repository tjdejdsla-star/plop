//! 결과를 직접 해 볼 AI 를 한 번 부른다. 상자에 가둘 수 없는 AI 는 읽기만 한다.
use super::{env, guide, set, PATIENCE};
use crate::app::A;
use crate::engines::{self, cage, Event, Fail, Outcome, Req, Role, Tools};
use crate::permissions::caged;
use crate::store::{tool_line, Row};
use crate::util::*;
use crate::work::choose::Choice;
use crate::work::desk::desk;
use crate::{conf, usage};
use std::path::Path;
use std::time::Duration;

pub struct Ask<'a> {
    pub by: &'a Choice,
    pub model: &'a str,
    pub effort: &'a str,
    /// 이 AI 의 폴더. 시험과 빌드가 만드는 것이 여기 쌓인다
    pub at: &'a Path,
    pub text: String,
    /// 보통의 몇 배까지 기다려 주나
    pub times: f64,
}

/// 답과, 탈 없이 해 본 것들(도구마다 한 줄).
pub fn sit(app: &A, j: &Row, ask: Ask<'_>) -> (Outcome, Vec<String>) {
    let (e, engine, jid) = (&ask.by.engine, &ask.by.pick.engine, j.i("id"));
    let shut = cage::holds(e.kind());
    let limit = set()["timeout"].as_f64().unwrap_or(PATIENCE).clamp(120.0, 3600.0) * ask.times;
    let req = Req {
        system: guide(ask.at),
        model: ask.model.into(),
        effort: ask.effort.into(),
        cwd: if shut { ask.at.into() } else { conf::work_dir() },
        tools: if shut { Tools::All } else { Tools::Read },
        only: shut.then(|| vec![ask.at.into()]),
        limit: Duration::from_secs_f64(limit),
        job: Some(jid),
        env: if shut { env(app, j) } else { vec![] },
        ..Req::new(Role::Work, ask.text)
    };
    let began = now();
    let live = desk(app).begin(jid, engine, (PATIENCE, PATIENCE));
    let mut did: Vec<(String, String)> = vec![];
    let mut hear = |ev: Event| {
        live.heard();
        match ev {
            Event::Limit(v) => usage::heard(app, engine, &v),
            Event::Tool { id, name, input } => did.push((id, Some(tool_line(&input, 200)).filter(|l| !l.is_empty()).unwrap_or(name))),
            Event::ToolEnd { id, ok: false, .. } => did.retain(|d| d.0 != id),
            _ => {}
        }
    };
    let inside = shut.then(|| caged::enter(app, jid));
    let out = e.run(app, &req, &mut hear, &live.stop).check(e.as_ref());
    drop(inside);
    app.store.add_run(Some(jid), "verify", began, &out.spent(began), Some(engine), Some(out.model.as_deref().unwrap_or(ask.model)));
    if out.fail == Some(Fail::Limit) {
        engines::limited(app, e.as_ref(), ask.model, &out);
    }
    (out, did.into_iter().map(|d| d.1).collect())
}
