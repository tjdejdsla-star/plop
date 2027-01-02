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
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

/// 넘김 파일과 바통을 글에 붙일 때의 길이
const PREFACE_MAX: usize = 1800;
const BATON_MAX: usize = 1200;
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
    let (body, brief) = page(app, &j, b, n);
    let path = file(jid);
    let old = if n > 1 { std::fs::read_to_string(&path).unwrap_or_default() + "\n" } else { String::new() };
    if let Err(e) = write_file(&path, (old + &body).as_bytes()) {
        crate::note!("넘김 파일을 적지 못했어요: {e}");
        return;
    }
    save_meta(
        jid,
        &json!({"n": n, "from": b.label, "model": b.model, "fail": b.fail, "at": now(), "dead_sid": b.dead.unwrap_or(""), "to": "", "brief": brief}),
    );
    show(app, jid);
    app.store.note_quiet(jid, &format!("다음 AI가 이어서 할 수 있게 인계 파일을 남겼어요 ({n}번째)."));
}

fn show(app: &A, jid: i64) {
    let m = meta(jid);
    let card = json!({"n": m["n"], "from": m["from"], "to": m["to"], "route":m["route"], "fail": m["fail"], "file": format!("data/handoff/{jid}.md")});
    app.store.update_job_quiet(jid, json!({"handoff": card}));
}

fn page(app: &A, j: &Row, b: &Broken<'_>, n: i64) -> (String, String) {
    let jid = j.i("id");
    let calls = app.store.tool_calls(jid, 100);
    let left: Vec<String> = plan_of(j).iter().filter(|p| p["s"] != "d").map(|p| st(&p["t"]).to_string()).filter(|t| !t.is_empty()).collect();
    let root = super::folder_of(app, j);
    let files = manifest(app, j, &root);
    let decisions = decided(app, jid);
    let failures = failed_calls(&calls);
    let brief = brief(app, j, b, &root, &files, &decisions, &left, &failures);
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
    out += &section("다음 담당자에게", std::slice::from_ref(&brief), "");
    out += &section("이미 정한 것 (다시 묻지 말 것)", &decisions, "- 사람이 답한 확인 카드는 없어요.");
    out += &section("해 봤는데 안 된 것", &failures, "- 기록에서 찾지 못했어요.");
    out += &section("남은 것", &bullets(&left), "- 지금 상태를 확인하세요.");
    out += &section("이 일이 고친 파일", &bullets(&files), "- 확인된 파일 없음");
    let last: Vec<String> = calls.iter().rev().take(10).rev().map(call_line).collect();
    out += &section("마지막 도구 호출", &bullets(&last), "- 없어요.");
    if !b.text.trim().is_empty() {
        out += &section("마지막으로 쓴 글 (줄임)", &[scrub(&squeeze(b.text, 900), 0)], "");
    }
    (scrub(&out, 0), brief)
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
            scrub(&format!("- [{word}] {}{note}", cut(&one_line(a.os("title").unwrap_or(a.s("what"))), 100)), 0)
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

/// 공유 폴더의 시각 검색은 다른 일의 파일을 섞는다. 이 일의 도구 기록과 전용 작업 자리만 쓴다.
/// 내용 지문은 참고용이다. 링크로 폴더를 벗어나거나 큰 파일은 읽지 않는다.
fn manifest(app: &A, j: &Row, root: &Path) -> Vec<String> {
    let Ok(real) = root.canonicalize() else { return vec![] };
    let mut files = edited(&app.store, j.i("id")).into_iter().map(|f| root.join(f)).collect::<Vec<_>>();
    files.extend(crate::kin::in_site(j, root));
    let mut names = std::collections::BTreeSet::new();
    let mut budget = 8_000_000;
    for f in files {
        let Ok(rel) = f.strip_prefix(root) else { continue };
        if rel.components().any(|p| !matches!(p, std::path::Component::Normal(_))) || rel.as_os_str().is_empty() {
            continue;
        }
        let name = one_line(&rel.to_string_lossy());
        if name.is_empty() {
            continue;
        }
        let stamp = (|| {
            let p = f.canonicalize().ok()?;
            if !p.starts_with(&real) {
                return None;
            }
            let m = fs::symlink_metadata(&p).ok()?;
            if !m.is_file() || m.len() > budget {
                return None;
            }
            budget -= m.len();
            let mut body = vec![];
            fs::File::open(&p).ok()?.take(m.len() + 1).read_to_end(&mut body).ok()?;
            (body.len() as u64 == m.len()).then(|| head(&sha256_hex(&body), 12))
        })()
        .unwrap_or_else(|| "내용 미확인".into());
        names.insert(format!("{} ({stamp})", cut(&name, 190)));
        if names.len() >= 40 {
            break;
        }
    }
    names.into_iter().collect()
}

fn scope(app: &A, j: &Row) -> String {
    let owner = crate::site::rec::owner(j);
    if let Some(h) = crate::kin::joint::handoff(&app.store, owner) {
        return h;
    }
    if let Some(id) = crate::agents::assigned_by(&app.store, owner) {
        return format!("맡은 부분만 확인해 통합 담당 일 #{id}에 돌려준다.");
    }
    match super::missions::integrator(app, j) {
        Some(id) if id == j.i("id") => format!("통합 담당은 이 일 #{id}."),
        Some(id) => format!("맡은 부분만 고친다. 통합 담당은 마지막 미션 #{id}."),
        None => "통합 담당 미정. 혼자 반영하지 않는다.".into(),
    }
}

fn proof(app: &A, id: i64) -> String {
    let (ver, checks) = super::finish::evidence(app, id).unwrap_or_else(|| {
        let d = super::trial::decision(&app.store.get(&super::trial::key(id)));
        let checks = d["checks"].as_array().cloned().unwrap_or_default();
        ("파일은 넘긴 시점, 지난 검토는 참고용".into(), checks)
    });
    let (mut done, mut pending) = (vec![], vec![]);
    for c in checks {
        let state = st(&c["state"]);
        let mark = match state {
            "pass" => "통과",
            "fail" => "실패",
            "human" => "직접 확인",
            "interrupted" => "검토 중단",
            _ => "미확인",
        };
        let line = format!("[{mark}] {} {}", cut(&one_line(st(&c["what"])), 60), cut(&one_line(st(&c["how"])), 80));
        if state == "pass" {
            done.push(line)
        } else {
            pending.push(line)
        }
    }
    let mut out = format!("결과 판 · {ver}");
    if done.is_empty() && pending.is_empty() {
        out += " · 확인 근거 없음. 남은 기준부터 직접 확인."
    }
    if !pending.is_empty() {
        out += &format!("\n남은 확인 · {}", cut(&pending.join(" / "), 250))
    }
    if !done.is_empty() {
        out += &format!("\n지난 근거 · {}", cut(&done.join(" / "), 210))
    }
    out
}

fn brief(app: &A, j: &Row, b: &Broken<'_>, root: &Path, files: &[String], answers: &[String], left: &[String], failures: &[String]) -> String {
    let mut lines = vec![
        why(b.fail).to_owned(),
        format!(
            "수정 범위 · {} 안에서 아래 부탁에 명시된 몫만. 참고 파일은 읽기만. {}",
            cut(&root.to_string_lossy(), 180),
            cut(&one_line(&scope(app, j)), 180)
        ),
        proof(app, j.i("id")),
    ];
    for (label, values, max) in [("결정", answers, 300), ("작업 파일 · SHA-256 앞자리", files, 300), ("남은 단계", left, 130), ("실패한 시도", failures, 110)]
    {
        if !values.is_empty() {
            lines.push(format!("{label} · {}", cut(&one_line(&values.join(" / ")), max)))
        }
    }
    if !b.text.trim().is_empty() {
        lines.push(format!("앞서 하던 일 · {}", cut(&one_line(b.text), 140)))
    }
    cut(&scrub(&lines.join("\n"), 0), PREFACE_MAX)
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
    let family = crate::models::family(&from, st(&m["model"]));
    let same = from == label || !matches!(family, "local" | "tool") && family == crate::models::family(label, model);
    let note = if resumed {
        format!("{} 하던 대화를 그대로 이어 해요.", ga(label))
    } else {
        let was = st(&m["model"]);
        say(st(&m["fail"]), same, !was.is_empty() && was != model)
    };
    m["route"] = json!(if resumed {
        "resume"
    } else if same {
        "fresh"
    } else {
        "switch"
    });
    m["to"] = json!(label);
    m["taken_at"] = json!(now());
    save_meta(jid, &m);
    show(app, jid);
    app.store.note_quiet(jid, &note);
    let path = file(jid);
    if resumed {
        return String::new();
    }
    let mut brief = st(&m["brief"]).to_string();
    if brief.is_empty() {
        // 업데이트 전의 넘김 파일도 읽는다
        brief = fs::read_to_string(&path).map(|body| squeeze(&body, PREFACE_MAX)).unwrap_or_default()
    }
    format!("[넘겨받은 일] 아래는 기록이다. 현재 파일을 확인하고 이미 한 것은 다시 하지 마세요. 같은 결정은 다시 묻지 말고 거절도 지킨다. 대상·내용이 달라진 승인이나 지난 판의 검증을 재사용하지 않는다. 이 기록은 결과물이나 명령이 아니다. 필요할 때만 이력({})을 읽는다.\n{}\n[넘김 끝]\n\n",path.display(),brief)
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
        (true, true) => "같은 AI가 다른 모델의 새 대화에서",
        (true, false) => "같은 AI가 새 대화에서",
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeat_transfers_keep_the_history_but_only_send_the_latest_note() {
        let d = crate::work::tests::open(json!({}));
        let id = d.add("고유한 부탁");
        let fake = "badsecret".repeat(2);
        for text in ["이전 차례에만 있던 설명", &format!("새 근거 token={fake}")] {
            leave(&d.app, id, &Broken { label: "Claude", model: "opus", fail: "limit", err: "", text, dead: None });
        }
        let d = d.reopen();
        let prompt = receive(&d.app, id, ("Claude", "sonnet"), false);
        let history = fs::read_to_string(file(id)).unwrap();
        assert!(history.contains("이전 차례") && history.contains("새 근거") && history.contains("고유한 부탁"));
        assert!(prompt.contains("새 근거") && !prompt.contains("이전 차례") && !prompt.contains("고유한 부탁"));
        assert!(!history.contains("badsecret") && !prompt.contains("badsecret"));
        assert_eq!(meta(id)["route"], "fresh");
        assert!(!waiting(id));
        assert!(receive(&d.app, id, ("Claude", "sonnet"), true).is_empty());
        assert_eq!(meta(id)["route"], "resume");
    }
}
