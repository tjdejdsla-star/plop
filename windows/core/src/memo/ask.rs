//! 꺼내 묻기(server/memo.py why_not·calm·surface·need_of): 담아 둔 것 가운데 지금 해 볼 만한 하나를 스레드로 꺼내 여쭤본다.
//! 쓸 곳이 분명하고, 작고 되돌릴 수 있고, 충분히 알맞고, 때가 되었을 때만. 하루에 하나, 바쁘거나 조용한 시간에는 묻지 않는다.
use super::table::{self, State, LIVE};
use super::{desk, thought};
use crate::prelude::*;
use crate::{notice, rules, threads};

const DAY: f64 = 86400.0;
/// "나중에" 뒤 적어도 이만큼은 다시 묻지 않는다(그 뒤에도 사정이 바뀌어야)
const LATER: f64 = 3.0 * DAY;
/// 적힌 날짜가 이 날수 안에 있으면 가깝다
const NEAR: i64 = 3;
const TUNE: &str = "memo_tune";
const OUT: &str = "memo_out";
const ASK: &str = "저장한 메모를 지금 해 볼까요?";

/// 이 메모의 한 걸음을 누가 할까. mine 은 몸으로 하는 일이라 AI 에게 맡기지 않고 알림으로 건다.
pub fn who(m: &Row) -> &'static str {
    let think = m.json("think");
    let step = Some(st(&think["step"])).filter(|t| !t.is_empty()).unwrap_or(m.s("apply_plan"));
    let install = think["needs"].as_array().is_some_and(|n| n.iter().any(|x| x == "install"));
    if !install && rules::hands_only(step) {
        "mine"
    } else {
        "ask"
    }
}

// ---------------------------------------------------------------- 사정
/// 그 프로젝트의 스레드가 마지막으로 움직인 때와 새로 생긴 때. 메모를 꺼내며 연 스레드는 빼고 본다.
pub fn moved(s: &Store, project: &str) -> (f64, f64) {
    if project.is_empty() {
        return (0.0, 0.0);
    }
    let sql = "SELECT MAX(updated) u, MAX(created) c FROM threads WHERE project=? AND state!='hidden' AND id NOT IN (SELECT out_thread FROM memos WHERE out_thread IS NOT NULL)";
    s.one(sql, [project]).map_or((0.0, 0.0), |r| (r.f("u"), r.f("c")))
}

/// 메모를 둘러싼 지금 사정.
pub struct Case {
    moved: f64,
    made: f64,
    /// 같은 얘기로 묶인 메모 수
    group: i64,
    /// 적힌 날짜가 가깝다
    pub near: bool,
}

impl Case {
    pub fn of(s: &Store, m: &Row) -> Case {
        let think = m.json("think");
        let (moved, made) = moved(s, st(&think["project"]));
        let group = m.os("grp").filter(|g| !g.is_empty()).map_or(0, |g| s.n(&format!("SELECT COUNT(*) FROM memos WHERE grp=? AND {LIVE}"), [g]));
        let today = midnight(now());
        let near = (0..=NEAR).any(|n| day(today + n as f64 * DAY + DAY / 2.0) == st(&think["date"]));
        Case { moved, made, group, near }
    }

    /// 나중에 견줄 표시.
    pub fn sign(&self) -> Value {
        json!({"grp_n": self.group, "date_hit": self.near})
    }

    /// 왜 지금인가.
    fn when(&self, recent: f64) -> Option<String> {
        match () {
            _ if self.near => Some("날짜가 가까워요".into()),
            _ if self.group >= 3 => Some(format!("같은 얘기가 {}번째예요", self.group)),
            _ if now() - self.moved <= recent => Some("관련 스레드에 최근 활동이 있어요".into()),
            _ => None,
        }
    }

    /// '나중에'를 고른 뒤로 사정이 바뀌었나.
    fn turned(&self, since: f64, sign: &Value) -> bool {
        (self.group >= 3 && self.group > int(&sign["grp_n"])) || (self.near && sign["date_hit"] != true) || (self.made > since && now() - since > LATER)
    }
}

/// 이 메모를 지금 꺼낼 만하면 까닭 한 줄.
fn ready(s: &Store, m: &Row) -> Option<String> {
    let (c, think) = (desk::conf(), m.json("think"));
    let has = |k: &str| truthy(&think[k]);
    let thought_over = State::of(m) == State::Kept && m.i("ponder_n") > 0 && !has("old") && think["read"] != "none";
    let rested = now() - m.f("created") >= c.rest_hours * 3600.0;
    if !thought_over || !rested || !has("project") {
        return None;
    }
    let small = has("small") && has("safe") && !has("needs") && has("step") && has("ask") && !thought::risky(st(&think["step"]));
    if !small || int(&think["fit"]) < c.fit + strict(s) {
        return None;
    }
    let case = Case::of(s, m);
    if now() - case.moved > c.live_days * DAY {
        return None;
    }
    let when = case.when(c.move_hours * 3600.0)?;
    (!m.b("later_at") || case.turned(m.f("later_at"), &m.json("later_sig"))).then_some(when)
}

/// 지금은 묻지 않는 까닭. 물어도 되면 None.
pub fn calm(s: &Store) -> Option<&'static str> {
    let c = desk::conf();
    let out = s.get(OUT);
    match () {
        _ if s.n("SELECT COUNT(*) FROM memos WHERE state='out'", []) > 0 => Some("이미 확인을 요청한 메모가 있어요"),
        _ if st(&out["day"]) == today() && int(&out["n"]) >= c.out_per_day => Some("오늘은 이미 하나를 꺼냈어요"),
        _ if notice::quiet_at(now()) => Some("조용한 시간이에요"),
        _ if threads::inbox::brief(s).count as i64 > c.max_turns => Some("'내 차례'에 확인할 항목이 많아요"),
        _ => None,
    }
}

/// 얼마나 까다롭게 고를까. 미루실수록 덜 꺼내고, 골라 주실수록 더 꺼낸다.
pub fn strict(s: &Store) -> i64 {
    int(&s.get(TUNE)["strict"])
}

pub fn tune(s: &Store, by: i64) {
    let _one = s.lock();
    s.set(TUNE, json!({"strict": (strict(s) + by).clamp(-10, 20), "at": now()}));
}

// ---------------------------------------------------------------- 꺼내기
/// 꺼낼 만한 것이 있으면 하나를 꺼낸다.
pub fn try_out(app: &A) {
    if calm(&app.store).is_none() {
        if let Some((m, when)) = pick(&app.store) {
            surface(app, &m, &when);
        }
    }
}

/// 지금 꺼낼 만한 것 가운데 가장 알맞은 하나와 그 까닭.
pub(super) fn pick(s: &Store) -> Option<(Row, String)> {
    let rows = s.q("SELECT * FROM memos WHERE IFNULL(state,'kept')='kept' AND IFNULL(ponder_n,0)>0 ORDER BY updated DESC LIMIT 200", []);
    let fit = |m: &Row| int(&m.json("think")["fit"]);
    rows.into_iter().filter_map(|m| ready(s, &m).map(|w| (m, w))).min_by_key(|(m, _)| -fit(m))
}

/// 닿는 프로젝트에 스레드를 열고 내 차례 카드로 올린다 → 그 스레드.
pub(super) fn surface(app: &A, m: &Row, when: &str) -> i64 {
    let (s, id, mut think) = (&app.store, m.i("id"), m.json("think"));
    let or = |a: &str, b: &str| if a.is_empty() { b.to_string() } else { a.to_string() };
    let title = head(&or(m.s("title"), &or(st(&think["topic"]), "저장한 메모")), 40);
    let ask = or(st(&think["ask"]), ASK);
    let thread = threads::open(s, think["project"].as_str(), &title);
    think["out_why"] = json!(head(&or(st(&think["why"]), when), 200));
    table::set(s, id, json!({"state": "out", "out_at": now(), "out_thread": thread, "think": think.to_string(), "fresh": 0, "updated": now()}));
    table::log(s, id, "확인을 요청했어요.");
    let out = s.get(OUT);
    let n = if st(&out["day"]) == today() { int(&out["n"]) } else { 0 };
    s.set(OUT, json!({"day": today(), "n": n + 1}));
    let line = s.add_talk("hub", &format!("저장한 메모에서 꺼냈어요. {ask}"), true, json!({"memo": {"id": id}}));
    threads::attach(s, "talk", line, thread);
    threads::inbox::add_news(s, thread);
    s.notify("turn", &title, &ask, json!({"level": 1, "open": format!("thread:{thread}"), "nid": format!("memo-{id}"), "thread": thread, "flow": true}));
    threads::touched(app);
    thread
}

/// 꺼내며 연 스레드에 맡긴 일이 없으면 거둔다(목록에 빈 스레드가 남지 않게).
pub fn hide_thread(s: &Store, thread: Option<i64>) {
    let Some(t) = thread else { return };
    if s.n("SELECT COUNT(*) FROM thread_items WHERE thread=? AND kind='job'", [t]) == 0 {
        s.x("UPDATE threads SET state='hidden' WHERE id=?", [t]);
    }
}

// ---------------------------------------------------------------- 스레드가 묻는 것
/// 꺼내 여쭤보는 중인 스레드들. 메모 조각이 없는 저장소에서는 빈 목록.
pub fn threads_out(s: &Store) -> Vec<i64> {
    let rows = s.try_q("SELECT out_thread FROM memos WHERE state='out' AND out_thread IS NOT NULL", []).unwrap_or_default();
    rows.iter().map(|r| r.i("out_thread")).collect()
}

/// 그 스레드에서 답을 기다리는 메모의 카드.
pub fn need(s: &Store, thread: i64) -> Option<Value> {
    let m = s.try_q("SELECT * FROM memos WHERE state='out' AND out_thread=? ORDER BY id DESC LIMIT 1", [thread]).ok()?.pop()?;
    let (id, think) = (m.i("id"), m.json("think"));
    let text = |k: &str| st(&think[k]);
    let act = |key: &str, label: &str, to: &str| {
        let (path, body) = if to.is_empty() { ("later", json!({})) } else { ("apply", json!({"to": to})) };
        json!({"id": key, "label": label, "call": {"path": format!("/memos/{id}/{path}"), "body": body}})
    };
    let later = act("later", "나중에", "");
    let acts = if who(&m) == "mine" {
        vec![act("apply", "내일 알려 주기", "remind"), later]
    } else {
        let name = if text("act").is_empty() { "지금 하기" } else { text("act") };
        let mut remind = act("remind", "내일 알려 주기", "remind");
        remind["place"] = json!("more");
        vec![act("apply", name, "task"), later, remind]
    };
    let ask = if text("ask").is_empty() { ASK } else { text("ask") };
    let why = [text("out_why"), text("why"), ask].into_iter().find(|t| !t.is_empty()).unwrap_or(ask);
    let note = [text("where"), text("cost")].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" · ");
    Some(
        json!({"kind": "memo", "text": ask, "sub": why, "acts": acts, "ref": format!("memo:{id}"), "step": "해 볼지 고르기", "memo": id, "note": head(&note, 120)}),
    )
}
