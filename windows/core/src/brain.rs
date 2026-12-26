//! plop 의 AI 를 이 PC 의 다른 프로그램에 빌려준다(server/brain.py): OpenAI 모양의 주소 둘.
//! 로컬 모델 서버(LM Studio, Ollama)를 부르던 작은 도우미가 주소만 http://127.0.0.1:<포트>/v1 로 바꾸면 그대로 돈다.
//!
//! 글의 길이와 생각 노력으로 무게를 정하고(가볍게, 보통, 깊게), 내 컴퓨터의 모델은 쓰지 않는다. 그것을 대신하려는 자리라서다.
//! 설정 파일의 "brain": {"off": true} 로 끈다. "alias" 에 적은 이름은 모델 목록에 함께 보인다.
use crate::engines::{self, Auth, Outcome, Req, Role};
use crate::http::{Blob, Peer};
use crate::prelude::*;
use crate::threads::text::rx;
use parking_lot::{Condvar, Mutex};
use std::time::Duration;

const MODELS: [&str; 3] = ["plop", "plop-light", "plop-deep"];
const MOST: usize = 400_000;
/// 한꺼번에 도는 수. 나머지는 기다린다
const SEATS: usize = 2;
const LIMIT: Duration = Duration::from_secs(600);
/// 화면에 남겨 두는 부른 프로그램의 수
const CLIENTS: usize = 20;
const KEY: &str = "brain_clients";
const ONLY_JSON: &str = "\n\n답은 JSON 객체 하나만, 앞뒤 설명·코드 울타리 없이 낸다.";
rx!(WANTS, r"(?i)JSON\s*(스키마|schema|객체 하나|object)");

/// 지금 도는 수.
#[derive(Default)]
struct Seats {
    used: Mutex<usize>,
    free: Condvar,
}

/// 자리 하나. 놓으면 다음 것이 시작한다.
struct Seat<'a>(&'a Seats);

impl Seats {
    fn sit(&self) -> Option<Seat<'_>> {
        let mut used = self.used.lock();
        let waited = self.free.wait_while_for(&mut used, |n| *n >= SEATS, LIMIT);
        if waited.timed_out() && *used >= SEATS {
            return None;
        }
        *used += 1;
        Some(Seat(self))
    }
}

impl Drop for Seat<'_> {
    fn drop(&mut self) {
        *self.0.used.lock() -= 1;
        self.0.free.notify_one();
    }
}

/// 얼마나 깊이 생각하나: (이름, Claude 의 모델, 노력)
type Weight = (&'static str, &'static str, &'static str);
const LIGHT: Weight = ("light", "sonnet", "low");
const NORMAL: Weight = ("normal", "sonnet", "medium");
const DEEP: Weight = ("deep", "opus", "high");

fn weight(d: &Value, length: usize) -> Weight {
    let model = st(&d["model"]);
    match st(&d["reasoning_effort"]).to_lowercase().as_str() {
        _ if model.ends_with("-light") => LIGHT,
        _ if model.ends_with("-deep") => DEEP,
        "high" | "xhigh" => DEEP,
        _ if length > 20_000 => DEEP,
        "none" | "minimal" | "low" => LIGHT,
        _ if length < 1500 => LIGHT,
        _ => NORMAL,
    }
}

/// 글이거나 [{"type": "text", "text": …}] 꼴.
fn words(content: &Value) -> String {
    match content {
        Value::Array(parts) => parts.iter().map(|p| st(&p["text"])).filter(|t| !t.is_empty()).collect::<Vec<_>>().join("\n"),
        v => st(v).to_string(),
    }
}

/// 주고받은 말을 (지시문, 물음)으로. 마지막 말 앞의 것은 앞 대화로 붙인다.
fn build(messages: &Value) -> Option<(String, String)> {
    let (mut system, mut turns) = (vec![], vec![]);
    for m in messages.as_array().into_iter().flatten() {
        let text = words(&m["content"]).trim().to_string();
        match st(&m["role"]) {
            _ if text.is_empty() => {}
            "system" | "developer" => system.push(text),
            role => turns.push((if role == "assistant" { "나" } else { "상대" }, text)),
        }
    }
    let (_, last) = turns.pop()?;
    let before: Vec<String> = turns.iter().map(|(who, t)| format!("[{who}] {t}")).collect();
    let prompt = if before.is_empty() { last } else { format!("앞 대화:\n{}\n\n이번 말:\n{last}", before.join("\n")) };
    Some((system.join("\n\n"), prompt))
}

/// 바라는 답의 모양: JSON 인가, 그 꼴(schema)이 있나.
fn format_of(d: &Value, system: &str, prompt: &str) -> (bool, Option<Value>) {
    let f = &d["response_format"];
    let shape = Some(f["json_schema"]["schema"].clone()).filter(Value::is_object);
    let tail: String = prompt.chars().skip(prompt.chars().count().saturating_sub(2000)).collect();
    let json = ["json_object", "json_schema"].contains(&st(&f["type"])) || WANTS.is_match(system) || WANTS.is_match(&tail);
    (json, shape)
}

/// 답에서 JSON 객체만. 못 찾으면 받은 그대로.
fn only_json(text: &str) -> String {
    let cut = text.find('{').zip(text.rfind('}')).and_then(|(from, to)| text.get(from..=to));
    cut.filter(|t| serde_json::from_str::<Value>(t).is_ok()).unwrap_or(text.trim()).to_string()
}

/// 나누는 일의 차례대로 묻는다 → (답, AI 의 이름).
fn think(app: &A, system: &str, prompt: &str, w: Weight, shape: Option<Value>) -> Result<(Outcome, String), String> {
    let mut why = vec![];
    for (e, model) in engines::chain(app, Role::Plan, None) {
        if e.auth() == Auth::Local {
            continue;
        }
        let claude = e.kind() == "claude_code";
        let req = Req {
            system: system.trim().into(),
            model: if claude { w.1.into() } else { model },
            effort: if claude { w.2.into() } else { String::new() },
            schema: shape.clone(),
            cwd: conf::data(),
            limit: LIMIT,
            light: true,
            ..Req::new(Role::Plan, prompt)
        };
        let out = engines::quiet(app, e.as_ref(), &req);
        if out.ok() && (out.data.is_some() || !out.text.trim().is_empty()) {
            return Ok((out, e.name().into()));
        }
        why.push(format!("{}:{}", e.name(), out.fail.map_or("빈 답", |f| f.name())));
    }
    Err(format!("AI 가 답하지 못했어요({})", head(&if why.is_empty() { "연결된 AI 없음".into() } else { why.join(", ") }, 200)))
}

/// 부른 프로그램의 이름: X-LLM-Client, 없으면 User-Agent.
fn who(rq: &Rq) -> String {
    let given = ["x-llm-client", "user-agent"].into_iter().find_map(|h| rq.header(h)).unwrap_or("");
    let plain: String = given.chars().filter(|c| c.is_alphanumeric() || "_-. ".contains(*c)).take(40).collect();
    let name = plain.trim_matches(|c| "-. ".contains(c));
    if name.is_empty() { "agent" } else { name }.to_string()
}

fn note(s: &Store, who: &str, w: Weight, engine: &str, ok: bool, sec: f64) {
    let _one = s.lock();
    let all = s.get(KEY);
    let was = |k: &str| int(&all[who][k]);
    let mut rows: Vec<(String, Value)> = all.as_object().into_iter().flatten().filter(|(k, _)| *k != who).map(|(k, v)| (k.clone(), v.clone())).collect();
    let one = json!({
        "calls": was("calls") + 1, "fails": was("fails") + !ok as i64, "last": now(), "weight": w.0, "engine": engine, "sec": (sec * 10.0).round() / 10.0,
    });
    rows.push((who.into(), one));
    rows.sort_by(|a, b| num(&b.1["last"]).total_cmp(&num(&a.1["last"])));
    rows.truncate(CLIENTS);
    s.set(KEY, Value::Object(rows.into_iter().collect()));
}

/// 화면의 '붙은 도우미': 누가 얼마나 불렀나.
pub fn clients(s: &Store) -> Value {
    let one = |(who, v): (&String, &Value)| {
        let mut row = json!({"who": who});
        for k in ["last", "calls", "fails", "weight", "engine", "sec"] {
            row[k] = v[k].clone();
        }
        row
    };
    s.get(KEY).as_object().into_iter().flatten().map(one).collect()
}

fn open(rq: &Rq) -> Result<(), Bad> {
    if truthy(&conf::get()["brain"]["off"]) {
        return bad(503, "plop 의 AI 빌려주기가 꺼져 있어요.");
    }
    match rq.from {
        Peer::Local(_) => Ok(()),
        Peer::Phone(_) => bad(401, pc!("이 PC 안에서만 쓸 수 있어요.")),
    }
}

fn models(_: &A, rq: &Rq) -> Res {
    open(rq)?;
    let c = conf::get();
    let own = c["brain"]["alias"].as_array().into_iter().flatten().filter_map(Value::as_str);
    let all: Vec<Value> = MODELS.into_iter().chain(own).map(|m| json!({"id": m, "object": "model", "owned_by": "plop"})).collect();
    Ok(json!({"object": "list", "data": all}).into())
}

fn chat(app: &A, rq: &Rq) -> Res {
    open(rq)?;
    let d = rq.json()?;
    let Some((mut system, prompt)) = build(&d["messages"]) else { return bad(400, "messages 에 사용자 말이 없어요") };
    let length = system.chars().count() + prompt.chars().count();
    if length > MOST {
        return bad(400, "글이 너무 길어요");
    }
    let w = weight(&d, length);
    let (json, shape) = format_of(&d, &system, &prompt);
    if json && shape.is_none() {
        system += ONLY_JSON;
    } else if let Some(n) = d["max_tokens"].as_i64().filter(|n| !json && (1..1500).contains(n)) {
        system += &format!("\n\n답은 짧게({n} 토큰 안쪽).");
    }
    let seats = app.of::<Seats>();
    let Some(seat) = seats.sit() else { return bad(503, "앞의 요청이 아직 끝나지 않았어요. 잠시 뒤 다시 보내 주세요.") };
    let started = now();
    let got = think(app, &system, &prompt, w, shape);
    drop(seat);
    note(&app.store, &who(rq), w, got.as_ref().map_or("", |(_, e)| e), got.is_ok(), now() - started);
    let (out, engine) = got.map_err(|why| Bad::new(503, why))?;
    let text = match &out.data {
        Some(v) if json => v.to_string(),
        _ if json => only_json(&out.text),
        _ => out.text.clone(),
    };
    Ok(answer(&d, started, (length, &text), &out.usage, json!({"weight": w.0, "engine": engine})))
}

/// OpenAI 의 답 모양. stream 을 바라면 다 된 답을 한 조각으로 흘려 준다.
fn answer(d: &Value, at: f64, (asked, text): (usize, &str), usage: &Value, plop: Value) -> Reply {
    let model = Some(st(&d["model"])).filter(|m| !m.is_empty()).unwrap_or("plop");
    let head = |object: &str| json!({"id": format!("plop-{}", (at * 1000.0) as i64), "object": object, "created": at as i64, "model": model});
    // 쓴 양을 알려 주지 않는 AI 는 글자 수로 어림한다
    let count = |k: &str, chars: usize| Some(int(&usage[k])).filter(|n| *n > 0).unwrap_or((chars / 3) as i64);
    let (put, got) = (count("input_tokens", asked), count("output_tokens", text.chars().count()));
    let usage = json!({"prompt_tokens": put, "completion_tokens": got, "total_tokens": put + got});
    if d["stream"] != json!(true) {
        let mut out = head("chat.completion");
        out["choices"] = json!([{"index": 0, "message": {"role": "assistant", "content": text}, "finish_reason": "stop"}]);
        (out["usage"], out["plop"]) = (usage, plop);
        return out.into();
    }
    let piece = |delta: Value, end: Value| {
        let mut out = head("chat.completion.chunk");
        out["choices"] = json!([{"index": 0, "delta": delta, "finish_reason": end}]);
        out
    };
    let mut last = piece(json!({}), json!("stop"));
    (last["usage"], last["plop"]) = (usage, plop);
    let body = format!("data: {}\n\ndata: {last}\n\ndata: [DONE]\n\n", piece(json!({"role": "assistant", "content": text}), Value::Null));
    Reply::Bytes(Blob { ctype: "text/event-stream; charset=utf-8".into(), body: body.into(), headers: vec![("Cache-Control", "no-store".into())] })
}

pub const PIECE: Piece = Piece {
    name: "brain",
    routes: |r| {
        r.get("/v1/models", models);
        r.post("/v1/chat/completions", chat);
    },
    state: |app, out| {
        out.insert("brains".into(), clients(&app.store));
    },
    ..Piece::NONE
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engines::{fake, model_server, own_app};
    use axum::http::{HeaderMap, HeaderValue};

    fn local(app: &A, method: &str, path: &str, d: &Value) -> Res {
        let (answer, _) = app.router.find(method, path).unwrap();
        let heads = HeaderMap::from_iter([("x-llm-client".parse().unwrap(), HeaderValue::from_static("diary/1.0"))]);
        answer(app, &Rq::new(method, path, heads, d.to_string().into(), Peer::Local(([127, 0, 0, 1], 5).into())))
    }

    #[test]
    fn talk_before_the_last_line_becomes_context() {
        let (system, prompt) = build(&json!([
            {"role": "system", "content": "짧게"}, {"role": "user", "content": [{"type": "text", "text": "안녕"}, {"type": "image_url"}]},
            {"role": "assistant", "content": "네"}, {"role": "user", "content": "날씨는?"},
        ]))
        .unwrap();
        assert_eq!((system.as_str(), prompt.as_str()), ("짧게", "앞 대화:\n[상대] 안녕\n[나] 네\n\n이번 말:\n날씨는?"));
        assert!(build(&json!([{"role": "system", "content": "짧게"}])).is_none() && build(&Value::Null).is_none());
    }

    #[test]
    fn length_effort_and_name_decide_how_deep() {
        let w = |d: Value, n: usize| weight(&d, n).0;
        assert_eq!((w(json!({}), 10), w(json!({}), 5000), w(json!({}), 30_000)), ("light", "normal", "deep"));
        assert_eq!((w(json!({"reasoning_effort": "high"}), 10), w(json!({"reasoning_effort": "low"}), 5000)), ("deep", "light"));
        assert_eq!((w(json!({"model": "plop-light"}), 30_000), w(json!({"model": "plop-deep"}), 10)), ("light", "deep"));
        assert_eq!(only_json("```json\n{\"a\": 1}\n```"), "{\"a\": 1}");
        assert_eq!(only_json("그냥 글"), "그냥 글");
        assert!(format_of(&json!({}), "아래 JSON 스키마에 맞춰", "").0 && !format_of(&json!({}), "", "안녕").0);
    }

    #[test]
    fn a_program_on_this_pc_borrows_the_ai() {
        let app = &own_app();
        crate::temp::data("brain");
        conf::save(json!({"engines": {"claude": {"bin": fake("claude_echo.py"), "warm": false}}, "roles": {"plan": [{"engine": "claude", "model": ""}]}, "brain": {"alias": ["qwen"]}})).unwrap();
        let ask = json!({"model": "qwen", "messages": [{"role": "user", "content": "날씨는?"}], "max_tokens": 100});
        let Ok(Reply::Json(out)) = local(app, "POST", "/v1/chat/completions", &ask) else { panic!("답이 와야 한다") };
        assert_eq!((&out["model"], &out["plop"]), (&json!("qwen"), &json!({"weight": "light", "engine": "claude"})));
        // 가짜 AI 는 받은 것을 그대로 답에 적는다
        let heard = crate::util::parse(st(&out["choices"][0]["message"]["content"]));
        assert_eq!((&heard["model"], &heard["effort"], &heard["prompt"]), (&json!("sonnet"), &json!("low"), &json!("날씨는?")));
        assert!(st(&heard["system"]).contains("100 토큰 안쪽"));
        let mut flow = ask.clone();
        flow["stream"] = json!(true);
        let Ok(Reply::Bytes(b)) = local(app, "POST", "/v1/chat/completions", &flow) else { panic!("흘려 줘야 한다") };
        let text = String::from_utf8(b.body.to_vec()).unwrap();
        assert!(b.ctype.starts_with("text/event-stream") && text.contains("날씨는?") && text.ends_with("data: [DONE]\n\n"), "{text}");
        let c = clients(&app.store);
        assert_eq!((&c[0]["who"], &c[0]["calls"], &c[0]["weight"]), (&json!("diary1.0"), &json!(2), &json!("light")));
        let Ok(Reply::Json(all)) = local(app, "GET", "/v1/models", &Value::Null) else { panic!() };
        assert_eq!(all["data"][3]["id"], "qwen");
        assert_eq!(local(app, "POST", "/v1/chat/completions", &json!({"messages": []})).err().map(|b| b.code), Some(400));
        conf::patch("brain", json!({"off": true})).unwrap();
        assert_eq!(local(app, "GET", "/v1/models", &Value::Null).err().map(|b| b.code), Some(503));
    }

    #[test]
    fn local_models_are_never_lent() {
        let app = &own_app();
        crate::temp::data("brain-local");
        let (base, got) = model_server(vec![]);
        conf::save(json!({"engines": {"local": {"base_url": base, "model": "m1"}}, "roles": {"plan": [{"engine": "local", "model": "m1"}]}})).unwrap();
        let ask = json!({"messages": [{"role": "user", "content": "안녕"}]});
        assert_eq!(local(app, "POST", "/v1/chat/completions", &ask).err().map(|b| b.code), Some(503));
        assert!(got.lock().is_empty());
    }
}
