//! 과정 보기(server/expert.py): 일 하나가 어떤 차례로 돌았고 무엇을 보고 돌리고 고쳤나. 전문가 보기와 하는 중 한 장이 쓴다.
mod explain;

pub use explain::told;

use crate::prelude::*;
use crate::work::handoff_note;
use std::collections::BTreeSet;

/// 화면에 보이는 마지막 명령과 파일의 수
const CMDS: usize = 40;
const FILES: usize = 30;
const CALLS: i64 = 200;
const CMD_MAX: usize = 400;
const OUT_MAX: usize = 600;
/// 오래된 기록을 치우는 간격(초)
const DAY: u64 = 86400;
/// 도구 이름 → 무엇을 한 것인가. AI 마다 이름이 다르다.
const KINDS: [(&str, &[&str]); 6] = [
    ("run", &["bash", "powershell", "cmd", "run_command", "command_execution", "execute", "shell", "exec"]),
    ("read", &["read", "glob", "grep", "ls", "notebookread", "read_file", "find_by_name", "grep_search", "list_dir", "view_file", "search"]),
    ("edit", &["write", "edit", "multiedit", "notebookedit", "write_file", "edit_file", "file_change"]),
    ("web", &["webfetch", "websearch", "web_search", "search_web", "web_fetch", "fetch"]),
    ("agent", &["task", "agent", "invoke_subagent", "subagent"]),
    ("todo", &["todowrite"]),
];

fn kind(tool: &str) -> &'static str {
    let tool = tool.to_lowercase();
    KINDS.iter().find(|(_, names)| names.contains(&tool.as_str())).map_or("other", |(k, _)| k)
}

/// 도구 기록을 화면이 읽는 모양으로 모은 것.
#[derive(Default)]
struct Seen {
    cmds: Vec<Value>,
    /// 명령마다의 기록 번호와 적힌 출력
    said: Vec<(i64, String)>,
    files: Vec<String>,
    reads: BTreeSet<String>,
    counts: Map<String, Value>,
}

impl Seen {
    fn of(s: &Store, job: i64) -> Seen {
        let mut out = Seen::default();
        for call in s.tool_calls(job, CALLS) {
            out.add(&call);
        }
        let old = out.cmds.len().saturating_sub(CMDS);
        out.cmds.drain(..old);
        out.said.drain(..old);
        out
    }

    fn add(&mut self, call: &Value) {
        let (tool, input, file) = (st(&call["tool"]), st(&call["input"]).trim(), st(&call["file_path"]).trim());
        let k = kind(tool);
        let n = self.counts.entry(k).or_insert(json!(0));
        *n = json!(int(n) + 1);
        match k {
            "todo" => return,
            "edit" if !file.is_empty() && !self.files.iter().any(|f| f == file) => self.files.push(file.into()),
            "read" => {
                self.reads.insert(if file.is_empty() { input.into() } else { file.into() });
            }
            _ => {}
        }
        let said = st(&call["result"]);
        let cmd = if k == "run" && !input.is_empty() { input.to_string() } else { format!("{tool} {input}").trim().to_string() };
        let mut row = json!({"cmd": head(&cmd, CMD_MAX), "out": head(said, OUT_MAX), "error": call["ok"] == false, "kind": k});
        if let Some(ms) = call["duration_ms"].as_f64().filter(|ms| *ms > 0.0) {
            row["secs"] = json!((ms / 100.0).round() / 10.0);
        }
        let long = said.chars().count();
        if long > OUT_MAX {
            row["more"] = json!(long);
        }
        self.cmds.push(row);
        self.said.push((int(&call["id"]), said.into()));
    }

    /// 쉬운 한 줄: "파일 5개 살펴봄 · 명령 3번 돌림".
    fn say(&self) -> String {
        let n = |k: &str| self.counts.get(k).map_or(0, int);
        let bits = [
            (self.reads.iter().filter(|r| !r.is_empty()).count() as i64, "파일 ", "개 살펴봄"),
            (n("run"), "명령 ", "번 돌림"),
            (self.files.len() as i64, "파일 ", "개 고침"),
            (n("web"), "웹 ", "번 찾아봄"),
            (n("agent"), "도우미 ", "번 부름"),
        ];
        bits.iter().filter(|(n, ..)| *n > 0).map(|(n, a, b)| format!("{a}{n}{b}")).collect::<Vec<_>>().join(" · ")
    }
}

fn job(app: &A, rq: &Rq) -> Result<Row, Bad> {
    app.store.job(rq.n(0)).ok_or(Bad::new(404, "없는 일이에요."))
}

fn trace(app: &A, rq: &Rq) -> Res {
    let (s, j) = (&app.store, job(app, rq)?);
    let id = j.i("id");
    let runs = s.q("SELECT * FROM runs WHERE job_id=? ORDER BY id", [id]);
    let mut steps: Vec<Value> = runs.iter().enumerate().map(|(i, r)| step(i + 1, r)).collect();
    let seen = Seen::of(s, id);
    if !seen.cmds.is_empty() {
        if steps.is_empty() {
            steps.push(json!({"n": 1, "cmds": [], "files": []}));
        }
        // 도구 기록은 어느 차례의 것인지 적혀 있지 않아 마지막 차례에 붙인다
        if let Some(last) = steps.last_mut() {
            last["cmds"] = json!(seen.cmds);
            last["files"] = json!(seen.files.iter().rev().take(FILES).rev().collect::<Vec<_>>());
            last["tools_say"] = json!(seen.say());
        }
    }
    let plan = j.json("plan").as_array().cloned().unwrap_or_default();
    Ok(json!({
        "steps": steps,
        "plan_steps": plan.iter().enumerate().filter(|(_, p)| p.is_object()).map(|(i, p)| plan_step(i, p)).collect::<Vec<_>>(),
        "tool_calls": s.tool_calls(id, CALLS), "pick": or_null(j.json("pick")), "meter": null, "handoff": handoff_note(id),
    })
    .into())
}

fn or_null(v: Value) -> Value {
    if v.is_object() {
        v
    } else {
        Value::Null
    }
}

fn step(n: usize, r: &Row) -> Value {
    let cost = (r.f("cost") * 10_000.0).round() / 10_000.0;
    json!({
        "n": n, "engine": r.v("engine"), "model": r.v("model"), "kind": r.v("kind"), "started": r.v("started"), "finished": r.v("finished"),
        "tokens": r.i("input_tokens") + r.i("output_tokens"), "cost": cost, "cmds": [], "files": [],
    })
}

fn plan_step(i: usize, p: &Value) -> Value {
    let or = |k: &str, or: &str| Some(st(&p[k])).filter(|s| !s.is_empty()).unwrap_or(or).to_string();
    let mut out = json!({"index": i, "t": or("t", ""), "s": or("s", "w")});
    for k in ["engine", "model", "started", "finished", "dur_ms", "failed_at", "fail_reason"] {
        if !p[k].is_null() {
            out[k] = p[k].clone();
        }
    }
    out
}

/// 줄여 보인 명령 하나의 온전한 출력. i 는 과정에 보인 차례.
fn output(app: &A, rq: &Rq) -> Res {
    let seen = Seen::of(&app.store, job(app, rq)?.i("id"));
    let i = rq.q("i").and_then(|i| i.parse::<usize>().ok()).unwrap_or(usize::MAX);
    let (Some(row), Some((call, said))) = (seen.cmds.get(i), seen.said.get(i)) else { return bad(404, "그 명령은 없어요.") };
    let whole = app.store.tool_out(*call).unwrap_or_else(|| said.clone());
    Ok(json!({"cmd": row["cmd"], "out": whole, "error": row["error"], "secs": row["secs"]}).into())
}

/// 하는 중인 일의 가벼운 한 장.
fn live(app: &A, rq: &Rq) -> Res {
    let seen = Seen::of(&app.store, job(app, rq)?.i("id"));
    Ok(json!({
        "tools_say": seen.say(), "counts": seen.counts, "todos": [], "todo_say": "", "bg": [], "bg_running": 0, "compacted": 0, "page": null, "screen": false,
    })
    .into())
}

fn routes(r: &mut Router) {
    r.get("/jobs/{n}/trace", trace);
    r.get("/jobs/{n}/trace/out", output);
    r.get("/jobs/{n}/live", live);
    r.post("/jobs/{n}/explain", explain::explain);
}

fn prune(app: &A) {
    app.store.tool_prune();
}

/// 화면은 이 이름이 있어야 전문가 칸(과정, PR 만들기)을 연다.
pub const PIECE: Piece = Piece { name: "expert", also: &[("diffx", 1)], routes, start: prune, every: DAY, tick: prune, ..Piece::NONE };

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tools_of_every_ai_are_told_in_easy_words() {
        let mut seen = Seen::default();
        for (tool, input, file) in [
            ("Read", "a.md", "a.md"),
            ("read_file", "a.md", "a.md"),
            ("PowerShell", "npm test", ""),
            ("Edit", "", "a.md"),
            ("WebSearch", "날씨", ""),
            ("TodoWrite", "", ""),
        ] {
            seen.add(&json!({"tool": tool, "input": input, "file_path": file, "result": "가".repeat(700), "ok": true, "duration_ms": 1240}));
        }
        assert_eq!(seen.say(), "파일 1개 살펴봄 · 명령 1번 돌림 · 파일 1개 고침 · 웹 1번 찾아봄");
        assert_eq!(seen.cmds.len(), 5, "할 일 목록은 명령이 아니다");
        assert_eq!((&seen.cmds[2]["cmd"], &seen.cmds[2]["secs"], &seen.cmds[2]["more"]), (&json!("npm test"), &json!(1.2), &json!(700)));
    }
}
