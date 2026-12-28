//! 완주를 화면에 보이는 것(server/finish.py 의 show·now·public·card): 단계 줄, 지금 하는 것 한 줄, 기준의 표와 누를 단추.
use super::book::{self, Book, Line};
use super::run::Run;
use super::table::{Claim, Do};
use crate::prelude::*;
use crate::result::words::{fit, techy, Level};
use crate::route::FINISH;
use crate::store::{plan_of, user_turn};
use crate::work::hold::{self, Hold, Why};
use crate::work::steps;
use std::path::PathBuf;

const DOING: [(&str, &str); 7] = [
    ("make", "만들고 있어요"),
    ("plan", "끝의 기준을 정하고 있어요"),
    ("look", "다른 AI 가 직접 해 보고 있어요"),
    ("fix", "안 되는 것을 고치고 있어요"),
    ("words", "새로 말씀하신 것을 하고 있어요"),
    ("polish", "조금 더 다듬고 있어요"),
    ("merge", "원본과 합치고 있어요"),
];
/// 단계 줄의 갈래(fin)와 글
const fn row_of(job: Do) -> (&'static str, &'static str) {
    match job {
        Do::Look => ("look", "다른 AI 가 직접 확인"),
        Do::Fix => ("fix", "고치고 다시 확인"),
        Do::Polish => ("fix", "조금 더 다듬고 확인"),
        Do::Merge => ("fix", "원본과 합치고 다시 확인"),
        _ => ("end", "마무리"),
    }
}

impl Run<'_> {
    /// 화면의 단계 줄. 만드는 동안은 보통 일과 같고, 그 뒤로 확인, 고치기, 마무리 줄이 하나씩 붙는다.
    pub fn show(&self, job: Do) {
        let s = &self.app.store;
        let _g = s.lock();
        let Some(j) = s.job(self.jid) else { return };
        let (turn, rounds) = (user_turn(&j), self.b.lock().t.rounds);
        let mut plan = plan_of(&j);
        let find = |plan: &[Value], kind: &str| plan.iter().position(|p| int(&p["followup"]) == turn && p["fin"] == kind);
        let any = ["look", "fix", "end"].iter().any(|k| find(&plan, k).is_some());
        if matches!(job, Do::Make | Do::Plan) || job == Do::Fix && !any {
            return; // 새로 하신 말씀을 하는 것은 만들기다
        }
        let (mut kind, text) = row_of(job);
        if kind == "look" && find(&plan, "fix").is_some() {
            kind = "fix"; // 고친 뒤 다시 보는 것까지 한 줄로
        }
        let at = find(&plan, kind).unwrap_or_else(|| {
            let mut row = json!({"t": text, "who": if kind == "look" { "다른 AI".into() } else { self.c.pick.label.clone() }, "s": "w", "fin": kind});
            if turn > 0 {
                row["followup"] = json!(turn);
            }
            let at = find(&plan, "end").unwrap_or(plan.len());
            plan.insert(at, row);
            at
        });
        if row_of(job).0 == "fix" {
            let nth = if job == Do::Fix && rounds > 1 { format!(" · {rounds}번째") } else { String::new() };
            plan[at]["t"] = json!(format!("{text}{nth}"));
        }
        steps::stand(&mut plan, at);
        let step = if job == Do::Look || kind == "end" { 3 } else { 2 };
        s.update_job(self.jid, json!({"plan": plan, "step": step}));
    }
}

/// 완주가 지금 하는 것 한 줄. 일의 줄(jobs.finish)만 보고 적으므로 목록에서도 쓴다. 완주가 아니면 None.
pub fn now_line(j: &Row) -> Option<&'static str> {
    if j.s("effort") != FINISH || !j.b("finish") {
        return None;
    }
    if j.s("status") == "queued" {
        return Some("차례를 기다려요");
    }
    let doing = j.json("finish")["do"].as_str().and_then(|d| DOING.iter().find(|x| x.0 == d));
    Some(doing.map_or("마무리하고 있어요", |x| x.1))
}

/// 지금 모습: working, paused, rest, you(사용자가 풀어 줄 것), done, left, stuck, enough
fn state_of(b: &Book, j: &Row) -> &'static str {
    match (b.t.end.as_deref(), Hold::of(j).map(|h| h.why)) {
        (Some("finish"), _) => "done",
        (Some("left"), _) => {
            if b.yours().is_empty() {
                "done"
            } else {
                "left"
            }
        }
        (Some("stuck"), _) => "stuck",
        (Some(_), _) => "enough",
        _ if !live(j) => "enough",
        (_, None) => "working",
        (_, Some(Why::User)) => "paused",
        (_, Some(w)) if w.yours() || matches!(w, Why::Login | Why::Disk) => "you",
        _ => "rest",
    }
}

fn live(j: &Row) -> bool {
    ["queued", "running"].contains(&j.s("status"))
}

/// 몇 개나 됐나.
fn sum(state: &str, all: usize, ok: usize) -> String {
    match state {
        "done" => format!("완주 · {all}개 모두 통과"),
        "left" => format!("{all}개 중 {ok}개 통과 · {}개는 직접 봐 주세요", all - ok),
        "enough" => format!("{all}개 중 {ok}개까지 통과하고 마쳤어요"),
        _ => format!("{all}개 중 {ok}개 통과"),
    }
}

/// 화면이 읽는 것: 지금 모습(state)과 한 줄(say), 몇 개나 됐나(sum), 기준의 표(rows), 누를 수 있는 것(acts). 완주로 한 적이 없으면 None.
pub fn public(app: &A, j: &Row) -> Option<Value> {
    let kept = book::kept(app, j.i("id"))?;
    let b = kept.lock();
    let state = state_of(&b, j);
    let doing = b.t.step.as_ref().map(|s| s.job).filter(|_| state == "working");
    let busy: Vec<&str> = match doing {
        Some(Do::Look) => b.arg.as_array().into_iter().flatten().map(st).collect(),
        Some(Do::Fix) => b.fixing(),
        _ => vec![],
    };
    let rows: Vec<Value> = b.rows().iter().map(|r| row(&b, r, doing.filter(|_| busy.contains(&r.key)))).collect();
    let (ok, all) = b.tally();
    let sum = if b.why.is_empty() { String::new() } else { sum(state, all, ok) };
    let say = hold::why(j).or_else(|| now_line(j).filter(|_| state == "working").map(String::from)).unwrap_or_else(|| sum.clone());
    let acts = acts(&b, j, state);
    Some(
        json!({"id": b.jid, "state": state, "say": say, "sum": sum, "ok": ok, "all": all, "round": b.t.rounds, "ver": b.t.ver, "rows": rows, "acts": acts, "until": b.until}),
    )
}

/// 기준 한 줄. busy 는 지금 이 기준을 하고 있는 단계.
fn row(b: &Book, r: &Line<'_>, busy: Option<Do>) -> Value {
    let got = b.why.get(r.key).cloned().unwrap_or_default();
    let mark = match r.crit.claim {
        Some(Claim::Pass) => "pass",
        Some(Claim::Fail) => "fail",
        Some(Claim::Human) => "human",
        None => "unknown",
    };
    let note = match (mark, busy) {
        ("pass", _) => "",
        (_, Some(Do::Look)) => "확인하는 중",
        (_, Some(_)) if b.unheard(&[r.key]) => "하는 중",
        (_, Some(_)) => "고치는 중",
        ("fail", _) => "안 됨",
        ("human", _) => "직접 보실 것",
        _ if b.t.end.is_some() => "확인 못 함",
        _ => "",
    };
    let text = if r.key == "0" { "하신 말씀 그대로".into() } else { head(&one_line(r.text), 300) };
    let shot = if pic(&got.shot).is_some() { format!("/jobs/{}/finish/shot/{}", b.jid, r.no) } else { String::new() };
    json!({"n": r.no, "text": text, "mark": mark, "note": note, "how": read(&got.how, Level::now()), "by": got.who, "shot": shot})
}

/// 해 본 것을 사람이 읽을 글로. 끝의 괄호에는 다음 AI 가 따라 할 명령과 위치가 들어(prompts/finish.md 의 look) 쉬운 말로 볼 때는 뺀다.
fn read(how: &str, level: Level) -> String {
    let all = one_line(how);
    let mut deep = 0;
    let open = all.trim_end_matches(['.', ' ']).char_indices().rev().find(|(_, c)| {
        deep += i32::from(*c == ')') - i32::from(*c == '(');
        deep <= 0
    });
    let told = match open {
        Some((at, '(')) if at > 0 && level == Level::Easy && techy(&all[at..], "") => all[..at].trim_end(),
        _ => &all,
    };
    fit(&level.line(told), 400)
}

fn acts(b: &Book, j: &Row, state: &str) -> Vec<Value> {
    if state == "left" {
        return vec![hold::act(j, "fine", "직접 봤어요, 잘 돼요", "finish", json!({"act": "fine"}))];
    }
    let on = live(j) && b.t.end.is_none();
    let mut out = match Hold::of(j) {
        _ if !on => vec![],
        Some(_) => hold::line(j, vec![]).and_then(|l| l["acts"].as_array().cloned()).unwrap_or_default(),
        None => vec![hold::act(j, "pause", "멈추기", "pause", json!({}))],
    };
    out.extend(end_now(b, j));
    out
}

/// 나온 결과가 있으면 거기서 마치는 단추.
fn end_now(b: &Book, j: &Row) -> Option<Value> {
    (live(j) && b.t.ver > 0 && b.t.end.is_none()).then(|| hold::act(j, "enough", "지금 결과로 마치기", "finish", json!({"act": "enough"})))
}

/// 멈춰 있는 일의 줄에 함께 둘 단추(hold::line 의 rest).
pub fn beside(app: &A, j: &Row) -> Vec<Value> {
    let Some(b) = book::kept(app, j.i("id")).filter(|_| j.s("effort") == FINISH) else { return vec![] };
    let b = b.lock();
    end_now(&b, j).into_iter().collect()
}

/// 결과 카드에 붙는 것. 완주가 아니면 None. 멈춘 까닭은 카드의 다른 줄이 말하므로 여기는 몇 개나 됐는지만 적는다.
pub fn card(app: &A, j: &Row) -> Option<Value> {
    now_line(j)?;
    let got = public(app, j)?;
    let sum = st(&got["sum"]);
    let (say, more) = match st(&got["state"]) {
        "working" => (st(&got["say"]), sum),
        _ if sum.is_empty() => ("아직 확인하기 전이에요", ""),
        _ => (sum, ""),
    };
    Some(json!({"state": got["state"], "ok": got["ok"], "all": got["all"], "rows": got["rows"], "acts": got["acts"], "say": say, "sum": more}))
}

/// 확인하며 찍어 담아 둔 사진. 치웠으면 None.
fn pic(shot: &str) -> Option<PathBuf> {
    Some(PathBuf::from(shot)).filter(|p| !shot.is_empty() && p.is_file())
}

/// n 번째 기준의 사진.
pub fn shot(app: &A, jid: i64, n: usize) -> Option<PathBuf> {
    let b = book::kept(app, jid)?;
    let b = b.lock();
    let seen = b.numbers().get(&n).and_then(|k| b.why.get(k))?;
    pic(&seen.shot)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_tried_reads_without_marks_or_places() {
        let how = "빈칸으로 눌러 보니 `안내 글`이 나와요 (node t.mjs, [1-빈칸.png](file:///var/folders/x/T/1-빈칸.png), `add(\"가\", 0)`).";
        assert_eq!(read(how, Level::Easy), "빈칸으로 눌러 보니 안내 글이 나와요");
        assert_eq!(read(how, Level::Mid), "빈칸으로 눌러 보니 안내 글이 나와요 (node t.mjs, 1-빈칸.png, add(\"가\", 0)).");
        for fine in ["볼 수 없어요 (로그인이 필요해요)", "3만 원부터 무료예요 (29,999 → 32,999)", "(직접 보고 좋다고 하셨어요)", ""]
        {
            assert_eq!(read(fine, Level::Easy), fine);
        }
    }

    #[test]
    fn everything_shown_reads_in_english() {
        let steps = [Do::Look, Do::Fix, Do::Polish, Do::Merge, Do::Finish].map(|d| row_of(d).1);
        let nth = [Do::Fix].map(|d| format!("{} · 3번째", row_of(d).1));
        let sums = ["done", "left", "enough", "working"].map(|s| sum(s, 5, 3));
        let marks = ["확인하는 중", "하는 중", "고치는 중", "안 됨", "직접 보실 것", "확인 못 함", "하신 말씀 그대로", "직접 봤어요, 잘 돼요"];
        let rest = ["차례를 기다려요", "마무리하고 있어요", "멈추기", "지금 결과로 마치기", "아직 확인하기 전이에요", "다른 AI"];
        let news = [
            "Claude가 기준 3개를 직접 해 봤어요: 3개 통과.",
            "Claude · Gemini가 기준 3개를 직접 해 봤어요: 1개 통과, 2개는 고쳐요.",
            "Claude · Gemini가 기준 3개를 직접 해 봤어요: 2개 통과, 1개는 판정이 갈려 한 번 더 봐요.",
            "세 시간 넘게 하고 있어요. 기준 5개 가운데 3개가 통과했어요. 지금 결과로 마칠 수도 있어요.",
            "앞선 판으로 되돌리지 못한 것이 있어요: main.js",
            "화면을 고쳤는데 전후 사진이 없어서 찍게 했어요.",
            "지금까지 나온 가장 좋은 결과로 마쳐요.",
            "이미 끝맺고 있어요.",
            "아직 나온 결과가 없어요.",
            "직접 보고 좋다고 하셨어요",
            pc!("PC 에서 Claude 로그인이 필요해요"),
            pc!("PC 의 저장 공간을 비워 주세요"),
        ];
        let told = DOING.iter().map(|d| d.1).chain(steps).chain(marks).chain(rest).chain(news).map(String::from).chain(nth).chain(sums);
        assert_eq!(crate::testing::without_english(told), [""; 0]);
    }
}
