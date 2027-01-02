//! 일 하나를 화면에 보일 모양으로(job_public)와, 펼쳤을 때 단계마다 보일 것(job_step_details).
use super::*;
use crate::models;

/// jobs.report 를 화면용 전체 보고로. 문지기(gate) 기록은 판정만 남긴다.
pub fn report_full(v: &Value) -> Value {
    let d = match v {
        Value::String(s) => parse(s),
        v => v.clone(),
    };
    if !truthy(&d["head"]) {
        return Value::Null;
    }
    let mut out = json!({});
    for k in ["head", "changes", "evidence", "missed", "said", "level", "early"] {
        if truthy(&d[k]) {
            out[k] = d[k].clone();
        }
    }
    let g = &d["gate"];
    let by = g["by"].as_str().filter(|s| !s.is_empty()).unwrap_or("rule");
    let ok = g.get("ok").map(truthy).unwrap_or(true);
    out["checked"] = json!({"by": by, "ok": ok, "fixed": g["fixed"].as_array().cloned().unwrap_or_default()});
    out
}

/// 끝남 카드에 실을 가벼운 모양: head, changes, missed, evidence_n.
pub fn report_card(v: &Value) -> Value {
    let d = report_full(v);
    if d.is_null() {
        return Value::Null;
    }
    let mut out = json!({"head": d["head"], "changes": d.get("changes").cloned().unwrap_or(json!([]))});
    if truthy(&d["missed"]) {
        out["missed"] = d["missed"].clone();
    }
    if let Some(e) = d["evidence"].as_array() {
        out["evidence_n"] = json!(e.len());
    }
    out
}

/// 있는 칸만 골라 옮긴다.
fn pick_keys(from: &Value, keys: &[&str]) -> Map<String, Value> {
    keys.iter().filter_map(|k| from.get(*k).filter(|v| !v.is_null()).map(|v| (k.to_string(), v.clone()))).collect()
}

const PICK_META: [&str; 7] = ["engine", "model", "model_label", "effort", "effort_label", "effort_step", "effort_of"];

/// 단계에 모델·노력이 비어 있으면 같은 AI 의 pick 정보를 채운다.
pub(crate) fn fill_step_meta(steps: &mut [Value], pick: &Value) {
    let meta = pick_keys(pick, &["engine", "model", "model_label", "effort", "effort_label"]);
    if meta.is_empty() {
        return;
    }
    let same = |who: &str| {
        let a = models::family(who, "");
        who.is_empty() || a == models::family(st(&pick["label"]), "") || a == models::family(st(&pick["engine"]), "")
    };
    for p in steps.iter_mut().filter_map(|p| p.as_object_mut()) {
        let has = |k: &str| p.get(k).is_some_and(truthy);
        if p.get("job_id").is_some_and(|v| !v.is_null()) || ["model", "model_label", "effort", "effort_label"].iter().any(|k| has(k)) {
            continue;
        }
        if same(p.get("who").map(st).unwrap_or("")) {
            p.extend(meta.clone());
        }
    }
}

/// 일을 맡은 AI: 고른 까닭까지 든 것, 이름, 바란 모델, 노력
struct Who {
    pick: Value,
    engine: Option<String>,
    want: Option<String>,
    effort: Option<String>,
}
impl Who {
    fn of(j: &Row) -> Who {
        let text = |k| j.os(k).map(String::from);
        Who { pick: models::display_pick(j), engine: text("engine"), want: text("want"), effort: text("effort") }
    }
    /// 제 것이 비어 있으면 다른 일의 것을 빌려 온다
    fn borrow(&mut self, k: Who) {
        self.pick = k.pick;
        self.engine = self.engine.take().or(k.engine);
        self.want = self.want.take().or(k.want);
        self.effort = self.effort.take().or(k.effort);
    }
}

/// 일이 남긴 것: 보고, 결과, 넘겨받은 기록, 평가, 시작 전 어림, 멈춘 까닭
fn outcome(j: &Row, d: &mut Value) {
    let rep = report_full(j.v("report"));
    if !rep.is_null() {
        d["report"] = rep;
    }
    let handoff = j.json("handoff");
    if handoff.is_object() {
        d["handoff"] = handoff; // 끊겨서 다른 AI 가 넘김 파일로 이어받은 기록
    }
    if j.b("summary") || j.b("path") {
        d["result"] = json!({"summary": j.s("summary"), "path": j.os("path")});
    }
    if j.b("rate") {
        d["rate"] = j.v("rate").clone();
    }
    let finish = j.json("finish");
    if finish.is_object() {
        d["finish"] = finish; // 완주: 기준 가운데 몇 개가 통과했나. 자세한 것은 /jobs/N/finish
    }
    if let Some(h) = crate::work::hold::public(j) {
        d["hold"] = h; // 멈춰 뒀거나 풀리기를 기다리는 까닭
    }
    if let Value::Object(mut e) = j.json("est") {
        // 시작 전 어림: 걸릴 시간과 사용 한도
        e.retain(|k, v| k != "at" && !v.is_null());
        d["estimate"] = Value::Object(e);
    }
    if j.s("status") == "failed" {
        d["failed"] = json!(true);
        d["error"] = json!(j.os("error").unwrap_or("문제가 생겨 멈췄어요."));
    }
}

impl Store {
    /// 프로젝트에 딸린 미션과 검토(만든 순서대로).
    pub fn children(&self, pid: i64) -> Vec<Row> {
        self.q("SELECT * FROM jobs WHERE parent=? ORDER BY id", [pid]).into_iter().map(decode_job).collect()
    }

    /// 화면용 미션 목록.
    pub fn missions_public(&self, pid: i64) -> Vec<Value> {
        let waiting = self.waiting_ids();
        self.children(pid)
            .iter()
            .filter(|k| !(k.s("status") == "canceled" && k.s("kind") == "review"))
            .map(|k| {
                let status = k.s("status");
                let mark = match status {
                    "done" => "d",
                    "running" => "c",
                    "failed" | "canceled" => "f",
                    _ => "w",
                };
                let editable = ["planning", "queued", "failed", "canceled"].contains(&status);
                let mut d = json!({
                    "id": k.i("id"), "title": k.s("title"), "s": mark, "kind": k.os("kind").unwrap_or("mission"), "status": status,
                    "editable": editable,
                });
                let pick = models::display_pick(k);
                for (to, from) in [("who", "label"), ("why", "why")] {
                    if truthy(&pick[from]) {
                        d[to] = pick[from].clone();
                    }
                }
                d.as_object_mut().unwrap().extend(pick_keys(&pick, &PICK_META));
                for key in ["engine", "model", "effort", "want"] {
                    if !truthy(&d[key]) && k.b(key) {
                        d[key] = k.v(key).clone();
                    }
                }
                if status == "done" && (k.b("summary") || k.b("path")) {
                    d["result"] = json!({"summary": k.s("summary"), "path": k.os("path")});
                }
                if status == "failed" {
                    d["error"] = json!(k.os("error").unwrap_or("문제가 생겨 멈췄어요."));
                }
                if waiting.contains(&k.i("id")) {
                    d["waiting"] = json!(true);
                }
                d
            })
            .collect()
    }

    /// 화면의 일 한 장. 조각이 더할 것(지금 하는 것 한 줄, 스레드의 프로젝트 이름)은 threads 가 준다.
    pub fn job_public(&self, j: &Row) -> Value {
        let status = j.s("status");
        let live = ["planning", "queued", "running"].contains(&status);
        let (mut plan, mut who) = (plan_of(j), Who::of(j));
        let mut d = json!({"id": j.i("id"), "raw": j.s("raw"), "title": j.s("title"), "cat": j.s("cat"), "step": j.i("step"), "status": status, "plan": []});
        if j.s("kind") == "project" {
            self.with_missions(j, &mut d, &mut plan, &mut who);
        }
        if live && j.b("followup") && !plan.is_empty() && plan.iter().all(|p| p["s"] == "d") {
            plan = self.plan_going_on(j, plan);
        }
        if let Some(t) = crate::threads::job_topic(self, j) {
            d["topic"] = json!(t);
        }
        if status == "running" || status == "planning" {
            if let Some(line) = crate::threads::job_now(j) {
                if let Some(full) = crate::threads::job_now_full(j, &line) {
                    d["now_full"] = json!(full);
                }
                d["now"] = json!(line);
            }
        }
        for (k, v) in [("engine", who.engine), ("want", who.want), ("effort", who.effort)] {
            if let Some(v) = v {
                d[k] = json!(v);
            }
        }
        if truthy(&who.pick) {
            d["pick"] = Value::Object(pick_keys(
                &who.pick,
                &["engine", "label", "why", "by", "need", "model", "model_label", "effort", "effort_label", "effort_step", "effort_of"],
            ));
            fill_step_meta(&mut plan, &who.pick);
        }
        d["plan"] = json!(plan);
        outcome(j, &mut d);
        d
    }

    /// 미션으로 나눈 일: 단계 목록이 곧 미션 목록이다. 미션이 하나뿐이면 그 단계와 맡은 AI 를 이 일의 것으로 보인다.
    fn with_missions(&self, j: &Row, d: &mut Value, plan: &mut Vec<Value>, who: &mut Who) {
        d["kind"] = json!("project");
        let ms = self.missions_public(j.i("id"));
        if !ms.is_empty() {
            let missions: Vec<&Value> = ms.iter().filter(|m| m["kind"] == "mission").collect();
            let kid = (missions.len() == 1).then(|| self.job(int(&missions[0]["id"]))).flatten();
            if !j.b("followup") {
                // 끝난 뒤 이어서 시킨 말을 하는 중이면 그 일의 단계를 그대로 둔다
                *plan = match &kid {
                    Some(k) => {
                        let mut p = plan_of(k);
                        fill_step_meta(&mut p, &models::display_pick(k));
                        p.extend(ms.iter().filter(|m| m["kind"] == "review").map(|m| mission_step(m, "w", "다른 AI")));
                        p
                    }
                    None => ms.iter().map(|m| mission_step(m, "c", "AI")).collect(),
                };
            }
            if let Some(k) = kid.filter(|_| !truthy(&who.pick)) {
                who.borrow(Who::of(&k));
            }
            if ms.iter().any(|m| m["waiting"] == true) {
                d["waiting"] = json!(true);
            }
            d["missions"] = json!(ms);
        }
        let council = j.json("council");
        if truthy(&council) {
            d["council"] = council; // 함께 논의한 기록: 계획을 함께 본 AI 와 고친 것, 결과를 검토한 AI
        }
    }

    /// 이어 하는 중인 일이 모두 체크로만 보이지 않게 새 단계를 붙인 목록
    fn plan_going_on(&self, j: &Row, plan: Vec<Value>) -> Vec<Value> {
        let mut row = j.clone();
        row.set("plan", json!(plan));
        let mut plan = self.append_followup_plan(&row, j.s("followup"), None, &[]).as_array().cloned().unwrap_or_default();
        if j.s("status") == "running" {
            if let Some(p) = plan.last_mut().filter(|p| p["s"] == "w") {
                p["s"] = json!("c");
            }
        }
        plan
    }

    /// 일 상세 화면에서 단계를 펼치면 보일 것과, 모두 모은 기록. pub_plan 은 job_public 이 준 plan.
    pub fn job_step_details(&self, j: &Row, plan: &[Value]) -> (Vec<Value>, Vec<Value>) {
        let own = j.v("notes").as_array().cloned().unwrap_or_default();
        if plan.is_empty() {
            return (vec![], own);
        }
        let mut s = Slots::new(plan.len());
        let cur = current_step(plan);
        if j.s("kind") == "project" {
            self.project_details(j, plan, &own, cur, &mut s);
        } else {
            for n in &own {
                s.note(n["step"].as_i64().map(|i| i as usize).filter(|i| *i < plan.len()).unwrap_or(cur), n);
            }
            s.doing(cur, j);
            if j.s("status") == "failed" {
                s.put(cur, "error", j.os("error").map(String::from));
            }
        }
        let (details, merged) = s.finish(plan);
        (details, if j.s("kind") == "project" { merged } else { own })
    }

    fn project_details(&self, j: &Row, plan: &[Value], own: &[Value], cur: usize, s: &mut Slots) {
        let kids = self.children(j.i("id"));
        let council = j.json("council");
        let missions: Vec<&Row> = kids.iter().filter(|k| k.s("kind") != "review").collect();
        if let (Some(kid), 1, false) = (missions.first(), missions.len(), j.b("followup")) {
            let steps = plan_of(kid);
            let len = steps.len().min(plan.len());
            let at = if steps.is_empty() { cur } else { current_step(&steps) };
            for n in kid.v("notes").as_array().into_iter().flatten() {
                let to = n["step"].as_i64().map(|i| i as usize).filter(|i| *i < len).unwrap_or(at);
                s.note(to, n);
            }
            if at < len {
                s.doing(at, kid);
                if kid.s("status") == "failed" {
                    s.put(at, "error", kid.os("error").map(String::from));
                }
            }
        }
        for (i, p) in plan.iter().enumerate() {
            let Some(c) = kids.iter().find(|k| p["job_id"] == *k.v("id")) else { continue };
            s.child(i, c, j.s("raw"));
            let rv = &council["review"];
            if c.s("kind") == "review" && s.rows[i].get("summary").is_none() && truthy(&rv["by"]) {
                let word = match (rv["ok"].as_bool(), truthy(&rv["fixed"])) {
                    (Some(true), _) => "통과",
                    (_, true) => "고칠 점을 찾아 반영했어요",
                    (None, _) => "검토를 마쳤어요",
                    _ => "고칠 점을 찾았어요",
                };
                s.put(i, "summary", Some(format!("{} 검토: {word}", st(&rv["by"]))));
            }
        }
        // 프로젝트 자체에 적힌 기록도 함께(검토 이야기는 검토 단계로)
        let review = plan.iter().position(|p| kids.iter().any(|k| k.s("kind") == "review" && p["job_id"] == *k.v("id")));
        for n in own {
            let to = n["step"].as_i64().map(|i| i as usize).filter(|i| *i < plan.len());
            let to = to.or(review.filter(|_| st(&n["t"]).contains("검토"))).unwrap_or(cur);
            s.note(to, n);
        }
    }
}

/// 미션 하나를 단계 한 줄로. 멈춘 것은 held 표시로 보인다.
fn mission_step(m: &Value, held: &str, who: &str) -> Value {
    let s = if m["s"] == "f" { json!(held) } else { m["s"].clone() };
    let mut row = json!({"t": m["title"], "who": m.get("who").cloned().unwrap_or(json!(who)), "s": s, "job_id": m["id"], "editable": truthy(&m["editable"])});
    row.as_object_mut().unwrap().extend(pick_keys(m, &["engine", "model", "model_label", "effort", "effort_label", "want"]));
    row
}

/// 지금 하는 단계(없으면 아직 안 한 첫 단계, 그것도 없으면 마지막).
fn current_step(plan: &[Value]) -> usize {
    plan.iter().position(|p| p["s"] == "c").or_else(|| plan.iter().position(|p| p["s"] == "w" || p["s"].is_null())).unwrap_or(plan.len().saturating_sub(1))
}

/// 맡긴 글(body)에서 사람에게 보일 만큼만. 받은 글과 같으면 비운다.
fn trim_body(body: &str, raw: &str) -> Option<String> {
    let mut b = body.trim();
    for tag in ["[플롭 고치기]", "[바뀐 요청]"] {
        b = b.strip_prefix(tag).unwrap_or(b).trim();
    }
    if one_line(b) == one_line(raw) {
        return None;
    }
    b = b.split("\n\n[첨부]").next().unwrap_or("").split("\n\n[붙임").next().unwrap_or("");
    let text = b.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('[')).collect::<Vec<_>>().join(" ");
    (!text.is_empty()).then(|| cut(&text, 220))
}

/// 단계마다 모으는 칸.
struct Slots {
    rows: Vec<Map<String, Value>>,
    notes: Vec<Vec<Value>>,
}

impl Slots {
    fn new(n: usize) -> Slots {
        Slots { rows: vec![Map::new(); n], notes: vec![vec![]; n] }
    }

    fn put(&mut self, i: usize, k: &str, v: Option<String>) {
        if let (Some(row), Some(v)) = (self.rows.get_mut(i), v.map(|v| v.trim().to_string()).filter(|v| !v.is_empty())) {
            row.entry(k).or_insert(json!(v));
        }
    }

    fn note(&mut self, i: usize, n: &Value) {
        let t = st(&n["t"]).trim();
        let Some(list) = self.notes.get_mut(i).filter(|_| !t.is_empty()) else { return };
        let same = |o: &Value| int(&o["at"]) == int(&n["at"]) && o["t"] == t;
        if !list.iter().any(same) {
            list.push(json!({"at": n["at"], "t": t, "step": i}));
        }
    }

    fn child(&mut self, i: usize, c: &Row, raw: &str) {
        for n in c.v("notes").as_array().into_iter().flatten() {
            self.note(i, n);
        }
        self.put(i, "summary", c.os("summary").map(String::from));
        if c.s("status") == "failed" {
            self.put(i, "error", c.os("error").map(String::from));
        }
        if c.s("kind") != "review" {
            self.put(i, "body", trim_body(c.s("body"), raw));
        }
        let subs: Vec<Value> = plan_of(c)
            .iter()
            .filter(|p| !st(&p["t"]).trim().is_empty())
            .map(|p| json!({"t": st(&p["t"]).trim(), "s": p["s"].as_str().unwrap_or("w")}))
            .collect();
        if !subs.is_empty() {
            self.rows[i].entry("substeps").or_insert(json!(subs));
        }
        self.doing(i, c);
    }

    /// 하는 중인 일의 한 줄. 줄인 말과 줄이지 않은 글은 늘 같은 일의 것으로 함께 넣는다.
    fn doing(&mut self, i: usize, j: &Row) {
        if j.s("status") != "running" || self.rows.get(i).is_none_or(|r| r.contains_key("now")) {
            return;
        }
        if let Some(line) = crate::threads::job_now(j) {
            self.put(i, "now_full", crate::threads::job_now_full(j, &line));
            self.put(i, "now", Some(line));
        }
    }

    fn finish(mut self, plan: &[Value]) -> (Vec<Value>, Vec<Value>) {
        let mut details = vec![];
        let mut merged = vec![];
        for (i, notes) in self.notes.iter_mut().enumerate() {
            notes.sort_by(|a, b| num(&a["at"]).total_cmp(&num(&b["at"])));
            merged.extend(notes.iter().cloned());
            let mut d = json!({"index": i, "notes": notes[notes.len().saturating_sub(40)..]});
            let m = d.as_object_mut().unwrap();
            m.extend(pick_keys(&plan[i], &["started", "finished", "dur_ms", "failed_at", "fail_reason"]));
            for k in ["summary", "error", "body", "now", "now_full", "substeps"] {
                if let Some(v) = self.rows[i].shift_remove(k) {
                    m.insert(k.into(), v);
                }
            }
            details.push(d);
        }
        merged.sort_by(|a, b| num(&a["at"]).total_cmp(&num(&b["at"])));
        let from = merged.len().saturating_sub(150);
        (details, merged.split_off(from))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::tools::memory_store;

    #[test]
    fn a_split_job_shows_its_missions_as_steps() {
        let s = memory_store();
        let p = s.add_job(NewJob {
            title: "앱 만들기".into(),
            raw: "앱 만들어 줘".into(),
            kind: Some("project".into()),
            status: "running".into(),
            ..Default::default()
        });
        for (t, st_) in [("화면 짜기", "done"), ("서버 짜기", "running")] {
            let m = s.add_job(NewJob { title: t.into(), kind: Some("mission".into()), parent: Some(p), status: "queued".into(), ..Default::default() });
            s.update_job(m, json!({"status": st_, "engine": "claude", "pick": {"engine": "claude", "label": "Claude"}}));
        }
        let d = s.job_public(&s.job(p).unwrap());
        assert_eq!(d["plan"][0]["t"], "화면 짜기");
        assert_eq!((&d["plan"][0]["s"], &d["plan"][1]["s"], &d["plan"][1]["who"]), (&json!("d"), &json!("c"), &json!("Claude")));
        assert_eq!(d["missions"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn a_running_mission_sends_its_long_line_whole() {
        let s = memory_store();
        let p = s.add_job(NewJob { title: "앱".into(), kind: Some("project".into()), status: "running".into(), ..Default::default() });
        let m = s.add_job(NewJob { title: "서버".into(), kind: Some("mission".into()), parent: Some(p), status: "queued".into(), ..Default::default() });
        s.add_job(NewJob { title: "화면".into(), kind: Some("mission".into()), parent: Some(p), status: "queued".into(), ..Default::default() });
        s.update_job(m, json!({"status": "running"}));
        let long = "빠진 자료를 넣고 순서를 맞췄어요 ".repeat(5) + "끝";
        s.note(m, &long);
        let j = s.job(p).unwrap();
        let plan = s.job_public(&j)["plan"].as_array().unwrap().clone();
        let (steps, _) = s.job_step_details(&j, &plan);
        assert!(st(&steps[0]["now"]).ends_with('…'));
        assert_eq!(steps[0]["now_full"], json!(long));
    }

    #[test]
    fn a_step_just_begun_sends_its_long_line_whole() {
        let long = "빠진 자료를 넣고 순서를 맞췄어요 ".repeat(5) + "끝";
        let (before, after) = (json!([{"t": "읽기", "s": "c"}, {"t": "쓰기", "s": "w"}]), json!([{"t": "읽기", "s": "d"}, {"t": "쓰기", "s": "c"}]));
        for split in [true, false] {
            let s = memory_store();
            let kind = split.then(|| "project".to_string());
            let top = s.add_job(NewJob { title: "앱".into(), kind, status: "running".into(), ..Default::default() });
            let id = match split {
                true => {
                    s.add_job(NewJob { title: "서버".into(), kind: Some("mission".into()), parent: Some(top), status: "queued".into(), ..Default::default() })
                }
                false => top,
            };
            s.update_job(id, json!({"status": "running", "plan": before}));
            s.note(id, &long);
            s.update_job(id, json!({"plan": after})); // 단계만 넘어가고 새 단계의 기록은 아직 없다
            let j = s.job(top).unwrap();
            let plan = s.job_public(&j)["plan"].as_array().unwrap().clone();
            let (steps, _) = s.job_step_details(&j, &plan);
            assert_eq!((&steps[0]["notes"][0]["t"], &steps[1]["notes"]), (&json!(long), &json!([])), "나눠 맡음 {split}");
            assert!(st(&steps[1]["now"]).ends_with('…'), "나눠 맡음 {split}");
            assert_eq!(steps[1]["now_full"], json!(long), "나눠 맡음 {split}");
        }
    }

    #[test]
    fn a_long_line_goes_out_both_cut_and_whole() {
        let s = memory_store();
        let id = s.add_job(NewJob { title: "글".into(), status: "running".into(), ..Default::default() });
        s.note(id, "초안을 쓰고 있어요");
        assert!(s.job_public(&s.job(id).unwrap())["now_full"].is_null());
        let long = "계획을 함께 봤어요: ".to_string() + &"빠진 자료를 넣고 순서를 맞췄어요 ".repeat(5) + "끝";
        s.note(id, &long);
        let d = s.job_public(&s.job(id).unwrap());
        assert!(st(&d["now"]).ends_with('…'));
        assert_eq!(d["now_full"], json!(long));
    }

    #[test]
    fn notes_land_on_their_step() {
        let s = memory_store();
        let id = s.add_job(NewJob {
            title: "글".into(),
            plan: json!([{"t": "읽기", "s": "d"}, {"t": "쓰기", "s": "c"}]),
            status: "running".into(),
            ..Default::default()
        });
        s.note(id, "초안을 쓰고 있어요");
        let j = s.job(id).unwrap();
        let (steps, all) = s.job_step_details(&j, &plan_of(&j));
        assert_eq!(steps[1]["notes"][0]["t"], "초안을 쓰고 있어요");
        assert_eq!(all.len(), 1);
    }

    #[test]
    fn reports_keep_the_verdict_only() {
        let r = report_full(&json!({"head": "고쳤어요", "gate": {"ok": false, "by": "claude", "raw": "…"}, "evidence": ["a"]}));
        assert_eq!(r["checked"], json!({"by": "claude", "ok": false, "fixed": []}));
        assert_eq!(report_card(&r)["evidence_n"], 1);
        assert!(report_full(&json!("{}")).is_null());
    }
}
