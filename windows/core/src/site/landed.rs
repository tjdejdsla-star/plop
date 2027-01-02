//! 원본에 들어갔나: 자리의 기록을 카드에 적을 말로 바꾼다. 못 들어갔으면 까닭과, 그 까닭에 실제로 되는 단추만 고른다.
//! 볼 때마다 기록 파일을 읽지 않게, 기록을 적을 때 한 번 셈해 kv(landed:<일>)에 둔다.
use super::rec::{Rec, Site, State};
use super::settle::LEFT_OUT;
use super::stale;
use crate::store::Store;
use crate::turn::close::Closed;
use crate::util::*;
use serde_json::{json, Value};
use std::path::Path;

pub const KEY: &str = "landed:";
/// 이만큼 지난 것은 내 차례로 올리지 않는다
const KEEP: f64 = 14.0 * 86400.0;
/// 원본에서 하던 합치기는 이만큼 기다렸다가 말한다
const BUSY_WAIT: f64 = 3600.0;
const FILES: usize = 8;

/// 까닭 하나: 제목, 까닭 한 줄, 단추들(첫째가 으뜸)
type Row = (&'static str, &'static str, &'static [&'static str]);
const NOT_YET: &str = "원본에 아직 못 합쳤어요";

fn why(code: &str) -> Row {
    match code {
        "clash" => (NOT_YET, "다른 작업도 같은 곳을 바꿨어요.", &["both", "drop"]),
        "dirty" => (NOT_YET, "원본의 같은 곳에 저장하지 않은 변경 내용이 있어요.", &["both", "drop"]),
        "unchecked" => ("원본에 아직 안 합쳤어요", "확인하지 못한 기준이 있어요.", &["more", "drop", "force"]),
        "review" => ("원본에 아직 안 합쳤어요", "검토를 통과하지 못한 항목이 있어요.", &["more", "drop", "force"]),
        "start" => ("원본에 합칠까요?", "이전 버전에서 시작한 작업이라 자동으로 합치지 않았어요.", &["put", "drop"]),
        "kept" => ("원본에 합칠까요?", "버렸다가 복원한 변경 내용이에요.", &["put", "drop"]),
        "race" => ("원본에 아직 안 합쳤어요", "여러 AI의 결과를 비교하는 중이라 고른 것만 합쳐요.", &["put", "drop"]),
        "last" => ("원본에 아직 안 합쳤어요", "아래 카드에서 허용하면 합쳐요.", &[]),
        "left" => ("원본에 아직 안 합쳤어요", "마지막 확인에서 제외했어요.", &["put", "drop"]),
        "alone" => ("원본에 합칠까요?", "비교할 다른 AI는 끝내지 못했어요.", &["put", "drop"]),
        "loose" => (NOT_YET, "원본 폴더가 어느 브랜치에도 있지 않아요.", &["put", "drop"]),
        "nobase" => (NOT_YET, "합칠 브랜치가 없어졌어요.", &["put", "drop"]),
        "moved" => (NOT_YET, "원본 폴더가 다른 브랜치로 바뀌어 있어요.", &["again", "drop"]),
        "busy" => (NOT_YET, "원본 폴더에서 하던 합치기가 아직 안 끝났어요.", &["again", "drop"]),
        "gone" => (NOT_YET, "원본 폴더가 없어졌어요.", &["drop"]),
        "lost" => (NOT_YET, "변경 내용이 담긴 브랜치를 찾지 못했어요.", &["drop"]),
        "torn" => (NOT_YET, "충돌을 해결하지 못한 파일이 있어요.", &["more", "drop", "force"]),
        stale::CODE => (NOT_YET, "다른 작업이 바꾼 파일이 예전 내용으로 돌아가 있어요.", &["more", "drop", "force"]),
        "inner" => (NOT_YET, "안에 별도의 저장소가 있어서 그 내용은 포함되지 않아요.", &["more", "drop", "force"]),
        "unkept" => (NOT_YET, "변경 내용을 Git에 저장하지 못했어요.", &["more", "drop"]),
        _ => (NOT_YET, "Git이 합치기를 거절했어요.", &["again", "drop"]),
    }
}

/// 까닭의 이름이 없던 때의 기록은 글을 보고 안다.
const OLD: [(&str, &str); 12] = [
    ("검토에서 안 된", "review"),
    ("겹침 표시", "torn"),
    ("겹침을 두 번", "clash"),
    ("같은 곳을 먼저", "clash"),
    ("저장 안 한", "dirty"),
    ("같은 줄", "dirty"),
    ("에서 시작한 자리", "start"),
    ("가지 없이", "loose"),
    ("다른 가지(", "moved"),
    ("없어졌어요", "gone"),
    ("하던 합치기", "busy"),
    ("담지 못했어요", "unkept"),
];

pub fn code(s: &Site) -> &str {
    let why = s.why.as_deref().unwrap_or("");
    s.code.as_deref().unwrap_or_else(|| OLD.iter().find(|(said, _)| why.contains(said)).map_or("other", |x| x.1))
}

/// 까닭 한 줄. 걸린 파일을 알면 이름까지 말한다.
pub fn line(s: &Site) -> String {
    let name = |f: &String| Path::new(f).file_name().map_or_else(|| f.clone(), |n| n.to_string_lossy().into_owned());
    let (n, first) = (s.stuck.len(), s.stuck.first().map(name));
    match (code(s), first) {
        ("clash", Some(f)) if n > 1 => format!("다른 작업도 {f} 등 {n}개 파일의 같은 곳을 바꿨어요."),
        ("clash", Some(f)) => format!("다른 작업도 {f}의 같은 곳을 바꿨어요."),
        ("dirty", Some(f)) if n > 1 => format!("원본의 {f} 등 {n}개 파일에 저장하지 않은 변경 내용이 있어요."),
        ("dirty", Some(f)) => format!("원본의 {f}에 저장하지 않은 변경 내용이 있어요."),
        ("torn", Some(f)) if n > 1 => format!("{f} 등 {n}개 파일에 충돌 표시가 남아 있어요."),
        ("torn", Some(f)) => format!("{f}에 충돌 표시가 남아 있어요."),
        (stale::CODE, Some(f)) if n > 1 => format!("다른 작업이 바꾼 {f} 등 {n}개 파일이 예전 내용으로 돌아가 있어요."),
        (stale::CODE, Some(f)) => format!("다른 작업이 바꾼 {f} 파일이 예전 내용으로 돌아가 있어요."),
        ("inner", Some(f)) => format!("{f} 안에 별도의 저장소가 있어요."),
        (code, _) => why(code).1.into(),
    }
}

fn detail(s: &Site) -> String {
    let mut rows = vec![format!("폴더: {}", s.name), format!("브랜치: {} → {}", s.branch, s.base_branch.as_deref().unwrap_or("아직 없음"))];
    if !s.stuck.is_empty() {
        let names = s.stuck.iter().take(FILES).cloned().collect::<Vec<_>>().join(", ");
        rows.push(if code(s) == stale::CODE { format!("예전 내용으로 돌아간 파일: {names}") } else { format!("충돌한 파일: {names}") });
    }
    if let Some(w) = s.why.as_ref().filter(|_| matches!(code(s), "other" | "unkept" | "moved" | "gone" | "lost")) {
        rows.push(format!("이유: {w}"));
    }
    rows.join("\n")
}

/// 지금 모습에 실패한 PR 검사를 얹는다. 합치기 줄과 따로 보이게 칸을 나눈다.
fn whole(rec: &Rec) -> Value {
    let (mut out, checks) = (look(rec).unwrap_or(Value::Null), crate::gitpr::fix::mark(rec));
    if !checks.is_null() {
        out = if out.is_object() { out } else { json!({"state": ""}) };
        out["checks"] = checks;
    }
    out
}

/// 기록 하나 → 지금 모습. held 는 사람을 기다린다, run 은 AI 가 이어서 푼다, in 은 들어갔다, off 는 되돌렸거나 버렸다.
fn look(rec: &Rec) -> Option<Value> {
    if let Some(s) = rec.sites.iter().find(|s| s.state == State::Held && !s.on_hub() || s.state.waits() && s.joining.is_some()) {
        let (state, at) = s.joining.map_or(("held", s.held_at), |at| ("run", Some(at)));
        return Some(json!({"state": state, "code": code(s), "at": at.unwrap_or(0.0), "line": line(s), "detail": detail(s)}));
    }
    let has = |state: State| rec.sites.iter().any(|s| s.state == state);
    if has(State::Merged) || rec.hub.iter().any(|h| h["state"] == "merged") {
        return Some(json!({"state": "in", "text": "원본에 합쳤어요", "acts": if rec.can_undo() { json!(["undo"]) } else { json!([]) }}));
    }
    if has(State::Undone) {
        return Some(json!({"state": "off", "text": "되돌렸어요. 원본은 그대로예요", "acts": ["redo"]}));
    }
    let back = rec.sites.iter().any(|s| s.state == State::Dropped && !s.branch_gone);
    if has(State::Dropped) {
        return Some(json!({"state": "off", "text": "버렸어요. 원본은 그대로예요", "acts": if back { json!(["back"]) } else { json!([]) }}));
    }
    truthy(&rec.hub_off).then(|| json!({"state": "off", "text": "원본에는 합치지 않았어요", "acts": []}))
}

/// 기록을 적을 때마다 카드가 볼 모습을 함께 적는다.
pub fn keep(s: &Store, rec: &Rec) {
    let key = format!("{KEY}{}", rec.job);
    let mut new = whole(rec);
    let old = s.get(&key);
    if new["state"] == "held" {
        let approval = super::preview::snapshot(s, rec, &old["approval"]);
        if approval.is_object() {
            new["approval"] = approval
        }
    }
    if old == new {
        return;
    }
    if new.is_null() {
        s.del(&key);
    } else {
        s.set(&key, new);
    }
}

pub fn act(job: i64, name: &str) -> Value {
    let (label, path, body) = match name {
        "both" => ("둘 다 남겨서 합치기", "both", json!({})),
        "more" => ("마저 고치기", "more", json!({})),
        "put" => ("원본에 합치기", "merge", json!({})),
        "again" => ("다시 합치기", "merge", json!({})),
        "force" => ("그래도 합치기", "merge", json!({})),
        "undo" => ("되돌리기", "undo", json!({})),
        "redo" => ("다시 합치기", "redo", json!({})),
        "back" => ("되돌리기", "drop", json!({"undo": true})),
        _ => ("버리기", "drop", json!({})),
    };
    json!({"id": name, "label": label, "call": {"path": format!("/site/{job}/{path}"), "body": body}})
}

fn button(job: i64, seen: &Value, name: &str) -> Value {
    let mut out = act(job, name);
    if matches!(name, "both" | "put" | "again" | "force") && seen["approval"]["stamp"].is_string() {
        out["call"]["body"]["stamp"] = seen["approval"]["stamp"].clone()
    }
    out
}

/// 결과 카드의 한 줄. running 이면 같은 일을 이어서 하는 중이라 단추를 두지 않는다.
pub fn row(job: i64, seen: &Value, running: bool) -> Option<Value> {
    let state = st(&seen["state"]);
    match state {
        "" => None,
        "held" | "run" if running => (state == "run").then(|| json!({"id": "merge", "state": "run", "text": "원본에 합치고 있어요", "acts": []})),
        "held" | "run" => {
            let (title, _, acts) = why(st(&seen["code"]));
            Some(
                json!({"id": "merge", "state": "held", "text": title, "line": seen["line"], "acts": acts.iter().map(|a| button(job, seen,a)).collect::<Vec<_>>()}),
            )
        }
        _ => {
            let acts = seen["acts"].as_array().into_iter().flatten().filter(|_| !running).map(|a| act(job, st(a))).collect::<Vec<_>>();
            Some(json!({"id": "merge", "state": state, "text": seen["text"], "acts": acts}))
        }
    }
}

/// 내 차례 카드: 사람이 정해야 원본에 들어간다. 이어서 하는 일이면 부르지 않는다.
pub fn need(job: i64, seen: &Value, closed: &Closed) -> Option<Value> {
    let (at, code, own) = (num(&seen["at"]), st(&seen["code"]), format!("site:{job}"));
    let old = now() - at;
    if let Some(card) = crate::gitpr::fix::need(job, &seen["checks"], closed) {
        return Some(card);
    }
    if !["held", "run"].contains(&st(&seen["state"])) || old > KEEP || code == "race" || code == "busy" && old < BUSY_WAIT || closed.has(&own, at) {
        return None;
    }
    // 빼고 원본에 넣지 않은 것은 결과 카드에만 남긴다
    let (title, _, acts) = why(code);
    let acts: Vec<Value> = acts.iter().filter(|_| code != LEFT_OUT).map(|a| button(job, seen, a)).collect();
    let step = acts.first()?["label"].clone();
    Some(json!({
        "kind": "merge", "text": title, "sub": title, "note": seen["line"], "acts": acts, "ref": own, "step": step,
        "detail": seen["detail"], "detail_label": "자세히", "impact":seen["approval"]["impact"],
    }))
}

/// 사람을 기다리는 일이 든 스레드를 찾는 조각 SQL.
pub const THREADS: &str = "SELECT i.thread FROM kv k JOIN thread_items i ON i.kind='job' AND i.ref=CAST(substr(k.k,8) AS INTEGER) \
     WHERE k.k>='landed:' AND k.k<'landed;' AND (k.v LIKE '%\"state\":\"held\"%' OR k.v LIKE '%\"state\":\"run\"%' OR k.v LIKE '%\"checks\":%')";

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::without_english;

    #[test]
    fn undoing_a_discard_keeps_its_own_action() {
        let back = act(3, "back");
        assert_eq!(back["label"], "되돌리기");
        assert_eq!(back["call"], json!({"path": "/site/3/drop", "body": {"undo": true}}));
        assert_ne!(back["call"], act(3, "undo")["call"]);
    }

    #[test]
    fn a_fix_to_the_old_plop_still_says_it_went_in_but_cannot_be_undone() {
        let rec = Rec { job: 3, hub: vec![json!({"state": "merged", "files": ["a.py"]})], ..Rec::default() };
        assert_eq!(row(3, &whole(&rec), false), Some(json!({"id": "merge", "state": "in", "text": "원본에 합쳤어요", "acts": []})));
        let left_out = Rec { hub_off: json!({"why": "app"}), ..Rec::default() };
        assert_eq!(whole(&left_out)["text"], "원본에는 합치지 않았어요");
        assert_eq!(whole(&Rec::default()), Value::Null);
    }

    #[test]
    fn a_reason_names_the_files_in_both_languages() {
        let said = |code: &str, files: &[&str]| {
            let mut s = Site::default();
            s.hold(code, "", files.iter().map(|f| f.to_string()).collect());
            line(&s)
        };
        assert_eq!(said("clash", &["src/index.html", "style.css"]), "다른 작업도 index.html 등 2개 파일의 같은 곳을 바꿨어요.");
        assert_eq!(said("dirty", &["a/app.js"]), "원본의 app.js에 저장하지 않은 변경 내용이 있어요.");
        let all = ["clash", "dirty", "torn", "inner", "gone", stale::CODE]
            .iter()
            .flat_map(|c| [said(c, &[]), said(c, &["a.md"]), said(c, &["a.md", "b.md", "c.md"])]);
        assert_eq!(without_english(all), [""; 0]);
    }
}
