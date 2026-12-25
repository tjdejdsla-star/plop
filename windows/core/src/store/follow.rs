//! 끝난 일에 이어 시키기: 말을 붙여 다시 세우고, 단계 목록에 이어 하기 단계를 더하거나 뗀다.
use super::*;
use regex::Regex;
use std::sync::LazyLock;

impl Store {
    /// 기다리는 일들의 맨 앞자리.
    pub fn top_pos(&self, j: &Row) -> f64 {
        let top = self.one("SELECT MIN(pos) m FROM jobs WHERE status IN ('planning','queued')", []).and_then(|r| r.of("m"));
        top.unwrap_or(j.f("pos")) - 1.0
    }

    /// 끝난(멈춘) 일에 이어 시킬 말을 붙여 맨 앞에 다시 세운다. 그사이 상태가 바뀌었으면 false.
    pub fn requeue_followup(&self, j: &Row, text: &str, label: Option<&str>, extra: Value) -> bool {
        let Some(cur) = self.job(j.i("id")) else { return false };
        if cur.s("status") != j.s("status") {
            return false;
        }
        let mut f = json!({
            "status": "queued", "step": 1, "followup": text,
            "pos": self.top_pos(&cur),
            "plan": self.append_followup_plan(&cur, text, label, &[]),
        });
        for (k, v) in extra.as_object().into_iter().flatten() {
            f[k] = v.clone();
        }
        let hit = self.update_job_if(j.i("id"), j.s("status"), f);
        if hit {
            crate::threads::again(self, &cur, text, label.is_none());
        }
        hit
    }

    /// 앞서 끝낸 단계는 모두 체크해 두고, 그 아래에 이어 하기 새 단계(followup=N)를 덧붙인다.
    pub fn append_followup_plan(&self, j: &Row, text: &str, label: Option<&str>, steps: &[String]) -> Value {
        let mut plan: Vec<Value> = plan_of(j).into_iter().filter(|p| p.is_object()).collect();
        if j.s("kind") == "project" && !plan.iter().any(|p| truthy(&p["followup"])) {
            let base = self.project_steps(j.i("id"));
            if !base.is_empty() {
                plan = base;
            }
        }
        if plan.iter().any(|p| truthy(&p["followup"]) && p["s"] != "d") {
            return json!(plan);
        }
        for p in plan.iter_mut().filter_map(|p| p.as_object_mut()) {
            p.insert("s".into(), json!("d"));
            p.shift_remove("editable");
            p.shift_remove("job_id");
        }
        let next = plan.iter().map(|p| int(&p["followup"])).max().unwrap_or(0) + 1;
        let who = st(&j.json("pick")["label"]).to_string();
        let mut titles: Vec<String> = steps.iter().map(|s| head(s.trim(), 32)).filter(|s| !s.is_empty()).take(3).collect();
        if titles.is_empty() {
            titles.push(match label.map(|l| head(l.trim(), 32)).filter(|l| !l.is_empty()) {
                Some(l) => l,
                None => followup_label(text),
            });
        }
        for t in titles {
            let mut row = json!({"t": t, "s": "w", "followup": next});
            if !who.is_empty() {
                row["who"] = json!(who);
            }
            plan.push(row);
        }
        json!(plan)
    }

    /// 미션으로 나눈 일의 단계를 한 줄씩(모두 끝낸 것으로).
    fn project_steps(&self, pid: i64) -> Vec<Value> {
        let ms = self.missions_public(pid);
        let done = |m: &Value, who: &str| json!({"t": m["title"], "who": m.get("who").cloned().unwrap_or(json!(who)), "s": "d"});
        let one: Vec<&Value> = ms.iter().filter(|m| m["kind"] == "mission").collect();
        if one.len() == 1 {
            if let Some(kid) = self.job(int(&one[0]["id"])) {
                let mut base = plan_of(&kid);
                base.extend(ms.iter().filter(|m| m["kind"] == "review").map(|m| done(m, "다른 AI")));
                return base;
            }
        }
        ms.iter().map(|m| done(m, "AI")).collect()
    }

    /// 이어서 시키던 것을 그만둘 때, 끝나지 않은 마지막 이어 하기 단계만 떼어 낸다.
    pub fn drop_pending_followup_plan(&self, j: &Row) -> Value {
        let mut plan = plan_of(j);
        let last = user_turn(j);
        if last > 0 && plan.iter().any(|p| int(&p["followup"]) == last && p["s"] != "d") {
            plan.retain(|p| int(&p["followup"]) != last);
        }
        for p in plan.iter_mut().filter(|p| p.is_object()) {
            p["s"] = json!("d");
        }
        json!(plan)
    }
}

/// jobs.plan 을 단계 목록으로.
pub fn plan_of(j: &Row) -> Vec<Value> {
    j.json("plan").as_array().cloned().unwrap_or_default()
}

/// 이 일에 사용자가 이어 시킨 차례 번호(없으면 0).
pub fn user_turn(j: &Row) -> i64 {
    plan_of(j).iter().map(|p| int(&p["followup"])).max().unwrap_or(0)
}

/// 이어서 시키는 말에서 단계 목록에 보일 짧은 한 줄을 뽑는다.
pub fn followup_label(text: &str) -> String {
    static RAW: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)\(원문:\s*(.+?)\)\s*$").unwrap());
    static PROJ: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s*\(프로젝트:\s*[^)]+\)\s*").unwrap());
    static HEAD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*\[[^\]]+\]\s*").unwrap());
    let mut s = text.trim();
    if let Some((_, rest)) = s.split_once("[바뀐 요청]") {
        s = rest.trim();
    }
    s = s.split("\n\n[첨부]").next().unwrap_or("").split("\n\n[붙임").next().unwrap_or("").trim();
    let from = RAW.captures(s).map(|c| c[1].trim().to_string()).filter(|x| !x.is_empty()).unwrap_or_else(|| s.to_string());
    let s = PROJ.replace_all(&from, " ");
    let s = one_line(&HEAD.replace(&s, ""));
    if s.is_empty() {
        "이어서 작업하기".into()
    } else {
        cut(&s, 32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::jobs::tests::job;
    use crate::store::tools::memory_store;

    #[test]
    fn a_follow_up_adds_one_step() {
        let s = memory_store();
        let id = job(&s, "보고서 쓰기");
        s.update_job(id, json!({"status": "running", "started": 10.0}));
        s.finish_job(id, Finish::default());
        assert!(s.requeue_followup(&s.job(id).unwrap(), "표를 하나 더 넣어 줘", None, Value::Null));
        let j = s.job(id).unwrap();
        assert_eq!(j.s("status"), "queued");
        assert_eq!(j.v("plan")[1], json!({"t": "표를 하나 더 넣어 줘", "s": "w", "followup": 1}));
        assert_eq!(s.drop_pending_followup_plan(&j).as_array().unwrap().len(), 1);
    }

    #[test]
    fn labels_are_short() {
        assert_eq!(followup_label("(프로젝트: 여행) 숙소도 찾아 줘"), "숙소도 찾아 줘");
        assert_eq!(followup_label("[바뀐 요청]\n더 짧게"), "더 짧게");
        assert_eq!(followup_label(""), "이어서 작업하기");
    }
}
