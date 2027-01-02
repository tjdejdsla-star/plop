//! 답이 온 카드를 그 일에 잇는다. 도는 중이면 AI 가 도구로 받아 가고, 받지 않고 끝났으면 끝난 뒤에 잇는다.
use super::required::by_words;
use super::*;
use crate::store::Finish;

/// 적어 둘 말의 수. 오래된 것부터 버린다
const KEPT: usize = 12;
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
    // 답과 함께 한 말("시간은 나중에 정할게요")과 그 전에 한 말("시작은 3시가 좋겠네요")도 일이 알아야 한다
    let said = st(&m["said"]);
    let said = if said.is_empty() { String::new() } else { format!(" 답하며 한 말: \"{said}\"") };
    let before: Vec<String> = m["talked"].as_array().into_iter().flatten().map(|w| format!("- \"{}\"", st(w))).collect();
    let before = match before.len() {
        0 => String::new(),
        _ => format!(
            "\n답을 기다리는 동안 사용자가 한 말이에요. 여기서 이미 정한 것은 다시 묻지 말고 따르고, 서로 다르면 나중 말을 따라요.\n{}",
            before.join("\n")
        ),
    };
    format!("{head} {tail}{said}{before}")
}

/// 질문의 답은 아니지만 일이 알아야 할 수 있는 말을 적어 둔다. 답이 오면 함께 전한다.
pub fn keep(s: &Store, id: i64, words: &str) {
    let _one = s.lock();
    let Some(a) = s.ask(id).filter(|a| a.s("status") == "pending" && visible(words)) else { return };
    let mut talked = a.json("more")["talked"].as_array().cloned().unwrap_or_default();
    talked.push(json!(plain(&json!(words), 300)));
    let from = talked.len().saturating_sub(KEPT);
    set_more(s, id, json!({"talked": talked[from..]}));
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

/// 이 스레드에서 답을 기다리는 물음(오래된 것부터). 큰 일의 물음은 나눠 맡은 작은 일에 달리므로 그것까지 본다.
pub fn open_in(s: &Store, thread: i64, except: &[i64]) -> Vec<Row> {
    let own = "SELECT ref FROM thread_items WHERE kind='job' AND thread=?1";
    let jobs = s.q(&format!("SELECT id, parent FROM jobs WHERE id IN ({own}) OR parent IN ({own})"), [thread]);
    let skip = |j: &Row| except.contains(&j.i("id")) || j.oi("parent").is_some_and(|p| except.contains(&p));
    let jobs: Vec<i64> = jobs.iter().filter(|j| !skip(j)).map(|j| j.i("id")).collect();
    pending_for(s, &jobs)
}

/// 이 스레드에 쓴 말이 답할 물음 하나. 일을 멈춰 둔 필수 질문이 먼저고(화면의 내 차례와 같다), 없으면 가장 새 물음이다.
fn waiting(s: &Store, thread: i64, except: &[i64]) -> Option<Row> {
    let mut all = open_in(s, thread, except);
    match all.iter().position(|a| required(&a.json("more"))) {
        Some(i) => Some(all.swap_remove(i)),
        None => all.pop(),
    }
}

/// 이 일이나 그 작은 일이 물었나.
fn asked_by(s: &Store, a: &Row, job: i64) -> bool {
    a.i("job_id") == job || s.job(a.i("job_id")).is_some_and(|j| j.oi("parent") == Some(job))
}

/// 고르는 카드가 떠 있는 스레드에 쓴 말로 일(parts)이 생겼으면, 그 말이 보기 밖의 답이다.
/// 답은 새로 생긴 일이 이어받는다. 물었던 일이 그대로 이어 하면 무엇에 대한 답인지를 lead 가 붙여 둔다.
/// 일 AI 가 보낸 말(capped)은 답이 아니다. 제가 띄운 카드에 스스로 답하는 길이 된다.
pub fn said_in_thread(s: &Store, here: &Value, parts: &[Value]) {
    let Some(thread) = here["thread"].as_i64().filter(|_| !truthy(&here["capped"])) else { return };
    let new: Vec<i64> = parts.iter().filter(|p| p["followup"] != true).map(|p| int(&p["id"])).collect();
    if let Some(a) = waiting(s, thread, &new) {
        // 필수 질문의 답은 직접 고르거나 대화 AI 가 답으로 읽었을 때만 받는다.
        // 진행 중에 다른 부탁을 덧붙였다고 해서 답한 것은 아니다.
        let m = a.json("more");
        if required(&m) {
            return;
        }
        let words = parts.iter().filter(|p| m["hold"] != true || asked_by(s, &a, int(&p["id"]))).map(|p| st(&p["raw"]).trim()).find(|w| !w.is_empty());
        if let Some(words) = words {
            answer(s, a.i("id"), &Reply::Words(words), "thread");
        }
    }
}

/// 이 스레드에 쓴 말로 그 일을 이어 할 때, 그 말이 답하는 물음. 일이 곧바로 시작될 수 있어 이어 하기 전에 물어본다.
pub fn lead(s: &Store, here: &Value, job: i64) -> String {
    let asked = here["thread"].as_i64().filter(|_| !truthy(&here["capped"])).and_then(|t| waiting(s, t, &[]));
    asked
        .filter(|a| asked_by(s, a, job) && !required(&a.json("more")))
        .map(|a| format!("(앞서 물었던 '{}'에 대한 답이에요) ", st(&a.json("more")["say"])))
        .unwrap_or_default()
}

/// 대화 AI 에게 보일 그 물음. "2번"이 무엇을 고른 말인지 안다. 없으면 빈 글.
/// 글로 답하는 필수 질문은 가리는 법과 함께 말마다 따로 건넨다(required::reading).
pub fn question(s: &Store, thread: i64) -> String {
    let Some(a) = waiting(s, thread, &[]).filter(|a| !by_words(&a.json("more"))) else { return String::new() };
    format!(
        "\n\n[이 스레드에서 사용자의 답을 기다리는 질문]\n{}\n{}\n사용자의 말이 이 질문의 답이면 고른 것을 풀어 써서 일로 넘긴다.",
        st(&a.json("more")["say"]),
        rows(&a).join("\n")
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
