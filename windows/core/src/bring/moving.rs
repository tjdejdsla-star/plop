//! 다른 AI 에게 적어 둔 것과 이 PC 의 되풀이를 plop 의 기억과 예약으로 옮긴다(server/bridges.py 의 가져오기).
//!
//! 읽어 둔 것을 카드 한 장으로 보이고, 사람이 고른 것만 넣는다. 비밀처럼 보이는 줄은 싣지 않고 몇 줄인지만 센다.
use super::timers;
use crate::extend::card;
use crate::prelude::*;
use crate::threads::text::rx;
use crate::{memory, schedule, threads};

const KEY: &str = "extend_import";
const KEEP: f64 = 14.0 * 86400.0;
const BIG: usize = 200_000;
const MOST: usize = 60;
/// AI 도구마다 늘 지키라고 적어 두는 글
const NOTES: [(&str, &str); 3] = [(".claude/CLAUDE.md", "Claude 지시문"), (".codex/AGENTS.md", "Codex 지시문"), (".gemini/GEMINI.md", "Gemini 지시문")];

rx!(
    PREFERS,
    r"(?i)해\s*줘|해\s*주세요|하지\s*(마|않)|말\s*것|금지|항상|늘\s|언제나|먼저|선호|좋아해|싫어|원해|바라|쓰지\s*마|\balways\b|\bnever\b|\bprefer|\bdon'?t\b|\bdo not\b|\bavoid\b|\bplease\b"
);
rx!(SECRET, r"(?i)passwd|키\s*[:=]|\bsk-[a-z0-9]{10,}|\bgh[pousr]_[a-z0-9]{10,}|\bxox[abp]-|\bAKIA[0-9A-Z]{12,}|-----BEGIN");
rx!(BULLET, r"^(?:[-*•>]|\d+[.)])\s*");

/// 옮길 것 하나.
fn item(kind: &str, text: &str, from: &str) -> Value {
    json!({"kind": kind, "to": kind, "text": text, "from": from, "src": from})
}

fn secret(line: &str) -> bool {
    memory::secret(line) || SECRET.is_match(line)
}

/// 글에서 바라는 것을 적은 줄을 고른다. 제목이 plop 의 프로젝트 이름이면 그 아래 줄은 그 프로젝트의 것이다 → (고른 것, 비밀이라 뺀 줄 수).
fn from_text(s: &Store, text: &str, from: &str) -> (Vec<Value>, usize) {
    let (mut out, mut hidden, mut code, mut project) = (vec![], 0, false, None);
    for line in text.lines().map(str::trim) {
        if line.starts_with("```") {
            code = !code;
        } else if line.starts_with('#') && !code {
            project = threads::project(s, line.trim_matches(['#', ' ']), false);
        } else if !code && !line.is_empty() && !line.starts_with('|') {
            let said = BULLET.replace(line, "");
            let said = said.trim();
            if said.chars().count() < 6 {
                continue;
            }
            if secret(said) {
                hidden += 1;
            } else if !memory::fits(said) {
                continue; // 기억 한 줄로는 너무 길다
            } else if let Some(p) = &project {
                let mut it = item("memsheet", said, from);
                it["project"] = json!(p);
                out.push(it);
            } else if PREFERS.is_match(said) {
                out.push(item("aboutme", said, from));
            }
        }
    }
    (out, hidden)
}

fn timer(t: timers::Timer) -> Value {
    let mut it = item("schedule", &format!("`{}` 실행해 줘", t.run), &t.from);
    it["when"] = json!(t.when);
    it
}

/// 받은 글이나 이 PC 를 읽어 옮길 것을 모은다.
fn gather(s: &Store, text: &str, scan: bool) -> Value {
    let mut read: Vec<&str> = vec![];
    let (mut items, mut hidden) = (vec![], 0);
    let mut add = |text: &str, from: &'static str| {
        let (some, n) = from_text(s, &head(text, BIG), from);
        items.extend(some);
        hidden += n;
        read.push(from);
    };
    if !text.trim().is_empty() {
        add(text, "붙여 넣은 글");
    }
    if scan {
        for (at, name) in NOTES {
            if let Ok(t) = std::fs::read_to_string(conf::ai_home().join(at)) {
                add(&t, name);
            }
        }
        items.extend(timers::all().into_iter().filter(|t| !secret(&t.run)).map(timer));
        read.push(if cfg!(windows) { "작업 스케줄러" } else { "crontab" });
    }
    let mut seen = std::collections::HashSet::new();
    items.retain(|i: &Value| seen.insert(format!("{}{}", st(&i["kind"]), st(&i["text"]).split_whitespace().collect::<String>())));
    items.truncate(MOST);
    json!({"items": items, "skipped": hidden, "read": read, "state": "draft", "at": now()})
}

fn about(id: &str) -> String {
    format!("import:{id}")
}

/// 화면에 줄 모양.
fn public(id: &str, rec: &Value) -> Value {
    let items: Vec<Value> = rec["items"].as_array().into_iter().flatten().enumerate().map(|(i, it)| with(it, "i", json!(i))).collect();
    json!({"import": {"id": id, "state": rec["state"], "skipped": rec["skipped"], "read": rec["read"], "items": items, "done": rec["done"]}})
}

fn with(v: &Value, k: &str, to: Value) -> Value {
    let mut v = v.clone();
    v[k] = to;
    v
}

fn records(s: &Store) -> Map<String, Value> {
    let mut all = s.get(KEY).as_object().cloned().unwrap_or_default();
    all.retain(|_, r| now() - num(&r["at"]) < KEEP);
    all
}

fn found(s: &Store, id: &str) -> Result<Value, Bad> {
    records(s).remove(id).ok_or_else(|| Bad::new(404, "그 가져오기는 없어요."))
}

fn put(s: &Store, id: &str, rec: &Value) {
    let _one = s.lock();
    let mut all = records(s);
    all.insert(id.into(), rec.clone());
    s.set(KEY, Value::Object(all));
}

/// {"text": 붙여 넣은 글} 이나 {"scan": true}
pub fn start(app: &A, rq: &Rq) -> Res {
    let d = rq.json()?;
    let (text, scan) = (st(&d["text"]), truthy(&d["scan"]));
    if text.trim().is_empty() && !scan {
        return bad(400, "text 나 scan 을 주세요.");
    }
    let (id, rec) = (format!("i{}", token(9).to_lowercase()), gather(&app.store, text, scan));
    put(&app.store, &id, &rec);
    if rec["items"].as_array().is_some_and(|i| !i.is_empty()) {
        ask(app, &id, &rec);
    }
    Ok(public(&id, &rec).into())
}

fn count(items: &[Value], kind: &str) -> usize {
    items.iter().filter(|i| i["kind"] == kind).count()
}

fn ask(app: &A, id: &str, rec: &Value) {
    let items = rec["items"].as_array().cloned().unwrap_or_default();
    let n = |k: &str| count(&items, k);
    let text = format!(
        "다른 곳에서 옮길 것을 찾았어요: 나를 기억하기 {}줄, 기억 한 장 {}줄, 예약 {}개. 고른 것만 넣을게요.",
        n("aboutme"),
        n("memsheet"),
        n("schedule")
    );
    let hidden = int(&rec["skipped"]);
    let hidden = if hidden > 0 { format!("비밀처럼 보이는 {hidden}줄은 뺐어요. ") } else { String::new() };
    let path = format!("/import/{id}/apply");
    let pick = |id: &str, label: &str, pick: Value| json!({"id": id, "label": label, "call": {"path": path, "body": {"pick": pick}}});
    let name = |i: &Value| match st(&i["kind"]) {
        "aboutme" => "기억",
        "memsheet" => "기억 한 장",
        _ => "예약",
    };
    let list = items.iter().take(12).map(|i| format!("\n- {}: {}", name(i), cut(&one_line(&format!("{} {}", st(&i["when"]), st(&i["text"]))), 80)));
    card::open(
        app,
        card::New {
            kind: "import",
            about: about(id),
            title: "가져오기".into(),
            sub: hidden + "가져온 예약은 중지된 상태로 추가해요(기존 예약과 중복되지 않게).",
            acts: json!([
                pick("all", "모두 넣기", json!("all")),
                {"id": "pick", "label": "골라 넣기", "open": about(id)},
                pick("drop", "그만두기", json!([])),
            ]),
            line: text.clone() + &list.collect::<String>(),
            text,
            place: Value::Null,
        },
    );
}

pub fn show(app: &A, rq: &Rq) -> Res {
    Ok(public(rq.s(0), &found(&app.store, rq.s(0))?).into())
}

fn add(app: &A, it: &Value) -> bool {
    let text = st(&it["text"]);
    match st(&it["kind"]) {
        "schedule" => schedule::bring(&app.store, text, st(&it["when"])),
        _ => memory::bring(app, text, it["project"].as_str()),
    }
}

/// {"pick": "all"} 이나 {"pick": [번호…]}. 아무것도 고르지 않으면 그만둔 것이다.
pub fn apply(app: &A, rq: &Rq) -> Res {
    let (s, id, d) = (&app.store, rq.s(0), rq.json()?);
    let mut rec = found(s, id)?;
    if rec["state"] != "draft" {
        return bad(409, "이미 정했어요.");
    }
    let items = rec["items"].as_array().cloned().unwrap_or_default();
    let picked = |i: usize| d["pick"] == "all" || d["pick"].as_array().is_some_and(|p| p.iter().any(|n| n.as_u64() == Some(i as u64)));
    let chosen: Vec<&Value> = items.iter().enumerate().filter(|(i, _)| picked(*i)).map(|(_, it)| it).collect();
    rec["state"] = json!(if chosen.is_empty() { "dropped" } else { "applied" });
    put(s, id, &rec); // 두 번 눌러도 한 번만 넣게 먼저 적는다
    let mut done = json!({"aboutme": 0, "memsheet": 0, "schedule": 0, "failed": 0});
    for it in &chosen {
        let k = if add(app, it) { st(&it["kind"]) } else { "failed" };
        done[k] = json!(int(&done[k]) + 1);
    }
    let failed = int(&done["failed"]);
    let line = match (chosen.is_empty(), failed) {
        (true, _) => "넣지 않았어요.".to_string(),
        (_, 0) => format!("넣었어요: 기억 {}줄, 기억 한 장 {}줄, 예약 {}개(멈춘 채).", done["aboutme"], done["memsheet"], done["schedule"]),
        _ => {
            format!("넣었어요: 기억 {}줄, 기억 한 장 {}줄, 예약 {}개(멈춘 채). {failed}개는 못 넣었어요.", done["aboutme"], done["memsheet"], done["schedule"])
        }
    };
    rec["done"] = done;
    put(s, id, &rec);
    card::close(s, &about(id), &line, if chosen.is_empty() { "dropped" } else { "done" });
    Ok(public(id, &rec).into())
}
