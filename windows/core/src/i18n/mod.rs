//! plop 의 말을 사용자 언어로(server/i18n.py). 안쪽 글은 한국어 그대로 두고, 밖으로 나가는 자리에서만 옮긴다.
//!
//! - 한국어면 아무것도 바꾸지 않는다. 사전도 열지 않는다.
//! - 그 밖의 언어는 사전(locales/<언어>.json)으로 옮긴다. 자료 폴더의 locales/ 에 같은 이름이 있으면 그 말이 먼저다.
//! - 요청에는 앱이 보낸 X-Plop-Lang, 없으면 브라우저 언어. 요청 밖(알림, AI 에게 줄 말)은 설정의 lang, 마지막에 본 앱의 언어, 윈도우 언어 차례.
mod book;
pub mod shape;

use crate::prelude::*;
use crate::{os, web};
use axum::http::HeaderMap;
use book::Book;
use parking_lot::RwLock;
use regex::Regex;
use std::cell::RefCell;
use std::sync::{Arc, LazyLock};

const KO: &str = "ko";

thread_local! {
    /// 이 요청의 언어. 요청 하나는 스레드 하나에서 끝난다
    static NOW: RefCell<Option<String>> = const { RefCell::new(None) };
}

#[derive(Default)]
struct Kept {
    /// 앱이 마지막으로 알려 준 언어(자료 폴더의 i18n.json)
    device: Option<String>,
    read: bool,
    system: Option<String>,
    book: Option<Arc<Book>>,
}
static KEPT: LazyLock<RwLock<Kept>> = LazyLock::new(RwLock::default);

/// 'en-US', 'ko_KR', 'English' → 'en', 'ko'. 모르면 None.
fn norm(code: &str) -> Option<String> {
    let c = code.trim().to_lowercase().replace('_', "-");
    let c = c.split([',', ';', '-']).next().unwrap_or("");
    let c = match c {
        "english" => "en",
        "korean" | "한국어" => KO,
        c => c,
    };
    ((2..=3).contains(&c.len()) && c.bytes().all(|b| b.is_ascii_lowercase())).then(|| c.to_string())
}

/// 사전이 있는 언어.
fn available() -> Vec<String> {
    let mine = std::fs::read_dir(conf::data().join("locales")).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned());
    let ours = web::ASSETS.iter().filter_map(|a| a.name.strip_prefix("locales/")).map(String::from);
    let mut all: Vec<String> = mine.chain(ours).filter_map(|f| norm(f.strip_suffix(".json")?)).chain([KO.to_string()]).collect();
    all.sort();
    all.dedup();
    all
}

/// 쓸 수 있는 언어로 맞춘다. 사전이 없는 언어는 영어로. 자주 불리므로 폴더를 훑지 않는다.
fn fit(code: &str) -> Option<String> {
    norm(code).map(|c| {
        let file = format!("{c}.json");
        let ours = c == KO || web::ASSETS.iter().any(|a| a.name.strip_prefix("locales/") == Some(&file));
        if ours || conf::data().join("locales").join(file).is_file() {
            c
        } else {
            "en".into()
        }
    })
}

fn setting() -> String {
    match st(&conf::get()["lang"]) {
        "" => "auto".into(),
        s => s.into(),
    }
}

fn device() -> Option<String> {
    if !KEPT.read().read {
        let saved = std::fs::read_to_string(conf::data().join("i18n.json")).ok().and_then(|t| fit(st(&parse(&t)["device"])));
        let mut k = KEPT.write();
        k.read = true;
        k.device = saved;
    }
    KEPT.read().device.clone()
}

/// 지금 글을 쓸 언어.
pub fn lang() -> String {
    NOW.with_borrow(|n| n.clone()).unwrap_or_else(home)
}

/// 요청 밖에서 쓸 언어: 알림, AI 에게 줄 말, 저장되는 글.
pub fn home() -> String {
    if let Some(c) = Some(setting()).filter(|s| s != "auto").and_then(|s| fit(&s)).or_else(device) {
        return c;
    }
    if let Some(c) = &KEPT.read().system {
        return c.clone();
    }
    // 시험은 돌리는 PC 의 말에 흔들리지 않게 늘 한국어로
    let system = if cfg!(test) { Some(KO.into()) } else { os::language() };
    let c = system.and_then(|l| fit(&l)).unwrap_or_else(|| "en".into());
    KEPT.write().system = Some(c.clone());
    c
}

pub fn is_ko() -> bool {
    lang() == KO
}

/// 요청 하나를 그 사람의 언어로 돌린다. f 가 끝나면 되돌린다.
pub fn during<T>(headers: &HeaderMap, f: impl FnOnce() -> T) -> T {
    let head = |k: &str| headers.get(k).and_then(|v| v.to_str().ok());
    let code = match (head("x-plop-lang"), head("accept-language")) {
        (Some(x), _) => fit(x),
        (None, Some(a)) if setting() == "auto" && device().is_none() => fit(a),
        _ => None,
    };
    NOW.set(code);
    let out = f();
    NOW.set(None);
    out
}

/// 앱이 보낸 언어를 기억한다. 막힌 요청이 바꾸지 못하게 지키는 것(guard)을 지난 뒤에 부른다.
pub fn seen(headers: &HeaderMap) {
    let Some(c) = headers.get("x-plop-lang").and_then(|v| v.to_str().ok()).and_then(fit) else { return };
    if device().as_ref() != Some(&c) {
        let _ = write_file(&conf::data().join("i18n.json"), json!({"device": c, "at": now() as i64}).to_string().as_bytes());
        KEPT.write().device = Some(c);
    }
}

fn book(code: &str) -> Option<Arc<Book>> {
    if let Some(b) = KEPT.read().book.as_ref().filter(|b| b.code == code) {
        return Some(b.clone());
    }
    let b = Arc::new(Book::open(code)?);
    KEPT.write().book = Some(b.clone());
    Some(b)
}

/// 글 하나를 그 언어로. 못 옮기면 그대로.
fn to(s: &str, code: &str) -> String {
    if code == KO || !shape::has_hangul(s) {
        return s.to_string();
    }
    book(code).map(|b| b.say(s)).unwrap_or_else(|| s.to_string())
}

/// 밖으로 나가는 글 하나(요청의 언어).
pub fn t(s: &str) -> String {
    to(s, &lang())
}

/// 알림처럼 요청 밖에서 나가는 글 하나.
pub fn note(s: &str) -> String {
    to(s, &home())
}

/// 옮기면 안 되는 칸: 길, 주소, 찾는 열쇠, 앱이 다시 보내 오는 이름과 코드 값, 터미널에 나온 글(data).
const KEEP: [&str; 53] = [
    "path", "paths", "file", "files", "url", "cwd", "id", "key", "token", "q", "query", "raw", "sig", "hash", "etag", "prompt", "diff", "cmd", "argv", "name",
    "names", "project", "proj", "projects", "cat", "cats", "category", "board", "folder", "tag", "tags", "model", "engine", "engines", "role", "kind",
    "status", "do", "type", "mode", "value", "code", "slug", "open", "nid", "lang", "level", "effort", "who", "src", "frm", "by", "data",
];

/// 폰이 그대로 할 것(일정 제목, 문자 내용). 안에 무엇이 들었든 옮기지 않는다.
const EXACT: &str = "args";

/// JSON 으로 나갈 값 전체. 칸 이름은 두고 값만 옮긴다.
pub fn deep(v: Value) -> Value {
    let code = lang();
    if code == KO {
        return v;
    }
    match book(&code) {
        Some(b) => walk(v, &b, 0),
        None => v,
    }
}

/// 이미 글이 된 JSON 하나를 그 언어로(소식). 옮길 것이 없거나 JSON 이 아니면 그대로.
pub fn told(text: &str, code: &str) -> String {
    match (book(code), serde_json::from_str(text)) {
        (Some(b), Ok(v)) if shape::has_hangul(text) => walk(v, &b, 0).to_string(),
        _ => text.to_string(),
    }
}

/// 이름·코드 칸은 글이나 글 목록일 때만 그대로 둔다. 안에 묶음이 들었으면 그 안은 보통처럼.
fn flat(v: &Value) -> bool {
    v.is_string() || v.as_array().is_some_and(|a| a.iter().all(Value::is_string))
}

/// 한도의 이름("이번 주")은 사용자가 지은 이름이 아니라 plop 의 말이다.
fn is_limit(m: &Map<String, Value>) -> bool {
    m.contains_key("pct") && matches!(m.get("name").and_then(Value::as_str), Some("5시간" | "이번 주"))
}

fn walk(v: Value, b: &Book, depth: u8) -> Value {
    if depth > 40 {
        return v;
    }
    match v {
        Value::String(s) => Value::String(if shape::has_hangul(&s) { b.say(&s) } else { s }),
        Value::Array(a) => Value::Array(a.into_iter().map(|x| walk(x, b, depth + 1)).collect()),
        Value::Object(m) => {
            let limit = is_limit(&m);
            let stays = |k: &str, x: &Value| k == EXACT || KEEP.contains(&k) && flat(x) && !(limit && k == "name");
            Value::Object(m.into_iter().map(|(k, x)| if stays(&k, &x) { (k, x) } else { (k, walk(x, b, depth + 1)) }).collect())
        }
        v => v,
    }
}

/// 요청 하나의 답을 그 언어로. 파일과 화면은 그대로 둔다(화면은 i18n.js 가 스스로 옮긴다).
pub fn reply(r: Reply) -> Reply {
    match r {
        Reply::Json(v) => Reply::Json(deep(v)),
        Reply::Code(c, v) => Reply::Code(c, deep(v)),
        r => r,
    }
}

/// AI 에게 붙일 언어 지시. 한국어면 빈 글.
pub fn ai_rule() -> String {
    let code = lang();
    if code == KO {
        return String::new();
    }
    let reads = if code == "en" { "English".to_string() } else { format!("{} ({code})", name(&code)) };
    let plain = if code == "en" { "English".to_string() } else { name(&code) };
    format!(
        "[Language] The person using plop reads {reads}. Write every sentence they will see in clear, plain {plain}, \
         even where the instructions above are written in Korean or ask for Korean or for 해요체 endings. \
         Keep code, commands, file names, paths, quoted titles and fixed values exactly as they are. \
         Keep any field labels or markers the instructions ask for (such as 다음:, 파일:, 요약:) exactly as written \
         and translate only what follows them. JSON keys and option values the instructions fix stay unchanged."
    )
}

/// 사전이 있는 언어 (코드, 이름, plop 에 든 것인가).
pub fn languages() -> Vec<(String, String, bool)> {
    let ours = |c: &str| c == KO || web::ASSETS.iter().any(|a| a.name == format!("locales/{c}.json"));
    available().into_iter().map(|c| (c.clone(), name(&c), ours(&c))).collect()
}

fn name(code: &str) -> String {
    match code {
        KO => "한국어".into(),
        "en" => "English".into(),
        c => c.into(),
    }
}

fn info() -> Value {
    let langs: Vec<Value> = available().iter().map(|c| json!({"code": c, "name": name(c)})).collect();
    json!({"ok": true, "lang": lang(), "home": home(), "setting": setting(), "langs": langs})
}

fn get(_: &A, _: &Rq) -> Res {
    Ok(info().into())
}

fn set(app: &A, rq: &Rq) -> Res {
    let body = rq.json()?;
    let v = st(&body["lang"]).trim();
    let code = if v == "auto" { Some("auto".into()) } else { fit(v) };
    let Some(code) = code else { return bad(400, "lang 은 auto 또는 언어 코드(ko, en …)여야 해요.") };
    conf::save(json!({"lang": code})).map_err(|e| Bad::new(500, e))?;
    app.store.changed();
    Ok(info().into())
}

/// 화면이 스스로 옮길 때 받는 사전.
fn strings(_: &A, rq: &Rq) -> Res {
    static NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^([A-Za-z_-]{2,8})\.json$").unwrap());
    let Some(m) = NAME.captures(rq.s(0)) else { return bad(404, "그런 주소는 없어요.") };
    let code = fit(&m[1]).unwrap_or_else(|| "en".into());
    let strings = if code == KO { json!({}) } else { Book::strings(&code) };
    Ok(json!({"ok": true, "lang": code, "strings": strings}).into())
}

fn script(_: &A, rq: &Rq) -> Res {
    web::page(rq, "i18n.js")
}

pub const PIECE: Piece = Piece {
    name: "i18n",
    routes: |r| {
        r.get("/i18n", get);
        r.post("/i18n", set);
        r.get("/i18n/{s}", strings);
        r.get("/i18n.js", script);
    },
    ..Piece::NONE
};

#[cfg(test)]
mod tests {
    use super::*;

    fn english(s: &str) -> String {
        Book::open("en").unwrap().say(s)
    }

    #[test]
    fn codes_are_fitted() {
        assert_eq!(norm("en-US,en;q=0.9").as_deref(), Some("en"));
        assert_eq!(norm("ko_KR").as_deref(), Some("ko"));
        assert_eq!(fit("fr").as_deref(), Some("en"));
        assert_eq!(norm("12"), None);
    }

    #[test]
    fn names_and_codes_stay() {
        let b = Book::open("en").unwrap();
        let v = walk(json!({"project": "여행 메모", "label": "설정", "engines": [{"label": "설정"}]}), &b, 0);
        assert_eq!(v["project"], "여행 메모");
        assert_eq!((&v["label"], &v["engines"][0]["label"]), (&json!("Settings"), &json!("Settings")));
    }

    #[test]
    fn limits_are_named_in_the_language() {
        let b = Book::open("en").unwrap();
        let v = walk(json!([{"name": "이번 주", "pct": 64, "group": "Fable"}, {"name": "이번 주"}]), &b, 0);
        assert_eq!((&v[0]["name"], &v[1]["name"]), (&json!("This week"), &json!("이번 주")));
        assert_eq!(
            english("받는 사람: room@venue.example.com. 제목: 모임 문의. 보낸 것은 되돌릴 수 없어요."),
            "To: room@venue.example.com. Subject: 모임 문의. It can't be taken back once sent."
        );
        assert_eq!(english("SHEET_KEY 키를 빌려줄까요?"), "Lend your SHEET_KEY key?");
    }

    #[test]
    fn half_translated_words_stay_korean() {
        assert_eq!(english("지민이 상담 준비"), "지민이 상담 준비");
        assert_eq!(english("  설정 "), "  Settings ");
    }
}
