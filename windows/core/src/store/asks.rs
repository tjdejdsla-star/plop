//! 확인 카드(asks 표): AI 가 허용을 물으면 하나 생기고, 답하거나 시간이 지나면 닫힌다.
use super::*;
use crate::threads::text::ask_text;
use crate::{choice, lastask};
use std::time::Duration;

/// 새 확인 카드.
#[derive(Clone, Debug)]
pub struct NewAsk {
    pub kind: String,
    pub title: String,
    /// 명령·파일처럼 하려는 것의 원문
    pub what: String,
    /// 어느 일에서
    pub from: String,
    pub job: Option<i64>,
    pub tool: Option<String>,
    pub input: Value,
    /// 답할 때까지 그 일이 멈춰 있는가
    pub blocking: bool,
    /// 알림은 낸 쪽이 제 말로 한다
    pub quiet: bool,
    /// 몇 초 뒤에 답이 없는 것으로 치는가(None 이면 끝없이)
    pub timeout: Option<f64>,
    pub sig: Option<String>,
    pub cat: Option<String>,
    pub why: Option<String>,
    /// 쉬운 풀이 {say, does[], if_yes, if_no, detail, …}
    pub more: Value,
}

impl Default for NewAsk {
    fn default() -> Self {
        NewAsk {
            kind: String::new(),
            title: String::new(),
            what: String::new(),
            from: String::new(),
            job: None,
            tool: None,
            input: Value::Null,
            blocking: true,
            quiet: false,
            timeout: Some(1800.0),
            sig: None,
            cat: None,
            why: None,
            more: Value::Null,
        }
    }
}

/// 일이 끝난 뒤에도 답할 수 있는 카드인가(원본에 합칠지, 올릴지).
pub fn outlives(a: &Row) -> bool {
    !a.b("blocking") && truthy(&a.json("more")["stay"])
}

impl Store {
    pub fn add_ask(&self, a: NewAsk) -> i64 {
        let title = crate::voice::polish(&a.title, false);
        let why = a.why.as_deref().map(|w| crate::voice::polish(w, true));
        let mut more = a.more;
        if let Some(say) = more["say"].as_str().map(|s| crate::voice::polish(s, true)) {
            more["say"] = json!(say);
        }
        let at = now();
        let input = (!a.input.is_null()).then(|| a.input.to_string());
        let more_text = more.is_object().then(|| more.to_string());
        let id = self.ins(
            "INSERT INTO asks(job_id,kind,title,what,frm,mac,tool_name,tool_input,blocking,created,expires,sig,cat,why,more) VALUES(?,?,?,?,?,0,?,?,?,?,?,?,?,?,?)",
            (a.job, &a.kind, &title, &a.what, &a.from, &a.tool, input, a.blocking as i64, at, a.timeout.map(|t| at + t), &a.sig, &a.cat, why, more_text),
        );
        self.changed();
        if a.quiet {
            return id;
        }
        // 바깥 알림에는 어느 일에서 무엇을 하려는지가 먼저 보이게 한다. 잠금 화면에는 명령 원문 대신 쉬운 말(say)만 쓴다.
        let say = st(&more["say"]).to_string();
        let from = if a.from.is_empty() || a.from == "플롭" { String::new() } else { format!("'{}' 일에서", a.from) };
        // 받는 사람과 제목이 든 줄은 잠금 화면에 쓰지 않는다
        let plain = Some(&more["plain"]).filter(|p| !(p["out"] == true && p["label"] == "내용"));
        let told = if more["plain"].is_object() { plain.map_or("", |p| st(&p["line"])) } else { st(&more["does"][0]) };
        // AI 가 까닭을 적지 않았으면 카드는 하던 단계로 대신하지만, 알림은 어느 일인지를 벌써 말했다
        let said = if more["plain"].is_object() && !say.is_empty() { st(&more["plain"]["why"]) } else { say.as_str() };
        let told = told.replace('\n', " · ");
        let line = [from.as_str(), said, told.as_str()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
        let text = if ["플롭 직접 전송", "플롭 본문 변경", "중요한 작업"].contains(&a.kind.as_str()) {
            title.clone() // 받는 사람과 본문은 plop 의 카드 안에만 둔다
        } else if line.is_empty() {
            a.what.clone()
        } else {
            format!("{line}\n{}", a.what)
        };
        let extra = self.ask(id).map_or(Value::Null, |a| self.ask_extra(&a));
        self.notify("ask", &title, &text, extra);
        id
    }

    /// 확인 카드를 알릴 때 싣는 것. 처음 뜰 때와 다시 울릴 때가 같은 말과 단추를 쓴다.
    pub fn ask_extra(&self, a: &Row) -> Value {
        let (id, card) = (a.i("id"), crate::turn::card::of(self, a));
        // 기억할 수 없는 물음이면 폰 알림의 단추도 둘이다
        let once = card["acts"].as_array().into_iter().flatten().any(|x| x["id"] == "once");
        json!({"two": !once, "id": id, "kind": a.s("kind"), "from": a.s("frm"), "level": 1, "mac": false, "open": format!("ask:{id}"), "nid": format!("ask-{id}"),
            "say": st(&a.json("more")["say"])})
    }

    pub fn ask(&self, aid: i64) -> Option<Row> {
        self.one("SELECT * FROM asks WHERE id=?", [aid])
    }

    /// 허용하거나 거절한다. 이미 답했거나 늦었으면 false.
    pub fn decide(&self, aid: i64, allow: bool, note: Option<&str>) -> bool {
        let late = {
            let _g = self.lock();
            // 고르는 카드는 보기를 골라야만, 마지막 확인은 카드를 열어야만 닫힌다(choice, lastask)
            let Some(a) = self.ask(aid).filter(|a| a.s("status") == "pending" && !choice::is_choice(a) && a.s("kind") != lastask::KIND) else { return false };
            let late = a.of("expires").is_some_and(|e| now() >= e);
            if !late {
                self.close_ask(aid, if allow { "allowed" } else { "denied" }, note);
            }
            late
        };
        if late {
            self.expire_ask(aid);
            return false;
        }
        self.after_decide(aid);
        true
    }

    /// 답이 없는 것으로 닫는다.
    pub fn expire_ask(&self, aid: i64) -> bool {
        let hit = self.close_ask(aid, "expired", None);
        if hit {
            self.after_decide(aid);
        }
        hit
    }

    /// 마지막 확인 카드를 닫는다. 이미 닫혔으면 false.
    pub fn close_last(&self, aid: i64, status: &str, note: &str) -> bool {
        let hit = self.close_ask(aid, status, Some(note));
        if hit {
            self.after_decide(aid);
        }
        hit
    }

    fn close_ask(&self, aid: i64, status: &str, note: Option<&str>) -> bool {
        self.x("UPDATE asks SET status=?, note=?, decided=? WHERE id=? AND status='pending'", (status, note, now(), aid)) > 0
    }

    fn after_decide(&self, aid: i64) {
        let Some(a) = self.ask(aid) else { return };
        if let Some(jid) = a.oi("job_id") {
            let start = a.s("kind") == crate::permissions::START;
            let word = match a.s("status") {
                _ if a.s("kind") == lastask::KIND => a.s("note"),
                "allowed" if start => "시작",
                "denied" if start => "나중에",
                "expired" if start => "답이 없었어요",
                "allowed" => "허용",
                "denied" => "거절",
                "expired" => "답이 없어 자동 거절",
                w => w,
            };
            // 허용한 연결 동작은 자동 허용과 같은 진행 제목을 쓴다. 거절과 만료는 실행으로 보이지 않게 한다.
            let tool = a.s("tool_name");
            let step = (word == "허용" && tool.starts_with("mcp__")).then(|| crate::permissions::step_for(tool, &a.json("tool_input"))).flatten();
            let line = step.map_or_else(|| format!("확인 '{}': {word}", a.s("title")), |step| format!("{word}: {step}"));
            self.note_quiet(jid, &line);
        }
        self.changed();
        self.notify("clear", "", "", json!({"nids": [format!("ask-{aid}")]})); // 한쪽에서 답하면 다른 기기 알림을 지운다
    }

    /// 답이 날 때까지(또는 seconds 초) 기다린다. 그사이 기한이 지나면 자동 거절.
    pub fn wait_ask(&self, aid: i64, seconds: f64) -> Option<Row> {
        self.wait_for(seconds, || {
            let a = self.ask(aid)?;
            if a.s("status") == "pending" && a.of("expires").is_some_and(|e| now() >= e) {
                self.expire_ask(aid);
                return self.ask(aid);
            }
            (a.s("status") != "pending").then_some(a)
        })
        .or_else(|| self.ask(aid))
    }

    /// 이 일이 since 뒤로 카드의 답을 기다린 시간. 겹친 카드는 한 번만 센다.
    pub fn asked_for(&self, jid: i64, since: f64) -> Duration {
        let (mut end, mut sum) = (since, 0.0);
        for r in self.q("SELECT created, IFNULL(decided, ?1) AS till FROM asks WHERE job_id=?2 AND blocking=1 ORDER BY created", rusqlite::params![now(), jid])
        {
            sum += (r.f("till") - r.f("created").max(end)).max(0.0);
            end = end.max(r.f("till"));
        }
        Duration::from_secs_f64(sum)
    }

    /// 확인 카드의 답을 기다리느라 멈춰 있는 일들.
    pub fn waiting_ids(&self) -> std::collections::HashSet<i64> {
        self.q("SELECT DISTINCT job_id FROM asks WHERE status='pending' AND blocking=1 AND job_id IS NOT NULL", []).iter().map(|r| r.i("job_id")).collect()
    }

    /// 기한이 지난 카드를 닫는다(1분마다). 고르는 카드는 choice 가 제 말로 내린다.
    pub fn expire_asks(&self) {
        for a in self.q("SELECT * FROM asks WHERE status='pending' AND expires IS NOT NULL AND expires<?", [now()]) {
            if !choice::is_choice(&a) {
                self.expire_ask(a.i("id"));
            }
        }
    }

    /// 일이 자리를 비웠다: 허용을 기다리던 카드를 닫는다.
    /// 고르는 카드는 일이 끝난 뒤에도 답할 수 있어서, 멈춘 일의 것만 내린다. 끝난 뒤에 묻는 카드는 그대로 둔다.
    pub fn cancel_asks_of(&self, jid: i64) {
        let job = self.job(jid);
        let ended = job.as_ref().is_some_and(|j| ["done", "failed"].contains(&j.s("status")));
        let paused = job.is_some_and(|j| matches!(j.s("status"), "queued" | "running"));
        for a in self.q("SELECT * FROM asks WHERE status='pending' AND job_id=?", [jid]).iter().filter(|a| !outlives(a)) {
            if !choice::is_choice(a) {
                self.expire_ask(a.i("id"));
            } else if !ended && !(paused && choice::required(&a.json("more"))) {
                choice::drop_card(self, a.i("id"), choice::STOPPED);
            }
        }
    }

    /// 확인 카드에 보일 '어느 일에서': 일 번호와 이름, 지금 단계. 미션이면 속한 큰 일을 이름으로, 미션은 part 로.
    pub fn ask_job(&self, jid: Option<i64>) -> Option<Value> {
        let j = self.job(jid?)?;
        // 바깥에서 들어온 글, 붙인 파일의 자리, 어느 일이 보냈는지 적은 표시는 뗀다
        let asked = |r: &Row| head(&one_line(&ask_text(r.s("raw"))), 120);
        let mut d = json!({"id": j.i("id"), "title": j.s("title")});
        if let Some(cur) = plan_of(&j).iter().find(|s| s["s"] == "c") {
            d["step"] = json!(head(st(&cur["t"]), 80));
        }
        if j.b("raw") {
            d["asked"] = json!(asked(&j));
        }
        if let Some(p) = j.oi("parent").and_then(|p| self.job(p)) {
            d["id"] = json!(p.i("id"));
            d["part"] = d["title"].take();
            d["title"] = json!(if p.b("title") { p.s("title") } else { j.s("title") });
            if p.b("raw") {
                d["asked"] = json!(asked(&p));
            }
        }
        Some(d)
    }

    /// 화면의 확인 카드 한 장.
    pub fn ask_card(&self, a: &Row) -> Value {
        let mut d = json!({"id": a.i("id"), "kind": a.s("kind"), "title": a.s("title"), "what": a.s("what"), "from": a.s("frm")});
        if a.b("sig") {
            d["remember"] = json!(true); // 허용하면 같은 종류는 다음부터 묻지 않음
        }
        if let Some(cat) = a.os("cat") {
            d["cat"] = json!(cat);
            if CARD_ALWAYS.contains(&cat) && a.b("sig") {
                d["can_always"] = json!(true);
            }
        }
        if let Some(why) = a.os("why") {
            d["why"] = json!(why);
        }
        if let Some(j) = self.ask_job(a.oi("job_id")) {
            d["job"] = j;
        }
        let more = a.json("more");
        for k in ["say", "does", "if_yes", "if_no", "detail"] {
            if truthy(&more[k]) {
                d[k] = more[k].clone();
            }
        }
        // 앱이 앞말을 붙여 보여 준다
        for (k, lead) in [("if_yes", "허용하면 "), ("if_no", "거절하면 ")] {
            if let Some(rest) = d[k].as_str().and_then(|s| s.strip_prefix(lead)).map(String::from) {
                d[k] = json!(rest);
            }
        }
        // 사본 올리기에서 같은 설명이 두 번 오면 한 번만 보낸다
        if truthy(&more["ship"]) && d["why"].is_string() && d["if_yes"] == d["why"] {
            d.as_object_mut().unwrap().shift_remove("if_yes");
        }
        if truthy(&more["brief"]) || truthy(&more["ship"]) || a.s("kind") == "고르기" {
            for (k, v) in crate::pieces::ask_choices(&more) {
                d[k] = v;
            }
        }
        let left = |end: f64| json!(((end - now()) / 60.0).floor().max(0.0) as i64);
        if more["src"].is_object() {
            // plop 밖에서 도는 AI 가 묻는 카드. 늘 직접 정한다.
            let src = &more["src"];
            d["src"] = json!({});
            for k in ["app", "label", "where", "cwd", "mode"] {
                if truthy(&src[k]) {
                    d["src"][k] = src[k].clone();
                }
            }
            let m = d.as_object_mut().unwrap();
            m.shift_remove("can_always");
            m.shift_remove("remember");
            if truthy(&src["until"]) {
                d["left_min"] = left(num(&src["until"]));
            }
        } else if let Some(end) = a.of("expires") {
            d["left_min"] = left(end); // 이만큼 지나면 답이 없는 것으로 치고 넘어간다
        }
        d
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::tools::memory_store;

    #[test]
    fn one_answer_counts() {
        let s = memory_store();
        let id =
            s.add_ask(NewAsk {
                kind: "명령".into(), title: "명령을 실행할까요?".into(), what: "git push".into(), from: "올리기".into(), ..Default::default()
            });
        assert!(s.decide(id, true, None));
        assert!(!s.decide(id, false, None));
        assert_eq!(s.wait_ask(id, 0.0).unwrap().s("status"), "allowed");
    }

    #[test]
    fn a_late_answer_is_refused() {
        let s = memory_store();
        let id = s.add_ask(NewAsk { title: "해도 될까요?".into(), timeout: Some(-1.0), ..Default::default() });
        assert!(!s.decide(id, true, None));
        assert_eq!(s.ask(id).unwrap().s("status"), "expired");
    }

    #[test]
    fn waiting_wakes_when_answered() {
        let s = std::sync::Arc::new(memory_store());
        let id = s.add_ask(NewAsk { title: "해도 될까요?".into(), ..Default::default() });
        let t = s.clone();
        let h = std::thread::spawn(move || t.wait_ask(id, 10.0).unwrap().s("status").to_string());
        std::thread::sleep(Duration::from_millis(50));
        s.decide(id, false, Some("싫어요"));
        assert_eq!(h.join().unwrap(), "denied");
    }

    #[test]
    fn a_notice_names_the_job_the_reason_and_the_place_in_one_line() {
        let s = memory_store();
        let heard = std::sync::Arc::new(parking_lot::Mutex::new(vec![]));
        let ear = heard.clone();
        s.notify_fns.write().push(std::sync::Arc::new(move |_: &str, _: &str, text: &str, _: &Value| ear.lock().push(text.to_string())));
        let line = "받는 곳: up.example.com\n보낸 것은 되돌리기 어려워요.";
        for (say, why) in [("사진 맡기려고", "사진을 맡기려고 해요."), ("", "'사진 고르기' 단계에서 요청했어요.")] {
            let more = json!({"say": say, "plain": {"text": "인터넷으로 내용을 보낼까요?", "why": why, "line": line, "label": "명령", "out": true}});
            s.add_ask(NewAsk { kind: "명령".into(), what: "curl".into(), from: "메뉴판".into(), more, ..Default::default() });
        }
        let to = "받는 곳: up.example.com · 보낸 것은 되돌리기 어려워요.\ncurl";
        assert_eq!(*heard.lock(), [format!("'메뉴판' 일에서 · 사진을 맡기려고 해요. · {to}"), format!("'메뉴판' 일에서 · {to}")]);
    }

    #[test]
    fn time_spent_on_answers_is_counted_once() {
        let s = memory_store();
        let at = now();
        for (from, till) in [(100.0, Some(80.0)), (90.0, Some(60.0)), (20.0, None)] {
            let id = s.add_ask(NewAsk { title: "해도 될까요?".into(), job: Some(1), blocking: true, ..Default::default() });
            s.x("UPDATE asks SET created=?, decided=? WHERE id=?", (at - from, till.map(|t| at - t), id));
        }
        let near = |since: f64, want: f64| (s.asked_for(1, at - since).as_secs_f64() - want).abs() < 2.0;
        assert!(near(200.0, 60.0), "겹친 카드 40초와 아직 기다리는 20초");
        assert!(near(70.0, 30.0), "일을 시작하기 전에 기다린 것은 빼고 센다");
        assert_eq!(s.asked_for(2, 0.0), Duration::ZERO);
    }
}
