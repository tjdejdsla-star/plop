//! 화면과 gate 가 부르는 주소: 카드에 답하기, 허용 설정, 기억한 허락, 허용 기록.
use super::kinds::Kind;
use super::strong::IMPORTANT;
use super::{judge, levels, memory, overview, plain, round, Call, Verdict};
use crate::prelude::*;
use crate::turn::{self, hold};
use crate::work::before;
use crate::{choice, lastask};

pub fn add(r: &mut Router) {
    r.post("/ask/{n}", answer);
    r.post("/asks/selected", selected);
    r.post("/asks/allow", allow_waiting);
    r.post("/asks/deny", deny_waiting);
    r.get("/permissions", show);
    r.post("/permissions", change);
    r.get("/permissions/log", history);
    r.get("/permissions/of", level_of);
    r.post("/permissions/pass", pass);
    r.get("/remembered", remembered);
    r.post("/remembered/forget", forget);
    r.get("/acts", acts);
    r.post("/internal/asks", tool_ask);
    r.get("/internal/asks/{n}", ask_state);
}

/// 한꺼번에 답하지 않고 하나씩 보고 정해야 하는 카드.
const ONE_BY_ONE: &[&str] = &[IMPORTANT, "키", "올리기", choice::KIND, "플롭 직접 전송", "플롭 본문 변경", lastask::KIND];
pub const START: &str = "시작 전";

/// 받는 사람이나 내용을 열어 보고 정해야 하는 카드인가. 골라 한꺼번에 답할 때 빼고, 윈도우 알림에도 허용 단추를 두지 않는다.
pub fn look_first(kind: &str) -> bool {
    kind == START || ONE_BY_ONE.contains(&kind)
}

// ---------------------------------------------------------------- 카드에 답하기
/// 카드 한 장의 답. {allow, note?, remember?, scope?: once|job|always, fix?, after?: 몇 초 뒤에} 고르는 카드면 {pick}|{text}|{allow}
fn answer(app: &A, rq: &Rq) -> Res {
    let d = Value::Object(rq.body()?);
    let id = rq.n(0);
    let a = app.store.ask(id);
    if let Some((a, sec)) = a.as_ref().and_then(|a| Some((a, hold::asked(a, &d)?))) {
        if let Some(no) = Some(a).filter(|a| a.s("kind") == lastask::KIND).and_then(|a| lastask::refusal(app, a, &d)) {
            return no; // 보고 누른 것이 그사이 달라졌으면 기다리지 않고 바로 알린다
        }
        if let Err(why) = crate::ship::check_review(&app.store, a, &d) {
            return bad(409, why);
        }
        let held = hold::put(app, a, sec, move |app| {
            if reply(app, id, &d).is_ok() {
                turn::looked(&app.store, app.store.ask(id).and_then(|a| a.oi("job_id")));
            }
        });
        return Ok(json!({"ok": true, "hold": held}).into());
    }
    hold::drop(&app.store, id); // 기다리는 사이에 거절로 바꿨거나 바로 하라고 했다
    let out = reply(app, id, &d)?;
    turn::looked(&app.store, a.and_then(|a| a.oi("job_id")));
    Ok(out)
}

fn reply(app: &A, id: i64, d: &Value) -> Res {
    if let Some(a) = app.store.ask(id).filter(choice::is_choice) {
        return choice::answer_card(app, &a, d);
    }
    if let Some(a) = app.store.ask(id).filter(|a| a.s("kind") == lastask::KIND) {
        return lastask::answer_card(app, &a, d);
    }
    let Some(allow) = d["allow"].as_bool() else { return bad(400, "allow 는 true 또는 false 여야 해요.") };
    if let Some(a) = app.store.ask(id).filter(|a| a.s("kind") == crate::ship::KIND) {
        if let Err(why) = crate::ship::check_review(&app.store, &a, d) {
            return bad(409, why);
        }
    }
    let note = d["note"].as_str().filter(|n| !n.is_empty()).map(|n| head(n, 500));
    if !app.store.decide(id, allow, note.as_deref()) {
        return bad(409, "이미 답했거나 없는 확인이에요.");
    }
    let mut out = json!({"ok": true});
    if let Some(a) = app.store.ask(id).filter(|_| allow) {
        if keep(app, &a, d) {
            out["once"] = turn::once_call(id);
        }
        if let (Some(job), Some(fix)) = (a.oi("job_id"), d["fix"].as_str().map(str::trim).filter(|f| !f.is_empty())) {
            fix_plan(app, job, &head(fix, 500));
        }
    }
    if let Some(job) = app.store.ask(id).filter(|a| !allow && a.s("kind") == START).and_then(|a| a.oi("job_id")) {
        if let Some(say) = before::put_aside(app, job) {
            return Ok(json!({"ok": true, "say": say}).into());
        }
    }
    crate::work::kick(app);
    Ok(out.into())
}

/// 허용한 것을 어디까지 이어 쓸지: 이번만, 이 일 동안, 늘. 다음에도 묻지 않게 새로 기억했으면 true.
fn keep(app: &A, a: &Row, d: &Value) -> bool {
    if a.json("more")["once"] == true {
        return false;
    }
    let scope = d["scope"].as_str().unwrap_or("");
    let sig = a.os("sig").unwrap_or("");
    if scope == "job" && a.s("kind") != IMPORTANT {
        let Some(job) = a.oi("job_id") else { return false };
        let sigs = if sig.is_empty() { vec![format!("cat:{}", a.s("cat"))] } else { memory::split(sig) };
        memory::grant(&app.store, job, &sigs);
        return false;
    }
    let always = scope != "once" && scope != "job" && d["remember"] != false && !sig.is_empty();
    always && memory::add(&app.store, &memory::split(sig), a.s("title"), a.s("what"), a.s("cat"), Some(a.i("id")))
}

/// 시작 전 카드에 적은 고칠 점을 그 일과 아직 시작하지 않은 갈래의 지시 끝에 붙인다.
fn fix_plan(app: &A, top: i64, fix: &str) {
    const HEAD: &str = "\n\n[뒤에 들어온 요청으로 바뀐 점 - 앞의 지시와 다르면 이것을 따른다]\n";
    for j in app.store.q("SELECT id, raw, body FROM jobs WHERE (id=? OR parent=?) AND status IN ('planning','queued')", (top, top)) {
        let body = if j.b("body") { j.s("body") } else { j.s("raw") };
        app.store.update_job_quiet(j.i("id"), json!({"body": format!("{body}{HEAD}시작 전 계획을 사용자가 이렇게 고쳐 달라고 했어요: {fix}")}));
    }
    app.store.note_quiet(top, &format!("시작 전에 고친 점: {}", head(fix, 120)));
}

/// 화면에 보인 카드만 한꺼번에. 늦게 도착한 물음은 남겨 둔다.
fn selected(app: &A, rq: &Rq) -> Res {
    let d = rq.json()?;
    let ids: Option<Vec<i64>> = d["ids"].as_array().and_then(|l| l.iter().map(|i| i.as_i64().filter(|i| *i > 0)).collect());
    let (Some(allow), Some(ids)) = (d["allow"].as_bool(), ids) else { return bad(400, "화면에 표시된 확인 번호와 답을 보내 주세요.") };
    let note = if allow { "모두 허용" } else { "모두 거절" };
    // 밖으로 나가는 허용은 하나씩 보고, 5초 안에 취소할 수 있어야 한다
    let out = |a: &Row| allow && plain::of_row(a).is_some_and(|p| p.out);
    let done = settle(app, allow, note, |a| ids.contains(&a.i("id")) && !look_first(a.s("kind")) && !out(a));
    Ok(json!({"decided": done}).into())
}

fn allow_waiting(app: &A, rq: &Rq) -> Res {
    let job = rq.json()?["job"].as_i64();
    let done = settle(app, true, "모두 허용", |a| job.is_none_or(|j| a.oi("job_id") == Some(j)) && !ONE_BY_ONE.contains(&a.s("kind")));
    Ok(json!({"allowed": done}).into())
}

fn deny_waiting(app: &A, rq: &Rq) -> Res {
    let d = rq.json()?;
    let job = d["job"].as_i64();
    let note = d["note"].as_str().filter(|n| !n.trim().is_empty()).map_or("모두 거절".into(), |n| head(n, 500));
    let done = settle(app, false, &note, |a| job.is_none_or(|j| a.oi("job_id") == Some(j)) && ![choice::KIND, lastask::KIND].contains(&a.s("kind")));
    Ok(json!({"denied": done}).into())
}

fn settle(app: &A, allow: bool, note: &str, fits: impl Fn(&Row) -> bool) -> Vec<i64> {
    let waiting = app.store.q("SELECT id, job_id, kind, more FROM asks WHERE status='pending' AND mac=0 ORDER BY id", []);
    let done: Vec<i64> = waiting.iter().filter(|a| fits(a)).map(|a| a.i("id")).filter(|id| app.store.decide(*id, allow, Some(note))).collect();
    crate::work::kick(app);
    done
}

// ---------------------------------------------------------------- 설정
fn show(app: &A, _: &Rq) -> Res {
    let mut out = overview::overview(&conf::get());
    // 입력창에서 고른 단계는 부탁마다 따로 적혀 있다
    for r in app.store.q("SELECT k, v FROM kv WHERE k GLOB 'reqperm:entry:*' ORDER BY rowid DESC LIMIT 300", []) {
        let id = r.s("k").rsplit(':').next().unwrap_or("").to_string();
        if out["level_entries"][&id].is_null() {
            out["level_entries"][id] = r.json("v");
        }
    }
    out["remembered"] = json!(app.store.get("remembered").as_object().map_or(0, Map::len));
    Ok(out.into())
}

fn change(app: &A, rq: &Rq) -> Res {
    let d = rq.body()?;
    let patch = overview::patch(&d, &conf::get()).map_err(|m| Bad::new(400, m))?;
    if !patch.is_empty() {
        conf::save(Value::Object(patch)).map_err(|m| Bad::new(500, m))?;
    }
    // 나중에 고른 것이 이긴다
    if let Some(e) = d.get("entry_level").filter(|e| e.is_object()) {
        app.store.del(&format!("reqperm:entry:{}", int(&e["entry"])));
    }
    if let Some(job) = d.get("job_level").map(|j| int(&j["job"])).filter(|j| round::of(&app.store, *j).is_some()) {
        round::open(&app.store, job, None);
    }
    if d.get("forget") == Some(&Value::Bool(true)) {
        memory::forget(&app.store, None);
    }
    app.store.changed();
    show(app, rq)
}

fn remembered(app: &A, _: &Rq) -> Res {
    Ok(json!({"items": memory::listing(&app.store)}).into())
}

fn forget(app: &A, rq: &Rq) -> Res {
    let d = rq.json()?;
    match d["sig"].as_str() {
        _ if d["all"] == true => memory::forget(&app.store, None),
        Some(sig) => memory::forget(&app.store, Some(sig)),
        None => return bad(400, "sig 또는 all:true 가 필요해요."),
    }
    ok()
}

// ---------------------------------------------------------------- 기록
fn outcome(r: &Row) -> &'static str {
    let note = r.s("note");
    if note.starts_with("Super") {
        return "super";
    }
    let auto = ["자동 허용", "기억한 허락", "모두 맡기기", "검토 AI", "이 일 동안"];
    match r.s("status") {
        "denied" => "denied",
        "allowed" if auto.iter().any(|a| note.starts_with(a)) => "auto",
        _ => "asked",
    }
}

/// 최근 며칠(또는 한 일이) 묻지 않고 지나간 것, 막은 것, 물은 것.
fn history(app: &A, rq: &Rq) -> Res {
    let days = rq.q_int("days", 7, 1, 30);
    let job: Option<i64> = rq.q("job").and_then(|v| v.parse().ok());
    const COLS: &str = "SELECT id, job_id, status, note, cat, title, what, tool_name, frm, created FROM asks WHERE";
    let rows = match job {
        Some(j) => app.store.q(&format!("{COLS} job_id=? ORDER BY id DESC LIMIT 2000"), [j]),
        None => app.store.q(&format!("{COLS} created>? ORDER BY id DESC LIMIT 2000"), [now() - days as f64 * 86400.0]),
    };
    let mut counts = json!({"auto": 0, "asked": 0, "denied": 0, "super": 0});
    let mut out = vec![];
    for r in &rows {
        let k = outcome(r);
        counts[k] = json!(int(&counts[k]) + 1);
        if out.len() < 200 {
            let note = r.s("note");
            let tool = r.s("tool_name");
            let what = if matches!(k, "auto" | "super") || tool.starts_with("mcp__") { super::doing::action(tool, r.s("what")) } else { r.s("what") };
            out.push(json!({
                "id": r.i("id"), "job": r.v("job_id"), "kind": k, "status": r.s("status"), "note": head(note, 80),
                "pass": r.s("status") == "denied" && note.starts_with("검토 AI") && !note.contains("이번만 허용함"),
                "cat": r.v("cat"), "label": r.os("cat").and_then(Kind::from).map_or("", Kind::label),
                "what": head(what, 160), "from": r.s("frm"), "at": r.f("created"),
            }));
        }
    }
    Ok(json!({"days": days, "job": job, "counts": counts, "rows": out}).into())
}

/// 일이나 스레드의 지금 단계와 어디서 정했는지.
fn level_of(app: &A, rq: &Rq) -> Res {
    let c = conf::get();
    let id = |k: &str| rq.q(k).and_then(|v| v.parse::<i64>().ok());
    let (table, id, facts) = match (id("job"), id("thread")) {
        (Some(j), _) => ("perm_jobs", j, levels::facts(&app.store, app.store.job(j).as_ref())),
        (_, Some(t)) => ("perm_threads", t, levels::thread_facts(&app.store, t)),
        _ => return bad(400, "job 이나 thread 를 주세요."),
    };
    let (level, from) = levels::effective(&c, &app.store, &facts);
    let own = c[table][id.to_string()].as_str().and_then(levels::Level::from);
    Ok(json!({"level": level.id(), "label": level.label(), "from": from, "own": own.map(levels::Level::id)}).into())
}

/// 검토 AI 가 막은 동작 하나를 하루 안에 한 번만 지나가게 한다.
fn pass(app: &A, rq: &Rq) -> Res {
    let d = rq.json()?;
    let Some(id) = d["id"].as_i64().or_else(|| d["id"].as_str().and_then(|s| s.parse().ok())) else {
        return bad(400, "id 는 권한 기록 줄 번호여야 해요.");
    };
    let Some(r) = app.store.ask(id).filter(|r| r.s("status") == "denied" && r.s("note").starts_with("검토 AI")) else {
        return bad(409, "검토 AI 가 막은 줄만 이번만 허용할 수 있어요.");
    };
    let until = memory::pass_give(&app.store, r.s("tool_name"), r.s("tool_input"), id, r.oi("job_id"));
    app.store.x("UPDATE asks SET note=? WHERE id=?", (head(&format!("{} · 이번만 허용함", r.s("note")), 300), id));
    if let Some(j) = r.oi("job_id") {
        app.store.note_quiet(j, "검토 AI 가 막은 동작을 사람이 이번만 허용했어요. 같은 동작은 다음에 한 번 지나가요.");
    }
    Ok(json!({"ok": true, "until": until}).into())
}

/// 방금 한 동작들. 윈도우의 물음 창이 떴을 때 어느 일에서 뜬 것 같은지 화면이 알려 준다.
fn acts(app: &A, rq: &Rq) -> Res {
    let since = now() - rq.q_int("sec", 300, 10, 3600) as f64;
    let g = judge::ground(app, &conf::get());
    let rows = app
        .store
        .q("SELECT * FROM asks WHERE tool_name IS NOT NULL AND COALESCE(decided, created)>? ORDER BY COALESCE(decided, created) DESC LIMIT 12", [since]);
    let list: Vec<Value> = rows
        .iter()
        .map(|a| {
            let kind = a.os("cat").and_then(Kind::from).unwrap_or(Kind::Command);
            let more = super::card::explain(&g, kind, a.s("tool_name"), &a.json("tool_input"));
            let at = a.of("decided").unwrap_or_else(|| a.f("created"));
            let auto = ["자동 허용", "기억한 허락"].contains(&a.s("note"));
            let mut does = more.get("does").cloned().unwrap_or(json!([]));
            if matches!(outcome(a), "auto" | "super") {
                for item in does.as_array_mut().into_iter().flatten() {
                    *item = json!(super::doing::action(a.s("tool_name"), st(item)));
                }
            }
            let mut d =
                json!({"id": a.i("id"), "at": fmt("%H:%M:%S", at), "ago_sec": (now() - at) as i64, "status": a.s("status"), "auto": auto, "does": does});
            if let Some(say) = more.get("say").filter(|s| truthy(s)) {
                d["say"] = say.clone();
            }
            if let Some(job) = app.store.ask_job(a.oi("job_id")) {
                d["job"] = job;
            }
            d
        })
        .collect();
    let busy = app.store.q("SELECT id FROM jobs WHERE status='running' AND (kind IS NULL OR kind!='project') ORDER BY id", []);
    let running: Vec<Value> = busy.iter().filter_map(|j| app.store.ask_job(j.oi("id"))).collect();
    Ok(json!({"acts": list, "running": running}).into())
}

// ---------------------------------------------------------------- 안쪽 통로(gate)
fn tool_ask(app: &A, rq: &Rq) -> Res {
    let d = rq.json()?;
    let Some(tool) = d["tool_name"].as_str().filter(|t| !t.is_empty()) else { return bad(400, "tool_name 이 필요해요.") };
    let input = if d["tool_input"].is_object() { d["tool_input"].clone() } else { json!({}) };
    let call = Call { job: d["job_id"].as_i64(), tool, input: &input, id: d["call"].as_str().unwrap_or("") };
    let got = match &d["outside"] {
        o if o.is_object() => elsewhere(app, &call, o),
        _ => Some(judge::decide(app, &call, d["cwd"].as_str())),
    };
    let Some(got) = got else { return Ok(json!({"status": "pass"}).into()) };
    let mut out = match got.verdict {
        Verdict::Allow => json!({"id": got.id, "status": "allowed"}),
        Verdict::Deny(m) => json!({"id": got.id, "status": "denied", "message": m}),
        Verdict::Ask(id) => {
            json!({"id": id, "status": "pending", "wait_min": overview::wait_for(app, &conf::get(), app.store.job(call.job.unwrap_or(0)).as_ref())})
        }
    };
    if got.strong {
        out["super"] = json!(true);
    }
    Ok(out.into())
}

/// plop 밖에서 켠 Claude Code·Codex·Antigravity 세션의 물음(그 AI 의 설정에 걸어 둔 훅이 보낸다).
fn elsewhere(app: &A, call: &Call<'_>, o: &Value) -> Option<judge::Decision> {
    let cwd = o["cwd"].as_str().unwrap_or("");
    let (name, engine) = match o["app"].as_str()? {
        "claude" => ("Claude", "claude"),
        "codex" => ("Codex", "codex"),
        // 물음이 필요한지 정하기 전에 부르는 훅이라, 둘러보는 명령만 받는다
        "agy" if ["pwd", "ls", "ls -a", "ls -l", "ls -la", "ls -al"].contains(&call.input["command"].as_str()?) => ("Antigravity", "gemini"),
        _ => return None,
    };
    let folder = cwd.trim_end_matches(['/', '\\']).rsplit(['/', '\\']).next().filter(|f| !f.is_empty()).unwrap_or("?");
    let c = conf::get();
    let g = judge::ground(app, &c);
    judge::elsewhere(app, call, head(&format!("{name} 세션 · {folder}"), 80), engine, cwd, c, g)
}

fn ask_state(app: &A, rq: &Rq) -> Res {
    let wait = rq.q("wait").and_then(|w| w.parse::<f64>().ok()).unwrap_or(0.0).clamp(0.0, 60.0);
    let id = rq.n(0);
    let Some(a) = judge::poll(app, id, wait) else { return bad(404, "그 확인을 찾지 못했어요.") };
    let mut d = json!({"id": id, "status": a.s("status"), "note": a.v("note")});
    if let Some(m) = judge::blocked_note(app, &a) {
        d["message"] = json!(m);
    }
    Ok(d.into())
}
