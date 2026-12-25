//! 어느 AI 의 어느 모델에게 얼마나 생각하게 할지 고른다(server/route.py, alloc.py, model_harness.py, cards.json).
//! 고르기만 한다. 돌리는 것은 work 와 talk.
//!   need   부탁에 필요한 것       cards  AI 마다의 능력과 모델       alloc  모델·노력의 단계(분배표)
//!   rank   잘할 차례와 까닭 한 줄   talk   대화에 답할 차례(차례표)    learn  지난 결과와 한도
//!   words  까닭에 쓰는 말           strong 완주를 맡길 센 모델
//!   press  화면을 누르는 Super 일
pub mod alloc;
pub mod cards;
pub mod learn;
pub mod need;
mod press;
pub mod rank;
mod strong;
pub mod talk;
pub mod words;

use crate::app::A;
use crate::engines::{self, Auth, Role, E};
use crate::permissions::levels;
use crate::store::Row;
use crate::util::*;
use crate::{conf, models};
pub use cards::{finishes, EFFORTS};
use cards::{Ai, Rules, Seat};
use need::Need;
pub use press::{may, nobody};
use rank::Facts;
use regex::Regex;
use serde_json::Value;
use std::sync::LazyLock;
use strong::PICKS;
pub use strong::{able, asleep, eased, harder, notes, stronger, with_effort, FINISH};

/// 무엇을 맡기려는가.
#[derive(Clone, Debug, Default)]
pub struct Want {
    pub cat: String,
    /// 받은 글과 제목(일의 모습을 본다)
    pub text: String,
    /// light, normal, heavy
    pub size: String,
    /// 사용자가 정한 AI("claude" 또는 "claude:opus")와 노력
    pub engine: Option<String>,
    pub effort: Option<String>,
    /// 계획이 적은 필요(jobs.need)
    pub need: Value,
    /// 몇 번째 다시 하는 것인가
    pub redo: i64,
    /// 이미 안 된 AI(한도, 꺼짐)
    pub skip: Vec<String>,
    /// 계획이 적은 난이도(jobs.lvl): easy, normal, hard
    pub level: String,
    /// 계획이 적은 표시(jobs.uses): "web,see,hear,long,hands,feel,risk"
    pub uses: String,
    /// Super 로 맡긴 일인가(하는 동안 묻지 않는다)
    pub unasked: bool,
    /// 기다리는 사람이 있는 가벼운 부탁
    pub quick: bool,
    /// 검토에서 모자랐던 결과를 다시 고치는 일
    pub stuck: bool,
    /// 남이 한 것을 읽고 고칠 곳만 짚는 일
    pub review: bool,
    /// 이 대화에서 방금 답한 AI. 이어지는 말은 그 AI 부터 받는다
    pub stay: String,
    /// engine 을 정한 까닭: 빈 글(사용자가 고름), named, resume, handoff, short, review
    pub how: String,
    /// how 가 handoff·short 일 때 까닭의 앞부분("Codex가 한도에 닿아")
    pub note: String,
}

impl Want {
    /// 저장된 일에서. 이미 맡던 AI 를 이어 갈지는 부르는 쪽이 engine 과 how 로 정한다.
    pub fn of_job(app: &A, j: &Row) -> Want {
        let sql = "SELECT COUNT(*) n FROM marks WHERE job_id=? AND what IN ('redo','fix','down')";
        let entry = j.oi("entry_id").map(|e| app.store.q("SELECT text FROM entries WHERE id=?", [e])).unwrap_or_default();
        let files = entry.first().and_then(|e| e.s("text").split_once("\n\n[첨부]\n").map(|x| x.1.to_string()));
        let mut text = format!("{}\n{}", j.s("raw"), j.s("title"));
        if let Some(f) = files {
            text += &format!("\n\n[첨부]\n{f}");
        }
        let own = |k: &str| j.os(k).filter(|s| !s.is_empty()).map(String::from);
        Want {
            cat: j.s("cat").into(),
            text,
            size: j.s("size").into(),
            engine: own("want"),
            effort: own("effort"),
            need: j.v("need").clone(),
            // 완주는 고치기를 스스로 센다. 고친 횟수로 더 센 모델을 부르지 않는다
            redo: if j.s("effort") == FINISH { 0 } else { app.store.q(sql, [j.i("id")]).first().map(|r| r.i("n")).unwrap_or(0) },
            level: j.s("lvl").into(),
            uses: j.s("uses").into(),
            unasked: levels::is_super(&app.store, j),
            quick: j.s("kind") == "quick",
            review: j.s("kind") == "review",
            ..Default::default()
        }
    }
}

/// 고른 것. jobs.pick 에 그대로 적힌다.
#[derive(Clone, Debug, Default, serde::Serialize)]
pub struct Pick {
    pub engine: String,
    pub label: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub model: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub model_label: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub effort: String,
    /// 완주일 때 AI 에게 실제로 줄 노력
    #[serde(skip)]
    pub real: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub effort_label: String,
    /// 왜 이 AI 인지 한 줄
    #[serde(skip_serializing_if = "String::is_empty")]
    pub why: String,
    /// user(사용자가 정함), ai·rule(일의 모습), only(하나뿐), order, level, save …
    pub by: String,
    /// 일의 종류
    #[serde(skip_serializing_if = "String::is_empty")]
    pub need: String,
    /// 노력의 몇 칸째 / 모두 몇 칸
    #[serde(skip_serializing_if = "is_zero")]
    pub effort_step: usize,
    #[serde(skip_serializing_if = "is_zero")]
    pub effort_of: usize,
    /// 분배표에서 따져 본 것 {step, base, trace}
    #[serde(skip_serializing_if = "Value::is_null")]
    pub alloc: Value,
    /// 모델과 노력을 고른 까닭
    #[serde(skip_serializing_if = "String::is_empty")]
    pub how: String,
}

impl Pick {
    /// AI 에게 줄 노력. 완주는 노력의 이름이 아니다.
    pub fn sent(&self) -> &str {
        if self.effort == FINISH {
            &self.real
        } else {
            &self.effort
        }
    }
}

fn is_zero(n: &usize) -> bool {
    *n == 0
}

pub const NO_AI: &str = "지금 쓸 수 있는 AI 가 없어요. 설정 > AI 에서 연결해 주세요.";

/// 맡길 차례. 앞의 것이 안 되면 다음 것에게 넘긴다.
pub fn order(app: &A, role: Role, want: &Want) -> Vec<Pick> {
    let named = want.engine.as_deref().filter(|w| !w.is_empty());
    let skip = |n: &str| want.skip.iter().any(|s| s == n);
    let ready: Vec<(E, String)> = engines::chain(app, role, named).into_iter().filter(|(e, _)| !skip(e.name())).collect();
    let resting = resting(app, role, named, want, &ready);
    let rules = Rules::now();
    let known = learn::known(app, &engines::all().iter().map(Ai::of).collect::<Vec<_>>(), &rules);
    let need = Need { save: rules.save.clone(), pace: known.pace.clone(), past: known.past.clone(), ..need::read(want) };
    let facts = Facts { others_resting: !resting.is_empty() && !ready.is_empty(), ..known.facts };
    let seats = |list: &[(E, String)]| list.iter().map(|(e, m)| (Ai::awake(app, e), m.clone())).collect::<Vec<_>>();
    let chooser = Chooser { role, want, need, facts, rules, waiting: false, away: seats(&resting) };
    chooser.line_up(seats(&ready), named.map(|w| w.split(':').next().unwrap_or(w)))
}

/// 찾아보거나 그림을 봐야 하는 일인데 그럴 수 있는 AI 를 하나도 잇지 않았으면 사용자에게 보일 말. 그대로 맡기면 지어낸 결과가 온다.
pub fn beyond(want: &Want) -> Option<String> {
    let seats = engines::listed(Role::Work, None).into_iter().filter_map(|(name, model)| Some((engines::get(&name).filter(|e| e.available())?, model)));
    beyond_all(&need::read(want), &seats.map(|(e, m)| (Ai::of(&e), m)).collect::<Vec<_>>())
}

fn beyond_all(need: &Need, seats: &[(Ai, String)]) -> Option<String> {
    let blind = |can: fn(&cards::Card) -> Option<bool>| {
        let every = |(a, m): &(Ai, String)| a.models.iter().flatten().chain([m]).all(|m| can(&a.card(m)) == Some(false));
        !seats.is_empty() && seats.iter().all(every)
    };
    let what = match need {
        n if n.web && blind(|c| c.web) => "web",
        n if n.see && blind(|c| c.see) => "see",
        _ => return None,
    };
    let who = rank::needed(what).1;
    Some(format!("{who} AI 가 없어서 하지 못했어요. 설정 > AI 에서 Claude 나 Gemini 를 연결한 뒤 다시 시켜 주세요."))
}

/// 한도를 빼고 골랐으면 이 일을 맡았을 (AI, 모델). 대신 맡은 did 보다 뚜렷이 잘할 때만.
pub fn better(app: &A, want: &Want, did: (&E, &str)) -> Option<(E, String)> {
    let named = want.engine.as_deref().filter(|w| !w.is_empty());
    let mut seats: Vec<(E, String)> = vec![];
    for (name, model) in engines::listed(Role::Work, named) {
        let new = !seats.iter().any(|(e, _)| e.name() == name);
        seats.extend(engines::get(&name).filter(|e| new && e.available() && may(want, e.kind())).map(|e| (e, model)));
    }
    let ais: Vec<(Ai, String)> = seats.iter().map(|(e, m)| (Ai::of(e), m.clone())).collect();
    let rules = Rules::now();
    let known = learn::known(app, &ais.iter().map(|(a, _)| a.clone()).collect::<Vec<_>>(), &rules);
    let need = Need { save: rules.save.clone(), past: known.past.clone(), ..need::read(want) };
    let facts = Facts { used: Default::default(), load: Default::default(), ..known.facts };
    let chooser = Chooser { role: Role::Work, want, need, facts, rules, waiting: false, away: vec![] };
    let (i, model) = chooser.better(ais, named.map(|w| w.split(':').next().unwrap_or(w)), (&Ai::of(did.0), did.1))?;
    Some((seats.swap_remove(i).0, model))
}

/// 지금 인터넷에서 찾아 달라고 시키는 말인데, 이 AI 가 찾을 수 있나.
pub fn told_to_look(e: &E, model: &str, text: &str) -> bool {
    static LOOK: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?:찾아|검색|조사|알아)\s*(?:서\s*)?(?:좀\s*)?(?:봐|보[라고세]|볼래|해|줘|달라|주[세라])").unwrap());
    LOOK.is_match(text) && need::read(&Want { text: text.into(), ..Default::default() }).web && Ai::of(e).card(model).web != Some(false)
}

/// 이 말에 답하려면 해야 하는데 이 AI 가 못 하는 것("인터넷에서 찾아보는 것 또는 사진을 보는 것"). 없으면 None.
pub fn unable(e: &E, model: &str, text: &str) -> Option<String> {
    let need = need::read(&Want { text: text.into(), ..Default::default() });
    let card = Ai::of(e).card(model);
    let list = [("인터넷에서 찾아보는 것", need.web, card.web), ("사진을 보는 것", need.see, card.see)];
    let no: Vec<&str> = list.into_iter().filter(|(_, want, has)| *want && *has == Some(false)).map(|x| x.0).collect();
    (!no.is_empty()).then(|| no.join(" 또는 "))
}

/// 깔려 있고 로그인도 됐지만 한도로 쉬는 AI.
fn resting(app: &A, role: Role, named: Option<&str>, want: &Want, ready: &[(E, String)]) -> Vec<(E, String)> {
    let c = conf::get();
    let listed = c["roles"][role.name()].as_array().into_iter().flatten().map(|r| (st(&r["engine"]).to_string(), st(&r["model"]).to_string()));
    let first = named.map(|w| w.split_once(':').map(|(e, m)| (e.to_string(), m.to_string())).unwrap_or((w.to_string(), String::new())));
    let mut out: Vec<(E, String)> = vec![];
    for (name, model) in first.into_iter().chain(listed) {
        let taken = ready.iter().chain(&out).any(|(e, _)| e.name() == name) || want.skip.contains(&name);
        if let Some(e) = (!taken).then(|| engines::get(&name)).flatten().filter(|e| e.available() && engines::resting(app, &name).is_some()) {
            out.push((e, model));
        }
    }
    out
}

impl Ai {
    pub fn of(e: &E) -> Ai {
        let conf = conf::get()["engines"][e.name()].clone();
        let models = Some(e.models()).filter(|m| !m.is_empty());
        let efforts = models.iter().flatten().filter_map(|m| Some((m.clone(), e.efforts(m)?))).collect();
        Ai { name: e.name().into(), label: e.label(), kind: e.kind().into(), auth: e.auth(), models, efforts, conf }
    }

    /// 한도에 닿아 쉬는 모델을 뺀 것. 표에서 가까운 아래 단계의 모델이 대신 맡는다.
    fn awake(app: &A, e: &E) -> Ai {
        let tired = engines::resting_models(app, e.name());
        let mut ai = Ai::of(e);
        if let Some(models) = &mut ai.models {
            models.retain(|m| !tired.iter().any(|(t, _)| m.contains(t.as_str())));
        }
        ai
    }
}

/// 고르기 한 번. AI 를 부르지도 저장소를 보지도 않아, 같은 재료면 늘 같은 답이 나온다.
#[derive(Clone)]
pub struct Chooser<'a> {
    pub role: Role,
    pub want: &'a Want,
    pub need: Need,
    pub facts: Facts,
    pub rules: Rules,
    /// 맡을 만한 AI 가 모두 쉬는 중이라 쉬는 것 가운데서 고른다
    pub waiting: bool,
    /// 쉬고 있어 이번에는 못 맡는 AI
    pub away: Vec<(Ai, String)>,
}

impl Chooser<'_> {
    fn seat(&self) -> Seat {
        match self.role {
            Role::Work => Seat::Work,
            Role::Talk => Seat::Talk,
            Role::Plan => Seat::Plan,
        }
    }

    /// 지금 쓸 수 있는 AI(ready)에서 고른다. 이 일을 할 수 있는 것이 모두 쉬면 쉬는 것(away)에서 고른다.
    pub fn line_up(&self, ready: Vec<(Ai, String)>, named: Option<&str>) -> Vec<Pick> {
        if self.role == Role::Talk {
            return self.answers(&ready, named);
        }
        if self.need.no_codex {
            return self.without_codex(ready, named);
        }
        if self.want.effort.as_deref() == Some(FINISH) {
            if let Some([strong, away]) = self.strong_only(&ready) {
                let mut out = Chooser { away, ..self.clone() }.settle(strong, named);
                let usual = self.settle(ready, named);
                if let (Some(p), Some(u)) = (out.first_mut(), usual.first()) {
                    if p.engine != u.engine {
                        (p.why, p.by) = (words::fixed(FINISH, &p.label, ""), FINISH.into());
                    }
                }
                return out;
            }
        }
        self.settle(ready, named)
    }

    fn settle(&self, ready: Vec<(Ai, String)>, named: Option<&str>) -> Vec<Pick> {
        let fits = |list: &[(Ai, String)]| !self.strictly(list).is_empty();
        if ready.is_empty() || !fits(&ready) && fits(&self.away) {
            return self.waiting().run(self.away.clone(), named);
        }
        self.run(ready, named)
    }

    /// 대화에 답할 차례. 꼭 필요한 것을 할 AI 가 없어도 답이 끊기지 않게 한다: 영상과 음성은 받아 적은 글로도 답할 수 있으니 들을 AI 다음에
    /// 다른 AI 도 세우고, 찾거나 볼 수 있는 AI 를 하나도 잇지 않았으면 있는 AI 가 아는 만큼 답한다.
    fn answers(&self, ready: &[(Ai, String)], named: Option<&str>) -> Vec<Pick> {
        let ask = |need: Need| {
            let c = Chooser { need, ..self.clone() };
            let now = c.strictly(ready);
            let awake = !now.is_empty();
            (if awake { c.run(now, named) } else { c.waiting().run(c.strictly(&self.away), named) }, awake)
        };
        let deaf = Need { hear: false, ..self.need.clone() };
        let (mut out, awake) = ask(self.need.clone());
        if self.need.hear {
            let (read, other_awake) = ask(deaf.clone());
            if out.is_empty() || other_awake && !awake {
                out = read;
            } else {
                let more: Vec<Pick> = read.into_iter().filter(|p| !out.iter().any(|o| o.engine == p.engine)).collect();
                out.extend(more);
            }
        }
        if out.is_empty() {
            return ask(Need { web: false, see: false, ..deaf }).0;
        }
        out
    }

    fn waiting(&self) -> Self {
        Chooser { waiting: true, away: vec![], ..self.clone() }
    }

    /// 꼭 필요한 것을 다 할 수 있는 자리만.
    fn strictly(&self, list: &[(Ai, String)]) -> Vec<(Ai, String)> {
        let need = self.heard(list);
        let fits = |(a, m): &&(Ai, String)| !rank::lacks(a, &self.with_model(a.clone(), m.clone(), &need).1, &need, self.seat());
        list.iter().filter(fits).cloned().collect()
    }

    /// 귀로 듣는 AI 가 하나도 없으면 명령으로 소리를 다룰 수 있는 AI 에게라도 맡긴다. 화면을 누르는 것도 같다.
    fn heard(&self, list: &[(Ai, String)]) -> Need {
        let some = |can: fn(&cards::Card) -> Option<bool>| list.iter().any(|(a, m)| can(&a.card(m)) == Some(true));
        Need { hear: self.need.hear && some(|c| c.hear), hands: self.need.hands && some(|c| c.hands), ..self.need.clone() }
    }

    pub fn run(&self, seats: Vec<(Ai, String)>, named: Option<&str>) -> Vec<Pick> {
        let need = self.heard(&seats);
        let seats: Vec<(Ai, String)> = self.able(seats.into_iter().map(|(a, m)| self.with_model(a, m, &need)).collect(), named, &need);
        let list: Vec<(&Ai, String)> = seats.iter().map(|(a, m)| (a, m.clone())).collect();
        // 사용자가 고른 AI(또는 하던 대화의 AI)가 되면 그것이 맨 앞이고, 나머지는 넘길 차례로 세운다
        if let Some(first) = seats.first().filter(|(a, _)| Some(a.name.as_str()) == named) {
            let how = if self.want.how.is_empty() { "user" } else { &self.want.how };
            let mut out = vec![self.made(&first.0, &first.1, words::fixed(how, &first.0.label, &self.want.note), how, false)];
            out.extend(self.ranked(&list[1..]));
            return out;
        }
        let mut out = self.ranked(&list);
        if let Some(p) = out.first_mut() {
            if let Some((how, extra)) = self.turn(&seats, p, named) {
                let why = words::fixed(how, &p.label, &extra);
                p.why = format!("{why} {}", p.how).trim().to_string();
                p.by = how.into();
            }
        }
        out
    }

    /// seats 에서 고르면 did 보다 이 일을 뚜렷이 잘할 것이 나오나: (자리, 모델)
    pub fn better(&self, seats: Vec<(Ai, String)>, named: Option<&str>, did: (&Ai, &str)) -> Option<(usize, String)> {
        let best = self.run(seats.clone(), named).into_iter().next()?;
        let i = seats.iter().position(|(a, _)| a.name == best.engine)?;
        let same = best.engine == did.0.name && best.model.eq_ignore_ascii_case(did.1);
        let wins = !same && rank::outdoes((&seats[i].0, &best.model), did, &self.need, self.seat(), &self.rules);
        wins.then_some((i, best.model))
    }

    /// 꼭 필요한 것을 못 하는 AI 는 뺀다. 아무도 못 하면 그 가운데 가장 맞는 AI 라도 하게 그대로 둔다. 사용자가 고른 AI 는 늘 남긴다.
    fn able(&self, seats: Vec<(Ai, String)>, named: Option<&str>, need: &Need) -> Vec<(Ai, String)> {
        let can = |(a, m): &(Ai, String)| Some(a.name.as_str()) == named || !rank::lacks(a, m, need, self.seat());
        if seats.iter().any(can) {
            seats.into_iter().filter(can).collect()
        } else {
            seats
        }
    }

    /// 고른 까닭보다 먼저 말할 사정(고르신 AI 를 못 씀, 내 컴퓨터에서만, 모두 쉼, 더 맞는 AI 가 쉼).
    fn turn(&self, seats: &[(Ai, String)], got: &Pick, named: Option<&str>) -> Option<(&'static str, String)> {
        if let Some(n) = named.filter(|_| self.want.how.is_empty()) {
            let label = self.away.iter().find(|(a, _)| a.name == n).map(|(a, _)| a.label.clone()).or_else(|| engines::get(n).map(|e| e.label()));
            return Some(("chosen_rest", label?));
        }
        let c = conf::get();
        if !self.want.cat.is_empty() && c["local_only_cats"].as_array().is_some_and(|a| a.iter().any(|x| x == self.want.cat.as_str())) {
            return Some(("local", String::new()));
        }
        if self.waiting {
            return Some(("wait", String::new()));
        }
        if self.away.is_empty() || got.by == "only" {
            return None;
        }
        let away: Vec<(Ai, String)> = self.away.iter().map(|(a, m)| self.with_model(a.clone(), m.clone(), &self.need)).collect();
        let all: Vec<(&Ai, String)> = seats.iter().chain(&away).map(|(a, m)| (a, m.clone())).collect();
        let free = Facts { used: Default::default(), load: Default::default(), ..self.facts.clone() };
        let best = rank::rank(&all, &self.need, self.seat(), &free, &self.rules);
        let (i, _) = best.order.first()?;
        let better = *i >= seats.len() && !["order", "none", "only", "spread"].contains(&best.by.as_str());
        better.then(|| ("cool", all[*i].0.label.clone()))
    }

    /// 자리에 모델이 적혀 있지 않으면 일에 맞는 모델을 고른다.
    fn with_model(&self, ai: Ai, model: String, need: &Need) -> (Ai, String) {
        let model = if model.is_empty() { st(&ai.conf["model"]).to_string() } else { model };
        let by_table = ai.conf["by_kind"] != false && !self.rules.order;
        let model = match model.is_empty() && by_table {
            true => rank::best_model(&ai, &ai.model_for(need, self.seat()), need, self.seat()),
            false => model,
        };
        (ai, model)
    }

    fn ranked(&self, list: &[(&Ai, String)]) -> Vec<Pick> {
        let r = rank::rank(list, &self.need, self.seat(), &self.facts, &self.rules);
        let first = |n: usize| n == 0;
        r.order
            .iter()
            .enumerate()
            .map(|(n, (i, model))| {
                let (ai, why) = (list[*i].0, if first(n) { r.why.clone() } else { String::new() });
                self.made(ai, model, why, if first(n) { &r.by } else { "" }, true)
            })
            .collect()
    }

    /// 고른 AI 에 실제로 쓸 모델과 노력을 붙인다.
    fn made(&self, ai: &Ai, model: &str, why: String, by: &str, need: bool) -> Pick {
        let asked = self.want.effort.as_deref().filter(|e| EFFORTS.contains(e)).unwrap_or("");
        let model = ai.with_effort(model, asked);
        let own = cards::split_effort(&model).1;
        let effort = match () {
            _ if !own.is_empty() => own.to_string(), // Gemini 는 노력이 모델 이름 끝에 있다
            _ if !asked.is_empty() && !model.contains("haiku") => ai.fit_effort(&model, asked),
            _ if self.role == Role::Work => ai.effort_for(&self.need, &model),
            _ => String::new(),
        };
        let plan = (self.role == Role::Work).then(|| ai.plan(&self.need)).flatten().filter(|p| model.is_empty() || p.model == model);
        let label = models::short(&model);
        let full = self.role == Role::Work && self.want.effort.as_deref() == Some(FINISH) && finishes(&model);
        let (effort, real) = if full { (FINISH.to_string(), if own.is_empty() { ai.deep(&effort, &model) } else { effort }) } else { (effort, String::new()) };
        let how = plan.as_ref().filter(|_| asked.is_empty() && !full).map(|p| p.why(if label.is_empty() { &model } else { &label })).unwrap_or_default();
        Pick {
            engine: ai.name.clone(),
            label: ai.label.clone(),
            model_label: label,
            effort_label: models::effort_label(&effort).into(),
            effort_step: if full { PICKS } else { EFFORTS.iter().position(|e| *e == effort).map(|i| i + 1).unwrap_or(0) },
            effort_of: match effort.as_str() {
                "" => 0,
                FINISH => PICKS,
                "max" => 5,
                _ => 4,
            },
            why: format!("{why} {how}").trim().to_string(),
            by: by.into(),
            need: if need { self.need.kind.clone() } else { String::new() },
            alloc: plan.map(|p| p.value()).unwrap_or(Value::Null),
            how,
            model,
            effort,
            real,
        }
    }
}

/// 이 모델의 등급(1 가장 가벼움 ~ 5)
pub fn level(e: &E, model: &str) -> i64 {
    Ai::of(e).card(model).level
}

/// 돈을 내고 쓰는 열쇠나 구독이 아니라 내 컴퓨터에서 도는 AI 인가.
pub fn is_local(e: &E) -> bool {
    e.auth() == Auth::Local
}

/// 글 한 번으로 끝나는 작은 부탁을 맡길 차례. 모델을 정해 두지 않았으면 그 AI 의 가벼운 것.
/// 내 컴퓨터의 AI 는 몇 분씩 걸려 다른 AI 가 없을 때만(설정 plan_local 이 true 면 적힌 차례 그대로).
pub fn small(app: &A, role: Role) -> Vec<(E, String)> {
    let mut out = engines::chain(app, role, None);
    if conf::get()["plan_local"] != true && out.iter().any(|(e, _)| !is_local(e)) {
        out.retain(|(e, _)| !is_local(e));
    }
    let light = |e: &E| Ai::awake(app, e).model_for(&Need::default(), Seat::Plan);
    out.into_iter().map(|(e, model)| (e.clone(), if model.is_empty() { light(&e) } else { model })).collect()
}

#[cfg(test)]
mod tests;
