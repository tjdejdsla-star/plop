//! 스레드 안에서 이어 말하기와, 끝난 일을 놓고 이야기하기(server/talkabout.py, dispatch.py thread_context).
//! 여기서 시키는 말은 새 일이 아니라 그 일에 이어서 시킨다. 대상이 다른 부탁이면 대화 AI 가 `[따로]` 를 붙여 새 일로 보낸다.
use super::session::KEEP;
use super::tasks::From;
use super::ATT_MARK;
use crate::prelude::*;
use crate::site::git;
use crate::{choice, rules, threads, work, workfolders};

/// 지금 놓고 이야기하는 결과 {job, title, at}
const NOW: &str = "talk_about";
const APART: &str = "[따로]";
const LIVE: [&str; 3] = ["planning", "queued", "running"];

const GUIDE: &str =
    "넘길 일의 대상이 {here}과 다르면(다른 앱·다른 프로젝트·다른 주제를 만들거나 고치는 일, 붙인 사진·글이 가리키는 대상이 {here}과 다른 경우도) \
    사용자가 보낼 자리를 잘못 골랐을 수 있다. 되묻거나 {here}에 끼워 맞추지 말고 `[일로 넘김] [따로]` 를 쓴다(맡길 내용은 그 뒤에 적는다). \
    그러면 plop 이 맞는 프로젝트를 찾아 옮겨 처리한다. 가를 때는 낱말이 아니라 '무엇을 바꾸거나 만들어 달라는가'가 {here}의 대상과 같은지를 본다.";
const IN_JOB: &str = "이 결과에 대한 물음은 위 내용으로 바로 답하고, 이 결과와 상관없는 이야기에도 여느 때처럼 답한다. \
    이 결과를 고치거나 더하거나 다시 만들어 달라는 말이면(표로 바꿔 줘, 더 짧게, 영어로도) [가르기]대로 넘긴다. 그러면 이 일에 이어서 시킨다. \
    이미 그렇게 되어 있는 것이 분명하면 넘기지 않고 근거를 알려 준다. ";
const IN_LINE: &str =
    "사용자가 이 줄의 입력창에서 말을 걸었다. 이 줄의 일과 결과에 대한 물음은 위 맥락으로 답하고, 앞선 일과 상관없는 이야기에도 여느 때처럼 답한다. \
    고치거나 새로 만들거나 실행해 달라는 말이면 [가르기]대로 넘긴다. 이미 그렇게 되어 있는 것이 분명하면 넘기지 않고 근거를 알려 준다. ";
const PASSING: &str = "받은 말이 이 결과와 상관없는 이야기면 이 맥락은 신경 쓰지 않는다. \
    이 결과와 상관없는 작업을 일로 넘길 때는 `[일로 넘김]` 대신 `[일로 넘김] [따로]` 를 쓴다.";

/// with 는 조사까지 붙인 말("이 결과와").
fn guide(here: &str, with: &str) -> String {
    GUIDE.replace("{here}과", with).replace("{here}", here)
}

fn has_result(j: &Row) -> bool {
    j.s("status") == "done" || (!LIVE.contains(&j.s("status")) && (j.b("summary") || j.b("path")))
}

/// 첫 화면에서 지금 놓고 이야기하는 결과. 마지막으로 말한 지 오래됐으면 없는 것으로 본다.
fn current(s: &Store) -> Option<i64> {
    let a = s.get(NOW);
    let last = num(&a["at"]).max(num(&a["seen"]));
    a["job"].as_i64().filter(|_| now() - last < KEEP)
}

/// 첫 화면에서 이 결과를 놓고 이야기하기 시작했다.
pub(super) fn look(s: &Store, j: &Row) {
    s.set(NOW, json!({"job": j.i("id"), "title": j.s("title"), "at": now()}));
}

/// 화면에서 짚은 자리(결과나 스레드)에서 시키는 말을 이어 줄 끝난 일. 스레드에 하는 일이 남아 있으면 없다(그때는 같은 스레드의 새 일이 된다).
pub(super) fn target(s: &Store, here: &Value) -> Option<Row> {
    let id = match (here["job"].as_i64(), here["thread"].as_i64()) {
        (Some(j), _) => j,
        (None, Some(t)) => s
            .one(
                "SELECT j.id FROM thread_items i JOIN jobs j ON j.id=i.ref WHERE i.thread=? AND i.kind='job' AND j.parent IS NULL
                   AND NOT (j.status='canceled' AND j.summary IS NULL AND j.path IS NULL)
                 ORDER BY (j.status IN ('planning','queued','running')) DESC, j.id DESC LIMIT 1",
                [t],
            )?
            .i("id"),
        (None, None) => return None,
    };
    s.job(id).filter(has_result)
}

/// 짚은 자리가 없으면 첫 화면에서 지금 놓고 이야기하는 결과까지. 대화 AI 가 앞뒤를 읽고 넘긴 말에만 쓴다.
pub(super) fn nearby(s: &Store, here: &Value) -> Option<Row> {
    let first = ["job", "thread", "room"].iter().all(|k| here[*k].is_null());
    if first {
        current(s).and_then(|id| s.job(id)).filter(has_result)
    } else {
        target(s, here)
    }
}

/// 넘김 줄이 다른 대상의 일이라고 적혀 있나 → (따로인가, 맡길 내용).
pub(super) fn apart(line: &str) -> (bool, &str) {
    match line.strip_prefix(APART) {
        Some(rest) => (true, rest.trim_matches([' ', ':', '·', '-'])),
        None => (false, line),
    }
}

/// 다른 폴더에서 하라고 골랐나. 하던 대화는 제 폴더를 떠날 수 없어, 그때는 같은 스레드의 새 일이 앞 결과를 이어받는다.
pub(super) fn leaves(app: &A, job: &Row, folder: &Value) -> bool {
    workfolders::chosen(folder).is_some_and(|to| !git::same(&to, &work::home_of(app, job)))
}

/// 끝난 일에 이어서 시킨다 → 화면에 줄 조각. 다른 폴더를 골랐거나 그사이 상태가 바뀌어 못 이으면 None.
/// 글에는 대화 AI 가 풀어 쓴 줄과 사용자가 쓴 그대로의 말, 붙인 것이 함께 간다.
pub(super) fn follow(app: &A, job: &Row, line: &str, from: &From) -> Option<Value> {
    if leaves(app, job, &from.here["folder"]) {
        return None;
    }
    let (s, text) = (&app.store, from.text.as_str());
    let (body, files) = text.split_once(ATT_MARK).map(|(b, f)| (b, format!("{ATT_MARK}{f}"))).unwrap_or((text, String::new()));
    let said = rules::strip_tag(body.trim_end()).0.trim();
    let same = said.is_empty() || line.split_whitespace().eq(said.split_whitespace());
    let words = if same { line.to_string() } else { format!("{line}\n(원문: {said})") };
    let id = job.i("id");
    let lead = choice::lead(s, from.here, id);
    if !work::follow(app, job, &format!("{words}{files}"), &work::Once { lead: &lead, ..from.once() }) {
        return None;
    }
    s.note_quiet(id, &format!("결과를 놓고 한 대화에서 이어서 시켰어요: {}", head(&one_line(line), 200)));
    s.changed();
    Some(json!({"id": id, "raw": words, "title": job.s("title"), "cat": job.s("cat"), "followup": true}))
}

/// 첫 화면에서 결과를 놓고 하는 이야기가 이어지고 있음을 적는다.
pub(super) fn touch(s: &Store) {
    if current(s).is_some() {
        let mut a = s.get(NOW);
        a["seen"] = json!(now());
        s.set(NOW, a);
    }
}

/// 이 말이 온 프로젝트: 스레드가 든 프로젝트, 보고 있던 프로젝트, 글 끝의 "(프로젝트: 이름)".
pub(super) fn project(s: &Store, here: &Value, text: &str) -> Option<String> {
    let line = here["thread"].as_i64().and_then(|t| s.one("SELECT project FROM threads WHERE id=?", [t]));
    if let Some(name) = line.as_ref().and_then(|r| r.os("project")) {
        return Some(name.into());
    }
    let seen = [&here["room"], &here["project"]].into_iter().map(st).find(|n| !n.is_empty()).map(String::from);
    seen.or_else(|| Some(rules::tag_name(rules::strip_tag(text.split(ATT_MARK).next().unwrap_or("").trim_end()).1)).filter(|n| !n.is_empty()))
}

/// 대화 AI 에게 줄 이 자리의 맥락: 놓고 이야기하는 결과와 스레드의 앞선 흐름.
pub(super) fn context(s: &Store, here: &Value, said: &[i64]) -> String {
    let (open, line) = (!here["job"].is_null(), here["thread"].as_i64());
    let job = nearby(s, here);
    let mut out = job.as_ref().map(|j| about(s, j, open || line.is_some())).unwrap_or_default();
    if let Some(t) = line {
        out.push_str(&threads::card::context(s, t, said));
        out.push_str(&choice::question(s, t));
        if job.is_none() {
            out.push_str(&format!("\n{IN_LINE}{}", guide("이 줄", "이 줄과")));
        }
    } else if let Some(room) = here["room"].as_str() {
        out.push_str(&threads::room::context(s, room, said.first().copied()));
    }
    out
}

/// 그 일을 하는 동안 plop 이 하지 않게 한 것과 까닭. "왜 막혔어?"에 짐작이 아니라 기록으로 답하게 한다.
fn stopped(s: &Store, job: i64) -> Option<String> {
    let rows = s.q(
        "SELECT title, note, COUNT(*) n FROM asks WHERE job_id=? AND status='denied' AND note<>'' GROUP BY title, note ORDER BY MAX(id) DESC LIMIT 5",
        [job],
    );
    let each = |r: &Row| format!("{} (까닭: {}, {}번)", head(&one_line(r.s("title")), 80), head(&one_line(r.s("note")), 120), r.i("n"));
    (!rows.is_empty()).then(|| format!("- 하는 동안 막히거나 거절된 것: {}", rows.iter().map(each).collect::<Vec<_>>().join("; ")))
}

fn about(s: &Store, j: &Row, explicit: bool) -> String {
    let mut l = vec![
        "[이 대화가 놓고 이야기하는 결과]".to_string(),
        "아래 결과를 바탕으로 답한다. 결과 파일은 읽어 봐도 된다(읽기만).".into(),
        format!("- 일: #{} {}", j.i("id"), j.s("title")),
        format!("- 맡긴 말: {}", head(j.s("raw"), 600)),
    ];
    if let Some(at) = j.of("finished") {
        l.push(format!("- 끝낸 때: {}", fmt("%m월 %d일 %H:%M", at)));
    }
    if j.b("summary") {
        l.push(format!("- 요약: {}", head(j.s("summary"), 500)));
    }
    let rep = threads::text::report(j);
    for (key, name) in [("head", "보고 한 줄"), ("changes", "바뀐 것"), ("missed", "못 한 것"), ("evidence", "근거")] {
        let t = plain(&rep[key]);
        if !t.is_empty() {
            l.push(format!("- {name}: {}", head(&t, 600)));
        }
    }
    l.extend(stopped(s, j.i("id")));
    if j.b("path") {
        l.push(format!("- 결과 파일: {}", j.s("path")));
    }
    let said = j.s("result_text").trim();
    if !said.is_empty() {
        let skip = said.chars().count().saturating_sub(2500);
        l.push(format!("- 일을 한 AI 가 남긴 말(끝부분):\n{}", said.chars().skip(skip).collect::<String>()));
    }
    l.push(if explicit { format!("{IN_JOB}{}", guide("이 결과", "이 결과와")) } else { PASSING.into() });
    l.join("\n")
}

/// 보고의 칸 하나를 한 줄 글로.
fn plain(v: &Value) -> String {
    match v {
        Value::Array(a) => a.iter().take(5).map(|x| head(&plain(x), 200)).filter(|x| !x.is_empty()).collect::<Vec<_>>().join("; "),
        Value::Object(o) => {
            ["before", "after", "t", "text"].iter().filter_map(|k| o.get(*k)).map(plain).filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" → ")
        }
        v => one_line(st(v)),
    }
}

/// POST /talk/new {job?}: 새 대화를 연다. 끝난 일 번호를 주면 그 결과를 놓고 이야기한다.
pub(super) fn fresh(app: &A, rq: &Rq) -> Res {
    let s = &app.store;
    let job = rq.body()?.get("job").cloned().unwrap_or_default();
    let found = match &job {
        Value::Null => None,
        v => {
            let id = v.as_i64().or_else(|| v.as_str()?.trim().parse().ok()).ok_or(Bad::new(400, "job 은 끝난 일 번호예요."))?;
            let j = s.job(id).ok_or(Bad::new(404, "그 일을 찾지 못했어요."))?;
            if !has_result(&j) {
                return bad(409, "끝난 일로만 대화를 시작할 수 있어요.");
            }
            Some(j)
        }
    };
    s.set("talk_session", json!({}));
    s.set("talk_new_at", now());
    let Some(j) = found else {
        s.set(NOW, json!({}));
        s.changed();
        return ok();
    };
    let about = json!({"job": j.i("id"), "title": j.s("title")});
    look(s, &j);
    // 같은 결과로 잇달아 열면 줄을 또 만들지 않는다
    let last = s.one("SELECT id FROM talk ORDER BY id DESC LIMIT 1", []).map(|r| r.i("id"));
    let id = last.filter(|id| s.talk_extra(*id)["about"]["job"] == about["job"]).unwrap_or_else(|| {
        let title = j.os("title").unwrap_or("끝난 일");
        s.add_talk("hub", &format!("'{title}' 결과를 놓고 이야기해요. 궁금한 것을 묻거나 고칠 것을 말해 주세요."), true, json!({"about": about}))
    });
    s.changed();
    Ok(Reply::Json(json!({"ok": true, "about": about, "talk_id": id})))
}

pub(super) fn state(app: &A, out: &mut Map<String, Value>) {
    let now = current(&app.store).map(|_| app.store.get(NOW)).map(|a| json!({"job": a["job"], "title": a["title"]}));
    out.insert("talk_about".into(), json!(true));
    out.insert("talk_about_now".into(), now.unwrap_or_default());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{memory_store, NewJob};

    fn job(s: &Store, title: &str, status: &str) -> i64 {
        s.add_job(NewJob { title: title.into(), raw: format!("{title} 만들어 줘"), status: status.into(), ..Default::default() })
    }

    #[test]
    fn a_thread_goes_on_from_its_last_result() {
        let s = memory_store();
        let (a, t) = (job(&s, "표지", "done"), threads::open(&s, None, "표지"));
        threads::attach(&s, "job", a, t);
        assert_eq!(target(&s, &json!({"thread": t})).map(|j| j.i("id")), Some(a));
        let b = job(&s, "목차", "queued");
        threads::attach(&s, "job", b, t);
        assert!(target(&s, &json!({"thread": t})).is_none(), "하는 일이 남아 있으면 새 일로");
        assert_eq!(target(&s, &json!({"job": a})).map(|j| j.i("id")), Some(a));
        look(&s, &s.job(a).unwrap());
        assert!(target(&s, &json!({})).is_none(), "짚은 자리가 없으면 새 일로");
        assert_eq!(nearby(&s, &json!({})).map(|j| j.i("id")), Some(a), "대화 AI 가 넘긴 말은 놓고 이야기하던 결과에 잇는다");
        assert!(nearby(&s, &json!({"room": "여행"})).is_none());
    }

    #[test]
    fn the_result_on_screen_is_given_to_the_talk() {
        let s = memory_store();
        let a = job(&s, "표지", "done");
        s.update_job_quiet(a, json!({"summary": "파란 표지로 만듦", "path": "drafts/표지.png"}));
        let t = context(&s, &json!({"job": a}), &[]);
        assert!(t.contains("- 요약: 파란 표지로 만들었어요") && t.contains("- 결과 파일: drafts/표지.png") && t.contains("이 결과의 대상"), "{t}");
        assert!(!t.contains("막히거나"), "{t}");
        for _ in 0..2 {
            s.ins("INSERT INTO asks(job_id,status,title,note,created) VALUES(?,'denied','그림 그리기','누르는 코드가 있음',1)", [a]);
        }
        let t = context(&s, &json!({"job": a}), &[]);
        assert!(t.contains("막히거나 거절된 것: 그림 그리기 (까닭: 누르는 코드가 있음, 2번)"), "{t}");
        assert_eq!(apart("[따로] 명함 만들기"), (true, "명함 만들기"));
    }
}
