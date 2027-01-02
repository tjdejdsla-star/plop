//! 바깥 AI(Claude Desktop 등)가 plop 에 일을 맡기고 결과를 받는 도구(server/plopcall.py 의 /plop/outside).
//!
//! 좁은 키로 부르고, 도구마다 그 범위가 있어야 한다. 이 PC 안에서만 되고, 그 키로 맡긴 일만 본다.
//! 맡긴 일은 사용자가 정한 기본 단계보다 넓은 권한을 얻지 못한다.
use super::{keys, made, over, project_tag, shape};
use crate::http::Peer;
use crate::permissions::{self, kinds::Kind};
use crate::prelude::*;
use crate::talk::{self, Line};
use crate::{guard, work};

/// 도구와 그 도구를 여는 범위
const TOOLS: [(&str, &str); 4] = [("plop_capture", "capture"), ("plop_status", "status"), ("plop_result", "result"), ("plop_ask", "answer")];
const PER_HOUR: usize = 20;
/// 키마다 기억하는 일의 수
const KEEP: usize = 300;
const NOT_MINE: &str = "이 키로 맡긴 일이 아니에요.";
/// 바깥 AI 가 이번 한 번 답해도 되는 것. 여기에 없는 종류(키, 보내기, 설치, 지우기, 새로 생긴 것)는 사람에게 남긴다
const HARMLESS: [Kind; 11] = [
    Kind::ReadOut,
    Kind::ReadWork,
    Kind::WriteShop,
    Kind::WriteWork,
    Kind::WriteOut,
    Kind::Command,
    Kind::Unclear,
    Kind::Web,
    Kind::Tools,
    Kind::ToolsRead,
    Kind::Apps,
];

/// 그 키로 맡긴 것을 적어 두는 자리: {"jobs", "entries", "times"}
pub fn book(name: &str) -> String {
    format!("plop_out:{name}")
}

fn list(v: &Value) -> Vec<i64> {
    v.as_array().into_iter().flatten().filter_map(Value::as_i64).collect()
}

/// 부른 바깥 AI 하나.
struct Caller<'a> {
    app: &'a A,
    name: String,
    d: Value,
    /// plop 이 맡긴 일 안에서 왔다. 제 카드에 스스로 답하지 못하게 한다
    job: bool,
}

type Got = Result<Value, Bad>;

fn call(app: &A, rq: &Rq) -> Res {
    if super::off() {
        return bad(403, "plop 도구가 꺼져 있어요.");
    }
    if let Peer::Phone(_) = rq.from {
        return bad(403, pc!("외부 AI 도구는 이 PC 안에서만 쓸 수 있어요."));
    }
    let scope = TOOLS.iter().find(|(t, _)| *t == rq.s(0)).map_or("", |(_, s)| s);
    let Some(name) = keys::owner(&app.store, rq, scope) else {
        return bad(401, format!("키가 맞지 않거나 이 도구({scope} 범위)에 쓸 수 없는 키예요."));
    };
    let c = Caller { app, name, d: rq.json()?, job: guard::sent_by_job(app, rq) };
    match scope {
        "capture" => c.capture(),
        "status" => c.status(),
        "result" => c.result(),
        _ => c.ask(),
    }
    .map(Into::into)
}

impl Caller<'_> {
    fn s(&self) -> &Store {
        &self.app.store
    }

    fn capture(&self) -> Got {
        let text = st(&self.d["text"]).trim();
        if text.chars().count() < 2 {
            return bad(400, "맡길 내용(text)을 적어 주세요.");
        }
        let shape = shape::clean(&self.d["schema"])?;
        self.count()?;
        let line = Line {
            text: format!("{}{}", head(text, 7900), project_tag(&self.d["project"])),
            src: "hub".into(),
            mode: "task".into(),
            here: json!({"capped": true, "shape": shape}),
            ..Line::default()
        };
        let jobs = made(&talk::take(self.app, line)?);
        let entries: Vec<i64> = jobs.iter().filter_map(|j| self.s().job(*j)?.oi("entry_id")).collect();
        self.write(|b| {
            for (k, new) in [("jobs", &jobs), ("entries", &entries)] {
                let mut all = list(&b[k]);
                all.extend(new.iter().filter(|n| !all.contains(n)).copied().collect::<Vec<_>>());
                b[k] = json!(all[all.len().saturating_sub(KEEP)..]);
            }
        });
        let note = if jobs.is_empty() {
            "일로 나뉘지 않았어요(바로 답한 말이면 plop 앱에 있어요)."
        } else {
            "맡겼어요. plop_status 로 상태를, 끝나면 plop_result 로 결과를 봐요."
        };
        Ok(json!({"jobs": jobs, "schema": shape.is_object(), "note": note}))
    }

    /// 한 시간에 맡길 수 있는 만큼만.
    fn count(&self) -> Result<(), Bad> {
        let mut ok = false;
        self.write(|b| {
            let mut times: Vec<f64> = b["times"].as_array().into_iter().flatten().map(num).filter(|t| now() - t < 3600.0).collect();
            ok = times.len() < PER_HOUR;
            if ok {
                times.push(now());
            }
            b["times"] = json!(times);
        });
        if ok {
            Ok(())
        } else {
            bad(429, format!("이 키로는 한 시간에 {PER_HOUR}번까지 맡길 수 있어요."))
        }
    }

    fn write(&self, change: impl FnOnce(&mut Value)) {
        let _one = self.s().lock();
        let key = book(&self.name);
        let mut b = self.s().get(&key);
        if !b.is_object() {
            b = json!({});
        }
        change(&mut b);
        self.s().set(&key, b);
    }

    /// 이 키로 맡긴 일인가. 나중에 나뉜 갈래와 그 아래의 일까지.
    fn owns(&self, j: &Row) -> bool {
        let b = self.s().get(&book(&self.name));
        let (jobs, entries) = (list(&b["jobs"]), list(&b["entries"]));
        jobs.contains(&j.i("id")) || j.oi("entry_id").is_some_and(|e| entries.contains(&e)) || j.oi("parent").is_some_and(|p| jobs.contains(&p))
    }

    fn job(&self) -> Result<Row, Bad> {
        self.s().job(int(&self.d["n"])).filter(|j| self.owns(j)).ok_or(Bad::new(404, NOT_MINE))
    }

    fn status(&self) -> Got {
        let j = self.job()?;
        let n = j.i("id");
        let asks = self.s().n("SELECT COUNT(*) FROM asks WHERE job_id=? AND status='pending'", [n]);
        let part = |k: &Row| json!({"n": k.i("id"), "title": k.s("title"), "status": k.s("status")});
        let parts: Vec<Value> = self.s().children(n).iter().take(10).map(part).collect();
        Ok(json!({"n": n, "title": j.s("title"), "status": j.s("status"), "done": over(&j), "waiting_me": asks, "parts": parts}))
    }

    fn result(&self) -> Got {
        let j = self.job()?;
        let n = j.i("id");
        if !over(&j) {
            return Ok(json!({"n": n, "done": false, "status": j.s("status"), "note": "아직 하는 중이에요. 조금 뒤에 다시 봐요."}));
        }
        let text = &crate::result::lines::unmarked(j.s("result_text"));
        Ok(json!({
            "n": n, "done": true, "status": j.s("status"), "summary": head(j.s("summary"), 800), "error": head(j.s("error"), 300), "file": j.os("path"),
            "answer": shape::answer(text), "text": head(text, 6000),
        }))
    }

    /// {} 기다리는 확인 보기, {id, allow, note?} 이번 한 번 답하기, {n, text} 끝난 일에 이어 말하기.
    fn ask(&self) -> Got {
        if !self.d["id"].is_null() {
            return self.answer();
        }
        let text = st(&self.d["text"]).trim();
        if !self.d["n"].is_null() && !text.is_empty() {
            let (j, text) = (self.job()?, head(text, 4000));
            let n = j.i("id");
            // 밖에서 이어 시킨 차례는 그 일의 단계보다 넓어지지 않는다
            let once = work::Once { by_job: true, ..Default::default() };
            if !over(&j) {
                work::say(self.app, n, &text).map_err(|why| Bad::new(409, why))?;
            } else if !work::follow(self.app, &j, &text, &once) {
                return bad(409, "그사이 이 일의 상태가 바뀌었어요. 다시 해 주세요.");
            }
            crate::talk::greet::write(self.app, n);
            return Ok(json!({"n": n, "answered": true, "note": "끝난 일에 이어서 맡겼어요. plop_status 로 봐요."}));
        }
        let rows = self.s().q("SELECT * FROM asks WHERE status='pending' AND job_id IS NOT NULL ORDER BY id DESC LIMIT 50", []);
        let mine = |a: &&Row| self.s().job(a.i("job_id")).is_some_and(|j| self.owns(&j)) && harmless(a);
        let one = |a: &Row| json!({"id": a.i("id"), "n": a.i("job_id"), "kind": a.s("kind"), "title": a.s("title"), "what": head(a.s("what"), 300), "why": a.s("why")});
        let waiting: Vec<Value> = rows.iter().filter(mine).take(10).map(one).collect();
        let any = !waiting.is_empty() || !list(&self.s().get(&book(&self.name))["jobs"]).is_empty();
        let note = if any {
            "답하려면 plop_ask 에 {id, allow} 를, 끝난 일에 이어 말하려면 {n, text} 를 줘요."
        } else {
            "이 키로 맡긴 일이 아직 없어요."
        };
        Ok(json!({"waiting": waiting, "note": note}))
    }

    fn answer(&self) -> Got {
        let id = int(&self.d["id"]);
        let mine = |a: &Row| a.oi("job_id").and_then(|j| self.s().job(j)).is_some_and(|j| self.owns(&j));
        let Some(a) = self.s().ask(id).filter(mine) else { return bad(404, "이 키로 맡긴 일의 확인이 아니에요.") };
        if self.job || !harmless(&a) {
            return bad(403, "이 확인은 plop 에서 직접 답해 주세요.");
        }
        let Some(allow) = self.d["allow"].as_bool() else { return bad(400, "allow 는 true 또는 false 여야 해요.") };
        let note = Some(head(st(&self.d["note"]).trim(), 500)).filter(|n| !n.is_empty());
        // 이번 한 번만이다. 늘 허용으로 남기지 않는다
        if !self.s().decide(id, allow, note.as_deref()) {
            return bad(409, "이미 답했거나 없는 확인이에요.");
        }
        work::kick(self.app);
        Ok(json!({"id": id, "answered": true}))
    }
}

/// 바깥 AI 가 답해도 되는 카드인가. 내용을 열어 보고 정해야 하는 것(보내기, 올리기, 키, 중요한 작업, 고르기)은 사람의 몫이다.
fn harmless(a: &Row) -> bool {
    !a.b("mac") && !permissions::look_first(a.s("kind")) && Kind::from(a.s("cat")).is_some_and(|k| HARMLESS.contains(&k))
}

/// Claude Desktop 등의 설정 파일이 있는 자리.
const WHERE: &str = if cfg!(windows) {
    r"%APPDATA%\Claude\claude_desktop_config.json"
} else if cfg!(target_os = "macos") {
    "~/Library/Application Support/Claude/claude_desktop_config.json"
} else {
    "~/.config/Claude/claude_desktop_config.json"
};

/// 바깥 AI 의 설정에 붙일 조각. 키 자리는 비워 둔다. 남의 설정 파일은 고치지 않는다.
fn config(app: &A, _: &Rq) -> Res {
    let me = std::env::current_exe().map_err(|e| Bad::new(500, format!("plop 의 위치를 알 수 없어요: {e}")))?;
    let server = json!({"command": me, "args": ["tools", "--outside"], "env": {"PLOP_URL": app.url(), "PLOP_KEY": ""}});
    let mut tools: Vec<&str> = TOOLS.iter().map(|(t, _)| *t).collect();
    tools.sort_unstable();
    Ok(json!({
        "config": {"mcpServers": {"plop": server}}, "where": WHERE, "scopes": keys::SCOPES.iter().filter(|s| **s != "signal").collect::<Vec<_>>(),
        "steps": [
            "plop 설정 > 좁은 키에서 capture·status·result·answer 범위로 키를 하나 만들어요.",
            "아래 조각을 Claude Desktop 설정 파일의 mcpServers 안에 붙여요.",
            "PLOP_KEY 칸에 만든 키(plp_…)를 넣어요.",
            "Claude Desktop 을 다시 켜면 plop_capture·plop_status·plop_result·plop_ask 도구가 보여요.",
        ],
        "tools": tools, "skill": "",
    })
    .into())
}

pub fn routes(r: &mut Router) {
    r.post("/plop/outside/{plop_capture|plop_status|plop_result|plop_ask}", call);
    r.get("/extend/plop-mcp/config", config);
}
