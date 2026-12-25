//! 답이 온 카드를 그 일에 잇는다. 도는 중이면 AI 가 도구로 받아 가고, 받지 않고 끝났으면 끝난 뒤에 잇는다.
use super::*;
use crate::store::Finish;

const ACTIVE: &[&str] = &["running", "planning", "queued"];

pub fn is_active(s: &Store, job: i64) -> bool {
    s.job(job).is_some_and(|j| ACTIVE.contains(&j.s("status")))
}

/// 이어서 할 것이 있는 답인가: 말로 답함, 추천과 다른 것, 남겨 둔 것.
fn needs_more(m: &Value) -> bool {
    truthy(&m["words"]) || truthy(&m["hold"]) || m["picked"].is_u64() && m["picked"] != m["rec"]
}

/// 한글 끝소리에 맞춘 조사.
fn with(word: &str, closed: &str, open: &str) -> String {
    format!("'{word}'{}", if jong(word) { closed } else { open })
}

pub fn followup_text(m: &Value) -> String {
    let q = st(&m["say"]);
    let rec = st(&m["options"][int(&m["rec"]) as usize]["label"]);
    let head = if truthy(&m["words"]) {
        format!("작업 중에 물었던 '{q}'에 사용자가 보기 대신 이렇게 답했어요: {}", st(&m["words"]))
    } else {
        let o = &m["options"][int(&m["picked"]) as usize];
        let does = if truthy(&o["does"]) { format!(" ({})", st(&o["does"])) } else { String::new() };
        format!("작업 중에 물었던 '{q}'에 사용자가 {} 골랐어요{does}.", with(st(&o["label"]), "을", "를"))
    };
    let tail = if truthy(&m["hold"]) {
        "고른 뒤에 하기로 남겨 둔 부분을 이 답대로 끝내 줘.".to_string()
    } else if needs_more(m) {
        format!("그동안 추천안 '{rec}'(으)로 해 두었으니, 답에 맞게 바꿔서 마무리해 줘. 이미 맞게 된 부분은 그대로 둔다.")
    } else {
        "이 답대로 마무리해 줘.".to_string()
    };
    format!("{head} {tail}")
}

/// 답이 온 카드를 일에 잇는다. 이었으면 true.
pub fn carry_on(app: &A, id: i64) -> bool {
    let s = &app.store;
    let Some(a) = s.ask(id).filter(|a| is_choice(a) && a.s("status") == "answered") else { return false };
    let Some(job) = a.oi("job_id") else { return false };
    let m = a.json("more");
    let done = !m["then"].is_null() && m["picked"].is_u64(); // 고른 것을 plop 이 이미 했다. 말로 답한 것은 일에 잇는다
    if done || !m["race"].is_null() || truthy(&m["carried"]) || truthy(&m["acked"]) || is_active(s, job) {
        return false;
    }
    if !needs_more(&m) {
        set_more(s, id, json!({"carried": now()}));
        s.note_quiet(job, "추천대로 해 두었던 그대로라 더 할 것은 없어요.");
        return false;
    }
    if s.job(job).is_none_or(|j| j.s("status") != "done") || crate::work::say(app, job, &followup_text(&m)).is_err() {
        return false;
    }
    set_more(s, id, json!({"carried": now()}));
    true
}

/// 이 스레드에서 답을 기다리는 가장 새 물음. 물음이 여럿이어도 한 말은 이것 하나에만 답한다.
fn waiting(s: &Store, thread: i64, except: &[i64]) -> Option<Row> {
    let jobs = s.q("SELECT ref FROM thread_items WHERE kind='job' AND thread=?", [thread]);
    let jobs: Vec<i64> = jobs.iter().map(|r| r.i("ref")).filter(|j| !except.contains(j)).collect();
    pending_for(s, &jobs).pop()
}

/// 고르는 카드가 떠 있는 스레드에 쓴 말로 일(parts)이 생겼으면, 그 말이 보기 밖의 답이다.
/// 답은 새로 생긴 일이 이어받는다. 물었던 일이 그대로 이어 하면 무엇에 대한 답인지를 lead 가 붙여 둔다.
/// 일 AI 가 보낸 말(capped)은 답이 아니다. 제가 띄운 카드에 스스로 답하는 길이 된다.
pub fn said_in_thread(s: &Store, here: &Value, parts: &[Value]) {
    let Some(thread) = here["thread"].as_i64().filter(|_| !truthy(&here["capped"])) else { return };
    let new: Vec<i64> = parts.iter().filter(|p| p["followup"] != true).map(|p| int(&p["id"])).collect();
    let Some(words) = parts.iter().map(|p| st(&p["raw"])).find(|w| !w.is_empty()) else { return };
    if let Some(a) = waiting(s, thread, &new) {
        answer(s, a.i("id"), &Reply::Words(words), "thread");
    }
}

/// 이 스레드에 쓴 말로 그 일을 이어 할 때, 그 말이 답하는 물음. 일이 곧바로 시작될 수 있어 이어 하기 전에 물어본다.
pub fn lead(s: &Store, here: &Value, job: i64) -> String {
    let asked = here["thread"].as_i64().filter(|_| !truthy(&here["capped"])).and_then(|t| waiting(s, t, &[]));
    asked.filter(|a| a.i("job_id") == job).map(|a| format!("(앞서 물었던 '{}'에 대한 답이에요) ", st(&a.json("more")["say"]))).unwrap_or_default()
}

/// 대화 AI 에게 보일 그 물음. "2번"이 무엇을 고른 말인지 안다. 없으면 빈 글.
pub fn question(s: &Store, thread: i64) -> String {
    let Some(a) = waiting(s, thread, &[]) else { return String::new() };
    let m = a.json("more");
    let line = |(i, o): (usize, &Value)| {
        let does = if truthy(&o["does"]) { format!(" - {}", st(&o["does"])) } else { String::new() };
        format!("{}. {}{does}{}", i + 1, st(&o["label"]), if int(&m["rec"]) == i as i64 { " (추천)" } else { "" })
    };
    let options: Vec<String> = m["options"].as_array().into_iter().flatten().enumerate().map(line).collect();
    format!(
        "\n\n[이 스레드에서 사용자의 답을 기다리는 물음]\n{}\n{}\n사용자의 말이 이 물음의 답이면 고른 것을 풀어 써서 일로 넘긴다.",
        st(&m["say"]),
        options.join("\n")
    )
}

/// 결과 글의 "고르기: {JSON}" 줄 → 카드.
pub fn from_result(s: &Store, job: i64, text: &str) -> usize {
    static LINE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^\s*고르기\s*[:：]\s*(\{.*\})\s*$").unwrap());
    let found = LINE.captures_iter(text).take(2).map(|c| parse(&c[1])).filter(Value::is_object);
    found.filter(|d| create(s, job, &Question::of(d, "line")).is_ok()).count()
}

/// 일이 끝난 뒤: 결과 글의 물음을 카드로, 도는 동안 받아 가지 않은 답은 이어 하기로.
pub fn finished(app: &A, j: &Row, f: &Finish) {
    let id = j.i("id");
    if !["review", "quick"].contains(&j.s("kind")) {
        if let Some(text) = f.text.as_deref() {
            from_result(&app.store, id, text);
        }
    }
    let left = app.store.q("SELECT id FROM asks WHERE kind=? AND status='answered' AND job_id=?", (KIND, id));
    if left.is_empty() {
        return;
    }
    // 끝맺기가 다 적힌 뒤에 잇는다
    let app = app.clone();
    App::thread("고른 답 잇기", move || {
        app.store.wait_for(120.0, || (!is_active(&app.store, id)).then_some(()));
        for a in left {
            carry_on(&app, a.i("id"));
        }
    });
}

/// 멈춘 일의 물음과 사흘이 지난 물음을 내린다.
pub fn tick(app: &A) {
    let s = &app.store;
    for a in s.q("SELECT * FROM asks WHERE kind=? AND status='pending'", [KIND]) {
        if a.oi("job_id").and_then(|j| s.job(j)).is_some_and(|j| j.s("status") == "canceled") {
            drop_card(s, a.i("id"), STOPPED);
        } else if a.of("expires").is_some_and(|e| now() >= e) {
            drop_card(s, a.i("id"), unpicked(&a.json("more")));
        }
    }
}
