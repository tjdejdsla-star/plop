//! 넘김 파일과 바통(server/handoff.py). AI 를 부르지 않고, 저장소의 기록에서 뽑아 적는다.
//!
//!   data/handoff/<일>.md        끊긴 차례마다 이어 적는다: 까닭, 남은 단계, 바뀐 파일, 마지막에 한 것
//!   data/handoff/<일>.json      마지막 차례의 요약 {n, from, model, fail, at, dead_sid, to}
//!   data/handoff/<일>-baton.md  끝까지 간 차례가 다음 차례에 넘기는 짧은 카드(미션, 길게 이어 시킨 일)
use super::ga;
use crate::app::A;
use crate::conf;
use crate::store::{plan_of, scrub, Row, Store};
use crate::util::*;
use regex::Regex;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::{Duration, Instant, UNIX_EPOCH};

/// 넘김 파일과 바통을 글에 붙일 때의 길이
const PREFACE_MAX: usize = 9000;
const BATON_MAX: usize = 1200;
/// 바뀐 파일을 찾을 때 들어가지 않는 폴더
const SKIP: [&str; 11] = ["node_modules", "build", "target", "dist", "__pycache__", "data", "tmp", "venv", "Pods", "DerivedData", "_정리대기"];
const EDITS: [&str; 7] = ["write", "edit", "multiedit", "notebookedit", "write_file", "edit_file", "file_change"];

/// 끊긴 차례 하나.
pub struct Broken<'a> {
    pub label: &'a str,
    pub model: &'a str,
    /// limit, login, timeout, down, empty, billing, other
    pub fail: &'a str,
    /// 오류 글
    pub err: &'a str,
    /// 마지막에 쓴 글
    pub text: &'a str,
    pub began: f64,
    /// 다시 잇지 않을 대화 번호
    pub dead: Option<&'a str>,
}

fn dir() -> PathBuf {
    conf::data().join("handoff")
}

pub fn file(jid: i64) -> PathBuf {
    dir().join(format!("{jid}.md"))
}

fn meta(jid: i64) -> Value {
    std::fs::read_to_string(dir().join(format!("{jid}.json"))).map(|s| parse(&s)).unwrap_or(Value::Null)
}

fn save_meta(jid: i64, m: &Value) {
    if let Err(e) = write_file(&dir().join(format!("{jid}.json")), m.to_string().as_bytes()) {
        crate::note!("넘김 파일을 적지 못했어요: {e}");
    }
}

fn why(fail: &str) -> &'static str {
    match fail {
        "limit" => "사용량 한도에 닿았어요",
        "login" => "로그인이 풀렸어요",
        "timeout" => "너무 오래 걸렸어요",
        "down" => "답 없이 멈췄어요",
        "empty" => "빈 결과로 끝났어요",
        "billing" => "충전 잔액이 없었어요",
        "stuck" => "고쳐도 나아지지 않았어요",
        "crash" => "답을 마치지 못하고 멈췄어요",
        _ => "오류로 멈췄어요",
    }
}

/// 가운데를 줄여 n 글자 안으로(앞 2/3, 뒤 1/3).
fn squeeze(s: &str, n: usize) -> String {
    let (s, len) = (s.trim(), s.trim().chars().count());
    if len <= n {
        return s.into();
    }
    let front = n * 2 / 3;
    let back: String = s.chars().skip(len - (n - front)).collect();
    format!("{}\n…(가운데 줄임)…\n{}", head(s, front).trim_end(), back.trim_start())
}

/// 끊긴 차례를 적고 화면의 넘김 칸(jobs.handoff)을 채운다.
pub fn leave(app: &A, jid: i64, b: &Broken<'_>) {
    let Some(j) = app.store.job(jid) else { return };
    let n = int(&meta(jid)["n"]) + 1;
    let body = page(app, &j, b, n);
    let path = file(jid);
    let old = if n > 1 { std::fs::read_to_string(&path).unwrap_or_default() + "\n" } else { String::new() };
    if let Err(e) = write_file(&path, (old + &body).as_bytes()) {
        crate::note!("넘김 파일을 적지 못했어요: {e}");
        return;
    }
    save_meta(jid, &json!({"n": n, "from": b.label, "model": b.model, "fail": b.fail, "at": now(), "dead_sid": b.dead.unwrap_or(""), "to": ""}));
    show(app, jid);
    app.store.note_quiet(jid, &format!("다음 AI가 이어서 할 수 있게 인계 파일을 남겼어요 ({n}번째)."));
}

fn show(app: &A, jid: i64) {
    let m = meta(jid);
    let card = json!({"n": m["n"], "from": m["from"], "to": m["to"], "fail": m["fail"], "file": format!("data/handoff/{jid}.md")});
    app.store.update_job_quiet(jid, json!({"handoff": card}));
}

fn page(app: &A, j: &Row, b: &Broken<'_>, n: i64) -> String {
    let jid = j.i("id");
    let calls = app.store.tool_calls(jid, 100);
    let left: Vec<String> = plan_of(j).iter().filter(|p| p["s"] != "d").map(|p| st(&p["t"]).to_string()).filter(|t| !t.is_empty()).collect();
    let root = super::folder_of(app, j);
    let mut files = changed(&root, b.began);
    for w in wrote(&calls) {
        if !files.contains(&w) {
            files.push(w);
        }
    }
    let mut out = String::new();
    if n == 1 {
        out += &format!("# 넘김 파일 · 일 {jid}\n\n이 파일은 결과물이 아니에요. 앞 AI 가 하다 끊긴 일을 이어받는 AI 가 읽는 기록이에요. 결과 파일(파일: 줄)로 적지 마세요.\n\n## 부탁 원문\n\n{}\n\n", scrub(&squeeze(j.os("raw").unwrap_or(j.s("title")), 3000), 0));
        if let Some(f) = j.os("followup") {
            out += &format!("## 이어서 시킨 말\n\n{}\n\n", scrub(&squeeze(f, 1200), 0));
        }
    }
    let err = if b.err.is_empty() { String::new() } else { format!(" ({})", scrub(&one_line(b.err), 160)) };
    let who = format!("{} {}", b.label, b.model);
    out +=
        &format!("## 차례 {n} · {} · {}\n\n- 끊긴 까닭: {}{err}\n- 진행: 도구 {}번 씀\n", who.trim(), fmt("%m월 %d일 %H:%M", now()), why(b.fail), calls.len());
    let goal = left.last().map(|t| format!("- 계획의 마지막 단계 '{t}' 까지 끝나면 끝이에요.\n")).unwrap_or_default();
    out += &section("끝났다고 볼 모습", &[format!("{goal}- 부탁 원문이 바라는 만큼만 해요. 부탁보다 크게 벌이지 않아요.")], "");
    out += &section("이미 정한 것 (다시 묻지 말 것)", &decided(app, jid), "- 사람이 답한 확인 카드는 없어요.");
    out += &section("해 봤는데 안 된 것", &failed_calls(&calls), "- 기록에서 찾지 못했어요.");
    out += &section("남은 것", &bullets(&left), "- 알 수 없어요. 아래 바뀐 파일부터 확인하세요.");
    let files: Vec<String> = files.iter().map(|f| relative(f, &root)).collect();
    out += &section("바뀐 파일 (시작한 뒤 고친 것)", &bullets(&files), "- 찾지 못했어요(아직 고친 파일이 없을 수 있어요).");
    let last: Vec<String> = calls.iter().rev().take(10).rev().map(call_line).collect();
    out += &section("마지막 도구 호출", &bullets(&last), "- 없어요.");
    if !b.text.trim().is_empty() {
        out += &section("마지막으로 쓴 글 (줄임)", &[scrub(&squeeze(b.text, 900), 0)], "");
    }
    out
}

fn section(title: &str, lines: &[String], none: &str) -> String {
    let body = if lines.is_empty() { none.to_string() } else { lines.join("\n") };
    format!("\n### {title}\n\n{body}\n")
}

fn bullets(items: &[String]) -> Vec<String> {
    items.iter().map(|t| format!("- {t}")).collect()
}

/// 사람이 이미 답한 확인 카드.
fn decided(app: &A, jid: i64) -> Vec<String> {
    let rows =
        app.store.q("SELECT title, what, status, note FROM asks WHERE job_id=? AND status IN ('allowed','denied','answered') ORDER BY id DESC LIMIT 8", [jid]);
    rows.iter()
        .map(|a| {
            let word = match a.s("status") {
                "allowed" => "허용함",
                "denied" => "거절함",
                _ => "답함",
            };
            let note = a.os("note").map(|n| format!(" · {}", cut(&one_line(n), 80))).unwrap_or_default();
            format!("- [{word}] {}{note}", cut(&one_line(a.os("title").unwrap_or(a.s("what"))), 100))
        })
        .collect()
}

fn call_line(c: &Value) -> String {
    cut(&one_line(&format!("{} {}", st(&c["tool"]), st(&c["input"]))), 180)
}

fn failed_calls(calls: &[Value]) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for c in calls.iter().filter(|c| c["ok"] == false) {
        let result = cut(&one_line(st(&c["result"])), 160);
        let line = format!("- {} → {}", call_line(c), if result.is_empty() { "오류" } else { &result });
        if !out.contains(&line) {
            out.push(line);
        }
    }
    out.split_off(out.len().saturating_sub(6))
}

/// 일이 시작한 뒤로 고친 파일 모두.
pub fn edited(s: &Store, jid: i64) -> Vec<String> {
    let all = s.q("SELECT DISTINCT tool, file_path FROM tool_calls WHERE job_id=? AND file_path!=''", [jid]);
    all.iter().filter(|c| EDITS.contains(&c.s("tool").to_lowercase().as_str())).map(|c| c.s("file_path").to_string()).collect()
}

/// 고친 파일 가운데 지금도 있는 것.
fn wrote(calls: &[Value]) -> Vec<String> {
    let there = |f: &str| crate::result::files::full(f).is_some_and(|p| p.exists());
    let mut out: Vec<String> = vec![];
    for c in calls.iter().filter(|c| EDITS.contains(&st(&c["tool"]).to_lowercase().as_str())) {
        let f = st(&c["file_path"]).to_string();
        if !f.is_empty() && !out.contains(&f) && there(&f) {
            out.push(f);
        }
    }
    out.split_off(out.len().saturating_sub(15))
}

/// since 뒤에 바뀐 파일. 큰 폴더에서 오래 붙잡지 않게 2초만 본다.
fn changed(root: &Path, since: f64) -> Vec<String> {
    let end = Instant::now() + Duration::from_secs(2);
    let mut stack = vec![root.to_path_buf()];
    let mut out: Vec<(f64, String)> = vec![];
    while let Some(d) = stack.pop() {
        if Instant::now() > end || out.len() >= 90 {
            break;
        }
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            let (Ok(kind), false) = (e.file_type(), name.starts_with('.')) else { continue };
            if kind.is_dir() && !SKIP.contains(&name.as_str()) {
                stack.push(e.path());
            } else if kind.is_file() {
                let at = e.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0.0, |d| d.as_secs_f64());
                if at >= since {
                    out.push((at, e.path().to_string_lossy().into_owned()));
                }
            }
        }
    }
    out.sort_by(|a, b| b.0.total_cmp(&a.0));
    out.into_iter().take(30).map(|x| x.1).collect()
}

fn relative(path: &str, root: &Path) -> String {
    Path::new(path).strip_prefix(root).map(|p| p.to_string_lossy().into_owned()).unwrap_or(path.into())
}

/// 아직 아무도 받아 가지 않은 넘김이 있나.
pub fn waiting(jid: i64) -> bool {
    let m = meta(jid);
    m.is_object() && !truthy(&m["to"])
}

/// 끊긴 대화라 다시 잇지 않을 것인가.
pub fn dead(jid: i64, session: &str) -> bool {
    !session.is_empty() && meta(jid)["dead_sid"] == session
}

/// 넘김을 받는다. 같은 대화를 그대로 잇는 때는 빈 글, 아니면 일 글 맨 앞에 붙일 글.
pub fn receive(app: &A, jid: i64, (label, model): (&str, &str), resumed: bool) -> String {
    let mut m = meta(jid);
    let from = st(&m["from"]).to_string();
    let note = if resumed {
        format!("{} 하던 대화를 그대로 이어 해요.", ga(label))
    } else {
        let was = st(&m["model"]);
        say(st(&m["fail"]), from == label, !was.is_empty() && was != model)
    };
    m["to"] = json!(label);
    m["taken_at"] = json!(now());
    save_meta(jid, &m);
    show(app, jid);
    app.store.note_quiet(jid, &note);
    let path = file(jid);
    match std::fs::read_to_string(&path) {
        Ok(body) if !resumed => format!(
            "[넘겨받은 일] 앞 AI 가 하다 끊긴 일이에요. 아래 넘김 파일을 먼저 읽고, 바뀐 파일의 지금 상태를 확인한 뒤 남은 것부터 이어 하세요. 이미 한 것은 다시 하지 마세요. 넘김 파일은 결과물이 아니니 '파일:' 줄에 적지 마세요.\n(넘김 파일: {})\n\n{}\n[넘김 파일 끝]\n\n",
            path.display(),
            squeeze(&body, PREFACE_MAX)
        ),
        _ => String::new(),
    }
}

/// 이어받았다는 한 줄. 누가 맡았는지는 화면이 따로 보여 주니 이름은 적지 않고, 까닭은 때가 되거나 사람이 풀 수 있는 것만 적는다.
fn say(fail: &str, same: bool, new_model: bool) -> String {
    let why = match fail {
        "limit" => "한도가 다 돼서",
        "billing" => "충전 잔액이 없어서",
        "login" => "로그인이 풀려서",
        _ => "",
    };
    let who = match (same, new_model) {
        (false, _) => "다른 AI 가",
        (true, true) => "다른 모델로",
        (true, false) => "",
    };
    [why, who, "이어서 하고 있어요."].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ")
}

// ---------------------------------------------------------------- 바통
fn baton_file(jid: i64) -> PathBuf {
    dir().join(format!("{jid}-baton.md"))
}

/// 결과 글에서 "이름: …" 줄(없음은 빼고) 마지막 n 개.
pub fn lines_of(text: &str, name: &str, n: usize) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for l in text.lines() {
        let Some(rest) = l.trim().strip_prefix(name).map(str::trim_start) else { continue };
        let Some(said) = rest.strip_prefix([':', '：']) else { continue };
        let said = one_line(said);
        if !said.is_empty() && !nothing(&said) {
            out.push(said);
        }
    }
    out.split_off(out.len().saturating_sub(n))
}

/// "없음" 이라고 적은 줄인가.
pub fn nothing(s: &str) -> bool {
    static NONE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(없음|없어요|없습니다)").unwrap());
    NONE.is_match(s.trim())
}

/// 끝까지 간 차례 하나의 바통을 적는다.
pub fn write_baton(app: &A, j: &Row, summary: &str, path: Option<&str>, text: &str) {
    let jid = j.i("id");
    let root = conf::work_dir();
    let files: Vec<String> = wrote(&app.store.tool_calls(jid, 200)).iter().map(|f| relative(f, &root)).collect();
    let cautions = [lines_of(text, "못 한 것", 1), lines_of(text, "더 알아둘 것", 2)].concat();
    let mut lines = vec![
        format!("[바통] 일 {jid} · {}", cut(&one_line(j.s("title")), 80)),
        format!("- 결론: {}", cut(&one_line(if summary.is_empty() { "끝났어요." } else { summary }), 300)),
        format!("- 결과 파일: {}", path.unwrap_or("없음")),
    ];
    for (name, items, most) in [
        ("바꾼 것", lines_of(text, "바뀐 것", 3), 300),
        ("고친 파일", files[files.len().saturating_sub(8)..].to_vec(), 300),
        ("근거", lines_of(text, "근거", 2), 250),
        ("주의점", cautions, 250),
    ] {
        if !items.is_empty() {
            lines.push(format!("- {name}: {}", cut(&items.join(" / "), most)));
        }
    }
    lines.push(format!("- 적은 때: {}", fmt("%m월 %d일 %H:%M", now())));
    let body = head(&scrub(&lines.join("\n"), 0), BATON_MAX);
    if let Err(e) = write_file(&baton_file(jid), (body + "\n").as_bytes()) {
        crate::note!("바통을 적지 못했어요: {e}");
    }
}

/// 바통 글. 없으면 빈 글.
pub fn baton(jid: i64) -> String {
    std::fs::read_to_string(baton_file(jid)).map(|s| s.trim().to_string()).unwrap_or_default()
}

/// 다른 일이 읽을 줄들: 바통의 결론·바꾼 것·고친 파일·주의점과 사용자가 답한 카드.
pub fn learned(app: &A, jid: i64) -> Vec<String> {
    let baton = baton(jid);
    let told = |l: &&str| ["- 결론", "- 바꾼 것", "- 고친 파일", "- 주의점"].iter().any(|h| l.starts_with(h));
    baton.lines().filter(told).map(String::from).chain(decided(app, jid).into_iter().take(3)).collect()
}

/// 앞 대화 대신 바통만 들고 새로 시작할 때 일 글 맨 앞에 붙일 글.
pub fn baton_preface(jid: i64) -> String {
    format!(
        "[바통 받은 일] 같은 일의 앞 차례들이 남긴 바통이다. 이어서 시키기가 길게 쌓여, 앞 대화 기록(시행착오)은 일부러 잇지 않고 새로 시작했다. 바통의 결론·결과 파일·고친 파일·근거를 출발점으로 삼고, 고칠 파일은 지금 상태를 다시 읽은 뒤 시작한다. 더 자세한 것이 필요하면 결과 파일을 연다. 바통 파일은 결과물이 아니니 '파일:' 줄에 적지 않는다.\n(바통 파일: {})\n\n{}\n[바통 끝]\n\n",
        baton_file(jid).display(),
        baton(jid)
    )
}

/// 이어서 시키기가 길게 쌓여 앞 대화 대신 바통으로 새로 시작할 때인가.
pub fn should_split(app: &A, j: &Row) -> bool {
    let (c, jid) = (conf::get(), j.i("id"));
    if c["baton"] == false || c["baton_split"] == false || baton(jid).is_empty() {
        return false;
    }
    let after = int(&c["baton_split_after"]).max(1);
    let kinds = app.store.q("SELECT kind FROM runs WHERE job_id=? AND kind IN ('work','followup') ORDER BY id DESC LIMIT 30", [jid]);
    kinds.iter().take_while(|r| r.s("kind") == "followup").count() as i64 >= after
}
