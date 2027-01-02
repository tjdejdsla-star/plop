//! 결과 카드의 머리글·파일·과정(server/cardrole.py): 무엇을 하기로 했고, 단계마다 무엇을 했고, 얼마나 썼는지.
use super::rounds::{family_runs, spent_sec};
use super::show::{base_name, file_word};
use super::text::{duration, overlap, rx};
use crate::models;
use crate::result::{self, plain::md_plain, story};
use crate::store::{Row, Store};
use crate::util::*;
use crate::work::trial::LEFT;
use serde_json::{json, Map, Value};

/// 결과 카드 머리 길이
pub const HEAD_MAX: usize = 120;
/// 대화방 끝남 글 길이(문장이 딱 넘치면 조금 더 준다)
pub const ROOM_MAX: usize = 60;
const ITEMS_MAX: usize = 12;
/// 글 파일의 미리 보기 한 줄. 이 안에 끝나는 문장이 없는 줄은 뺀다
const PREVIEW_MAX: usize = 90;
const MISSED_TAG: &str = " · 못 한 것: ";

rx!(
    NOISE,
    r"^(요청 접수|상세 계획을 세우는|자동 허용|Super\s*:|plop 이 허용|허용했어요|허락 설정|확인 '.*'\s*:\s*(허용|거절)|못 한 것\s*:)|결과 틀|결과 파일에 (이번 )?결과를 덧붙"
);
rx!(INTAKE, r"^(요청 접수|상세 계획을 세우는)");
rx!(
    PLOP_SAY,
    r"^(Haiku가 한 일이라|직접 돌려 (본|볼)|실행 검토|다른 Claude 가 결과|Codex 한도|.{0,20}한도 때문에|서버가 다시 켜져|설정을 바꿨어요|올리기를 여쭤봤어요|올려도 되는지 확인을 요청했어요|결과 화면에서|.{0,12}이\(가\) 끝맺는 말)"
);
rx!(GOAL, r"^이해한 목표\s*[:：]\s*");
rx!(MARKS, r"\*\*|__|`|^#+\s*|^[-*]\s+");
rx!(MACHINE, r"(?i)^(처리함|처리했음|완료|끝|done|ok)\b.*$|^\S{1,8}\s*\((함께|합침)\)$");
rx!(NONE, r"^(없음|없어요|없습니다)");
rx!(END, r"[요다죠까음함됨임][.!?](?:\s|$)|[.!?]\s");

pub fn clean(s: &str) -> String {
    one_line(&MARKS.replace_all(&one_line(s), ""))
}

/// 단계에서 한 말이 아니라 plop 이 남긴 안내.
pub fn noise(t: &str) -> bool {
    INTAKE.is_match(t) || NOISE.is_match(t)
}

/// 일한 AI 가 적은 목표.
pub fn goal(j: &Row) -> Option<String> {
    let notes = j.json("notes");
    let said = notes.as_array()?.iter().map(|n| one_line(st(&n["t"]))).find(|t| GOAL.is_match(t))?;
    Some(clean(&GOAL.replace(&said, ""))).filter(|g| !g.is_empty())
}

pub fn sentences(s: &str) -> Vec<String> {
    let s = one_line(s);
    let mut out = vec![];
    let mut k = 0;
    for m in END.find_iter(&s) {
        out.push(s[k..m.end()].trim().to_string());
        k = m.end();
    }
    out.push(s[k..].trim().to_string());
    out.retain(|x| !x.is_empty());
    out
}

/// n 자 안에 드는 앞 문장들. 첫 문장부터 넘치면 빈 글(줄임표로 끊지 않는다).
fn whole(s: &str, n: usize) -> String {
    let s = one_line(s);
    if s.chars().count() <= n {
        return s;
    }
    let mut out = String::new();
    for x in sentences(&s) {
        let t = if out.is_empty() { x } else { format!("{out} {x}") };
        if t.chars().count() > n {
            break;
        }
        out = t;
    }
    out
}

/// 끝맺은 문장으로 줄인 요약. 첫 문장부터 넘치면 그 문장은 그대로 둔다.
pub fn fit(s: &str, n: usize) -> String {
    let room = if n == ROOM_MAX { n + 12 } else { n };
    for n in [n, room] {
        let got = whole(s, n);
        if !got.is_empty() {
            return got;
        }
    }
    sentences(s).into_iter().next().unwrap_or_default()
}

/// 옛 요약 "A · 못 한 것: B · C" → ("A · C", "B")
pub fn split_missed(s: &str) -> (String, String) {
    let Some((front, rest)) = s.split_once(MISSED_TAG) else { return (s.into(), String::new()) };
    let (missed, tail) = rest.split_once(" · ").unwrap_or((rest, ""));
    let front = if tail.is_empty() { front.to_string() } else { format!("{front} · {tail}") };
    (front, missed.trim().into())
}

/// 사람이 읽을 것이 없는 글("완료", "ok").
fn machine(s: &str) -> bool {
    s.is_empty() || MACHINE.is_match(s)
}

/// 결과 카드 머리: 보고의 요약, 없으면 일의 요약.
pub fn head_of(rep: &Value, summary: &str) -> String {
    let h = one_line(st(&rep["head"]));
    if !machine(&h) {
        return h;
    }
    let h = one_line(split_missed(summary).0.split(" · ").next().unwrap_or(""));
    if machine(&h) {
        String::new()
    } else {
        h
    }
}

/// 옛 보고에는 검토한 AI 가 고치는 AI 에게 쓴 말이 붙어 있다. 그 말은 보이지 않는다
const OLD_LEFT: &str = "직접 돌려 본 검토에서 아직 안 되는 것이 있어요 - ";

pub fn missed_of(rep: &Value, summary: &str) -> String {
    let own = one_line(st(&rep["missed"]));
    let m = if own.is_empty() || NONE.is_match(&own) { split_missed(summary).1 } else { own };
    if m.starts_with(OLD_LEFT) {
        LEFT.into()
    } else {
        m
    }
}

/// 결과 파일 칸.
pub fn files(job: i64, path: &str, shown: &[Value]) -> Vec<Value> {
    let word = |s: &Value| match st(&s["kind"]) {
        "image" => "그림",
        "video" => "영상",
        "audio" => "소리",
        "pdf" => "PDF",
        "page" => "웹 문서",
        _ => file_word(st(&s["name"])),
    };
    let named = shown.iter().filter(|s| s["kind"] != "pair" && truthy(&s["name"]));
    let mut out: Vec<Value> = named
        .map(|s| {
            let mut f = json!({"name": s["name"], "kind": word(s)});
            // 앱에서 본문 그림과 별도로 PDF·문서 원본을 바로 열거나 받을 수 있어야 한다.
            if matches!(st(&s["kind"]), "pdf" | "file") && truthy(&s["url"]) {
                f["url"] = s["url"].clone();
            } else if s["kind"] == "doc" {
                if let Some(url) = st(&s["url"]).strip_suffix("/doc").filter(|u| u.contains("/show/")) {
                    f["url"] = json!(format!("{url}?raw=1"));
                }
            }
            f
        })
        .collect();
    let name = &*nfc(base_name(path));
    let url = format!("/jobs/{job}/file");
    if path.is_empty() || shown.iter().any(|s| s["main"] == true || (truthy(&s["name"]) && s["url"] == url)) {
        return out;
    }
    let mut it = json!({"name": name, "kind": file_word(name)});
    if result::files::seen(path).is_some() {
        it["url"] = json!(url);
    }
    out.insert(0, it);
    out
}

/// 결과가 글 파일이면 맨 앞 세 줄. 굵은 글씨와 표의 기호는 걷는다.
pub fn preview(path: &str) -> Vec<String> {
    let Some(f) = result::files::seen(path).filter(|_| file_word(base_name(path)) == "글") else { return vec![] };
    let text = std::fs::read(&f.path).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
    md_plain(&head(&text, 4000), true).lines().map(|l| whole(l, PREVIEW_MAX)).filter(|l| !l.is_empty()).take(3).collect()
}

/// 작업 정보의 결과 칸: 머리글, 못 한 것, 파일, 다음에 누를 단추 하나.
pub fn card(j: &Row, rep: &Value, shown: &[Value], next: &[Value]) -> Value {
    let (summary, path) = (j.s("summary"), j.s("path"));
    let next: Vec<&Value> = next.iter().filter(|b| b["do"] != "write").collect(); // 이어서 말할 칸은 늘 있다
                                                                                  // 앞세운 것, 없으면 이어 맡기기, 없으면 맨 앞
    let one = next.iter().find(|b| truthy(&b["primary"])).or(next.iter().find(|b| b["do"] == "follow")).or(next.first());
    let mut out = json!({
        "head": fit(&head_of(rep, summary), HEAD_MAX), "missed": missed_of(rep, summary),
        "files": files(j.i("id"), path, shown), "preview": preview(path), "next": one.into_iter().collect::<Vec<_>>(),
    });
    if let Some(o) = out.as_object_mut() {
        o.retain(|_, v| truthy(v));
    }
    out
}

/// 단계마다 한 것. 결과 요약을 되풀이하는 말은 뺀다(결과는 결과 칸에만).
fn phases(plan: &[Value], details: &[Value], head: &str, said: &str) -> (Vec<Value>, Option<usize>) {
    let said = one_line(said);
    let repeats = |t: &str| t.chars().count() >= 15 && (said.contains(t) || (!head.is_empty() && overlap(t, head) >= 0.5));
    let mut out = vec![];
    let mut at = None;
    for (i, p) in plan.iter().enumerate() {
        let notes = details.iter().find(|d| d["index"] == i).and_then(|d| d["notes"].as_array()).cloned().unwrap_or_default();
        let real: Vec<(&Value, String)> =
            notes.iter().map(|n| (&n["at"], one_line(st(&n["t"])))).filter(|(_, t)| !t.is_empty() && !INTAKE.is_match(t)).collect();
        let items: Vec<(String, String)> = real
            .iter()
            .filter(|(_, t)| !NOISE.is_match(t) && !repeats(t))
            .map(|(at, t)| (hm(num(at)), crate::util::head(&clean(super::text::display_note(t)), 120)))
            .collect();
        let name = match one_line(st(&p["t"])) {
            t if t.is_empty() => format!("단계 {}", i + 1),
            t => t,
        };
        let desc = say_of(items.iter().map(|x| x.1.as_str()));
        let last = &items[items.len().saturating_sub(ITEMS_MAX)..];
        let mut ph = json!({
            "name": name, "steps": real.len(), "done": p["s"] == "d",
            "items": last.iter().map(|(at, t)| json!({"at": at, "text": t})).collect::<Vec<_>>(),
        });
        if !desc.is_empty() && desc.trim_end_matches('.') != name {
            ph["desc"] = json!(desc);
        }
        let span = if truthy(&p["started"]) && truthy(&p["finished"]) { num(&p["finished"]) - num(&p["started"]) } else { 0.0 };
        let sec = if truthy(&p["dur_ms"]) { num(&p["dur_ms"]) / 1000.0 } else { span };
        if sec > 0.0 {
            ph["time"] = json!(duration(sec));
            ph["sec"] = json!(sec as i64);
        }
        if p["s"] == "c" {
            ph["now"] = json!(true);
            at = Some(i);
        }
        out.push(ph);
    }
    (out, at)
}

/// 단계 설명으로 쓸 한 줄(plop 이 남긴 안내는 뺀다).
fn say_of<'a>(items: impl Iterator<Item = &'a str>) -> String {
    let said = items.map(clean).find(|t| !t.is_empty() && !PLOP_SAY.is_match(t) && !GOAL.is_match(t));
    said.map(|t| fit(&t, HEAD_MAX)).unwrap_or_default()
}

/// 맨 앞 기획 단계: 무엇을 하기로 정했나. 시간은 접수에서 첫 단계 시작까지.
fn plan_phase(j: &Row, plan: &[Value], details: &[Value]) -> Option<Value> {
    let names: Vec<String> = plan.iter().map(|p| one_line(st(&p["t"]))).filter(|t| !t.is_empty()).collect();
    let (first, last) = (names.first()?, names.last()?);
    let mut desc = goal(j).map(|g| whole(&format!("목표를 이렇게 잡았어요: {g}"), HEAD_MAX)).unwrap_or_default();
    if desc.is_empty() {
        desc = match names.len() {
            1 => format!("{first} 한 단계로 하기로 했어요."),
            n => format!("{first}부터 {last}까지 {n}단계로 나눠 하기로 했어요."),
        };
    }
    let mut out = json!({"name": "기획", "kind": "plan", "done": true, "desc": desc, "items": []});
    let taken = details.iter().filter(|d| d["index"] == 0).flat_map(|d| d["notes"].as_array().into_iter().flatten());
    let taken = taken.filter(|n| INTAKE.is_match(&one_line(st(&n["t"])))).map(|n| num(&n["at"])).filter(|t| *t > 0.0).fold(f64::INFINITY, f64::min);
    let wait = num(&plan[0]["started"]) - taken;
    if wait > 0.0 && wait < 3600.0 {
        out["time"] = json!(duration(wait));
    }
    Some(out)
}

/// 이 차례에 쓴 시간과 양, 누가 했는지.
pub fn used(s: &Store, j: &Row, since: f64, until: f64) -> Value {
    let runs = family_runs(s, j.i("id"), since, until);
    let sec = spent_sec(&runs);
    let mut out = Map::new();
    if sec > 0.0 {
        out.insert("time".into(), json!(duration(sec)));
        out.insert("sec".into(), json!(sec as i64));
    }
    let sum = |keys: &[&str]| runs.iter().map(|r| keys.iter().map(|k| r.i(k)).sum::<i64>()).sum::<i64>();
    let (tin, tout) = (sum(&["input_tokens", "cache_write"]), sum(&["output_tokens"]));
    if tin + tout > 0 {
        out.extend([("tokens".to_string(), json!(tin + tout)), ("tokens_in".into(), json!(tin)), ("tokens_out".into(), json!(tout))]);
    }
    let cost = runs.iter().filter(|r| ["", "claude"].contains(&r.s("engine"))).map(|r| r.f("cost")).sum();
    for kind in ["five", "week"] {
        if let Some(pct) = crate::usage::limits::share(s, kind, cost) {
            out.insert(kind.into(), json!(pct));
        }
    }
    let who = workers(&runs, &j.json("pick"));
    if !who.is_empty() {
        out.insert("who".into(), json!(who));
    }
    Value::Object(out)
}

fn workers(runs: &[Row], pick: &Value) -> Vec<Value> {
    let mut out: Vec<Value> = vec![];
    for r in runs {
        let role = match r.s("kind") {
            "verify" | "review" => "검토",
            "work" | "followup" | "plan" => "일",
            _ => continue,
        };
        let (engine, model) = (r.os("engine").unwrap_or("claude"), r.s("model"));
        let label = match models::label(engine, model) {
            l if l.is_empty() => model.to_string(),
            l => l,
        };
        if out.iter().any(|w| w["model"] == label && w["role"] == role) {
            continue;
        }
        let mut w = json!({"name": models::family(engine, model), "model": label, "role": role});
        if role == "일" && truthy(&pick["effort_label"]) && (!truthy(&pick["model"]) || pick["model"] == model) {
            w["effort"] = pick["effort_label"].clone();
        }
        out.push(w);
    }
    out
}

rx!(TOLD, r"[요다][.!]?$");

/// 바뀐 것의 앞이 문장이면("…가 없었어요") 뒤의 문장이 이미 그 말을 담는다. 짧은 값끼리일 때만 앞을 남긴다(13px → 14px).
fn plain_change(c: &mut Value) {
    if TOLD.is_match(st(&c["before"]).trim()) {
        c["before"] = json!("");
    }
}

/// 펼쳐 보는 과정에는 지나온 단계와 한 일만. 뺀 것은 작업 기록에 있고 전체 시간은 카드의 맨 아래 줄에 있다.
pub fn tidy(p: &mut Value) {
    const KEEP: [&str; 6] = ["name", "done", "now", "desc", "time", "sec"];
    // 뒤의 것은 전에 저장한 기록에 남은 같은 뜻의 말
    let short = [duration(0.0), "1분 안쪽".into()];
    let Some(p) = p.as_object_mut() else { return };
    if let Some(phases) = p.get_mut("phases").and_then(Value::as_array_mut) {
        let mine = |x: &Value| x["kind"] != "plan" && x["past"] != true;
        let fresh = phases.iter().any(mine);
        phases.retain(|x| if fresh { mine(x) } else { x["kind"] != "plan" });
        for x in phases.iter_mut().filter_map(Value::as_object_mut) {
            x.retain(|k, v| KEEP.contains(&k.as_str()) && !(k == "time" && short.iter().any(|s| *v == s.as_str())));
        }
        p.shift_remove("step_now");
    }
    p.get_mut("changes").and_then(Value::as_array_mut).into_iter().flatten().for_each(plain_change);
    if let Some(used) = p.get_mut("used").and_then(Value::as_object_mut) {
        used.retain(|k, _| !["time", "sec"].contains(&k.as_str()));
        for w in used.get_mut("who").and_then(Value::as_array_mut).into_iter().flatten().filter_map(Value::as_object_mut) {
            w.retain(|k, v| !(k == "role" && *v == "일"));
        }
    }
}

/// 과정 한 벌: phases, step_now, used, changes, basis, log.
pub fn process(s: &Store, j: &Row, rep: &Value, since: f64, until: f64) -> Value {
    let plan = s.job_public(j)["plan"].as_array().cloned().unwrap_or_default();
    let details = s.job_step_details(j, &plan).0;
    let (mut phases, mut at) = phases(&plan, &details, &head_of(rep, j.s("summary")), st(&rep["said"]));
    let (told, lines) = story::of(s, j, phases.len()).unwrap_or_default();
    for (ph, line) in phases.iter_mut().zip(lines).filter(|(_, line)| !line.is_empty()) {
        ph["desc"] = json!(line);
    }
    // 이어 시킨 일은 앞 차례의 단계도 계획에 남아 있다. 걸린 시간은 이 차례의 것이라 단계도 이 차례의 것만 보인다
    for (ph, _) in phases.iter_mut().zip(&plan).filter(|(_, p)| truthy(&p["finished"]) && num(&p["finished"]) <= since) {
        ph["past"] = json!(true);
    }
    if let Some(mut p) = plan_phase(j, &plan, &details) {
        if !told.is_empty() {
            p["desc"] = json!(told);
        }
        phases.insert(0, p);
        at = at.map(|i| i + 1);
    }
    let mut out = Map::new();
    if !phases.is_empty() {
        out.insert("phases".into(), json!(phases));
    }
    if let Some(at) = at {
        out.insert("step_now".into(), json!(at));
    }
    let used = used(s, j, since, until);
    if truthy(&used) {
        out.insert("used".into(), used);
    }
    let changes: Vec<Value> = changes(rep).map(|c| json!({"before": one_line(st(&c["before"])), "after": one_line(st(&c["after"]))})).collect();
    if !changes.is_empty() {
        out.insert("changes".into(), json!(changes));
    }
    let basis: Vec<String> = rep["evidence"].as_array().into_iter().flatten().map(|b| one_line(st(b))).filter(|b| !b.is_empty()).collect();
    if !basis.is_empty() {
        out.insert("basis".into(), json!(basis));
    }
    if truthy(&rep["said"]) || j.b("result_text") {
        out.insert("log".into(), json!({"title": "작업 기록", "url": format!("/done/{}/doc?html=1", j.i("id"))}));
    }
    Value::Object(out)
}

/// 보고에서 바뀐 것(뒤가 있는 것만).
pub fn changes(rep: &Value) -> impl Iterator<Item = &Value> {
    rep["changes"].as_array().into_iter().flatten().filter(|c| !st(&c["after"]).trim().is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heads_end_with_a_whole_sentence() {
        let long = format!("앞 문장을 고쳤어요. {}", "가".repeat(130));
        assert_eq!(fit(&long, HEAD_MAX), "앞 문장을 고쳤어요.");
        let one = "가".repeat(130);
        assert_eq!(fit(&one, HEAD_MAX), one);
        assert_eq!(sentences("했어요. 또 했다. 끝"), ["했어요.", "또 했다.", "끝"]);
    }

    #[test]
    fn the_opened_process_shows_only_steps_and_what_was_done() {
        let mut p = json!({
            "phases": [{"name": "기획", "kind": "plan"}, {"name": "읽기", "done": true, "time": "1분 안쪽", "items": [1]}, {"name": "쓰기", "time": "3분", "sec": 180}],
            "step_now": 2,
            "changes": [{"before": "규칙이 없었어요.", "after": "규칙을 넣었어요."}, {"before": "13px", "after": "14px"}],
            "used": {"time": "4분", "sec": 240, "tokens": 9, "who": [{"model": "A", "role": "일"}, {"model": "B", "role": "검토"}]},
        });
        tidy(&mut p);
        let want = json!({
            "phases": [{"name": "읽기", "done": true}, {"name": "쓰기", "time": "3분", "sec": 180}],
            "changes": [{"before": "", "after": "규칙을 넣었어요."}, {"before": "13px", "after": "14px"}],
            "used": {"tokens": 9, "who": [{"model": "A"}, {"model": "B", "role": "검토"}]},
        });
        assert_eq!(p, want);
    }

    #[test]
    fn steps_of_an_earlier_round_are_left_out() {
        let names = |phases: Value| {
            let mut p = json!({"phases": phases});
            tidy(&mut p);
            p["phases"].as_array().unwrap().iter().map(|x| st(&x["name"]).to_string()).collect::<Vec<_>>()
        };
        assert_eq!(names(json!([{"name": "가", "past": true}, {"name": "나"}])), ["나"]);
        assert_eq!(names(json!([{"name": "가", "past": true}])), ["가"], "남는 것이 없으면 그대로 둔다");
    }

    #[test]
    fn what_was_left_out_is_its_own_line() {
        assert_eq!(split_missed("고쳤어요 · 못 한 것: 색 · 보고.md"), ("고쳤어요 · 보고.md".into(), "색".into()));
        assert_eq!(head_of(&json!({}), "완료"), "");
        assert_eq!(missed_of(&json!({"missed": "없어요."}), ""), "");
        assert_eq!(missed_of(&json!({"missed": format!("{OLD_LEFT}4절 884번이 틀림")}), ""), LEFT);
    }

    #[test]
    fn steps_say_what_happened_without_the_result() {
        let plan = [json!({"t": "쓰기", "s": "d"})];
        let details = [
            json!({"index": 0, "notes": [{"at": 1.0, "t": "요청 접수"}, {"at": 2.0, "t": "자료를 읽었어요."}, {"at": 3.0, "t": "여행 일정을 사흘로 정리해 표로 만들었어요."}]}),
        ];
        let (p, now) = phases(&plan, &details, "여행 일정을 사흘로 정리해 표로 만들었어요.", "");
        assert_eq!((p[0]["steps"].clone(), p[0]["items"].as_array().unwrap().len(), now), (json!(2), 1, None));
        assert_eq!(p[0]["desc"], "자료를 읽었어요.");
        let old = [json!({"index": 0, "notes": [{"at": 1.0, "t": "기억한 허락: 연결된 도구 'blog' 쓰기 (list_posts)"}]})];
        assert_eq!(phases(&plan, &old, "", "").0[0]["desc"], "글 목록 보기");
    }

    #[test]
    fn same_named_documents_in_different_folders_keep_all_three_addresses() {
        let work = crate::result::files::tests::room();
        let main = "작업실/drafts/안내.txt";
        let second = "작업실/안내.txt";
        let last = "작업실/일정.txt";
        for path in [main, second, last] {
            std::fs::write(work.join(path), path).unwrap();
        }
        let rep = json!({"show_files":[{"path":second},{"path":last}]});
        let shown = crate::result::show::of(5, "공연 자료", main, &rep, &[]);
        let rows = files(5, main, &shown.show);
        assert_eq!(rows[0]["name"], rows[1]["name"]);
        let urls: Vec<_> = rows.iter().map(|f| st(&f["url"])).collect();
        assert_eq!(urls, ["/jobs/5/file", "/done/5/show/0?raw=1", "/done/5/show/1?raw=1"]);
    }

    #[test]
    fn pdf_and_document_files_keep_their_urls() {
        let shown = [
            json!({"kind": "pdf", "name": "플롭-109-도시계획-기본서.pdf", "url": "/done/109/show/0", "main": true}),
            json!({"kind": "file", "name": "안내문.docx", "url": "/done/109/show/1"}),
            json!({"kind": "image", "name": "표지.png", "url": "/done/109/show/2"}),
            json!({"kind": "doc", "name": "첫 글.md", "url": "/done/109/show/3/doc"}),
            json!({"kind": "doc", "name": "둘째 글.txt", "url": "/done/109/show/4/doc"}),
        ];
        let list = files(109, "workbench/drafts/플롭-109-도시계획-기본서.pdf", &shown);
        assert_eq!(list.len(), 5);
        assert_eq!((&list[0]["name"], &list[0]["kind"], &list[0]["url"]), (&json!("플롭-109-도시계획-기본서.pdf"), &json!("PDF"), &json!("/done/109/show/0")));
        assert_eq!((&list[1]["name"], &list[1]["kind"], &list[1]["url"]), (&json!("안내문.docx"), &json!("워드 문서"), &json!("/done/109/show/1")));
        assert!(list[2]["url"].is_null());
        assert_eq!(list[3]["url"], "/done/109/show/3?raw=1");
        assert_eq!(list[4]["url"], "/done/109/show/4?raw=1");
    }
}
