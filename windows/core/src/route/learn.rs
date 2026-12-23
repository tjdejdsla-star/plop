//! 고를 때 볼 사정을 저장소에서 모은다: 지난 결과, 한도를 쓰는 빠르기, 요즘 맡은 몫(server/worker.py 의 _learned·_pace·_load·_alloc_hist).
//! 대화 한 번마다 부르므로 1분 동안은 기억해 둔 것을 쓴다.
use super::alloc::{self, History, Pace, Past, Window};
use super::cards::{since, Ai, Rules};
use super::rank::{learn_adj, Facts};
use crate::app::A;
use crate::usage;
use crate::util::*;
use parking_lot::Mutex;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::Arc;

const KEEP: f64 = 60.0;
const DAY: f64 = 86400.0;
/// (한도 종류, 화면 이름, 창 길이)
const WINDOWS: [(&str, &str, f64); 2] = [("five", "5시간", 5.0 * 3600.0), ("week", "이번 주", 7.0 * DAY)];

/// 모아 둔 것.
#[derive(Clone, Debug, Default)]
pub struct Known {
    at: f64,
    pub facts: Facts,
    pub pace: HashMap<String, Pace>,
    pub past: Arc<History>,
}

#[derive(Default)]
pub struct Memo(Mutex<Option<Known>>);

/// 지난 결과가 바뀌었으니 다음에 다시 센다.
pub fn forget(app: &A) {
    *app.of::<Memo>().0.lock() = None;
}

pub fn known(app: &A, ais: &[Ai], rules: &Rules) -> Known {
    let memo = app.of::<Memo>();
    if let Some(k) = memo.0.lock().as_ref().filter(|k| now() - k.at < KEEP) {
        return k.clone();
    }
    let k = gather(app, ais, rules);
    *memo.0.lock() = Some(k.clone());
    k
}

fn gather(app: &A, ais: &[Ai], rules: &Rules) -> Known {
    let mut k = Known { at: now(), past: Arc::new(past(app, ais)), ..Default::default() };
    k.facts.learned = learned(app);
    k.facts.load = load(app);
    k.facts.runs = if rules.learn { runs(app) } else { HashMap::new() };
    for ai in ais {
        let windows = windows(app, ai);
        if let Some(most) = windows.iter().map(|w| w.pct).reduce(f64::max) {
            k.facts.used.insert(ai.name.clone(), most);
            let pace = if rules.pace { alloc::pace(&windows, now(), &rules.save) } else { Pace::default() };
            k.pace.insert(ai.name.clone(), pace);
        }
    }
    k
}

/// 그 AI 가 스스로 알려 준 한도 창들. 이미 새로 시작한 창은 뺀다.
fn windows(app: &A, ai: &Ai) -> Vec<Window> {
    if ai.kind == "claude_code" {
        let one = |(kind, name, span): (&str, &'static str, f64)| {
            let rec = usage::limit(app, kind, &ai.name);
            let (pct, reset) = (rec["pct"].as_f64()?, num(&rec["reset"]));
            let recent = (kind == "week" && ai.name == "claude").then(|| recent_rate(app, kind, reset)).flatten();
            (reset > now()).then_some(Window { name, pct, reset, span, recent })
        };
        return WINDOWS.into_iter().filter_map(one).collect();
    }
    let rec = app.store.get("ai_usage");
    let own = rec[ai.name.as_str()]["windows"].as_array().cloned().unwrap_or_default();
    let one = |w: &Value| {
        let (_, name, span) = WINDOWS.into_iter().find(|x| w["name"] == x.1)?;
        let (pct, reset) = (w["pct"].as_f64()?, num(&w["reset"]));
        (!truthy(&w["group"]) && reset > now()).then_some(Window { name, pct, reset, span, recent: None })
    };
    own.iter().filter_map(one).collect()
}

/// 한도 창 하나의 최근 여섯 시간 빠르기(%/시간). 기록이 한 시간도 안 되면 모른다.
fn recent_rate(app: &A, kind: &str, reset: f64) -> Option<f64> {
    let rows = app.store.q("SELECT at, pct FROM limit_log WHERE kind=? AND reset=? AND at>? ORDER BY at", (kind, reset, now() - 6.0 * 3600.0));
    let (first, last) = (rows.first()?, rows.last()?);
    let hours = (now() - first.f("at")) / 3600.0;
    (rows.len() >= 2 && hours >= 1.0).then(|| ((last.f("pct") - first.f("pct")) / hours).max(0.0))
}

/// 그동안의 결과에서 낸 보정값. 종류가 빈 것은 모두 합친 것.
fn learned(app: &A) -> HashMap<(String, String), f64> {
    let mut out: HashMap<(String, String), [i64; 4]> = HashMap::new();
    for r in app.store.marks_sum(90.0) {
        let n = ["done", "failed", "up", "down"].map(|k| int(&r[k]));
        let name = st(&r["engine"]).to_string();
        for key in [st(&r["kind"]).to_string(), String::new()] {
            let t = out.entry((name.clone(), key)).or_default();
            for i in 0..4 {
                t[i] += n[i];
            }
        }
    }
    out.into_iter().map(|(k, [d, f, u, w])| (k, learn_adj(d, f, u, w))).collect()
}

/// 하루 동안 맡은 일의 몫. 몇 개 안 되면 치우침을 말하지 않는다.
fn load(app: &A) -> HashMap<String, f64> {
    let sql = "SELECT engine, COUNT(*) n FROM jobs WHERE started>? AND engine IS NOT NULL AND engine!='' GROUP BY engine";
    let rows = app.store.q(sql, [now() - DAY]);
    let all: i64 = rows.iter().map(|r| r.i("n")).sum();
    if all < 4 {
        return HashMap::new();
    }
    rows.iter().map(|r| (r.s("engine").to_string(), r.i("n") as f64 / all as f64)).collect()
}

/// 실행 기록에서 낸 보정값: 열에 하나보다 자주 못 해내면 그만큼 뒤로. 잘 해냈다고 덤을 주지는 않는다(덤을 주면 아직 안 써 본 모델이 늘 진다).
/// 사람이 그만둔 일과 한 글자도 못 낸 실행(한도에 막힘, plop 다시 켜기)은 모델이 못 해낸 것이 아니라서 세지 않는다.
fn runs(app: &A) -> HashMap<(String, String), f64> {
    let sql = "SELECT engine, model, COUNT(*) n, SUM(ok) wins
        FROM (SELECT r.* FROM runs r LEFT JOIN jobs j ON j.id=r.job_id
              WHERE r.engine!='' AND (r.ok=1 OR r.ok=0 AND r.output_tokens>0 AND ifnull(j.status,'')!='canceled') ORDER BY r.id DESC LIMIT 512)
        WHERE kind='work' GROUP BY engine, model";
    let one = |r: &crate::store::Row| {
        let n = r.f("n");
        (r.f("wins") / n - 0.9).min(0.0) * 2.0 * n / (n + 4.0)
    };
    app.store.q(sql, []).iter().map(|r| ((r.s("engine").to_string(), r.s("model").to_string()), one(r))).collect()
}

/// 끝난 일들의 결과를 분배표의 단계별로.
fn past(app: &A, ais: &[Ai]) -> History {
    let kinds: HashMap<&str, (&str, &str)> = ais.iter().map(|a| (a.name.as_str(), (a.family(), since(a)))).collect();
    let rows = app.store.alloc_rows(0.0, 60.0);
    let list: Vec<Past> = rows
        .iter()
        .filter_map(|r| {
            let (kind, from) = *kinds.get(r.s("engine"))?;
            if day(r.f("at")).as_str() < from {
                return None;
            }
            Some(Past {
                kind: kind.into(),
                need: r.s("need").into(),
                feel: r.b("feel"),
                level: r.oi("lv").filter(|l| *l > 0).unwrap_or(3),
                step: r.oi("step")?.max(0) as usize,
                marks: r.s("marks").split(',').filter(|m| !m.is_empty()).map(String::from).collect(),
            })
        })
        .collect();
    History::of(&list)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::NewJob;

    #[test]
    fn a_bad_mark_lowers_the_next_choice_and_a_good_one_raises_it() {
        let room = crate::result::files::tests::room();
        let app = room.app();
        let id = app.store.add_job(NewJob { title: "표지 그리기".into(), status: "running".into(), ..Default::default() });
        app.store.update_job(id, serde_json::json!({"engine": "gemini", "need": "design", "status": "done"}));
        let score = || learned(&app).get(&("gemini".to_string(), "design".to_string())).copied().unwrap_or(0.0);
        app.store.rate_job(id, -1);
        let bad = score();
        app.store.rate_job(id, 1);
        let good = score();
        assert!(bad < 0.0 && good > 0.0, "{bad} {good}");
        app.store.rate_job(id, 0);
        assert_eq!(score(), 0.0);
    }
}
