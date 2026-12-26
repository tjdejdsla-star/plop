//! 끝난 일의 기록에서 견줄 값을 읽는다: 못 한 것, 다시 한 일, 실패한 명령, 쓴 양.
use super::weigh::{mid, Side};
use super::Goal;
use crate::prelude::*;
use crate::route::need::KINDS;
use crate::threads::text::rx;
use std::collections::{BTreeMap, BTreeSet, HashMap};

const DAY: f64 = 86400.0;
/// 사람이 시킨 일. 검토나 나누기처럼 plop 이 덧붙인 것은 세지 않는다
const ASKED: &str = "(kind IS NULL OR kind IN ('','mission'))";
/// 이만큼은 있어야 그 종류의 버릇을 말할 수 있다
const ENOUGH: usize = 8;

rx!(UNMET, r"(?m)^\s*못 한 것\s*[:：]\s*(\S.*)$");
// 이런 일은 숫자만 세고 글은 밖으로 싣지 않는다
rx!(PRIVATE, r"(?i)학생|세특|생기부|생활기록|학교|교무|학번|담임|상담|가정통신|환자|진료");
rx!(DIGITS, r"\d+");

/// 설정 evolve.hide 는 이 컴퓨터에서만 가릴 말을 보탠다.
fn private(text: &str) -> bool {
    let (conf, low) = (conf::get(), text.to_lowercase());
    PRIVATE.is_match(text) || conf["evolve"]["hide"].as_array().into_iter().flatten().any(|w| !st(w).is_empty() && low.contains(&st(w).to_lowercase()))
}

/// 일 하나에서 읽은 값.
#[derive(Default)]
pub struct Case {
    engine: String,
    unmet: Option<String>,
    redo: bool,
    /// 명령 기록이 없으면 None
    fail: Option<f64>,
    /// 같은 AI 의 가운데 값에 견준 쓴 양
    used: Option<f64>,
}

fn unmet(result: &str) -> Option<String> {
    UNMET.captures_iter(result).map(|c| c[1].trim().to_string()).find(|t| !t.starts_with('없'))
}

fn list(ids: &[i64]) -> String {
    ids.iter().map(i64::to_string).collect::<Vec<_>>().join(",")
}

/// 끝난 지 하루 지난 일만 센다(다시 시킴은 나중에 온다). sign 이 있으면 그 글이 든 실패만 센다. 모두 세면 한 가지를 고친 티가 묻힌다.
pub fn measure(s: &Store, ids: &[i64], sign: &str) -> HashMap<i64, Case> {
    let (ids, mut out) = (list(ids), HashMap::<i64, Case>::new());
    for r in s.q(&format!("SELECT id, engine, status, result_text FROM jobs WHERE id IN ({ids}) AND status IN ('done','failed') AND finished<?"), [now() - DAY])
    {
        let case = Case { engine: r.s("engine").into(), unmet: unmet(r.s("result_text")), redo: r.s("status") == "failed", ..Default::default() };
        out.insert(r.i("id"), case);
    }
    let mut give = |sql: &str, sign: &[&str], put: &dyn Fn(&mut Case, f64)| {
        for r in s.q(sql, rusqlite::params_from_iter(sign)) {
            out.get_mut(&r.i("job_id")).into_iter().for_each(|c| put(c, r.f("n")));
        }
    };
    give(&format!("SELECT DISTINCT job_id, 1 n FROM marks WHERE what IN ('redo','fix','failed','down') AND job_id IN ({ids})"), &[], &|c, _| c.redo = true);
    let failed = format!("SELECT job_id, SUM(ok=0 AND instr(IFNULL(result,''),?)>0) n FROM tool_calls WHERE job_id IN ({ids}) GROUP BY job_id");
    give(&failed, &[sign], &|c, n| c.fail = Some(n));
    // 토큰은 값의 비율(새로 읽기 1, 쓰기 5, 다시 읽기 0.1)로 더한다
    let used =
        format!("SELECT job_id, SUM(input_tokens+5.0*output_tokens+0.1*cache_read+1.25*cache_write) n FROM runs WHERE job_id IN ({ids}) GROUP BY job_id");
    give(&used, &[], &|c, n| c.used = Some(n).filter(|n| *n > 0.0));
    level(&mut out);
    out
}

/// AI 마다 세는 법이 달라 그 AI 의 가운데 값으로 나눈다.
fn level(out: &mut HashMap<i64, Case>) {
    let mut by = HashMap::<String, Vec<f64>>::new();
    out.values().for_each(|c| by.entry(c.engine.clone()).or_default().extend(c.used));
    for c in out.values_mut() {
        c.used = c.used.zip(mid(Goal::Use, &by[&c.engine])).map(|(n, mid)| n / mid);
    }
}

pub fn side(cases: &HashMap<i64, Case>, ids: &[i64]) -> Side {
    let rows: Vec<&Case> = ids.iter().filter_map(|i| cases.get(i)).collect();
    let of = |goal: Goal| {
        let one = |c: &&Case| match goal {
            Goal::Unmet => Some(c.unmet.is_some() as i64 as f64),
            Goal::Redo => Some(c.redo as i64 as f64),
            Goal::Fail => c.fail,
            Goal::Use => c.used,
        };
        (goal, rows.iter().filter_map(one).collect())
    };
    Goal::ALL.into_iter().map(of).collect()
}

fn ids(rows: Vec<Row>) -> Vec<i64> {
    rows.iter().map(|r| r.i("id")).collect()
}

/// 그때 앞에 끝난 같은 종류의 일들 / 그 뒤에 시작한 일들.
pub fn before(s: &Store, need: &str, at: f64) -> Vec<i64> {
    ids(s.q(&format!("SELECT id FROM jobs WHERE need=? AND status='done' AND finished<? AND {ASKED} ORDER BY id DESC LIMIT 40"), (need, at)))
}

pub fn since(s: &Store, need: &str, at: f64) -> Vec<i64> {
    ids(s.q(&format!("SELECT id FROM jobs WHERE need=? AND started>? AND {ASKED}"), (need, at)))
}

/// 그 종류의 일 몇 개에서 이 오류가 났나.
pub fn seen(s: &Store, need: &str, sign: &str) -> i64 {
    let sql = "SELECT COUNT(DISTINCT t.job_id) n FROM tool_calls t JOIN jobs j ON j.id=t.job_id WHERE t.ok=0 AND j.need=? AND instr(t.result,?)>0";
    s.n(sql, (need, sign))
}

/// 바꿔 볼 것을 고르는 AI 에게 줄 재료: 지난 4주의 일 종류마다 되풀이된 헛수고.
pub fn facts(s: &Store) -> Vec<Value> {
    let sql = format!("SELECT id, need, topic, title, raw, result_text, report FROM jobs WHERE created>? AND status='done' AND need IS NOT NULL AND {ASKED}");
    let rows = s.q(&sql, [now() - 28.0 * DAY]);
    let cases = measure(s, &rows.iter().map(|r| r.i("id")).collect::<Vec<_>>(), "");
    let of = |need: &&str| {
        let mine: Vec<&Row> = rows.iter().filter(|r| r.s("need") == *need && cases.contains_key(&r.i("id"))).collect();
        (mine.len() >= ENOUGH).then(|| kind(s, need, &mine, &cases))
    };
    KINDS.iter().filter_map(of).collect()
}

fn kind(s: &Store, need: &str, mine: &[&Row], cases: &HashMap<i64, Case>) -> Value {
    let arm = side(cases, &mine.iter().map(|r| r.i("id")).collect::<Vec<_>>());
    let show: Vec<&&Row> = mine.iter().filter(|r| !["topic", "title", "raw", "result_text"].iter().any(|k| private(r.s(k)))).collect();
    let unmet: Vec<String> = show.iter().filter_map(|r| cases[&r.i("id")].unmet.as_ref()).map(|t| head(&one_line(t), 160)).collect();
    let judged = |r: &&&Row| Some(r.json("report")["judge"].clone()).filter(|v| v["kind"] == "better").map(|v| head(&one_line(st(&v["text"])), 120));
    let better: Vec<String> = show.iter().filter_map(judged).collect();
    let mean = |g: Goal| mid(g, &arm[&g]).map(|n| (n * 100.0).round() / 100.0);
    json!({"need": need, "jobs": mine.len(), "unmet": mean(Goal::Unmet), "redo": mean(Goal::Redo), "fail": mean(Goal::Fail),
        "unmet_lines": unmet[unmet.len().saturating_sub(12)..], "better": better[better.len().saturating_sub(5)..],
        "errors": errors(s, &show.iter().map(|r| r.i("id")).collect::<Vec<_>>())})
}

/// 두 일 넘게 되풀이된 오류, 많은 것부터.
fn errors(s: &Store, jobs: &[i64]) -> Vec<String> {
    let mut by = BTreeMap::<String, BTreeSet<i64>>::new();
    for r in s.q(&format!("SELECT job_id, tool, substr(result,1,160) said FROM tool_calls WHERE ok=0 AND job_id IN ({})", list(jobs)), []) {
        let said = DIGITS.replace_all(&head(&one_line(r.s("said")), 110), "N").to_string();
        if !said.is_empty() && !private(&said) {
            by.entry(format!("{}: {said}", r.s("tool"))).or_default().insert(r.i("job_id"));
        }
    }
    let mut all: Vec<(usize, String)> = by.into_iter().map(|(said, jobs)| (jobs.len(), said)).filter(|(n, _)| *n >= 2).collect();
    all.sort_by(|a, b| b.cmp(a));
    all.into_iter().take(8).map(|(n, said)| format!("{n}개 일에서 {said}")).collect()
}
