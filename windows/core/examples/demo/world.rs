//! 보기 자료를 채우는 손. 시계를 그때로 옮겨 놓고 진짜 함수로 적으므로, 적힌 때와 모양이 진짜와 같다.
use plop_core::prelude::*;
use plop_core::store::{Finish, NewJob};
use plop_core::{result, threads};
use std::path::PathBuf;

/// 이름 하나를 두 언어로.
pub type Both = (&'static str, &'static str);

pub const SHOP: Both = ("빵집 주문 페이지", "Bakery order page");
pub const TRIP: Both = ("가을 여행", "Autumn trip");
pub const CLUB: Both = ("독서 모임 소식지", "Reading club newsletter");
pub const BUDGET: Both = ("우리 집 가계부", "Home budget");
pub const GARDEN: Both = ("베란다 텃밭", "Balcony garden");

/// 일을 맡은 AI.
#[derive(Clone, Copy)]
pub struct Ai(pub &'static str, pub &'static str, pub &'static str, pub &'static str, pub &'static str);

pub const OPUS: Ai = Ai("claude", "Claude", "opus", "Opus", "high");
pub const SONNET: Ai = Ai("claude", "Claude", "sonnet", "Sonnet", "medium");
pub const FABLE: Ai = Ai("claude", "Claude", "fable", "Fable", "xhigh");
pub const ASTRA: Ai = Ai("codex", "Codex", "gpt-6-astra", "GPT-6-astra", "high");
pub const NEON: Ai = Ai("gemini", "Gemini", "gemini-4-neon-high", "Gemini Neon", "high");
pub const CARBON: Ai = Ai("gemini", "Gemini", "gemini-4-carbon-medium", "Gemini Carbon", "medium");

/// 한때에 적는 것들 사이의 틈(분). 틈이 없으면 채우는 빠르기에 따라 차례가 바뀌어 사진이 그때마다 달라진다
const GAP: f64 = 0.4 / 60.0;
const EFFORTS: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];

/// 맡기는 일 하나.
#[derive(Clone)]
pub struct Task<'a> {
    /// 맡긴 때(지금부터 몇 분 앞)
    pub ago: f64,
    pub text: &'a str,
    pub title: &'a str,
    pub steps: &'a [&'a str],
    pub need: &'a str,
    pub by: Ai,
    pub why: &'a str,
    pub kind: Option<&'a str>,
    pub parent: Option<i64>,
    pub after: Vec<i64>,
}

impl Default for Task<'_> {
    fn default() -> Self {
        Task { ago: 60.0, text: "", title: "", steps: &[], need: "write", by: OPUS, why: "", kind: None, parent: None, after: vec![] }
    }
}

pub struct World {
    pub app: A,
    pub ko: bool,
    /// 채우기 시작한 때
    pub now: f64,
    pub work: PathBuf,
}

impl World {
    /// 앞에서 채운 일의 번호.
    pub fn job_named(&self, title: &str) -> Option<i64> {
        self.s().one("SELECT id FROM jobs WHERE title=? ORDER BY id DESC", [title]).map(|r| r.i("id"))
    }

    /// 가장 가까운 지난 그 요일(월요일이 0)이 며칠 앞인가. 오늘은 세지 않는다.
    pub fn since(&self, weekday: i64) -> i64 {
        let today = fmt("%u", self.now).parse::<i64>().unwrap_or(1) - 1;
        (today - weekday - 1).rem_euclid(7) + 1
    }

    pub fn s(&self) -> &Store {
        &self.app.store
    }

    pub fn t<'a>(&self, ko: &'a str, en: &'a str) -> &'a str {
        if self.ko {
            ko
        } else {
            en
        }
    }

    pub fn name(&self, both: Both) -> &'static str {
        if self.ko {
            both.0
        } else {
            both.1
        }
    }

    /// 지금부터 그만큼 앞의 시각에 선다.
    pub fn at(&self, min_ago: f64) {
        clock::stand_at(self.now - min_ago * 60.0);
    }

    /// n일 앞의 HH:MM 이 지금부터 몇 분 앞인지. 사진마다 같은 시각이 적히게 지난 날의 일에 쓴다.
    pub fn on(&self, days: i64, hm: &str) -> f64 {
        let (h, m) = hm.split_once(':').unwrap_or(("9", "0"));
        let sec = h.parse::<f64>().unwrap_or(9.0) * 3600.0 + m.parse::<f64>().unwrap_or(0.0) * 60.0;
        let noon = midnight(self.now) + 43_200.0 - days as f64 * 86_400.0;
        (self.now - midnight(noon) - sec) / 60.0
    }

    /// 결과 폴더에 파일을 두고 작업 폴더에서의 자리를 준다.
    pub fn draft(&self, name: &str, data: impl AsRef<[u8]>) -> String {
        let path = conf::drafts_dir().join(name);
        write_file(&path, data.as_ref()).and_then(|()| crate::seed::last::stamp(&path, now())).expect("보기 폴더에 쓰기");
        format!("{}/{name}", conf::drafts())
    }

    pub fn thread(&self, min_ago: f64, project: Option<Both>, title: &str) -> i64 {
        self.at(min_ago);
        let name = project.map(|p| threads::projects::touch(self.s(), self.name(p), "on", ""));
        threads::open(self.s(), name.as_deref(), title)
    }

    pub fn me(&self, min_ago: f64, thread: Option<i64>, text: &str) -> i64 {
        self.at(min_ago);
        let id = self.s().add_talk("me", text, true, Value::Null);
        thread.into_iter().for_each(|t| threads::attach(self.s(), "talk", id, t));
        id
    }

    pub fn plop(&self, min_ago: f64, thread: Option<i64>, text: &str, extra: Value) -> i64 {
        self.at(min_ago);
        let id = self.s().add_talk("hub", text, true, extra);
        self.s().set_talk_engine(id, "claude:sonnet", None);
        thread.into_iter().for_each(|t| threads::attach(self.s(), "talk", id, t));
        id
    }

    /// 한 줄을 적어 맡긴다: 내 말, 바로 시작한다는 답, 그 일. 아직 줄에 서 있다.
    pub fn order(&self, thread: i64, k: Task) -> i64 {
        let ago = k.ago;
        let said = self.me(ago, Some(thread), k.text);
        let id = self.job(thread, Task { ago: ago - 2.0 * GAP, ..k });
        let ok = self.t("바로 시작할게요.", "Starting now.");
        self.plop(ago - GAP, Some(thread), ok, json!({"moved": {"to": "task", "jobs": [id]}, "ack": {"text": ok, "by": "default", "v": 1}, "reply_to": said}));
        id
    }

    /// 일만 적는다. 나눠 맡긴 일과 예약이 만든 일처럼 말 없이 생긴 것에 쓴다.
    pub fn job(&self, thread: i64, k: Task) -> i64 {
        let s = self.s();
        self.at(k.ago - k.parent.map_or(0, |p| s.children(p).len()) as f64 * GAP);
        let entry = s.add_entry(k.text, "pc", None);
        let plan: Vec<Value> = k.steps.iter().map(|t| json!({"t": t, "s": "w"})).collect();
        let some = |t: &str| Some(t.to_string()).filter(|t| !t.is_empty());
        let id = s.add_job(NewJob {
            entry: Some(entry),
            raw: k.text.into(),
            title: k.title.into(),
            cat: self.t("작업실", "Workshop").into(),
            plan: json!(plan),
            status: "queued".into(),
            body: some(k.text),
            size: some(if plan.len() > 3 { "heavy" } else { "light" }),
            need: some(k.need),
            lvl: some("normal"),
            kind: k.kind.map(String::from),
            parent: k.parent,
            after: k.after,
            ..NewJob::default()
        });
        if k.parent.is_none() {
            threads::attach(s, "job", id, thread);
        }
        let project = s.one("SELECT project FROM threads WHERE id=?", [thread]).and_then(|r| r.os("project").map(String::from));
        let mut pick = self.pick(k.by, k.why);
        pick["need"] = json!(k.need);
        s.update_job_quiet(id, json!({"topic": project, "pick": pick}));
        id
    }

    /// 누가 왜 맡았는지.
    pub fn pick(&self, by: Ai, why: &str) -> Value {
        let why = if why.is_empty() { self.t("이런 일을 잘해 왔어요", "It has done well at this kind of work") } else { why };
        let Ai(engine, label, model, model_label, effort) = by;
        json!({"engine": engine, "label": label, "model": model, "model_label": model_label, "effort": effort,
            "effort_label": plop_core::models::effort_label(effort), "effort_step": EFFORTS.iter().position(|e| *e == effort).map_or(0, |i| i + 1),
            "effort_of": 4, "why": why, "by": "ai"})
    }

    /// 시작했다. step 번째 단계를 하는 중이고 단계마다 per 분이 걸렸다.
    pub fn start(&self, id: i64, min_ago: f64, by: Ai, step: usize, per: f64) {
        self.at(min_ago);
        let s = self.s();
        let mut plan = s.job(id).map(|j| j.v("plan").clone()).unwrap_or_default();
        let began = now();
        for (i, p) in plan.as_array_mut().into_iter().flatten().filter(|p| p["s"] != "d").enumerate() {
            let (from, to) = (began + i as f64 * per * 60.0, began + (i + 1) as f64 * per * 60.0);
            stamp(p, &self.pick(by, ""));
            if i + 1 < step {
                p["s"] = json!("d");
                p["started"] = json!(from);
                p["finished"] = json!(to);
                p["dur_ms"] = json!((per * 60_000.0) as i64);
            } else if i + 1 == step {
                p["s"] = json!("c");
                p["started"] = json!(from);
            }
        }
        s.update_job(
            id,
            json!({"status": "running", "step": 2, "started": began, "engine": by.0, "model": by.2, "session_id": format!("demo-{id}"), "plan": plan}),
        );
    }

    /// 과정에 남는 짧은 말.
    pub fn note(&self, id: i64, min_ago: f64, text: &str) {
        self.at(min_ago);
        self.s().note_quiet(id, text);
    }

    /// AI 의 마지막 글로 끝맺는다. 결과 카드, 확인할 것, 다음 단추는 진짜와 같은 길로 만들어진다.
    pub fn done(&self, id: i64, min_ago: f64, by: Ai, text: &str) {
        self.at(min_ago);
        let s = self.s();
        let Some(j) = s.job(id) else { return };
        if j.s("status") == "queued" {
            // 이어서 시킨 차례는 시킨 때에, 처음 하는 일은 맡긴 조금 뒤에 시작했다
            let began = j.f("started").max(j.f("created")) + 12.0;
            let left = j.v("plan").as_array().map_or(1, |p| p.iter().filter(|p| p["s"] != "d").count().max(1));
            let per = ((now() - began) / 60.0 / left as f64).max(0.5);
            self.start(id, (self.now - began) / 60.0, by, 99, per * 0.9);
            self.at(min_ago);
        }
        let j = s.job(id).unwrap_or_default();
        let mut d = result::digest(&j, text);
        d.fin.text = Some(text.into());
        for title in &d.mine {
            let m = s.add_mine(title, Some(j.s("title")), Some(id), None);
            s.x("UPDATE mine SET kind='check' WHERE id=?", [m]);
        }
        self.spent(id, by, j.f("started"));
        s.finish_job(id, Finish { summary: d.fin.summary, path: d.fin.path, text: d.fin.text });
        // 끝난 뒤에 적어야 가짜 AI 가 보고를 고쳐 쓰지 않는다. 확인할 것에 딸린 파일은 끝날 때 앞자리에 적혀 있으니 그 차례를 지킨다
        let mut report = d.report;
        let mut show = s.job(id).map(|j| j.json("report")["show_files"].as_array().cloned().unwrap_or_default()).unwrap_or_default();
        let more: Vec<_> = report["show_files"].as_array().into_iter().flatten().filter(|f| show.iter().all(|s| s["path"] != f["path"])).cloned().collect();
        show.extend(more);
        if !show.is_empty() {
            report["show_files"] = json!(show);
        }
        s.update_job_quiet(id, json!({"report": report, "followup": null}));
    }

    /// 쓴 만큼을 적는다(사용량 화면이 이것을 센다).
    pub fn spent(&self, id: i64, by: Ai, started: f64) {
        let sec = (now() - started).max(1.0);
        let usage = json!({"input_tokens": 9000 + (sec * 21.0) as i64, "output_tokens": 1500 + (sec * 9.0) as i64, "cache_read": 60_000 + (sec * 300.0) as i64,
            "cache_write": 8000, "cost": sec * 0.0009, "duration_ms": (sec * 1000.0) as i64, "turns": 3 + (sec / 60.0) as i64, "ok": true});
        self.s().add_run(Some(id), "work", started, &usage, Some(by.0), Some(by.2));
    }

    /// 열어 본 결과로 적는다.
    pub fn seen(&self, thread: i64, id: i64) {
        self.s().done_seen(id);
        self.s().x("UPDATE threads SET seen_at=? WHERE id=?", (now(), thread));
    }

    /// 멈췄다. retry 면 다시 해도 겹치지 않는다.
    pub fn failed(&self, id: i64, min_ago: f64, state: &str, reason: &str, retry: bool) {
        self.at(min_ago);
        let at = now();
        self.s().update_job(id, json!({"status": "failed", "error": reason, "finished": at, "followup": null}));
        self.s().set(&format!("execution:{id}"), json!({"state": state, "reason": reason, "can_retry": retry, "finished": at}));
    }

    /// 앱처럼 주소로 부른다. 시각은 지금으로 적힌다.
    pub fn post(&self, path: &str, body: Value) -> Value {
        let url = format!("{}{path}", self.app.url());
        let sent = ureq::post(&url).header("content-type", "application/json").send(body.to_string());
        let said = sent.map_err(|e| e.to_string()).and_then(|mut r| r.body_mut().read_to_string().map_err(|e| e.to_string()));
        let got = parse(said.as_deref().unwrap_or(""));
        assert!(got.is_object() && got["ok"] != false, "{path} {body}: {said:?}");
        got
    }

    /// 끝난 일에 이어서 시킨다.
    pub fn again(&self, id: i64, min_ago: f64, text: &str) {
        self.at(min_ago);
        let s = self.s();
        if let Some(j) = s.job(id) {
            s.requeue_followup(&j, text, None, json!({"started": now()}));
        }
    }
}

fn stamp(step: &mut Value, pick: &Value) {
    step["who"] = pick["label"].clone();
    for k in ["engine", "model", "model_label", "effort", "effort_label"] {
        step[k] = pick[k].clone();
    }
}
