//! 하는 중인 일이 대화에 이어 하는 말: 알아들은 것과 먼저 할 것, 단계마다 나온 것, 오래 걸리거나 멈춰 선 까닭.
//! 적어 두지 않고 그릴 때마다 일의 기록에서 짓는다. 끝나면 결과가 그 자리를 갖는다.
use super::flow::title;
use super::rounds::Round;
use super::text::{clean_note, plain, rx, step_name};
use super::who::plan_steps;
use crate::store::{followup_label, plan_of, Row, Store};
use crate::util::*;
use crate::work::hold::{self, Hold, Why};
use crate::work::steps::{base, is_default, needs_plan};
use serde_json::{json, Value};

/// 한 단계 안에서 이어 한 말은 이만큼(초) 떨어진 것만 보인다
const APART: f64 = 60.0;
/// 새 말이 이만큼(초) 없으면 마지막으로 확인한 단계와 지난 시간을 알린다
const QUIET: f64 = 180.0;
const MOST: usize = 12;
/// 할 일을 나누며 적은, 무엇으로 알아들었고 무엇부터 할지(kv)
const GREET: &str = "greet:";
/// 이어 맡긴 긴 말에 하는 대꾸(kv)
const GREET_MORE: &str = "greet_more:";
/// 부탁을 통째로 옮겨 말하는 길이. 더 길면 일부만 옮기지 않는다. 빠진 부탁은 못 알아들은 것처럼 보인다.
const WHOLE: usize = 80;

/// 맡길 때 적어 둔 대꾸. 없거나 대꾸가 아닌 글이면 버린다.
pub fn remember(s: &Store, job: i64, say: &Value) {
    let say = plain(&clean_note(st(say)), None);
    if fits(&say) {
        s.set(&format!("{GREET}{job}"), say);
    }
}

fn fits(say: &str) -> bool {
    (8..=300).contains(&say.chars().count())
}

/// 이어 맡긴 말이 길어 AI 가 읽고 대꾸를 써야 하면 그 말. 짧은 말은 그대로 옮겨 답한다.
pub fn long_request(s: &Store, j: &Row) -> Option<String> {
    let r = super::rounds::History::read(s, &[j]).rounds(j).pop().filter(|r| r.i > 1 && r.mine)?;
    Some(request_text(&r.text)).filter(|ask| ask.chars().count() > WHOLE)
}

/// 이어 맡긴 말을 읽고 쓴 대꾸. 그사이 다른 말을 이어 했으면 쓰이지 않게 어느 말의 대꾸인지 함께 적는다.
pub fn remember_more(s: &Store, job: i64, ask: &str, say: &str) -> bool {
    let say = plain(&clean_note(say), None);
    let good = fits(&say);
    if good {
        s.set(&format!("{GREET_MORE}{job}"), json!({"of": ask, "say": say}));
    }
    good
}

/// 화면에 놓을 plop 의 말 한 마디.
pub fn word(text: String, at: f64) -> Value {
    json!({"kind": "talk", "who": "plop", "text": text, "at": at, "done": true})
}

fn request_text(raw: &str) -> String {
    rx!(HEADING, r"^(?:\[[^\]\n]+\]\s*)+");
    let words = raw.split("\n(원문:").next().unwrap_or("").trim();
    if super::text::choice_title(words).is_some() || words.starts_with("[첨부]") || words.starts_with("[붙임") {
        return String::new();
    }
    let own = super::text::asked(&super::text::bubble(words));
    let body = HEADING.replace(super::handed::bare(&own), "");
    plain(&clean_note(&body), None)
}

/// 이번 차례를 맡으며 하는 말. plop 이 스스로 이어 한 차례면 None.
pub fn hearing(s: &Store, j: &Row, r: &Round) -> Option<String> {
    if r.i > 1 && !r.mine {
        return None;
    }
    // 이어 맡긴 말은 앞 일의 이름과 다르다. 내부 지시와 첨부 자료는 인용하지 않는다.
    let change = if r.i > 1 { request_text(&r.text) } else { String::new() };
    let cut = r.i == 1 && (j.s("title").ends_with('…') || j.s("raw").trim_start().starts_with('['));
    let own = if cut { request_text(j.s("raw")) } else { change.clone() };
    let task = if own.is_empty() { title(j) } else { own };
    let long = task.chars().count() > WHOLE;
    if j.s("status") == "planning" {
        return Some(if long {
            "적어 주신 내용을 모두 받았어요. 무엇부터 할지 정리하고 있어요.".into()
        } else {
            format!("‘{task}’ 요청을 받았어요. 무엇부터 할지 정리하고 있어요.")
        });
    }
    let said = s.get(&format!("{GREET}{}", j.i("id")));
    if r.i == 1 && truthy(&said) {
        return Some(st(&said).into());
    }
    let more = if long && r.i > 1 { s.get(&format!("{GREET_MORE}{}", j.i("id"))) } else { Value::Null };
    if more["of"] == json!(change) {
        return Some(st(&more["say"]).into());
    }
    let plan = plan_steps(s, j);
    let now = &plan[base(&plan)..];
    // 이어서 맡긴 직후에는 첫 단계 자리에 부탁을 줄인 임시 제목이 들어 있다.
    // 실제 계획이 나올 때까지 이 제목을 첫 행동으로 다시 읽지 않는다.
    let first = now
        .first()
        .map(|p| step_name(st(&p["t"])))
        .filter(|t| !t.is_empty() && t != &task && !is_default(t) && !t.ends_with('…'))
        .filter(|t| !needs_plan(now) || *t != followup_label(&r.text));
    let waits = j.s("status") == "queued" && !j.b("started");
    Some(match (r.i > 1, first) {
        (true, Some(f)) if long => format!("적어 주신 내용을 모두 반영할게요. 먼저 ‘{f}’부터 할게요."),
        (true, None) if long => "적어 주신 내용을 모두 반영할게요. 앞 결과에서 바꿀 부분을 먼저 확인할게요.".into(),
        (_, Some(f)) if long && waits => format!("적어 주신 내용을 모두 맡았어요. 차례가 되면 ‘{f}’부터 할게요."),
        (_, Some(f)) if long => format!("적어 주신 내용을 모두 맡았어요. ‘{f}’부터 차례로 할게요."),
        (_, None) if long => "적어 주신 내용을 모두 맡았어요. 요청하신 조건부터 확인할게요.".into(),
        (true, Some(f)) if !change.is_empty() => format!("‘{task}’ 요청을 반영할게요. 먼저 ‘{f}’부터 할게요."),
        (true, None) if !change.is_empty() => format!("‘{task}’ 요청을 반영할게요. 앞 결과에서 바꿀 부분을 먼저 확인할게요."),
        (true, Some(f)) => format!("앞 결과에 이어서 ‘{f}’부터 차례로 할게요."),
        (true, None) => format!("‘{task}’에서 바꿀 부분을 먼저 확인할게요."),
        (_, Some(f)) if waits => format!("‘{task}’ 맡았어요. 차례가 되면 ‘{f}’부터 할게요."),
        (_, Some(f)) => format!("‘{task}’ 맡았어요. ‘{f}’부터 차례로 할게요."),
        _ if waits => format!("‘{task}’ 맡았어요. 차례가 되면 요청하신 조건부터 확인할게요."),
        _ => format!("‘{task}’ 맡았어요. 요청하신 조건부터 확인할게요."),
    })
}

/// 하는 중에 보탠 말에 하는 대꾸.
pub fn added(j: &Row) -> String {
    match current(j).filter(|_| j.s("status") == "running") {
        Some(step) => format!("‘{step}’ 진행 중에 주신 내용도 함께 확인할게요."),
        None => format!("‘{}’에 방금 주신 내용도 반영할게요.", title(j)),
    }
}

/// 지금 하는 단계의 이름.
pub fn current(j: &Row) -> Option<String> {
    plan_of(j).iter().find(|p| p["s"] == "c").map(|p| step_name(st(&p["t"]))).filter(|t| !t.is_empty())
}

/// 입력창 위 한 줄이 방금 대화에 한 말과 같은가.
pub fn just_said(j: &Row) -> bool {
    j.json("notes").as_array().and_then(|n| n.last()).is_some_and(|n| n["ai"] == true)
}

/// 줄에서 기다리는 까닭은 일시 정지 기록과 별도로 관리한다.
pub fn queued(j: &Row, reason: &str) -> Option<String> {
    let why = reason.trim();
    if j.s("status") != "queued" || Hold::of(j).is_some() || why.is_empty() || why == crate::work::rest::SOON {
        return None;
    }
    if let Some(when) = why.strip_prefix("한도가 풀리면 시작 · ") {
        return Some(format!("지금은 AI 사용 한도가 차서 기다리고 있어요. {when} 한도가 풀리면 자동으로 시작할게요."));
    }
    Some(match why {
        crate::work::waits::SAME_THREAD | "먼저 할 일이 끝나면 시작" => "앞 일이 끝나면 이어서 시작할게요.".into(),
        "같은 프로젝트 코드를 고치는 중" => "다른 작업에서 같은 프로젝트를 고치고 있어요. 끝나면 이어서 시작할게요.".into(),
        "Claude 한도를 아끼려 차례 대기" => "Claude 사용 한도를 아끼려고 앞 일이 끝날 때까지 기다리고 있어요.".into(),
        _ => match why.strip_suffix("일이 끝나면 시작") {
            Some(which) => format!("{} 일이 끝나면 이어서 시작할게요.", clean_note(which)),
            None => format!("지금은 기다리고 있어요. {}", clean_note(why)),
        },
    })
}

/// 차례를 시작한 뒤 이어 한 말들(때, 글). asks 면 내 차례 카드가 떠 있어 오래 걸린다는 말은 하지 않는다.
pub fn along(s: &Store, j: &Row, from: f64, asks: bool) -> Vec<(f64, String)> {
    let mut out = if j.s("kind") == "project" && !j.b("followup") { missions(s, j, from) } else { steps(j, from) };
    out.retain(|(_, t)| !t.is_empty());
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out.dedup_by(|b, a| a.1 == b.1);
    out.drain(..out.len().saturating_sub(MOST));
    out.extend(stands(s, j));
    if !asks && j.s("status") == "running" && Hold::of(j).is_none() && !j.b("hold") {
        let began = plan_of(j).iter().find(|p| p["s"] == "c").map_or(0.0, |p| num(&p["started"]));
        let last = out.last().map_or(0.0, |x| x.0).max(from).max(j.f("started")).max(began);
        if last > 0.0 && (j.s("kind") != "project" || j.b("followup") || s.children(j.i("id")).iter().any(|k| k.s("status") == "running")) {
            out.extend(still(j, last, now()));
        }
    }
    out
}

/// 단계마다 AI 가 한 말. 말없이 넘어간 단계는 넘어갔다고 알린다.
fn steps(j: &Row, from: f64) -> Vec<(f64, String)> {
    let plan = plan_of(j);
    let at = base(&plan);
    let notes = j.json("notes");
    let said: Vec<(f64, i64, String)> = notes
        .as_array()
        .into_iter()
        .flatten()
        .filter(|n| n["ai"] == true && num(&n["at"]) >= from - 1.0)
        .map(|n| (num(&n["at"]), n["step"].as_i64().unwrap_or(-1), plain(&clean_note(st(&n["t"])), None)))
        .filter(|(_, _, t)| !t.is_empty())
        .collect();
    let mut out: Vec<(f64, String)> = vec![];
    let mut seen = None;
    for (i, (t, step, text)) in said.iter().enumerate() {
        if seen != Some(*step) || i + 1 == said.len() || out.last().is_none_or(|l| t - l.0 >= APART) {
            out.push((*t, text.clone()));
        }
        seen = Some(*step);
    }
    for (i, p) in plan.iter().enumerate().skip(at + 1) {
        let started = num(&p["started"]);
        let before = &plan[i - 1];
        if started <= 0.0 || started < from || before["s"] != "d" || said.iter().any(|x| x.1 == i as i64) {
            continue;
        }
        out.push((started, format!("‘{}’ 마쳤어요. 이제 ‘{}’ 시작해요.", step_name(st(&before["t"])), step_name(st(&p["t"])))));
    }
    out
}

/// 나눠 맡긴 일: 하는 중인 미션이 한 말과 끝난 미션.
fn missions(s: &Store, j: &Row, from: f64) -> Vec<(f64, String)> {
    let kids: Vec<Row> = s.children(j.i("id")).into_iter().filter(|k| !["review", "quick"].contains(&k.s("kind"))).collect();
    let mut ended: Vec<&Row> = kids.iter().filter(|k| k.s("status") == "done").collect();
    ended.sort_by(|a, b| a.f("finished").total_cmp(&b.f("finished")));
    let mut out: Vec<(f64, String)> =
        ended.iter().enumerate().map(|(n, k)| (k.f("finished"), format!("‘{}’ 마쳤어요. {}개 중 {}개 끝났어요.", title(k), kids.len(), n + 1))).collect();
    out.extend(kids.iter().filter(|k| k.s("status") == "running").flat_map(|k| steps(k, from)));
    out
}

/// 한도, 인터넷, 로그인 때문에 선 까닭. 내가 멈춘 것과 내 차례 카드가 말하는 것은 뺀다.
fn stands(s: &Store, j: &Row) -> Option<(f64, String)> {
    let of = |j: &Row| {
        let h = Hold::of(j).filter(|h| !h.why.yours() && h.why != Why::User)?;
        Some((h.at, hold::why(j)?))
    };
    if j.s("kind") != "project" {
        return of(j);
    }
    let open: Vec<Row> = s.children(j.i("id")).into_iter().filter(|k| ["queued", "running"].contains(&k.s("status"))).collect();
    if open.iter().any(|k| k.s("status") == "running") {
        None
    } else {
        open.iter().find_map(of)
    }
}

/// 오래 말이 없으면 경과 시간을 갱신한다. 실제로 진척됐는지는 추측하지 않는다.
fn still(j: &Row, last: f64, now: f64) -> Option<(f64, String)> {
    let n = ((now - last) / QUIET).floor();
    if n < 1.0 {
        return None;
    }
    let at = last + n * QUIET;
    let what = current(j).map_or_else(|| format!("‘{}’ 작업", title(j)), |name| format!("‘{name}’ 단계"));
    Some((at, format!("{what}에 대한 마지막 소식 이후 {}째 추가 보고가 없어요. 더 요청할 내용은 아래 답장칸에 적어 주세요.", spent(at - last))))
}

fn spent(sec: f64) -> String {
    match (sec / 60.0).round() as i64 {
        m if m < 60 => format!("{m}분"),
        m if m % 60 == 0 => format!("{}시간", m / 60),
        m => format!("{}시간 {}분", m / 60, m % 60),
    }
}

/// 이어 한 말들을 때에 맞춰 끼운다. 하는 중인 일의 진행 줄은 그 말들 뒤에 온다.
pub fn weave(items: Vec<Value>, mut tells: Vec<(f64, String)>) -> Vec<Value> {
    if tells.is_empty() {
        return items;
    }
    tells.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (live, mut out): (Vec<Value>, Vec<Value>) = items.into_iter().partition(|it| it["kind"] == "step" && it["s"] != "d");
    for (at, text) in tells {
        let i = out.iter().rposition(|it| num(&it["at"]) <= at).map_or(0, |i| i + 1);
        out.insert(i, word(text, at));
    }
    out.extend(live);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::memory_store;

    fn job(plan: Value, notes: Value) -> Row {
        let mut r = Row::default();
        for (k, v) in
            [("id", json!(1)), ("title", json!("숙소 찾기")), ("status", json!("running")), ("started", json!(100.0)), ("plan", plan), ("notes", notes)]
        {
            r.set(k, v);
        }
        r
    }

    #[test]
    fn a_new_job_says_what_it_heard_and_where_it_starts() {
        let s = memory_store();
        let mut j = job(json!([{"t": "후기 읽기", "s": "c"}, {"t": "표 만들기", "s": "w"}]), json!([]));
        let mut r = Round::default();
        r.i = 1;
        assert_eq!(hearing(&s, &j, &r).unwrap(), "‘숙소 찾기’ 맡았어요. ‘후기 읽기’부터 차례로 할게요.");
        remember(&s, 1, &json!("계단 없는 숙소로 이해했어요. 후기부터 읽어 볼게요."));
        assert_eq!(hearing(&s, &j, &r).unwrap(), "계단 없는 숙소로 이해했어요. 후기부터 읽어 볼게요.");
        r.i = 2;
        assert!(hearing(&s, &j, &r).is_none(), "plop 이 스스로 잇는 차례");
        r.mine = true;
        assert_eq!(hearing(&s, &j, &r).unwrap(), "앞 결과에 이어서 ‘후기 읽기’부터 차례로 할게요.");
        j.set("status", json!("planning"));
        r.i = 1;
        assert!(hearing(&s, &j, &r).unwrap().contains("정리하고 있어요"));
    }

    #[test]
    fn followup_replies_include_the_changes_without_project_or_internal_notes() {
        let s = memory_store();
        let mut r = Round::default();
        r.i = 2;
        r.mine = true;
        r.text = "장소를 강당으로 바꾸고 준비물에 필기구를 추가해 줘\n(프로젝트: 독서)\n\n[첨부]\n내부 자료".into();
        let mut j = job(json!([{"t":"바꿀 곳 찾기","s":"c","followup":1}]), json!([]));
        for status in ["running", "planning"] {
            j.set("status", json!(status));
            let reply = hearing(&s, &j, &r).unwrap();
            assert!(reply.contains("강당") && reply.contains("필기구") && !reply.contains("독서") && !reply.contains("자료"), "{reply}");
            if status == "running" {
                assert!(reply.contains("바꿀 곳 찾기"), "{reply}");
            }
        }
    }

    #[test]
    fn a_long_request_is_never_quoted_in_part() {
        let s = memory_store();
        let mut j = job(json!([{"t":"바꿀 곳 찾기","s":"c","followup":1}]), json!([]));
        let mut r = Round::default();
        r.mine = true;
        // 지우라는 부탁의 말투가 무엇이든 한쪽만 옮긴 대꾸가 나오면 안 된다
        for drop in ["삭제하고", "지워 주시고", "이제 안 보였으면 하고", "걷어내 주시되", "필요 없을 것 같으니 정리해 주시고"]
        {
            let words = format!("[초대장 수정]\n초대장을 처음 받는 분들이 날짜와 모임 장소를 한눈에 알 수 있도록 아래에 두 번 들어간 안내 문장을 {drop} 처음 오시는 분들도 쉽게 찾아올 수 있도록 길 안내 지도를 추가해 줘");
            j.set("raw", json!(words));
            r.text = format!("{words}\n(프로젝트: 독서)\n\n[첨부]\n비공개 내용");
            for (i, status) in [(1, "running"), (2, "planning"), (2, "queued"), (2, "running")] {
                r.i = i;
                j.set("status", json!(status));
                let reply = hearing(&s, &j, &r).unwrap();
                assert!(reply.starts_with("적어 주신 내용을 모두 "), "{reply}");
                assert!(["지도", "안내 문장", "비공개", "독서"].iter().all(|t| !reply.contains(t)), "{reply}");
                assert_eq!(reply.contains("바꿀 곳 찾기"), status != "planning", "{reply}");
            }
        }
        assert_eq!(request_text("[추가 수정] 장소를 바꿔 줘"), "장소를 바꿔 줘");
        assert_eq!(request_text("안내를 고쳐 줘\n\n[사용자가 @ 로 가리킨 것]\n- 비공개 내용"), "안내를 고쳐 줘");
    }

    #[test]
    fn a_written_reply_is_used_only_for_the_words_it_was_written_for() {
        let s = memory_store();
        let j = job(json!([{"t":"바꿀 곳 찾기","s":"c","followup":1}]), json!([]));
        let mut r = Round::default();
        (r.i, r.mine) = (2, true);
        r.text = "초대장 아래에 두 번 들어간 안내 문장은 지워 주시고, 준비물은 표로 바꿔 주시고, 처음 오시는 분들도 쉽게 찾아올 수 있도록 마지막 장에는 길 안내 지도를 하나 추가해 줘".into();
        let say = "겹친 안내 문장은 지우고 준비물은 표로 바꿀게요. 마지막 장에는 길 안내 지도를 넣을게요.";
        assert!(!remember_more(&s, 1, &r.text, "네"), "대꾸가 아닌 글");
        assert!(hearing(&s, &j, &r).unwrap().starts_with("적어 주신 내용을 모두 반영할게요."));
        assert!(remember_more(&s, 1, &r.text, say));
        assert_eq!(hearing(&s, &j, &r).unwrap(), say);
        // 쓰는 사이에 다른 말을 이어 했으면 앞말의 대꾸를 쓰지 않는다
        r.text = r.text.replace("표로", "그림으로");
        assert!(hearing(&s, &j, &r).unwrap().starts_with("적어 주신 내용을 모두 반영할게요."));
        r.text = "장소를 강당으로 바꿔 줘".into();
        assert!(hearing(&s, &j, &r).unwrap().starts_with("‘장소를 강당으로 바꿔 줘’ 요청을 반영할게요."));
    }

    #[test]
    fn followup_placeholder_is_never_read_back_as_the_next_action() {
        let s = memory_store();
        let mut j = job(json!([{"t":"초대장 쓰기","s":"d"}]), json!([]));
        let mut r = Round::default();
        r.i = 2;
        r.mine = true;
        r.text = "초대장 장소를 학교 강당으로 바꾸고 준비물에 필기구를 추가해 줘".into();
        j.set("plan", s.append_followup_plan(&j, &r.text, None, &[]));
        for status in ["queued", "running"] {
            j.set("status", json!(status));
            let reply = hearing(&s, &j, &r).unwrap();
            assert_eq!(reply.matches("강당").count(), 1, "{reply}");
            assert_eq!(reply.matches("필기구").count(), 1, "{reply}");
            assert!(!reply.contains('…') && reply.ends_with("먼저 확인할게요."), "{reply}");
        }
    }

    #[test]
    fn shared_view_acknowledges_once_with_or_without_a_stored_reply() {
        for by in ["", "default", "talk"] {
            let p = crate::testing::Plop::new();
            let s = p.store();
            let t = crate::threads::open(s, None, "숙소");
            let raw = "계단 없는 숙소 찾아 줘";
            let me = s.add_talk("me", raw, true, json!({}));
            crate::threads::attach(s, "talk", me, t);
            let j = s.add_job(crate::store::NewJob { title: "숙소 찾기".into(), raw: raw.into(), status: "running".into(), ..Default::default() });
            crate::threads::attach(s, "job", j, t);
            s.update_job(j, json!({"started": now(), "plan": [{"t": "후기 읽기", "s": "c", "started": now()}]}));
            let reply = "계단이 없는지 후기에서 먼저 살펴볼게요.";
            if !by.is_empty() {
                let text = if by == "talk" { reply } else { "바로 시작할게요." };
                let ack = s.add_talk("hub", text, true, json!({"moved": {"jobs": [j]}, "ack": {"by": by}}));
                crate::threads::attach(s, "talk", ack, t);
            }
            let page = p.call("GET", &format!("/threads/{t}?steps=3&cards=3"), Value::Null).unwrap();
            let items = page["items"].as_array().unwrap();
            let answers: Vec<_> = items.iter().filter(|it| it["kind"] == "talk" && it["who"] != "me").collect();
            assert_eq!(answers.len(), 1, "{by} {items:?}");
            let text = st(&answers[0]["text"]);
            assert!(if by == "talk" { text == reply } else { text.contains("숙소 찾기") && text.contains("후기 읽기") }, "{by} {text}");
        }
    }

    #[test]
    fn one_shared_update_per_race_keeps_distinct_findings() {
        let p = crate::testing::Plop::new();
        let s = p.store();
        let t = crate::threads::open(s, None, "비교");
        for finding in ["계단이 있어요.", "경사로가 있어요."] {
            let j = s.add_job(crate::store::NewJob {
                title: "숙소 찾기".into(), raw: "숙소 찾아 줘".into(), status: "running".into(), ..Default::default()
            });
            crate::threads::attach(s, "job", j, t);
            s.set(&format!("race_of:{j}"), "r1");
            let note = |step: i64, text: &str| json!({"at": now(), "step":step, "t":text, "ai":true});
            s.update_job(j, json!({"started":now(), "notes":[note(0, "후기를 읽어요."), note(1, finding)]}));
        }
        let page = p.call("GET", &format!("/threads/{t}?steps=3&cards=3"), Value::Null).unwrap();
        for text in ["후기를 읽어요.", "계단이 있어요.", "경사로가 있어요."] {
            assert_eq!(page["items"].as_array().unwrap().iter().filter(|it| it["text"] == text).count(), 1, "{page}");
        }
    }

    #[test]
    fn each_step_tells_what_came_out() {
        let plan = json!([{"t": "찾기", "s": "d", "started": 100.0}, {"t": "읽기", "s": "d", "started": 200.0}, {"t": "쓰기", "s": "c", "started": 300.0}]);
        let note = |at: f64, step: i64, t: &str| json!({"at": at, "step": step, "t": t, "ai": true});
        let notes = json!([note(110.0, 0, "세 곳을 찾았어요."), note(130.0, 0, "하나 더 찾았어요."), {"at": 210.0, "step": 1, "t": "허용: 파일 읽기"}, note(305.0, 2, "표로 적고 있어요.")]);
        let said: Vec<String> = steps(&job(plan, notes), 100.0).into_iter().map(|x| x.1).collect();
        assert_eq!(said, ["세 곳을 찾았어요.", "표로 적고 있어요.", "‘찾기’ 마쳤어요. 이제 ‘읽기’ 시작해요."]);
    }

    #[test]
    fn a_choice_resumes_without_showing_instructions() {
        let plan = json!([{"t": "작업 중에 물었던 '어느 차로 예약할까요?'에 사용자가…", "followup": 1, "s": "w"}]);
        let mut j = job(plan, json!([]));
        j.set("status", json!("queued"));
        let mut r = Round::default();
        r.i = 2;
        r.mine = true;
        r.text = "작업 중에 물었던 '어느 차로 예약할까요?'에 사용자가 '첫 차'를 골랐어요.".into();
        let text = hearing(&memory_store(), &j, &r).unwrap();
        assert!(text.contains("답에 맞춰 이어 하기") && !text.contains("물었던"), "{text}");
        assert!(queued(&j, "Claude 한도를 아끼려 차례 대기").unwrap().contains("앞 일이 끝날 때까지"));
    }

    #[test]
    fn a_queue_limit_is_explained_until_work_starts() {
        let mut j = job(json!([]), json!([]));
        let why = "한도가 풀리면 시작 · 오후 3:50쯤";
        assert!(queued(&j, why).is_none());
        j.set("status", json!("queued"));
        assert!(queued(&j, crate::work::rest::SOON).is_none());
        let line = queued(&j, why).unwrap();
        assert!(line.contains("한도") && line.contains("오후 3:50쯤") && line.contains("자동으로"));
        assert_eq!(queued(&j, "같은 곳을 고치는 「초대장」 일이 끝나면 시작").unwrap(), "같은 곳을 고치는 「초대장」 일이 끝나면 이어서 시작할게요.");
    }

    #[test]
    fn a_long_silence_is_told() {
        let j = job(json!([{"t": "쓰기", "s": "c", "started": 100.0}]), json!([]));
        assert!(still(&j, 100.0, 279.0).is_none());
        let (at, text) = still(&j, 100.0, 1350.0).unwrap();
        assert!(at == 1180.0 && text.contains("18분"));
        let (_, text) = still(&j, 1_000.0, 1_180.0).unwrap();
        assert!(text.contains("‘쓰기’ 단계") && text.contains("3분째") && text.contains("답장칸"));
        assert!(!text.contains("18분") && !text.contains("시작 후"));
        assert_eq!((spent(3600.0).as_str(), spent(5000.0).as_str()), ("1시간", "1시간 23분"));
    }

    #[test]
    fn words_go_in_by_time_and_the_live_line_stays_last() {
        let items =
            vec![json!({"kind": "talk", "id": 1, "at": 10.0}), json!({"kind": "step", "s": "r", "at": 11.0}), json!({"kind": "talk", "id": 2, "at": 50.0})];
        let out = weave(items, vec![(60.0, "나".into()), (20.0, "가".into())]);
        let read: Vec<&str> = out.iter().map(|x| x["text"].as_str().unwrap_or(st(&x["kind"]))).collect();
        assert_eq!(read, ["talk", "가", "talk", "나", "step"]);
    }
}
