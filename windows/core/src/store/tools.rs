//! 도구를 부른 기록(tool_calls), plop 에 대한 의견(feedback), 내가 확인할 것(mine). 비밀 값 가리기도 여기.
use super::*;
use regex::Regex;
use std::sync::LazyLock;

const NAMES: &str = r#"["']?(?:api[_-]?key|access[_-]?token|refresh[_-]?token|plop[_-]?token|token|secret|password|passwd|authorization|cookie|private[_-]?key)["']?\s*[=:]\s*["']?"#;
static SECRET: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        r#"(?s)-----BEGIN [A-Z0-9 ]*PRIVATE KEY-----.*?-----END [A-Z0-9 ]*PRIVATE KEY-----|sk-(?:ant-|proj-)?[A-Za-z0-9_\-]{{12,}}|gh[pousr]_[A-Za-z0-9]{{20,}}|AIza[0-9A-Za-z_\-]{{20,}}|xox[abpr]-[A-Za-z0-9\-]{{10,}}|eyJ[A-Za-z0-9_\-]{{8,}}\.eyJ[A-Za-z0-9_\-]{{8,}}\.[A-Za-z0-9_\-]{{8,}}|(?i:(?P<bearer>(?:bearer|basic)\s+)[A-Za-z0-9._\-+/=]{{12,}})|(?i:(?P<name>{NAMES})(?:(?:bearer|basic)\s+)?[^\s"',;}}{{]{{6,}})"#
    ))
    .unwrap()
});
static SECRET_KEY: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)(?:api[_-]?key|token|secret|password|passwd|authorization|cookie|private[_-]?key|credential|session[_-]?key)").unwrap());

/// 도구 결과를 기록에 줄여 적는 길이와, 따로 두는 온전한 글의 가장 긴 길이
const RESULT: usize = 1200;
const WHOLE: usize = 200_000;
const DAY: f64 = 86400.0;

/// 열쇠·토큰·비밀번호를 가리고 길이를 자른다(limit 0 이면 자르지 않음).
pub fn scrub(s: &str, limit: usize) -> String {
    let out = SECRET.replace_all(s, |c: &regex::Captures| {
        let lead = c.name("bearer").or(c.name("name")).map(|m| m.as_str()).unwrap_or("");
        format!("{lead}[가림]")
    });
    if limit > 0 {
        cut(&out, limit)
    } else {
        out.into_owned()
    }
}

/// 권한 카드에 펼쳐 보이는 입력에도 기록과 같은 가림 규칙을 적용한다.
pub(crate) fn request_preview(input: &Value) -> Value {
    scrub_value(input, 0)
}

fn scrub_value(v: &Value, depth: u8) -> Value {
    if depth > 3 {
        return json!("…");
    }
    match v {
        Value::Object(m) => Value::Object(
            m.iter().take(20).map(|(k, v)| (k.clone(), if SECRET_KEY.is_match(k) { json!("[가림]") } else { scrub_value(v, depth + 1) })).collect(),
        ),
        Value::Array(a) => Value::Array(a.iter().take(10).map(|x| scrub_value(x, depth + 1)).collect()),
        Value::String(s) => json!(scrub(s, 300)),
        v => v.clone(),
    }
}

/// 도구가 만진 파일 자리.
pub fn tool_file(input: &Value) -> String {
    ["file_path", "path", "notebook_path", "target_file", "TargetFile", "AbsolutePath", "Path"]
        .iter()
        .find_map(|k| input[*k].as_str().map(str::trim).filter(|s| !s.is_empty()))
        .or_else(|| input["changes"].as_array()?.iter().find_map(|c| c["path"].as_str()))
        .map(|s| scrub(s.trim(), 300))
        .unwrap_or_default()
}

/// 도구에 넣은 것을 짧은 한 줄로.
pub fn tool_line(input: &Value, limit: usize) -> String {
    if let Some(s) = input.as_str() {
        return scrub(&one_line(s), limit);
    }
    if input.is_null() {
        return String::new();
    }
    let safe = scrub_value(input, 0);
    const FIRST: [&str; 11] = ["command", "CommandLine", "file_path", "path", "Path", "notebook_path", "url", "Url", "query", "Query", "pattern"];
    if let Some(s) = FIRST.iter().chain(&["description"]).find_map(|k| safe[*k].as_str().filter(|s| !s.trim().is_empty())) {
        return scrub(&one_line(s), limit);
    }
    let files: Vec<&str> = safe["changes"].as_array().into_iter().flatten().filter_map(|c| c["path"].as_str()).take(6).collect();
    if !files.is_empty() {
        return scrub(&files.join(", "), limit);
    }
    scrub(&safe.to_string(), limit)
}

/// 도구를 부르기 시작한 것.
#[derive(Clone, Debug, Default)]
pub struct ToolStart<'a> {
    pub job: Option<i64>,
    pub engine: &'a str,
    pub model: &'a str,
    pub tool: &'a str,
    pub call_id: &'a str,
}

impl Store {
    pub fn tool_start(&self, t: ToolStart<'_>, input: &Value) -> i64 {
        let step = t.job.and_then(|j| self.job(j)).and_then(|j| {
            let plan = plan_of(&j);
            let i = plan.iter().position(|p| p["s"] == "c")?;
            Some((i as i64, head(st(&plan[i]["t"]), 80)))
        });
        let (idx, title) = step.map(|(i, t)| (Some(i), t)).unwrap_or_default();
        self.ins(
            "INSERT INTO tool_calls(job_id,step_idx,step_title,engine,model,call_id,tool,input,file_path,ok,result,started) VALUES(?,?,?,?,?,?,?,?,?,NULL,'',?)",
            (t.job, idx, title, t.engine, t.model, head(t.call_id, 120), head(t.tool, 80), tool_line(input, 600), tool_file(input), now()),
        )
    }

    /// 열려 있는 도구 호출에 결과를 채운다. call_id 를 모르면 그 일의 가장 최근 것.
    pub fn tool_end(&self, job: Option<i64>, call_id: &str, ok: bool, result: &str) -> bool {
        let Some(job) = job else { return false };
        let row = (!call_id.is_empty())
            .then(|| self.one("SELECT id, started FROM tool_calls WHERE job_id=? AND call_id=? AND finished IS NULL ORDER BY id DESC LIMIT 1", (job, call_id)))
            .flatten()
            .or_else(|| self.one("SELECT id, started FROM tool_calls WHERE job_id=? AND finished IS NULL ORDER BY id DESC LIMIT 1", [job]));
        let Some(r) = row else { return false };
        let whole = scrub(result.trim(), WHOLE);
        self.end_row(&r, ok, &cut(&whole, RESULT));
        if whole.chars().count() > RESULT {
            self.x("INSERT OR REPLACE INTO tool_outs(call,text) VALUES(?,?)", (r.i("id"), whole));
        }
        true
    }

    /// 실행이 중간에 끝났을 때 닫히지 않은 것을 정리한다.
    pub fn tool_close_all(&self, job: i64, why: &str) {
        for r in self.q("SELECT id, started FROM tool_calls WHERE job_id=? AND finished IS NULL", [job]) {
            self.end_row(&r, false, &scrub(why, 300));
        }
    }

    fn end_row(&self, r: &Row, ok: bool, result: &str) {
        let at = now();
        let ms = ((at - r.of("started").unwrap_or(at)).max(0.0) * 1000.0) as i64;
        self.x("UPDATE tool_calls SET ok=?, result=?, finished=?, duration_ms=? WHERE id=?", (ok as i64, result, at, ms, r.i("id")));
    }

    /// 일의 도구 호출 기록(시간 차례, 최근 limit 건).
    pub fn tool_calls(&self, job: i64, limit: i64) -> Vec<Value> {
        self.q("SELECT * FROM (SELECT * FROM tool_calls WHERE job_id=? ORDER BY id DESC LIMIT ?) ORDER BY id", (job, limit.clamp(1, 1000)))
            .into_iter()
            .map(|mut r| {
                let ok = r.oi("ok").map(|x| x != 0);
                r.set("ok", ok);
                for k in ["step_title", "engine", "model", "call_id", "tool", "input", "file_path", "result"] {
                    let s = r.s(k).to_string();
                    r.set(k, s);
                }
                Value::Object(r.0)
            })
            .collect()
    }

    /// 도구 하나가 낸 온전한 글. 짧았거나 며칠이 지났으면 기록에 적힌 것뿐이다.
    pub fn tool_out(&self, call: i64) -> Option<String> {
        self.one("SELECT text FROM tool_outs WHERE call=?", [call]).map(|r| r.s("text").to_string())
    }

    /// 도구 기록은 30일, 온전한 글은 사흘만 둔다.
    pub fn tool_prune(&self) {
        self.x("DELETE FROM tool_calls WHERE started < ?", [now() - 30.0 * DAY]);
        self.x("DELETE FROM tool_outs WHERE call NOT IN (SELECT id FROM tool_calls WHERE started >= ?)", [now() - 3.0 * DAY]);
    }

    // ---- plop 자체에 대한 의견
    pub fn add_feedback(&self, text: &str, src: &str) -> i64 {
        let at = now();
        let id = self.ins("INSERT INTO feedback(text,src,status,created,updated) VALUES(?,?,'new',?,?)", (text.trim(), src, at, at));
        self.changed();
        id
    }

    pub fn set_feedback(&self, fid: i64, status: Option<&str>, note: Option<&str>) -> bool {
        if self.one("SELECT id FROM feedback WHERE id=?", [fid]).is_none() {
            return false;
        }
        if let Some(s) = status.filter(|s| ["new", "taken", "done"].contains(s)) {
            self.x("UPDATE feedback SET status=?, updated=? WHERE id=?", (s, now(), fid));
        }
        if let Some(n) = note {
            self.x("UPDATE feedback SET note=?, updated=? WHERE id=?", (head(n.trim(), 1000), now(), fid));
        }
        self.changed();
        true
    }

    /// 아직 안 끝난 것 모두와 최근에 끝난 것. only 를 주면 그 상태만.
    pub fn feedback_list(&self, only: Option<&str>, days: f64, limit: i64) -> Vec<Value> {
        let rows = match only {
            Some(s) => self.q("SELECT * FROM feedback WHERE status=? ORDER BY id DESC LIMIT ?", (s, limit)),
            None => {
                self.q("SELECT * FROM feedback WHERE status!='done' OR updated>? ORDER BY (status='done'), id DESC LIMIT ?", (now() - days * 86400.0, limit))
            }
        };
        rows.iter()
            .map(|r| {
                let mut d = json!({"id": r.i("id"), "text": r.s("text"), "status": r.s("status"), "day": day(r.f("created")), "at": hm(r.f("created"))});
                if let Some(n) = r.os("note") {
                    d["note"] = json!(n);
                }
                d
            })
            .collect()
    }

    // ---- 내가 확인할 것(끝난 일이 남긴 확인 부탁·시안 고르기)
    pub fn add_mine(&self, title: &str, from: Option<&str>, job: Option<i64>, note: Option<&str>) -> i64 {
        let id = self.ins(
            "INSERT INTO mine(title,frm,status,created,job_id,note) VALUES(?,?,'open',?,?,?)",
            (head(title.trim(), 80), from, now(), job, note.map(|n| head(n, 300)).filter(|n| !n.is_empty())),
        );
        self.changed();
        id
    }

    pub fn set_mine(&self, mid: i64, done: bool) -> bool {
        let hit = self.x("UPDATE mine SET status=?, done_at=? WHERE id=? AND status!='handed'", (if done { "done" } else { "open" }, done.then(now), mid)) > 0;
        if hit {
            self.changed();
        }
        hit
    }

    pub fn mine_list(&self) -> Vec<Value> {
        self.q(
            "SELECT * FROM mine WHERE (kind='check' OR title='시안 고르기') AND (status='open' OR (status='done' AND done_at>?)) ORDER BY (status='done'), id DESC",
            [now() - KEEP_MINE_DAYS * 86400.0],
        )
        .iter()
        .map(|r| {
            let mut d = json!({"id": format!("m{}", r.i("id")), "title": r.s("title"), "done": r.s("status") == "done"});
            for (k, col) in [("from", "frm"), ("job", "job_id"), ("note", "note")] {
                if r.b(col) {
                    d[k] = r.v(col).clone();
                }
            }
            if let Some(due) = due(r.s("due")) {
                d["due"] = json!(due);
            }
            if let Some(at) = r.of("done_at") {
                d["at"] = json!(hm(at));
                d["day"] = json!(day(at));
            }
            d
        })
        .collect()
    }
}

/// 언제까지인지. 옛 자료는 {day, time} 으로 적혀 있다.
fn due(raw: &str) -> Option<String> {
    let v: Value = serde_json::from_str(raw).unwrap_or_else(|_| json!({"day": raw}));
    let words = [st(&v["day"]), st(&v["time"])].into_iter().filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ");
    Some(words).filter(|w| !w.is_empty())
}

/// 시험에 쓰는 빈 저장소(메모리). 저장소 옆에 두는 파일은 그 시험의 임시 폴더에 놓인다.
#[cfg(test)]
pub fn memory_store() -> Store {
    let mut s = Store::open(Path::new(":memory:"), Arc::new(Bus::default())).unwrap();
    s.dir = crate::temp::folder("store");
    crate::threads::tables(&s);
    s
}

/// 여러 시험이 나눠 쓰는 저장소. 시험 하나보다 오래 산다.
#[cfg(test)]
pub fn shared_store() -> Store {
    Store { dir: crate::temp::late(), ..memory_store() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secrets_are_masked() {
        let fake = "abcdefgh".repeat(2); // 통째로 적으면 저장소의 비밀 검사가 진짜 열쇠로 안다
        assert_eq!(scrub(&format!("curl -H 'Authorization: Bearer {fake}'"), 0), "curl -H 'Authorization: [가림]'");
        assert_eq!(scrub("key sk-ant-abcdefghijklmnop done", 0), "key [가림] done");
        assert_eq!(scrub("PASSWORD=hunter2hunter2", 0), "PASSWORD=[가림]");
        assert_eq!(scrub("그냥 글", 0), "그냥 글");
        assert_eq!(tool_line(&json!({"env": {"API_KEY": "x"}, "n": 1}), 600), r#"{"env":{"API_KEY":"[가림]"},"n":1}"#);
        assert_eq!(tool_line(&json!({"command": "git  status\n"}), 600), "git status");
    }

    #[test]
    fn a_tool_call_opens_and_closes() {
        let s = memory_store();
        let j = s.add_job(NewJob { title: "일".into(), plan: json!([{"t": "읽기", "s": "c"}]), status: "running".into(), ..Default::default() });
        s.tool_start(ToolStart { job: Some(j), engine: "claude", tool: "Read", call_id: "c1", ..Default::default() }, &json!({"file_path": "a.txt"}));
        assert!(s.tool_end(Some(j), "c1", true, "내용"));
        let t = &s.tool_calls(j, 10)[0];
        assert_eq!((&t["tool"], &t["file_path"], &t["ok"], &t["step_title"]), (&json!("Read"), &json!("a.txt"), &json!(true), &json!("읽기")));
    }

    #[test]
    fn a_long_result_is_kept_whole_for_three_days() {
        let s = memory_store();
        let j = s.add_job(NewJob { title: "일".into(), ..Default::default() });
        let long = "가".repeat(5000);
        for (id, said) in [("c1", long.as_str()), ("c2", "짧은 답")] {
            s.tool_start(ToolStart { job: Some(j), engine: "claude", tool: "Bash", call_id: id, ..Default::default() }, &json!({"command": "ls"}));
            s.tool_end(Some(j), id, true, said);
        }
        let calls = s.tool_calls(j, 10);
        let whole = |i: usize| s.tool_out(int(&calls[i]["id"]));
        assert_eq!((st(&calls[0]["result"]).chars().count(), whole(0), whole(1)), (RESULT, Some(long), None));
        s.tool_prune();
        assert!(whole(0).is_some());
        s.x("UPDATE tool_calls SET started=?", [now() - 4.0 * DAY]);
        s.tool_prune();
        assert_eq!((whole(0), s.tool_calls(j, 10).len()), (None, 2));
    }
}
