//! 시작하기 전에 걸릴 시간 어림(server/estimate.py). AI 를 부르지 않고 이 plop 이 해 온 일의 기록으로만 셈한다.
use crate::prelude::*;

/// 이보다 오래된 기록은 보지 않는다
const KEEP: f64 = 60.0 * 86400.0;
/// 비슷한 일이 이만큼은 있어야 그 기록을 믿는다
const ENOUGH: usize = 3;

/// 어림할 일 하나.
#[derive(Clone, Debug, Default)]
pub struct Part {
    pub engine: String,
    pub need: String,
    /// light, heavy, review. 모르면 빈 글
    pub size: String,
    /// 먼저 끝나야 하는 것의 자리(0부터)
    pub after: Vec<usize>,
}

/// 걸릴 시간(초): 짧으면, 보통, 길면.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Guess {
    pub lo: f64,
    pub mid: f64,
    pub hi: f64,
}

impl Guess {
    pub fn text(&self) -> String {
        span(self.lo, self.hi)
    }
}

/// 기록이 없을 때의 보통 값.
fn usual(size: &str) -> Guess {
    let (lo, mid, hi) = match size {
        "light" => (30.0, 75.0, 150.0),
        "heavy" => (420.0, 840.0, 1500.0),
        "review" => (60.0, 120.0, 240.0),
        _ => (90.0, 210.0, 420.0),
    };
    Guess { lo, mid, hi }
}

/// 끝난 일 하나가 쓴 시간. 내 답을 기다린 시간은 뺀다.
struct Past {
    engine: String,
    need: String,
    size: String,
    sec: f64,
}

fn past(s: &Store) -> Vec<Past> {
    let rows = s.q(
        "SELECT j.engine, j.need, CASE WHEN j.kind='review' THEN 'review' ELSE IFNULL(j.size,'') END size,
           SUM(CASE WHEN r.duration_ms>0 THEN r.duration_ms/1000.0 ELSE r.finished-r.started END)
           - IFNULL((SELECT SUM(a.decided-a.created) FROM asks a WHERE a.job_id=j.id AND a.blocking=1 AND a.decided>=j.started), 0) sec
         FROM jobs j JOIN runs r ON r.job_id=j.id AND r.kind='work'
         WHERE j.status='done' AND j.finished>? AND IFNULL(j.kind,'')!='project' GROUP BY j.id",
        [now() - KEEP],
    );
    let read = |r: &Row| Past { engine: r.s("engine").into(), need: r.s("need").into(), size: r.s("size").into(), sec: r.f("sec") };
    rows.iter().map(read).filter(|p| p.sec > 0.0).collect()
}

/// 같은 AI 의 같은 종류부터 보고, 기록이 모자라면 조건을 하나씩 푼다.
fn one(past: &[Past], p: &Part) -> Guess {
    let same = |a: &str, b: &str| !a.is_empty() && a == b;
    let tries: [&dyn Fn(&Past) -> bool; 4] =
        [&|r| same(&p.engine, &r.engine) && same(&p.need, &r.need), &|r| same(&p.engine, &r.engine), &|r| same(&p.need, &r.need), &|_| true];
    for fits in tries {
        let mut sec: Vec<f64> = past.iter().filter(|r| r.size == p.size && fits(r)).map(|r| r.sec).collect();
        if sec.len() >= ENOUGH {
            sec.sort_by(f64::total_cmp);
            return Guess { lo: at(&sec, 0.25), mid: at(&sec, 0.5), hi: at(&sec, 0.8) };
        }
    }
    usual(&p.size)
}

/// 줄 세운 값에서 p(0~1) 자리의 값. 사이는 잇는다.
fn at(sorted: &[f64], p: f64) -> f64 {
    let x = p * (sorted.len() - 1) as f64;
    let i = x as usize;
    sorted.get(i + 1).map_or(sorted[i], |next| sorted[i] + (next - sorted[i]) * x.fract())
}

/// 나눠 하는 일은 차례를 따라 가장 긴 길이 걸리는 시간이다.
pub fn of(s: &Store, parts: &[Part]) -> Guess {
    let past = past(s);
    let mut ends: Vec<Guess> = vec![];
    for p in parts {
        let own = one(&past, p);
        let from = |k: fn(&Guess) -> f64| p.after.iter().filter_map(|a| ends.get(*a)).map(k).fold(0.0, f64::max);
        ends.push(Guess { lo: from(|g| g.lo) + own.lo, mid: from(|g| g.mid) + own.mid, hi: from(|g| g.hi) + own.hi });
    }
    let most = |k: fn(&Guess) -> f64| ends.iter().map(k).fold(0.0, f64::max);
    Guess { lo: most(|g| g.lo), mid: most(|g| g.mid), hi: most(|g| g.hi) }
}

/// 이미 있는 일 하나(나눈 일이면 딸린 일을 모아서).
pub fn job(s: &Store, j: &Row) -> Guess {
    let kids: Vec<Row> = if j.s("kind") == "project" { s.children(j.i("id")) } else { vec![] };
    let kids: Vec<Row> = kids.into_iter().filter(|k| k.s("status") != "canceled").collect();
    let place = |id: i64| kids.iter().position(|k| k.i("id") == id);
    let part = |j: &Row| Part {
        engine: Some(st(&j.json("pick")["engine"])).filter(|e| !e.is_empty()).unwrap_or(j.s("engine")).into(),
        need: j.s("need").into(),
        size: if j.s("kind") == "review" { "review" } else { j.s("size") }.into(),
        after: j.s("after").split(',').filter_map(|a| place(a.trim().parse().ok()?)).collect(),
    };
    match kids.is_empty() {
        true => of(s, &[part(j)]),
        false => of(s, &kids.iter().map(part).collect::<Vec<_>>()),
    }
}

pub fn public(s: &Store, j: &Row) -> Value {
    let g = job(s, j);
    json!({"min": g.lo as i64, "max": g.hi as i64, "text": g.text()})
}

fn words(sec: f64) -> String {
    let m = sec / 60.0;
    let near = |m: f64, step: f64| ((m / step).round() * step) as i64;
    match m {
        _ if sec < 45.0 => "1분 안쪽".into(),
        m if m < 10.0 => format!("{}분", near(m, 1.0).max(1)),
        m if m < 55.0 => format!("{}분", near(m, 5.0)),
        m => match (near(m, 10.0) / 60, near(m, 10.0) % 60) {
            (h, 0) => format!("{h}시간"),
            (h, m) => format!("{h}시간 {m}분"),
        },
    }
}

fn span(lo: f64, hi: f64) -> String {
    let (a, b) = (words(lo), words(hi));
    match () {
        _ if a == b && a.ends_with("안쪽") => a,
        _ if a == b => format!("약 {a}"),
        _ if a.ends_with("안쪽") => format!("{b} 안쪽"),
        _ if b.contains("시간") => format!("{b} 안쪽"),
        _ => format!("{}~{b}", a.trim_end_matches('분')),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::memory_store;
    use crate::testing::without_english;

    fn past_job(s: &Store, engine: &str, need: &str, size: &str, sec: f64) {
        let id = s.ins(
            "INSERT INTO jobs(title,status,engine,need,size,started,finished,created) VALUES('표','done',?,?,?,?,?,1)",
            (engine, need, size, now() - 100.0, now()),
        );
        s.x("INSERT INTO runs(job_id,kind,started,finished,duration_ms) VALUES(?,'work',0,1,?)", (id, (sec * 1000.0) as i64));
    }

    fn part(engine: &str, need: &str, size: &str, after: &[usize]) -> Part {
        Part { engine: engine.into(), need: need.into(), size: size.into(), after: after.to_vec() }
    }

    #[test]
    fn it_looks_at_the_most_alike_jobs_first() {
        let s = memory_store();
        assert_eq!(of(&s, &[part("claude", "code", "heavy", &[])]), usual("heavy"), "기록이 없으면 보통 값");
        for sec in [600.0, 1200.0, 1800.0] {
            past_job(&s, "claude", "code", "heavy", sec);
            past_job(&s, "claude", "write", "heavy", sec / 10.0);
        }
        let mid = |engine, need| of(&s, &[part(engine, need, "heavy", &[])]).mid;
        assert_eq!((mid("claude", "code"), mid("gemini", "write")), (1200.0, 120.0));
        assert_eq!(mid("claude", "media"), 390.0, "같은 AI 가 한 같은 크기의 일 모두");
        assert_eq!(of(&s, &[part("claude", "code", "light", &[])]), usual("light"));
    }

    #[test]
    fn waiting_for_my_answer_is_not_work() {
        let s = memory_store();
        for _ in 0..3 {
            past_job(&s, "claude", "code", "light", 500.0);
        }
        s.x("INSERT INTO asks(job_id,blocking,created,decided) SELECT id,1,started+1,started+401 FROM jobs", []);
        assert_eq!(of(&s, &[part("claude", "code", "light", &[])]).mid.round(), 100.0);
    }

    #[test]
    fn missions_take_as_long_as_the_longest_way() {
        let s = memory_store();
        let g = of(&s, &[part("", "", "light", &[]), part("", "", "heavy", &[]), part("", "", "review", &[0, 1])]);
        assert_eq!((g.lo, g.hi), (480.0, 1740.0));
    }

    #[test]
    fn the_time_reads_like_words() {
        let says = [(10.0, 20.0), (20.0, 160.0), (170.0, 420.0), (290.0, 310.0), (840.0, 1740.0), (3000.0, 5400.0), (3600.0, 7200.0)];
        let said: Vec<String> = says.iter().map(|(a, b)| span(*a, *b)).collect();
        assert_eq!(said, ["1분 안쪽", "3분 안쪽", "3~7분", "약 5분", "15~30분", "1시간 30분 안쪽", "2시간 안쪽"]);
        assert_eq!(without_english(said), [""; 0]);
    }
}
