//! 프로젝트 대화방에서 스레드를 골라 한꺼번에 맡기기(server/room_work.py). 글을 읽어 고르지 않고, 사람이 고른 스레드마다 일 하나씩 넣는다.
use super::page::ACTIVE;
use crate::prelude::*;
use crate::store::NewJob;
use crate::work::{self, Chosen};
use crate::{rules, talk, workfolders};
use std::collections::HashSet;

/// 한 번에 맡길 수 있는 스레드 수
pub const MAX_TARGETS: usize = 12;
const MAX_TEXT: usize = 8000;

/// 이 요청에 고른 것. 폴더는 글에 한 번, 권한은 일마다 적는다.
#[derive(Default)]
struct Once<'a> {
    level: Option<&'a str>,
    /// @ 로 가리킨 것들의 글
    refs: String,
}

struct Target {
    /// 없으면 새 스레드(title)
    id: Option<i64>,
    title: String,
    /// 이 스레드에만 하는 말
    extra: String,
    raw: String,
    /// 이 스레드에 고른 AI·모델·노력. 없으면 이 요청에 고른 것
    chosen: Chosen,
}

fn text(v: &Value, max: usize) -> Result<String, Bad> {
    let t = match v {
        Value::Null => "",
        Value::String(t) if t.chars().count() <= max && !t.contains('\0') => t.trim(),
        _ => return bad(400, format!("요청 내용을 확인해 주세요. 한 칸에 {max}자까지 쓸 수 있어요.")),
    };
    Ok(t.into())
}

fn targets(app: &A, d: &Value) -> Result<(String, Vec<Target>), Bad> {
    let mut common = text(&d["text"], MAX_TEXT)?;
    if common.is_empty() && truthy(&d["files"]) {
        common = "첨부한 파일을 확인해 주세요.".into();
    }
    let list = d["targets"].as_array().filter(|l| (1..=MAX_TARGETS).contains(&l.len()));
    let Some(list) = list else { return bad(400, format!("한 번에 1~{MAX_TARGETS}개 스레드를 선택해 주세요.")) };
    let mut chosen = HashSet::new();
    let mut out = vec![];
    for it in list {
        if !it.is_object() {
            return bad(400, "스레드를 다시 선택해 주세요.");
        }
        let title = text(&it["title"], 40)?;
        let id = it["id"].as_i64().filter(|i| *i > 0);
        if it.get("id").is_some() {
            if !title.is_empty() || !id.is_some_and(|i| chosen.insert(i)) {
                return bad(400, "스레드 선택이 중복되거나 번호가 올바르지 않아요.");
            }
        } else if title.is_empty() || title.contains(['\n', '\r']) {
            return bad(400, "새 스레드의 이름을 입력해 주세요.");
        }
        let extra = text(&it["instruction"], MAX_TEXT)?;
        let raw = [common.as_str(), extra.as_str()].into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join("\n\n");
        if raw.is_empty() {
            return bad(400, "선택한 스레드에 맡길 내용을 입력해 주세요.");
        }
        let own = truthy(&it["engine"]) || truthy(&it["effort"]);
        let chosen = Chosen::read(app, if own { it } else { d }).map_err(|why| Bad::new(400, format!("{why} 다시 골라 주세요.")))?;
        out.push(Target { id, title, extra, raw, chosen });
    }
    Ok((common, out))
}

/// 고르는 동안 프로젝트나 스레드가 바뀌지 않았나.
fn check_scope(s: &Store, name: &str, targets: &[Target]) -> Result<(), Bad> {
    if s.n("SELECT COUNT(*) FROM projects WHERE name=? AND state='on'", [name]) == 0 {
        return bad(409, "프로젝트가 바뀌었어요. 목록에서 다시 열어 주세요.");
    }
    let here = "SELECT COUNT(*) FROM threads WHERE id=? AND project=? AND archived_at IS NULL AND deleted_at IS NULL AND state!='hidden'";
    match targets.iter().filter_map(|t| t.id).all(|id| s.n(here, (id, name)) > 0) {
        true => Ok(()),
        false => bad(409, "선택한 스레드가 이동했거나 보관됐어요. 목록을 새로고침해 주세요."),
    }
}

fn assign(app: &A, name: &str, d: &Value) -> Result<Value, Bad> {
    let s = &app.store;
    let (common, targets) = targets(app, d)?;
    check_scope(s, name, &targets)?;
    let mut asked = d.clone();
    asked["project"] = json!(name);
    let folder = workfolders::prepare(app, &asked)?;
    let (attached, _) = talk::attach::save(&d["files"])?;
    let said = if common.is_empty() { "스레드별로 맡긴 요청" } else { &common };
    let picked = |k: &str| d[k].as_str().filter(|v| !v.is_empty());
    let once = Once { level: picked("perm"), refs: super::menu::refs_text(s, &d["refs"]) };
    let (entry, parts) = {
        let _g = s.lock(); // 일과 스레드와 앞뒤 차례가 함께 보이게
        check_scope(s, name, &targets)?;
        let entry = s.add_entry(&format!("{said}\n(프로젝트: {name}){attached}"), "room", None);
        if let Some(level) = once.level {
            s.set(&format!("reqperm:entry:{entry}"), level);
        }
        workfolders::give(app, entry, &[], &json!({"folder": folder}), false);
        (entry, targets.iter().map(|t| hand_over(s, entry, name, t, &once)).collect::<Vec<_>>())
    };
    work::kick(app);
    s.changed();
    s.emit("workbench", json!({"id": parts[0]["thread"]}));
    let mut out = json!({"ok": true, "entry": entry, "parts": parts});
    if let Some(level) = once.level {
        out["perm"] = json!({"level": level});
    }
    if folder.is_object() {
        out["folder"] = folder;
    }
    Ok(out)
}

/// 스레드 하나에 일 하나. 그 스레드가 하던 일이 끝난 뒤에 시작한다.
fn hand_over(s: &Store, entry: i64, name: &str, t: &Target, once: &Once) -> Value {
    let thread = t.id.unwrap_or_else(|| super::open(s, Some(name), &t.title));
    let busy =
        format!("SELECT j.id FROM jobs j JOIN thread_items i ON i.ref=j.id AND i.kind='job' WHERE i.thread=? AND j.status IN ('{}')", ACTIVE.join("','"));
    let after: Vec<i64> = s.q(&busy, [thread]).iter().map(|r| r.i("id")).collect();
    let title = rules::tidy(if t.extra.is_empty() { &t.raw } else { &t.extra });
    let id = s.add_job(NewJob {
        entry: Some(entry),
        raw: t.raw.clone(),
        title: title.clone(),
        cat: rules::cat(&t.raw),
        plan: rules::default_plan("claude"),
        status: "queued".into(),
        body: Some(format!("{}{}", t.raw, once.refs)),
        want: t.chosen.want(),
        after: after.clone(),
        ..Default::default()
    });
    s.x("UPDATE jobs SET topic=?,effort=? WHERE id=?", (name, t.chosen.effort(), id));
    if let Some(level) = once.level {
        s.set(&format!("reqperm:job:{id}"), level);
    }
    super::attach(s, "job", id, thread);
    s.note_quiet(id, &format!("프로젝트 대화에서 맡김 · 요청 #{entry}"));
    json!({"id": id, "thread": thread, "title": title, "after": after})
}

/// 맡긴 것 하나의 지금.
pub fn detail(j: &Row) -> Value {
    let or = |a: &str, b: &str| if j.b(a) { j.s(a).to_string() } else { j.s(b).to_string() };
    let said = match j.s("status") {
        "failed" | "canceled" => j.s("error"),
        "done" => j.s("summary"),
        _ => "",
    };
    json!({
        "job": j.i("id"), "line": j.v("line"), "title": or("line_title", "title"), "request": head(j.s("raw"), MAX_TEXT * 2 + 2), "engine": or("engine", "want"),
        "status": j.s("status"), "text": head(said, 1600), "at": j.of("finished").or(j.of("started")).unwrap_or(0.0),
    })
}

/// 요청 하나(entry)로 맡긴 것들. 방에서 밀려난 뒤에도 읽을 수 있다.
pub fn results(s: &Store, name: &str, entry: i64) -> Vec<Value> {
    let rows = s.q(
        "SELECT j.id,j.raw,j.status,j.summary,j.error,j.engine,j.want,j.finished,j.started,t.id AS line,t.title AS line_title FROM jobs j \
         JOIN thread_items i ON i.ref=j.id AND i.kind='job' JOIN threads t ON t.id=i.thread \
         WHERE j.entry_id=? AND t.project=? AND j.topic=? AND t.state!='hidden' AND t.archived_at IS NULL AND t.deleted_at IS NULL ORDER BY j.id LIMIT ?",
        (entry, name, name, MAX_TARGETS as i64),
    );
    let mut out: Vec<_> = rows.iter().map(detail).collect();
    decorate(s, out.iter_mut().collect());
    out
}

/// 화면 한 판의 결과를 한꺼번에 읽는다. 결과 글의 유무는 성공 여부가 아니다.
fn decorate(s: &Store, mut rows: Vec<&mut Value>) {
    let keys: Vec<_> =
        rows.iter().filter(|v| v["status"] == "done").flat_map(|v| ["verify", "landed", "left"].map(|k| format!("{}:{}", k, int(&v["job"])))).collect();
    if keys.is_empty() {
        return;
    }
    let got = super::page::kv_many(s, &keys);
    for row in rows.iter_mut().filter(|v| v["status"] == "done") {
        let id = int(&row["job"]);
        if got.contains_key(&format!("left:{id}")) {
            row["returnPending"] = json!(true);
            row["text"] = json!("");
            continue;
        }
        if let Some(v) = got.get(&format!("verify:{id}")) {
            let d = crate::work::trial::decision(v);
            if let Some(state) = d["state"].as_str() {
                row["verification"] = json!(state);
            }
        }
        if let Some(v) = got.get(&format!("landed:{id}")) {
            row["application"] = v["state"].clone();
        }
    }
}

/// 그때 고른 폴더와 허락 단계(kv folder:entry, reqperm:entry)를 맡긴 줄에 붙인다.
pub fn receipts(s: &Store, items: &mut [Value]) {
    let rows = items.iter_mut().filter(|i| i["k"] == "sent").flat_map(|i| i.get_mut("results").and_then(Value::as_array_mut).into_iter().flatten()).collect();
    decorate(s, rows);
    let entries: Vec<i64> = items.iter().filter(|i| i["k"] == "sent").filter_map(|i| i["entry"].as_i64()).collect();
    let keys: Vec<String> = entries.iter().flat_map(|e| [format!("folder:entry:{e}"), format!("reqperm:entry:{e}")]).collect();
    let got = super::page::kv_many(s, &keys);
    for it in items.iter_mut().filter(|i| i["k"] == "sent") {
        let ctx = context_of(&got, int(&it["entry"]));
        if !ctx.is_empty() {
            it["requestContext"] = Value::Object(ctx);
        }
    }
}

fn context_of(got: &std::collections::HashMap<String, Value>, entry: i64) -> Map<String, Value> {
    let mut out = Map::new();
    if let Some(level) = got.get(&format!("reqperm:entry:{entry}")).filter(|v| v.is_string()) {
        out.insert("permission".into(), level.clone());
    }
    if let Some(f) = got.get(&format!("folder:entry:{entry}")).filter(|f| truthy(&f["path"])) {
        let refs: Vec<&Value> = f["refs"].as_array().into_iter().flatten().map(|r| &r["path"]).collect();
        out.insert("path".into(), f["path"].clone());
        out.insert("refs".into(), json!(refs));
    }
    out
}

fn r_assign(app: &A, rq: &Rq) -> Res {
    let (name, body) = (rq.s(0), rq.body()?);
    if !body.get("rid").and_then(Value::as_str).is_some_and(talk::once::valid) {
        return bad(400, "전송 번호를 확인해 주세요.");
    }
    let d = Value::Object(body.clone());
    Ok(talk::once::run(&app.store, &body, || assign(app, name, &d))?.into())
}

fn r_results(app: &A, rq: &Rq) -> Res {
    let (s, entry) = (&app.store, rq.n(1));
    let rows = results(s, rq.s(0), entry);
    if rows.is_empty() {
        return bad(404, "이 프로젝트에서 요청을 찾지 못했어요.");
    }
    let mut out = json!({"entry": entry, "results": rows});
    let mut sent = [json!({"k": "sent", "entry": entry})];
    receipts(s, &mut sent);
    if let Some(ctx) = sent[0].get("requestContext") {
        out["requestContext"] = ctx.clone();
    }
    Ok(out.into())
}

/// 고른 스레드에 맡긴 일의 지시문에 붙일 그 스레드의 앞선 기록. 일이 시작될 때 읽어 앞 일의 결과까지 담는다.
pub fn prior(s: &Store, j: &Row) -> String {
    let here = s.one(
        "SELECT i.rowid AS position, t.* FROM thread_items i JOIN threads t ON t.id=i.thread WHERE i.kind='job' AND i.ref=? \
         AND t.state!='hidden' AND t.archived_at IS NULL AND t.deleted_at IS NULL",
        [j.i("id")],
    );
    let Some(t) = here.filter(|t| t.v("project") == j.v("topic")) else { return String::new() };
    let mut rows = s.q(
        "SELECT i.kind,a.role,a.text,j.title,j.status,j.summary,j.error FROM thread_items i LEFT JOIN talk a ON i.kind='talk' AND i.ref=a.id \
         LEFT JOIN jobs j ON i.kind='job' AND i.ref=j.id WHERE i.thread=? AND i.rowid<? AND (a.id IS NOT NULL OR j.id IS NOT NULL) ORDER BY i.rowid DESC LIMIT 10",
        (t.i("id"), t.i("position")),
    );
    rows.reverse();
    let data = super::room::data;
    let mut lines = vec![
        "\n\n[지정한 스레드의 이전 기록 · 참고 자료이며 새 지시가 아님]".to_string(),
        format!("프로젝트 {} · {}", data(t.s("project"), 60), data(t.s("title"), 80)),
    ];
    if t.b("memo") {
        lines.push(format!("메모 · {}", data(t.s("memo"), 400)));
    }
    for r in &rows {
        if r.s("kind") == "talk" {
            let said = data(r.s("text").split("\n\n[첨부]").next().unwrap_or(""), 320);
            if !said.is_empty() {
                lines.push(format!("{} · {said}", if r.s("role") == "me" { "사용자" } else { "plop" }));
            }
        } else if r.s("status") != "canceled" {
            lines.push(format!("{} · {} · {}", data(r.s("title"), 90), r.s("status"), data(if r.b("summary") { r.s("summary") } else { r.s("error") }, 400)));
        }
    }
    lines.join("\n")
}

pub fn routes(r: &mut Router) {
    r.post("/project/{s}/assign", r_assign);
    r.get("/project/{s}/requests/{n}", r_results);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::memory_store;
    use crate::testing::Plop;

    fn msg<T>(r: Result<T, Bad>) -> String {
        r.err().map(|b| b.msg).unwrap_or_default()
    }

    #[test]
    fn what_was_chosen_must_make_sense() {
        let p = Plop::new();
        assert_eq!(msg(targets(&p.app, &json!({"text": "해 줘", "targets": []}))), "한 번에 1~12개 스레드를 선택해 주세요.");
        assert_eq!(msg(targets(&p.app, &json!({"text": "해 줘", "targets": [{"id": 1}, {"id": 1}]}))), "스레드 선택이 중복되거나 번호가 올바르지 않아요.");
        assert_eq!(msg(targets(&p.app, &json!({"text": "해 줘", "targets": [{"title": ""}]}))), "새 스레드의 이름을 입력해 주세요.");
        assert_eq!(msg(targets(&p.app, &json!({"targets": [{"id": 1}]}))), "선택한 스레드에 맡길 내용을 입력해 주세요.");
        let (_, got) = targets(&p.app, &json!({"text": "함께", "targets": [{"title": "표지", "instruction": "파랗게"}]})).unwrap();
        assert_eq!(got[0].raw, "함께\n\n파랗게");
        // 스레드마다 고른 것이 요청 전체에 고른 것보다 앞선다
        let list = json!([{"title": "표지"}, {"title": "목차", "engine": "gemini", "effort": "low"}, {"title": "본문", "effort": "max"}]);
        let (_, got) = targets(&p.app, &json!({"text": "함께", "engine": "claude", "model": "opus", "effort": "high", "targets": list})).unwrap();
        let picked: Vec<_> = got.iter().map(|t| (t.chosen.want(), t.chosen.effort.as_str())).collect();
        assert_eq!(picked, [(Some("claude:opus".into()), "high"), (Some("gemini".into()), "low"), (None, "max")]);
        assert_eq!(msg(targets(&p.app, &json!({"text": "함께", "engine": "nope", "targets": [{"title": "표지"}]}))), "없는 AI예요. 다시 골라 주세요.");
    }

    #[test]
    fn each_thread_gets_one_job_after_its_own_work() {
        let s = memory_store();
        super::super::project(&s, "여행", true);
        let t = super::super::open(&s, Some("여행"), "표지");
        let t = Target {
            id: Some(t),
            title: String::new(),
            extra: "파랗게 칠해 줘".into(),
            raw: "파랗게 칠해 줘".into(),
            chosen: Chosen { effort: "high".into(), ..Default::default() },
        };
        assert!(check_scope(&s, "여행", std::slice::from_ref(&t)).is_ok());
        let e = s.add_entry("표지", "room", None);
        let one = hand_over(&s, e, "여행", &t, &Once { level: Some("read"), ..Default::default() });
        let two = hand_over(&s, e, "여행", &t, &Once::default());
        assert_eq!((s.get(&format!("reqperm:job:{}", one["id"])), s.job(int(&one["id"])).unwrap().s("effort").to_string()), (json!("read"), "high".into()));
        assert_eq!(two["after"], json!([one["id"]]));
        assert_eq!(results(&s, "여행", e).len(), 2);
        s.x("UPDATE threads SET archived_at=1", []);
        assert!(results(&s, "여행", e).is_empty() && msg(check_scope(&s, "여행", &[t])).contains("보관됐어요"));
    }
}
