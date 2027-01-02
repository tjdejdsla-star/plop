//! 일(jobs)과 받은 글(entries), 끝난 일(done), 결과로 배우기(marks).
use super::*;

/// 새 일 하나.
#[derive(Clone, Debug, Default)]
pub struct NewJob {
    pub entry: Option<i64>,
    pub raw: String,
    pub title: String,
    pub cat: String,
    pub plan: Value,
    /// 비우면 "planning"
    pub status: String,
    pub body: Option<String>,
    /// 줄 맨 앞에 세운다
    pub front: bool,
    pub size: Option<String>,
    pub want: Option<String>,
    pub need: Option<String>,
    pub lvl: Option<String>,
    pub uses: Option<String>,
    pub kind: Option<String>,
    pub parent: Option<i64>,
    /// 먼저 끝나야 하는 일들
    pub after: Vec<i64>,
}

/// 서버가 꺼질 때 하던 일에 다시 줄 말.
pub const RECOVER_AGAIN: &str = "서버가 다시 켜져서 멈췄던 일이다. 이미 한 것(만든 파일, 보낸 것, 올린 것)은 다시 하지 말고, 하던 데서 이어서 끝까지 해 줘.";

fn check_status(s: &str) -> bool {
    let ok = JOB_STATUSES.contains(&s);
    if !ok {
        crate::note!("알 수 없는 작업 상태: {s}");
    }
    debug_assert!(ok, "알 수 없는 작업 상태: {s}");
    ok
}

/// jobs 의 한 줄에서 JSON 열(plan, notes, pick)을 푼다.
pub fn decode_job(mut r: Row) -> Row {
    for k in ["plan", "notes"] {
        let v = r.json(k);
        r.set(k, if v.is_array() { v } else { json!([]) });
    }
    let pick = r.json("pick");
    r.set("pick", if pick.is_object() { pick } else { Value::Null });
    r
}

impl Store {
    // ---- 받은 글
    pub fn add_entry(&self, text: &str, src: &str, sense: Option<&str>) -> i64 {
        self.ins("INSERT INTO entries(text,src,created,sense) VALUES(?,?,?,?)", (text, src, now(), sense))
    }

    pub fn entry(&self, eid: i64) -> Option<Row> {
        self.one("SELECT * FROM entries WHERE id=?", [eid])
    }

    // ---- 일
    pub fn add_job(&self, j: NewJob) -> i64 {
        let status = if j.status.is_empty() { "planning" } else { &j.status };
        if !check_status(status) {
            return 0;
        }
        let _g = self.lock();
        let pos = if j.front {
            self.one("SELECT MIN(pos) m FROM jobs", []).map(|r| r.f("m")).unwrap_or(0.0) - 1.0
        } else {
            self.one("SELECT MAX(pos) m FROM jobs", []).map(|r| r.f("m")).unwrap_or(0.0) + 1.0
        };
        let plan = if j.plan.is_array() { j.plan.to_string() } else { "[]".into() };
        let after = (!j.after.is_empty()).then(|| j.after.iter().map(|a| a.to_string()).collect::<Vec<_>>().join(","));
        let id = self.ins(
            "INSERT INTO jobs(entry_id,pos,raw,title,cat,body,step,status,plan,created,size) VALUES(?,?,?,?,?,?,?,?,?,?,?)",
            (j.entry, pos, &j.raw, &j.title, &j.cat, &j.body, (status != "planning") as i64, status, plan, now(), &j.size),
        );
        self.x(
            "UPDATE jobs SET want=?,need=?,lvl=?,uses=?,kind=?,parent=?,after=? WHERE id=?",
            (&j.want, &j.need, &j.lvl, &j.uses, &j.kind, j.parent, after, id),
        );
        id
    }

    /// 일 하나. plan·notes 는 배열, pick 은 객체나 Null 로 풀려 있다.
    pub fn job(&self, jid: i64) -> Option<Row> {
        self.one("SELECT * FROM jobs WHERE id=?", [jid]).map(decode_job)
    }

    /// 여러 열을 고치고 화면에 알린다: update_job(3, json!({"status": "queued", "step": 1}))
    pub fn update_job(&self, jid: i64, f: Value) {
        self.update_job_quiet(jid, f);
        self.changed();
    }

    pub fn update_job_quiet(&self, jid: i64, f: Value) {
        self.write_job(jid, f, "");
    }

    /// 그사이 상태가 바뀌었으면 쓰지 않는다. 썼으면 true.
    pub fn update_job_if(&self, jid: i64, status: &str, f: Value) -> bool {
        let hit = self.write_job(jid, f, &format!(" AND status='{}'", status.replace('\'', "")));
        if hit {
            self.changed();
        }
        hit
    }

    fn write_job(&self, jid: i64, f: Value, more: &str) -> bool {
        let Value::Object(mut f) = f else { return false };
        for k in ["summary", "error"] {
            if let Some(Value::String(s)) = f.get(k) {
                let s = crate::voice::polish(s, true);
                f.insert(k.into(), json!(s));
            }
        }
        if let Some(s) = f.get("status") {
            if !check_status(st(s)) {
                return false;
            }
        }
        if self.set_cols("jobs", jid, &f, more) == 0 {
            return false;
        }
        if f.get("status").map(st) == Some("failed") {
            if let Some(j) = self.job(jid) {
                // 미션이 멈춘 것은 프로젝트가 대신 알린다
                if !j.b("parent") {
                    let extra = json!({"id": jid, "level": 3, "open": format!("job:{jid}"), "nid": format!("failed-{jid}")});
                    self.notify("failed", j.s("title"), f.get("error").map(st).unwrap_or(""), extra);
                }
            }
        }
        true
    }

    /// 일의 기록에 한 줄. 지금 하는 단계에 단다.
    pub fn note(&self, jid: i64, text: &str) {
        self.note_quiet(jid, text);
        self.changed();
    }

    pub fn note_quiet(&self, jid: i64, text: &str) {
        self.note_as(jid, json!({"at": now(), "t": crate::voice::polish(text, true)}));
    }

    /// 일하는 AI 가 스스로 한 말. 스레드의 대화가 plop 의 말로 이어 보인다.
    pub fn note_said(&self, jid: i64, text: &str) {
        self.note_as(jid, json!({"at": now(), "t": crate::voice::polish(text, true), "ai": true}));
        self.changed();
    }

    fn note_as(&self, jid: i64, mut entry: Value) {
        let _g = self.lock(); // 읽고-붙이고-쓰기를 한 번에
        let Some(j) = self.job(jid) else { return };
        let plan = j.v("plan").as_array().cloned().unwrap_or_default();
        let at = plan.iter().position(|p| p["s"] == "c").or_else(|| plan.iter().rposition(|p| p["s"] == "d"));
        if let Some(i) = at {
            entry["step"] = json!(i);
        }
        let mut notes = j.v("notes").as_array().cloned().unwrap_or_default();
        notes.push(entry);
        // 넘치면 대화에 보이는 말보다 과정 기록을 먼저 버린다
        while notes.len() > 150 {
            let old = notes[..75].iter().position(|n| n["ai"] != true).unwrap_or(0);
            notes.remove(old);
        }
        self.x("UPDATE jobs SET notes=? WHERE id=?", (json!(notes).to_string(), jid));
    }

    /// 줄에 선 일 번호들(앞에서부터).
    pub fn queued_ids(&self) -> Vec<i64> {
        self.q("SELECT id FROM jobs WHERE status='queued' ORDER BY pos", []).iter().map(|r| r.i("id")).collect()
    }

    pub fn reorder(&self, ids: &[i64]) {
        {
            let _g = self.lock();
            let rows = self.q("SELECT id,pos FROM jobs WHERE status IN ('planning','queued','failed') ORDER BY pos", []);
            let known: Vec<i64> = rows.iter().map(|r| r.i("id")).collect();
            let first: Vec<i64> = ids.iter().copied().filter(|i| known.contains(i)).collect();
            let rest = known.iter().copied().filter(|i| !first.contains(i));
            let mut slots: Vec<f64> = rows.iter().map(|r| r.f("pos")).collect();
            slots.sort_by(f64::total_cmp);
            for (jid, pos) in first.iter().copied().chain(rest).zip(slots) {
                self.x("UPDATE jobs SET pos=? WHERE id=?", (pos, jid));
            }
        }
        self.changed();
    }

    /// 최근에 쓴 주제 이름들(최근 것부터).
    pub fn topics(&self, days: f64, n: i64) -> Vec<String> {
        self.q(
            "SELECT topic, MAX(created) c FROM jobs WHERE topic IS NOT NULL AND topic!='' AND created>? GROUP BY topic ORDER BY c DESC LIMIT ?",
            (now() - days * 86400.0, n),
        )
        .iter()
        .map(|r| r.s("topic").to_string())
        .collect()
    }

    // ---- 끝내기
    /// 일을 끝낸다. 조각은 finish_pre·finish_post 로 앞뒤에 끼어든다. 이미 끝났거나 그만둔 일이면 false.
    pub fn finish_job(&self, jid: i64, mut f: Finish) -> bool {
        let pre = self.finish_pre.read().clone();
        for h in pre {
            h(self, jid, &mut f);
        }
        if !self.finish_core(jid, &mut f) {
            return false;
        }
        let post = self.finish_post.read().clone();
        for h in post {
            h(self, jid, &f);
        }
        true
    }

    fn finish_core(&self, jid: i64, f: &mut Finish) -> bool {
        let Some(j) = self.job(jid) else { return false };
        if ["done", "canceled"].contains(&j.s("status")) {
            return false;
        }
        f.summary = f.summary.take().map(|s| crate::voice::polish(&s, true));
        let at = now();
        let mut plan = j.v("plan").clone();
        for p in plan.as_array_mut().into_iter().flatten().filter(|p| p.is_object()) {
            p["s"] = json!("d");
            if !truthy(&p["finished"]) {
                p["finished"] = json!(at);
                if p["started"].is_number() {
                    p["dur_ms"] = json!(((at - num(&p["started"])).max(0.0) * 1000.0) as i64);
                }
            }
        }
        {
            // 끝난 상태와 읽지 않은 결과를 함께 적는다
            let c = self.lock();
            let Ok(tx) = c.unchecked_transaction() else { return false };
            let hit = self.x(
                "UPDATE jobs SET status='done',step=4,summary=?,path=?,result_text=?,finished=?,error=NULL,plan=? WHERE id=? AND status=? AND started IS ?",
                (&f.summary, &f.path, &f.text, at, plan.to_string(), jid, j.s("status"), j.of("started")),
            );
            if hit == 0 {
                return false;
            }
            // 자식이 끝났다고 보이기 전에 그 아래의 반환 대기도 함께 남겨야 한다.
            if !crate::agents::left::stage(self, &j, f, at) {
                return false;
            }
            if !j.b("parent") {
                self.insert_done(j.s("title"), j.s("cat"), f, Some(jid), j.os("topic"), at);
            }
            if tx.commit().is_err() {
                return false;
            }
        }
        self.changed();
        if !j.b("parent") {
            self.tell_done(j.s("title"), j.s("cat"), f, Some(jid));
        }
        true
    }

    /// 일이 아닌 끝난 것(예약이 바로 한 것 등)을 결과에 올린다.
    pub fn add_done(&self, title: &str, cat: &str, f: &Finish) {
        self.insert_done(title, cat, f, None, None, now());
        self.changed();
        self.tell_done(title, cat, f, None);
    }

    fn insert_done(&self, title: &str, cat: &str, f: &Finish, jid: Option<i64>, topic: Option<&str>, at: f64) {
        let cat = if cat.is_empty() { "작업실" } else { cat };
        self.x("INSERT INTO done(job_id,title,cat,at,path,summary,topic,fresh) VALUES(?,?,?,?,?,?,?,1)", (jid, title, cat, at, &f.path, &f.summary, topic));
    }

    fn tell_done(&self, title: &str, cat: &str, f: &Finish, jid: Option<i64>) {
        let nid = jid.map(|j| format!("done-{j}")).unwrap_or_else(|| format!("done-{}", head(title, 40)));
        let open = jid.map(|j| format!("done:{j}")).unwrap_or_else(|| "made".into());
        let extra = json!({"path": f.path, "cat": cat, "id": jid, "level": 4, "open": open, "nid": nid});
        self.notify("done", title, f.summary.as_deref().unwrap_or(""), extra);
    }

    /// 끝난 일을 열어 봤다. 바뀐 게 있었으면 true.
    pub fn done_seen(&self, jid: i64) -> bool {
        crate::threads::result_seen(self, jid);
        if self.x("UPDATE done SET fresh=NULL WHERE job_id=? AND fresh=1", [jid]) == 0 {
            return false;
        }
        self.changed();
        self.notify("clear", "", "", json!({"nids": [format!("done-{jid}")]}));
        true
    }

    /// 최근 n 날 동안 하루에 몇 개씩 끝났나(오래된 날부터).
    pub fn done_days(&self, n: i64) -> Vec<i64> {
        let today = midnight(now());
        (0..n)
            .rev()
            .map(|back| {
                let a = midnight(today - back as f64 * 86400.0 + 3600.0);
                self.n("SELECT COUNT(*) FROM done WHERE at>=? AND at<?", (a, midnight(a + 90000.0)))
            })
            .collect()
    }

    /// 서버가 꺼질 때 하던 일은 다시 줄에 세우고, 기다리던 확인 카드는 닫는다. 켤 때 한 번.
    pub fn recover(&self) {
        // 미션을 거느린 프로젝트는 스스로 돌지 않으므로(미션이 돈다) 그대로 둔다. 이어서 시킨 말을 하던 중이었으면 다시 줄에 세운다.
        const MINE: &str = "status='running' AND NOT (IFNULL(kind,'')='project' AND followup IS NULL)";
        for r in self.q(&format!("SELECT id, session_id, followup, hold, report FROM jobs WHERE {MINE}"), []) {
            let keep = r.b("session_id") && !r.b("followup"); // 하던 대화가 있으면 이어서(같은 것을 두 번 보내지 않게)
            let how = if keep || r.b("followup") { "하던 데서 이어서" } else { "처음부터 다시" };
            if !r.b("hold") {
                self.note_quiet(r.i("id"), &format!("서버가 다시 켜져서 이 일을 {how} 합니다."));
            }
            if let Some(report) = crate::work::early::recovered(self, &r) {
                self.x("UPDATE jobs SET report=? WHERE id=?", (report.to_string(), r.i("id")));
            }
            if keep {
                self.x("UPDATE jobs SET followup=? WHERE id=?", (RECOVER_AGAIN, r.i("id")));
            }
        }
        self.x(&format!("UPDATE jobs SET status='queued', step=1 WHERE {MINE}"), []);
        // 시작 전 브리프 카드는 닫지 않는다: 답을 기다리는 쪽이 꺼진 AI 가 아니라 줄 세우기다
        self.x("UPDATE asks SET status='expired', decided=? WHERE status='pending' AND blocking=1 AND IFNULL(kind,'')!='시작 전'", [now()]);
        self.x(
            "UPDATE talk SET done=1, failed=1, text=CASE WHEN text='' THEN '서버가 다시 켜져서 답이 끊겼어요. 다시 물어봐 주세요.' ELSE text END WHERE done=0",
            [],
        );
    }

    // ---- 결과로 배우기: 어느 AI 가 어떤 종류의 일을 어떻게 끝냈는지
    /// what: done 끝냄 · failed 끝까지 못 감 · up 좋아요 · down 별로 · redo 다시 시킴 · fix 검토에서 고칠 것 · pass 검토 통과
    pub fn mark_job(&self, jid: i64, what: &str, kind: Option<&str>) -> bool {
        const MARKS: [&str; 7] = ["done", "failed", "up", "down", "redo", "fix", "pass"];
        let Some(j) = self.job(jid).filter(|j| j.b("engine") && MARKS.contains(&what)) else { return false };
        let pick = j.json("pick");
        let lv = match j.s("lvl") {
            "easy" => Some(2),
            "normal" => Some(3),
            "hard" => Some(4),
            _ => None,
        };
        let model = j.os("model").or(pick["model"].as_str()).map(String::from);
        let feel = j.s("uses").split(',').any(|u| u == "feel") as i64;
        self.x(
            "INSERT INTO marks(engine,kind,what,job_id,at,model,step,lv,feel) VALUES(?,?,?,?,?,?,?,?,?)",
            (j.s("engine"), kind.or(j.os("need")), what, jid, now(), model, pick["alloc"]["step"].as_i64(), lv, feel),
        );
        true
    }

    /// 끝난 일에 좋아요(1)·별로(-1)를 남기거나 지운다(0).
    pub fn rate_job(&self, jid: i64, rate: i64) -> Option<i64> {
        self.job(jid)?;
        let rate = rate.signum();
        {
            let _g = self.lock();
            self.x("DELETE FROM marks WHERE job_id=? AND what IN ('up','down')", [jid]);
            self.x("UPDATE jobs SET rate=? WHERE id=?", ((rate != 0).then_some(rate), jid));
            if rate != 0 {
                self.mark_job(jid, if rate > 0 { "up" } else { "down" }, None);
            }
        }
        self.changed();
        Some(rate)
    }

    /// 분배표가 배울 기록: 단계가 적힌 표시를 (일, 단계)마다 모은다.
    pub fn alloc_rows(&self, since: f64, days: f64) -> Vec<Row> {
        self.q(
            "SELECT engine, kind AS need, MAX(IFNULL(feel,0)) AS feel, MAX(lv) AS lv, step, MIN(at) AS at, GROUP_CONCAT(what) AS marks FROM marks \
             WHERE at>? AND step IS NOT NULL AND job_id IS NOT NULL GROUP BY job_id, engine, step",
            [since.max(now() - days * 86400.0)],
        )
    }

    /// 최근 days 일 동안의 기록: [{engine, kind, done, failed, up, down}]
    /// 다시 하게 만든 결과(redo)는 끝까지 못 간 것과 같은 무게로 친다. 검토에서 나온 고칠 것(fix)은 검토 통과(pass)와 서로 지우고 남는 만큼만:
    /// 그대로 다 세면 검토를 자주 받는 AI 일수록 나빠 보인다.
    pub fn marks_sum(&self, days: f64) -> Vec<Value> {
        self.q(
            "SELECT engine, kind, SUM(what='done') AS done, SUM(what='up') AS up, SUM(what='down') AS down, \
             SUM(what IN ('failed','redo')) + MAX(0, SUM(what='fix') - SUM(what='pass')) AS failed \
             FROM marks WHERE at>? GROUP BY engine, kind",
            [now() - days * 86400.0],
        )
        .iter()
        .map(|r| json!({"engine": r.v("engine"), "kind": r.v("kind"), "done": r.i("done"), "failed": r.i("failed"), "up": r.i("up"), "down": r.i("down")}))
        .collect()
    }

    // ---- 사용 기록
    /// AI 를 한 번 돌린 기록. u 는 엔진이 준 쓴 양(input_tokens …, cost, ok)과 못 끝낸 까닭(fail).
    pub fn add_run(&self, jid: Option<i64>, kind: &str, started: f64, u: &Value, engine: Option<&str>, model: Option<&str>) {
        let id = self.ins(
            "INSERT INTO runs(job_id,kind,started,finished,input_tokens,output_tokens,cache_read,cache_write,cost,duration_ms,turns,ok) VALUES(?,?,?,?,?,?,?,?,?,?,?,?)",
            (
                jid, kind, started, now(), int(&u["input_tokens"]), int(&u["output_tokens"]), int(&u["cache_read"]), int(&u["cache_write"]),
                num(&u["cost"]), int(&u["duration_ms"]), int(&u["turns"]), truthy(&u["ok"]) as i64,
            ),
        );
        let more = (int(&u["gemini"]), engine, model.filter(|m| !m.is_empty()), u["fail"].as_str(), id);
        self.x("UPDATE runs SET gemini=?, engine=?, model=?, fail=? WHERE id=?", more);
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::store::tools::memory_store;

    pub fn job(s: &Store, title: &str) -> i64 {
        s.add_job(NewJob {
            raw: title.into(),
            title: title.into(),
            cat: "작업실".into(),
            status: "queued".into(),
            plan: json!([{"t": "하기", "s": "w"}]),
            ..Default::default()
        })
    }

    #[test]
    fn a_job_runs_to_the_end_once() {
        let s = memory_store();
        let id = job(&s, "보고서 쓰기");
        s.update_job(id, json!({"status": "running", "started": 10.0}));
        assert!(s.finish_job(id, Finish { summary: Some("다 썼어요.".into()), ..Default::default() }));
        assert!(!s.finish_job(id, Finish::default()), "두 번 끝나지 않는다");
        let j = s.job(id).unwrap();
        assert_eq!((j.s("status"), j.s("summary")), ("done", "다 썼어요."));
        assert_eq!(j.v("plan")[0]["s"], "d");
        assert_eq!(s.n("SELECT COUNT(*) FROM done WHERE job_id=?", [id]), 1);
        assert!(s.done_seen(id) && !s.done_seen(id));
    }

    #[test]
    fn what_a_review_found_counts_only_beyond_what_it_passed() {
        let s = memory_store();
        let marked = |ai: &str, marks: &[&str]| {
            let id = job(&s, "코드");
            s.update_job(id, json!({"engine": ai, "need": "code"}));
            marks.iter().for_each(|m| assert!(s.mark_job(id, m, None)));
        };
        marked("claude", &["done", "redo", "fix", "pass", "pass", "up"]);
        marked("codex", &["fix", "pass", "fix", "fix"]);
        let sums = s.marks_sum(1.0);
        let of = |ai: &str| sums.iter().find(|r| r["engine"] == ai).unwrap();
        assert_eq!(*of("claude"), json!({"engine": "claude", "kind": "code", "done": 1, "failed": 1, "up": 1, "down": 0}));
        assert_eq!(of("codex")["failed"], 2);
    }

    #[test]
    fn a_restart_puts_running_jobs_back_in_line() {
        let s = memory_store();
        let id = job(&s, "하던 일");
        s.update_job(id, json!({"status": "running", "session_id": "abc"}));
        let t = s.add_talk("hub", "", false, Value::Null);
        s.recover();
        let j = s.job(id).unwrap();
        assert_eq!((j.s("status"), j.s("followup")), ("queued", RECOVER_AGAIN));
        assert!(s.talk_list(5).iter().any(|x| x["id"] == t && x["failed"] == true));
    }
}
