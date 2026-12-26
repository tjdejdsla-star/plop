//! 맡길 수 있는 AI 를 이 부탁을 잘할 차례로 세우고, 고른 까닭을 한 줄로 적는다(server/route.py 의 rank·_why).
use super::alloc::{self, State};
use super::cards::{Ai, Card, Rules, Seat};
use super::need::{Need, EASY, HARD, NORMAL};
use super::words::{ga, why};
use crate::engines::Auth;
use std::collections::HashMap;

/// 특기 한 가지에 주는 덤
const GOOD: f64 = 0.5;
/// 꼭 필요한 것을 못 하면 깎는 점수(사실상 맨 뒤로)
const MISSING: f64 = 5.0;
/// 할 수 있는지 모르면
const UNKNOWN: f64 = 0.3;
/// 등급이 한 칸 모자랄 때마다
const SHORT: f64 = 1.2;
/// 등급이 남을 때: 쉬운 일은 가벼운 AI 쪽으로, 어려운 일은 센 AI 쪽으로
const EXTRA: f64 = 0.25;
/// 차이가 이보다 작으면 비슷한 것으로 보고, 그 일을 더 잘하는 쪽, 그것도 같으면 적힌 순서
const TIE: f64 = 0.2;
/// 비슷할 때 맡은 몫이 이만큼 덜한 구독 AI 가 있으면 그쪽으로
const SPREAD_GAP: f64 = 0.15;

/// 고를 때 함께 볼 사정.
#[derive(Clone, Debug, Default)]
pub struct Facts {
    /// AI 이름 → 한도를 쓴 비율(%)
    pub used: HashMap<String, f64>,
    /// (AI 이름, 일의 종류) → 지난 결과의 보정값. 종류가 빈 것은 모두 합친 것
    pub learned: HashMap<(String, String), f64>,
    /// AI 이름 → 하루 동안 맡은 몫(0~1)
    pub load: HashMap<String, f64>,
    /// (AI 이름, 모델) → 실행 기록의 보정값
    pub runs: HashMap<(String, String), f64>,
    /// 다른 AI 가 잠깐 쉬는 중이라 하나만 남았나
    pub others_resting: bool,
}

/// 점수의 조각. 차례는 같은 크기일 때 먼저 말할 것의 차례다.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Part {
    Can,
    Level,
    Long,
    Cost,
    Good,
    Learn,
    Run,
}
const PARTS: [Part; 7] = [Part::Can, Part::Level, Part::Long, Part::Cost, Part::Good, Part::Learn, Part::Run];
/// 비슷한 AI 끼리 가릴 조각: 잘하는 정도와 한도 사정만. 지난 결과처럼 흔들리는 덤은 뺀다.
const FIT: [Part; 5] = [Part::Can, Part::Level, Part::Long, Part::Cost, Part::Good];

/// 꼭 필요한 것 → (일의 모습, 그 능력)
pub(super) fn needed(k: &str) -> (&'static str, &'static str) {
    match k {
        "web" => ("인터넷에서 찾아봐야 하는 일이라", "인터넷을 볼 수 있는"),
        "see" => ("그림을 봐야 하는 일이라", "그림을 볼 수 있는"),
        "hear" => ("음성을 들어야 하는 일이라", "음성을 들을 수 있는"),
        "hands" => ("로그인된 웹이나 앱 화면을 직접 눌러야 하는 일이라", "로그인된 웹을 직접 다룰 수 있는"),
        _ => ("파일을 다뤄야 하는 일이라", "파일을 다룰 수 있는"),
    }
}

struct Row<'a> {
    i: usize,
    ai: &'a Ai,
    model: String,
    p: [f64; 7],
    miss: Vec<&'static str>,
    sum: f64,
    /// 갖춘 등급 - 필요한 등급
    gap: i64,
}

impl Row<'_> {
    fn get(&self, p: Part) -> f64 {
        self.p[p as usize]
    }

    /// 이 일에 얼마나 맞나(천분의 일까지).
    fn fit(&self) -> i64 {
        (FIT.iter().map(|p| self.get(*p)).sum::<f64>() * 1000.0).round() as i64
    }
}

/// 세운 차례 (자리, 모델)와 까닭.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ranked {
    pub order: Vec<(usize, String)>,
    pub why: String,
    pub by: String,
}

/// 긴 자료를 다루는 능력.
pub fn context_score(context: Option<i64>) -> f64 {
    match context {
        None => -0.2,
        Some(c) if c < 64 => -1.0,
        Some(c) if c < 200 => -0.4,
        Some(c) if c >= 500 => 0.3,
        _ => 0.0,
    }
}

/// 한도를 많이 쓴 구독 AI 에서 깎는 점수.
fn pressure(pct: Option<f64>, save: &str, light: bool) -> f64 {
    let (from, top) = match save {
        "quality" => return 0.0,
        "save" => (50.0, 1.5),
        _ => (80.0, 1.0),
    };
    match pct {
        Some(p) if p >= from => ((p - from) / (100.0 - from)).min(1.0) * top * if light { 1.0 } else { 0.5 },
        _ => 0.0,
    }
}

fn learned(f: &Facts, name: &str, kind: &str) -> f64 {
    let at = |k: &str| f.learned.get(&(name.to_string(), k.to_string())).copied().unwrap_or(0.0);
    (0.5 * at("") + if kind.is_empty() { 0.0 } else { at(kind) }).clamp(-1.5, 1.5)
}

/// 지난 결과에서 점수 보정값(-1.5~1.5). 실패와 "별로"는 크게, 말없이 끝난 일은 조금만 친다.
/// 열두 번 넘게 맡은 AI 는 횟수가 아니라 비율로 본다. 그러지 않으면 많이 맡은 AI 일수록 나빠 보인다.
pub fn learn_adj(done: i64, failed: i64, up: i64, down: i64) -> f64 {
    let quiet = (done - up - down).max(0) as f64;
    let w = (12.0 / (done + failed).max(1) as f64).min(1.0);
    let good = (0.1 * quiet).min(1.0) + w * up as f64;
    let bad = w * (failed as f64 + 2.0 * down as f64);
    let v = 1.5 * (good - bad) / (good + bad + 6.0);
    (v * 1000.0).round() / 1000.0
}

/// 갖춰야 할 수 있는 것들: (이름, 이 일에 필요한가, 그 AI 가 할 수 있나)
fn must(r: &Need, c: &Card, seat: Seat) -> [(&'static str, bool, Option<bool>); 5] {
    [("web", r.web, c.web), ("see", r.see, c.see), ("hear", r.hear, c.hear), ("hands", r.hands, c.hands), ("tools", seat == Seat::Work, c.tools)]
}

/// 꼭 필요한 것을 못 하는 AI 인가.
pub fn lacks(ai: &Ai, model: &str, r: &Need, seat: Seat) -> bool {
    must(r, &ai.card(model), seat).iter().any(|(_, want, has)| *want && *has == Some(false))
}

/// 그 AI 가 내놓는 모델 가운데 이 일에 맞는 것. like(표가 고른 모델, 없으면 빈 글)가 늘 앞이고, 점수는 그 모델이 이 일을 못 할 때 나머지에서 고르는 데만 쓴다.
pub fn best_model(ai: &Ai, like: &str, r: &Need, seat: Seat) -> String {
    let models = || ai.models.iter().flatten().filter(|m| !lacks(ai, m, r, seat));
    if models().any(|m| m == like) {
        return like.into();
    }
    let fit = |m: &String| {
        let c = ai.card(m);
        let gap = (c.level - r.level) as f64;
        let long = if r.long { context_score(c.context) } else { 0.0 };
        gap.min(0.0) + if r.heavy { 0.15 * gap.max(0.0) } else { 0.0 } + long
    };
    let mut best: Option<(&String, f64)> = None;
    for m in models() {
        let v = fit(m);
        if best.is_none_or(|b| v > b.1 + 1e-9) {
            best = Some((m, v));
        }
    }
    best.map(|b| b.0.clone()).unwrap_or_else(|| like.to_string())
}

/// a 가 b 보다 이 일을 뚜렷이 잘할까. 한도와 비용은 빼고 능력만 본다.
pub fn outdoes(a: (&Ai, &str), b: (&Ai, &str), r: &Need, seat: Seat, rules: &Rules) -> bool {
    let rules = Rules { save: "quality".into(), learn: false, ..rules.clone() };
    let r = Need { save: rules.save.clone(), pace: HashMap::new(), ..r.clone() };
    let sum = |(ai, model): (&Ai, &str)| score(ai, model, &r, seat, &Facts::default(), &rules).0.iter().sum::<f64>();
    sum(a) - sum(b) >= TIE
}

/// AI 하나가 이 부탁에 얼마나 맞나.
fn score(ai: &Ai, model: &str, r: &Need, seat: Seat, f: &Facts, rules: &Rules) -> ([f64; 7], Vec<&'static str>, i64) {
    let c: Card = ai.card(model);
    let (mut p, mut miss) = ([0.0; 7], vec![]);
    for (k, want, has) in must(r, &c, seat) {
        match has {
            _ if !want => {}
            Some(true) => {}
            Some(false) => {
                miss.push(k);
                p[Part::Can as usize] -= MISSING;
            }
            None => p[Part::Can as usize] -= UNKNOWN,
        }
    }
    let need = if r.level > 0 { r.level } else { NORMAL };
    let gap = c.level - need;
    let (quality, balance, save) = (rules.save == "quality", rules.save == "balance", rules.save == "save");
    p[Part::Level as usize] = match gap {
        g if g < 0 => SHORT * g as f64,
        0 => 0.0,
        g if quality || (balance && need >= HARD) => EXTRA * g as f64,
        // 쉬운 일인 줄 알 때만 가벼운 쪽으로
        g if save || (balance && need <= EASY && !r.kind.is_empty()) => -EXTRA * g as f64,
        _ => 0.0,
    };
    if r.long {
        p[Part::Long as usize] = context_score(c.context);
    }
    p[Part::Cost as usize] = match (ai.auth, r.pace.get(&ai.name)) {
        (Auth::Subscription, Some(pace)) => -alloc::pace_penalty(pace, seat != Seat::Work, r.lv >= 4) - if save { 0.3 } else { 0.0 },
        (Auth::Subscription, None) => -pressure(f.used.get(&ai.name).copied(), &rules.save, !r.heavy) - if save { 0.3 } else { 0.0 },
        (Auth::Key, _) if save => -0.8,
        (Auth::Key, _) if !quality => -0.3,
        _ => 0.0,
    };
    let good = ai.goods(model);
    let at = |k: &str| good.get(k).copied().unwrap_or(0.0);
    p[Part::Good as usize] = GOOD * at(&r.kind) + if r.heavy { GOOD * 0.5 * at("big") } else { 0.0 };
    if rules.learn {
        p[Part::Learn as usize] = learned(f, &ai.name, &r.kind);
    }
    (p, miss, gap)
}

/// 누가 이 일을 잘하는지는 한도 때문에 낮추기 전의 모델로 견준다. 낮춘 모델로 견주면 한도를 두 번 세어, 뚜렷이 더 잘하는 일까지 다른 AI 로 몰린다.
fn unhurried(ai: &Ai, model: &str, r: &Need, seat: Seat) -> String {
    let lowered = seat != Seat::Talk && !r.pace.is_empty() && ai.plan(r).is_some_and(|p| p.model == model);
    let free = || ai.plan(&Need { pace: HashMap::new(), ..r.clone() }).map(|p| p.model);
    lowered.then(free).flatten().filter(|m| !m.is_empty()).unwrap_or_else(|| model.to_string())
}

/// 차례를 세운다. ais 는 적힌 순서대로의 (AI, 모델).
pub fn rank(ais: &[(&Ai, String)], r: &Need, seat: Seat, f: &Facts, rules: &Rules) -> Ranked {
    let Some((first, _)) = ais.first() else {
        return Ranked::default();
    };
    let order: Vec<(usize, String)> = ais.iter().enumerate().map(|(i, (_, m))| (i, m.clone())).collect();
    let to = format!("{}에게", first.label);
    if ais.len() == 1 && !f.others_resting {
        return Ranked { order, why: format!("맡길 수 있는 AI 가 {} 하나라 {to} 맡겼어요.", first.label), by: "only".into() };
    }
    if rules.order {
        return Ranked { order, why: format!("정해 둔 순서대로 {to} 맡겼어요."), by: "order".into() };
    }
    if seat == Seat::Talk {
        return super::talk::rank(ais, r, rules);
    }
    let row = |(i, (ai, model)): (usize, &(&'_ Ai, String))| -> (usize, [f64; 7], Vec<&'static str>, i64) {
        let (mut p, miss, gap) = score(ai, &unhurried(ai, model, r, seat), r, seat, f, rules);
        p[Part::Run as usize] = f.runs.get(&(ai.name.clone(), model.clone())).copied().unwrap_or(0.0);
        (i, p, miss, gap)
    };
    let mut rows: Vec<Row> =
        ais.iter().enumerate().map(row).map(|(i, p, miss, gap)| Row { i, ai: ais[i].0, model: ais[i].1.clone(), sum: p.iter().sum(), p, miss, gap }).collect();
    let top = rows.iter().map(|x| x.sum).fold(f64::MIN, f64::max);
    let tied: Vec<&Row> = rows.iter().filter(|x| top - x.sum < TIE).collect();
    let mut win = tied.iter().min_by_key(|x| (-x.fit(), x.i)).map(|x| x.i).unwrap_or(0);
    let mut how = Won::Score;
    if let Some(i) = alike_first(win, &tied, r, seat, rules) {
        (win, how) = (i, Won::Alike);
    }
    if let Some(i) = spread(win, &tied, r, f, rules) {
        (win, how) = (i, Won::Spread);
    }
    rows.sort_by(|a, b| (b.i == win).cmp(&(a.i == win)).then(b.sum.total_cmp(&a.sum)).then(a.i.cmp(&b.i)));
    let (why, by) = reason(&rows[0], &rows[1..], how, r, f, rules);
    Ranked { order: rows.iter().map(|x| (x.i, x.model.clone())).collect(), why, by: by.into() }
}

#[derive(Clone, Copy, PartialEq)]
enum Won {
    Score,
    /// 어느 AI 든 비슷한 가벼운 일이라 '비슷하면 먼저' 인 AI 에게
    Alike,
    /// 비슷해서 요즘 덜 맡은 AI 에게
    Spread,
}

/// 어렵지 않고 크지 않고 손맛·위험이 없는 일은 '비슷하면 먼저' 인 AI 가 받는다. 센 AI 의 한도를 가벼운 일에 쓰지 않으려는 것.
fn alike_first(win: usize, tied: &[&Row], r: &Need, seat: Seat, rules: &Rules) -> Option<usize> {
    let hard = r.level >= HARD || r.heavy || r.feel || r.risk || r.stuck;
    if tied.len() < 2 || rules.save == "quality" || hard || seat == Seat::Talk {
        return None;
    }
    if r.lv > EASY && (!r.light || ["think", "code"].contains(&r.kind.as_str())) {
        return None;
    }
    let pool: Vec<usize> = tied.iter().filter(|x| x.miss.is_empty() && x.ai.first_if_alike()).map(|x| x.i).collect();
    if pool.contains(&win) {
        None
    } else {
        pool.into_iter().min()
    }
}

/// 비슷한 일이 늘 첫 AI 로만 가면 그 한도만 빨리 찬다. 요즘 덜 맡은 구독 AI 가 있으면 그쪽으로.
fn spread(win: usize, tied: &[&Row], r: &Need, f: &Facts, rules: &Rules) -> Option<usize> {
    if f.load.is_empty() || tied.len() < 2 || rules.save == "quality" || r.level >= HARD {
        return None;
    }
    let share = |x: &Row| {
        let load = f.load.get(&x.ai.name).copied().unwrap_or(0.0);
        load.max(f.used.get(&x.ai.name).copied().unwrap_or(0.0) / 100.0)
    };
    let sub = |x: &&&Row| x.ai.auth == Auth::Subscription;
    let now = tied.iter().find(|x| x.i == win).filter(sub)?;
    let pool = tied.iter().filter(sub).filter(|x| x.i != win && x.miss.is_empty());
    let alt = pool.min_by(|a, b| share(a).total_cmp(&share(b)).then(a.i.cmp(&b.i)))?;
    (share(now) - share(alt) >= SPREAD_GAP).then_some(alt.i)
}

/// 왜 이 AI 인가. 견준 AI 와의 점수를 조각별로 놓고, 가장 크게 가른 조각으로 말한다.
fn reason(win: &Row, rest: &[Row], how: Won, r: &Need, f: &Facts, rules: &Rules) -> (String, &'static str) {
    let label = &win.ai.label;
    let to = format!("{label}에게 맡겼어요.");
    let kind = why(&r.kind);
    let or = |other: &'static str| kind.unwrap_or(other);
    let plain = |by: &'static str| (kind.map(|k| format!("{k} {to}")).unwrap_or_else(|| to.clone()), if r.by.is_empty() { by } else { r.by });
    match how {
        Won::Alike => return (format!("{} 어느 AI 든 비슷해서 {label}에게 먼저 맡겼어요.", or("가볍고")), "alike"),
        Won::Spread => return (format!("{} 어느 AI 든 비슷해서, 요즘 덜 맡은 {to}", or("특별히 가릴 것이 없는 일이라")), "spread"),
        Won::Score => {}
    }
    if let Some(m) = win.miss.first() {
        return (format!("{} AI 가 없어서, 그 가운데 가장 맞는 {to}", needed(m).1), "none");
    }
    // 적힌 순서의 첫 AI 가 밀렸으면 그 AI 와, 첫 AI 가 맡았으면 그다음 AI 와 견준다
    let Some(run) = rest.iter().find(|x| x.i == 0).or(rest.first()) else {
        return plain("order");
    };
    let diff = |p: Part| win.get(p) - run.get(p);
    let key = PARTS.into_iter().reduce(|a, b| if diff(b) > diff(a) { b } else { a }).unwrap_or(Part::Good);
    if win.sum - run.sum < TIE || diff(key) < TIE {
        if kind.is_some() && diff(Part::Good) > 0.0 {
            return plain("rule");
        }
        if win.fit() > run.fit() {
            return (format!("{} 조금 더 알맞은 {to}", or("특별히 가릴 것이 없는 일이라")), "rule");
        }
        return match kind {
            Some(k) => (format!("{k} 어느 AI 든 비슷해서, 정해 둔 순서대로 {to}"), "order"),
            None => (format!("특별히 가릴 것이 없는 일이라 정해 둔 순서대로 {to}"), "order"),
        };
    }
    match key {
        Part::Can => {
            let unsure = must(r, &Card::default(), Seat::Work).into_iter().find(|x| x.1).map(|x| x.0);
            let (look, can) = needed(run.miss.first().copied().or(unsure).unwrap_or("tools"));
            (format!("{look} {can} {to}"), "can")
        }
        Part::Level => (level_reason(win, run, r, kind, &to), "level"),
        Part::Long => (format!("긴 자료를 읽어야 하는 일이라, 한 번에 많이 읽는 {to}"), "can"),
        Part::Cost => (cost_reason(win, run, r, f, rules, &to), "save"),
        Part::Learn => (format!("{} 그동안 결과가 더 좋았던 {to}", if kind.is_some() { "이런 일은" } else { "이 plop 에서" }), "learn"),
        Part::Good | Part::Run => plain("rule"),
    }
}

fn level_reason(win: &Row, run: &Row, r: &Need, kind: Option<&'static str>, to: &str) -> String {
    let easy = kind.unwrap_or("어렵지 않은 일이라");
    if run.gap >= 0 && win.gap <= run.gap {
        return format!("{easy} 가벼운 {to}");
    }
    // 견준 AI 가 이 일에 모자라거나, 더 센 AI 를 골랐다
    match r.level {
        l if l >= HARD => format!("어려운 일이라, 어려운 일을 더 잘 해내는 {to}"),
        l if l <= EASY && win.gap <= 0 => format!("{easy} 이 일을 해낼 만한 가장 가벼운 {to}"),
        _ => format!("{} 더 잘 해내는 {to}", kind.unwrap_or("이 일을 해낼 만한 AI 가운데")),
    }
}

fn cost_reason(win: &Row, run: &Row, r: &Need, f: &Facts, rules: &Rules, to: &str) -> String {
    let kind = why(&r.kind);
    let who = ga(&run.ai.label);
    if let Some(p) = r.pace.get(&run.ai.name).filter(|p| p.state != State::Ok) {
        return format!("{} {who} {}, {to}", kind.unwrap_or("어느 AI 든 비슷한 일이고"), alloc::pace_text(p));
    }
    let used = f.used.get(&run.ai.name).copied().filter(|p| run.ai.auth == Auth::Subscription && pressure(Some(*p), &rules.save, true) > 0.0);
    if let Some(pct) = used {
        let ahead = (run.sum - run.get(Part::Cost)) - (win.sum - win.get(Part::Cost));
        return match kind.filter(|_| ahead >= TIE) {
            Some(k) => format!("{k} {who} 더 맞지만, 한도를 {}% 써서 {to}", pct as i64),
            None => format!("어느 AI 든 비슷한 일이고 {who} 한도를 {}% 써서, {to}", pct as i64),
        };
    }
    format!("{} 비용이 덜 드는 {to}", kind.unwrap_or("어느 AI 든 비슷한 일이라"))
}
