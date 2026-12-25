//! AI 마다의 능력 카드와 특기, 그리고 일에 맞는 모델과 노력(server/route.py 의 card·good_w·model_for·effort_for, server/cards.json).
//! 처음 값은 cards.json 에 있고, 설정 engines.<이름> 의 card·good·by_kind … 가 그 앞에 선다.
use super::alloc::{self, Pace, Plan};
use super::need::Need;
use crate::app::A;
use crate::engines::{self, Auth, E};
use crate::util::*;
use crate::{chrome, conf};
use regex::{Regex, RegexBuilder};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::LazyLock;

pub const TRAITS: [&str; 9] = ["research", "longread", "media", "code", "write", "files", "think", "simple", "big"];
pub const EFFORTS: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];

/// 고르는 데 쓰는 AI 하나의 사실. 엔진에서 뽑아 오고, 시험에서는 손으로 만든다.
#[derive(Clone, Debug)]
pub struct Ai {
    pub name: String,
    pub label: String,
    /// claude_code, codex, agy, openai …
    pub kind: String,
    pub auth: Auth,
    /// 지금 내놓는 모델. 아직 모르면 None
    pub models: Option<Vec<String>>,
    /// 모델마다 고를 수 있는 노력. 없는 모델은 모름
    pub efforts: HashMap<String, Vec<String>>,
    /// 설정 engines.<이름>
    pub conf: Value,
    /// plop 의 확장으로 사용자의 Chrome 을 다룰 수 있나. 이어져 있을 때만이라 카드에 적어 두지 않는다
    pub linked: bool,
}

/// 카드. None 은 모름.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Card {
    pub web: Option<bool>,
    pub tools: Option<bool>,
    pub see: Option<bool>,
    pub hear: Option<bool>,
    /// 로그인된 웹이나 앱 화면을 직접 누를 수 있나
    pub hands: Option<bool>,
    /// 한 번에 읽는 양(천 토큰)
    pub context: Option<i64>,
    /// 어려운 일을 어디까지 해내나(1~5)
    pub level: i64,
}

struct Data {
    engines: Value,
    models: Vec<(Regex, Value)>,
    /// 대화 차례표: 갈래마다 먼저 답할 AI 의 종류
    talk: Value,
    /// 완주를 맡길 센 모델의 집안 이름
    finish: Vec<String>,
    /// 답하기 전에 챙길 것을 일러 줄 모델의 집안 이름: 많이, 조금
    help: [Vec<String>; 2],
}

static DATA: LazyLock<Data> = LazyLock::new(|| {
    let raw = parse(&crate::web::text("cards.json").unwrap_or_default());
    let rx = |m: &Value| RegexBuilder::new(st(&m["match"])).case_insensitive(true).build().ok();
    let models = raw["models"].as_array().into_iter().flatten().filter_map(|m| Some((rx(m)?, m.clone()))).collect();
    Data {
        engines: raw["engines"].clone(),
        models,
        talk: raw["talk"]["order"].clone(),
        finish: names(&raw["finish"]),
        help: ["more", "some"].map(|k| names(&raw["help"][k])),
    }
});

/// "26b", "7B" 처럼 이름에 적힌 모델 크기
static SIZE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)(?:^|[^\w.])(\d+(?:\.\d+)?)\s*b\b").unwrap());
static SMALL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)mini|small|tiny|nano").unwrap());

/// 설정 route 의 고르기 방식.
#[derive(Clone, Debug)]
pub struct Rules {
    /// best(가장 잘할 AI) | order(적힌 순서대로)
    pub order: bool,
    /// quality | balance | save
    pub save: String,
    pub learn: bool,
    /// 한도를 쓰는 빠르기로 아낄지
    pub pace: bool,
    /// 설정 talk_order: 대화에서 표보다 먼저 답할 AI
    pub talk_order: Value,
}

impl Rules {
    pub fn of(route: &Value) -> Rules {
        let save = match st(&route["save"]) {
            s @ ("quality" | "save") => s,
            _ => "balance",
        };
        let order = route["mode"] == "order";
        Rules { order, save: save.into(), learn: route["learn"] != false, pace: route["pace"] != "off", talk_order: Value::Null }
    }

    pub fn now() -> Rules {
        let c = crate::conf::get();
        Rules { talk_order: c["talk_order"].clone(), ..Rules::of(&c["route"]) }
    }
}

/// 이 갈래를 먼저 받을 차례(AI 이름이나 종류). 표에 줄이 없는 갈래는 plain 줄을 쓴다. 설정 talk_order(mine)에 적은 AI 가 표보다 앞선다.
pub fn talk_line(kind: &str, mine: &Value) -> Vec<String> {
    let table = &DATA.talk;
    let own = if mine[kind].is_null() && table[kind].is_null() { "plain" } else { kind };
    let row = if table[own].is_null() { &table["plain"] } else { &table[own] };
    names(&mine[own]).into_iter().chain(names(row)).collect()
}

/// 이 AI 의 분배표를 쓰기 시작한 날. 그 앞의 결과는 단계 번호와 모델이 지금과 달라 배우지 않는다.
pub fn since(ai: &Ai) -> &str {
    ai.table().map(|t| st(&t["since"])).unwrap_or("")
}

/// plop 의 Chrome 확장으로 로그인된 웹을 누를 수 있는 AI(hands.rs 의 pick)
const LINKS: [&str; 3] = ["claude_code", "codex", "agy"];

impl Ai {
    pub fn of(e: &E) -> Ai {
        let conf = conf::get()["engines"][e.name()].clone();
        let models = Some(e.models()).filter(|m| !m.is_empty());
        let efforts = models.iter().flatten().filter_map(|m| Some((m.clone(), e.efforts(m)?))).collect();
        Ai { name: e.name().into(), label: e.label(), kind: e.kind().into(), auth: e.auth(), models, efforts, conf, linked: false }
    }

    /// 지금 이 컴퓨터에서 할 수 있는 것까지 본 것.
    pub fn here(app: &A, e: &E) -> Ai {
        Ai { linked: LINKS.contains(&e.kind()) && chrome::ready(app), ..Ai::of(e) }
    }

    /// 한도에 닿아 쉬는 모델을 뺀 것. 표에서 가까운 아래 단계의 모델이 대신 맡는다.
    pub fn awake(app: &A, e: &E) -> Ai {
        let tired = engines::resting_models(app, e.name());
        let mut ai = Ai::here(app, e);
        if let Some(models) = &mut ai.models {
            models.retain(|m| !tired.iter().any(|(t, _)| m.contains(t.as_str())));
        }
        ai
    }
}

impl Ai {
    /// 이 모델을 얼마나 거들까: 2 가벼운 모델(내 컴퓨터에서 도는 것은 모두), 1 가운데 모델, 0 센 모델(하는 법을 묶지 않는다). 낱말은 cards.json 의 help.
    pub fn help(&self, model: &str) -> u8 {
        let model = if model.is_empty() { st(&self.conf["model"]) } else { model };
        match &DATA.help {
            _ if self.auth == Auth::Local => 2,
            [more, _] if is_one_of(model, more) => 2,
            [_, some] if is_one_of(model, some) => 1,
            _ => 0,
        }
    }

    /// cards.json 의 이름: openai 는 내 컴퓨터와 열쇠를 가른다.
    pub fn family(&self) -> &str {
        match (self.kind.as_str(), self.auth) {
            ("openai", Auth::Local) => "openai:local",
            ("openai", _) => "openai:key",
            (k, _) => k,
        }
    }

    fn row(&self) -> &'static Value {
        &DATA.engines[self.family()]
    }

    /// 그 모델의 줄. 내 컴퓨터의 모델은 이름이 제각각이라 보지 않는다.
    fn model_row(&self, model: &str) -> Value {
        if model.is_empty() || self.auth == Auth::Local {
            return Value::Null;
        }
        let mine = |m: &Value| matches!(st(&m["engine"]), "" | "*") || m["engine"] == self.family() || m["engine"] == self.kind.as_str();
        DATA.models.iter().find(|(re, m)| mine(m) && re.is_match(model)).map(|x| x.1.clone()).unwrap_or_default()
    }

    /// 설정이나 카드의 칸 하나. 설정이 먼저다.
    fn part(&self, key: &str) -> &Value {
        if self.conf[key].is_object() {
            &self.conf[key]
        } else {
            &self.row()[key]
        }
    }

    pub fn card(&self, model: &str) -> Card {
        let model = if model.is_empty() { st(&self.conf["model"]) } else { model };
        let own = &self.conf["model_profiles"][model];
        let mut v = json!({"web": null, "tools": true, "see": null, "hear": false, "hands": null, "context": null, "level": 3});
        let row = self.model_row(model);
        for part in [&self.row()["card"], &row["card"], &self.conf["card"], own] {
            for (k, x) in part.as_object().into_iter().flatten() {
                // 모른다(null)고 적은 것은 맨 앞의 표에서만 받아들인다
                if v.get(k).is_some() && (!x.is_null() || std::ptr::eq(part, &self.row()["card"])) {
                    v[k] = x.clone();
                }
            }
            if std::ptr::eq(part, &row["card"]) && self.auth == Auth::Local {
                if let Some(l) = local_level(model) {
                    v["level"] = json!(l);
                }
            }
        }
        if truthy(&self.conf["no_tools"]) {
            v["tools"] = json!(false);
        }
        Card {
            web: v["web"].as_bool(),
            tools: v["tools"].as_bool(),
            see: v["see"].as_bool(),
            hear: v["hear"].as_bool(),
            hands: if self.linked { Some(true) } else { v["hands"].as_bool() },
            context: v["context"].as_i64(),
            level: v["level"].as_i64().unwrap_or(3).clamp(1, 5),
        }
    }

    /// 다른 AI 보다 앞서는 일의 종류와 정도(0~1).
    pub fn goods(&self, model: &str) -> HashMap<String, f64> {
        let model = if model.is_empty() { st(&self.conf["model"]) } else { model };
        let row = self.model_row(model);
        let base = weights(if row["good"].is_null() { &self.row()["good"] } else { &row["good"] });
        let own = &self.conf["good"];
        let Some(own_map) = own.as_object() else {
            return if own.is_array() { weights(own) } else { base };
        };
        // 1 보다 큰 값이 있으면 0~3 으로 적던 옛 꼴이다: 3 이면 특기
        let old = own_map.values().any(|v| num(v) > 1.0);
        let mut out = base;
        for (k, v) in own_map.iter().filter(|(k, v)| TRAITS.contains(&k.as_str()) && v.is_number()) {
            let w = match num(v) {
                x if !old => x.clamp(0.0, 1.0),
                x if x >= 3.0 => 1.0,
                x if x >= 2.5 => 0.5,
                _ => 0.0,
            };
            out.insert(k.clone(), w);
        }
        out.retain(|_, w| *w > 0.0);
        out
    }

    /// 비슷한 가벼운 일을 먼저 받을 AI 인가.
    pub fn first_if_alike(&self) -> bool {
        self.conf["first_if_alike"].as_bool().unwrap_or_else(|| truthy(&self.row()["first_if_alike"]))
    }

    /// 분배표. 모델을 못박았거나 껐으면 없다.
    pub fn table(&self) -> Option<&Value> {
        if !st(&self.conf["model"]).is_empty() || self.conf["alloc"] == false || self.conf["by_kind"] == false {
            return None;
        }
        Some(self.part("alloc")).filter(|t| truthy(&t["steps"]))
    }

    /// 이 일을 이 AI 에게 맡길 때의 단계. 분배표가 없으면 None.
    pub fn plan(&self, r: &Need) -> Option<Plan> {
        let none = Pace::default();
        alloc::plan(self.table()?, r, self.family(), r.pace.get(&self.name).unwrap_or(&none), self.models.as_deref())
    }

    /// 이 일에 쓸 모델. 없으면 빈 글(그 AI 의 기본 모델).
    pub fn model_for(&self, r: &Need, seat: Seat) -> String {
        if !st(&self.conf["model"]).is_empty() || self.conf["by_kind"] == false {
            return String::new();
        }
        if let Some(p) = self.plan(r).filter(|p| seat == Seat::Work && !p.model.is_empty()) {
            let known = self.models.as_ref().is_some_and(|m| m.contains(&p.model));
            return if known { p.model } else { String::new() };
        }
        let mine = names(&self.part("by_role")[seat.role()]);
        let Some(models) = &self.models else {
            // 켜자마자처럼 목록을 아직 모를 때. 기본 모델은 무거워서 첫 답이 오래 걸린다.
            // Codex 는 표에 가족 이름만 있어 목록 없이는 부를 수 없다
            return mine.into_iter().next().filter(|_| self.kind != "codex").unwrap_or_default();
        };
        let mut want = mine;
        if seat != Seat::Plan {
            if seat == Seat::Work || ["research", "media", "longread"].contains(&r.kind.as_str()) {
                want.extend(names(&self.part("by_kind")[r.kind.as_str()]));
            }
            if seat == Seat::Work && self.needs_top(r) {
                want.extend(names(&self.part("top")["model"]));
            }
            want.extend(names(&self.part("by_level")[r.level.to_string()]));
        }
        if seat != Seat::Talk {
            let own = &self.conf["default"];
            want.extend(names(if own.is_null() { &self.row()["default"] } else { own }));
        }
        want.iter().find_map(|m| alloc::named(m, models)).unwrap_or_default().to_string()
    }

    fn needs_top(&self, r: &Need) -> bool {
        let top = self.part("top");
        let at = |k: &str, other: i64| if top[k].is_null() { other } else { int(&top[k]) };
        let known = top["kinds"].as_array().into_iter().flatten().any(|k| k == r.kind.as_str());
        (known && r.level >= at("min_level", 5)) || (r.stuck && r.level >= at("stuck_level", 4))
    }

    /// 이 일에 쓸 노력. 없으면 빈 글(그 AI 의 기본값).
    pub fn effort_for(&self, r: &Need, model: &str) -> String {
        if self.conf["effort"] == false {
            return String::new();
        }
        if let Some(e) = self.conf["effort"].as_str() {
            return e.into();
        }
        // 분배표가 고른 모델 그대로일 때만. 한도로 모델이 바뀌었으면 아래 표로
        if let Some(p) = self.plan(r).filter(|p| !p.effort.is_empty() && (model.is_empty() || p.model == model)) {
            return p.effort;
        }
        let low = model.to_lowercase();
        let by_model = self.part("effort_by_model").as_object().into_iter().flatten();
        if let Some((_, v)) = by_model.filter(|_| !low.is_empty()).find(|(k, _)| low.contains(k.as_str())) {
            return st(v).into();
        }
        st(&self.part("effort_by_level")[r.level.to_string()]).into()
    }

    /// 고른 노력. 그 모델에 없으면 바로 아래 것.
    pub fn fit_effort(&self, model: &str, asked: &str) -> String {
        let has = |e: &&&str| self.efforts.get(model).is_none_or(|had| had.iter().any(|h| h == **e));
        upto(asked).find(has).map(|e| e.to_string()).unwrap_or_default()
    }

    /// 노력이 모델 이름 끝에 붙는 AI(Gemini)에서, 고른 노력의 모델 이름으로 바꾼다. 그 노력이 없는 모델이면 바로 아래 것.
    pub fn with_effort(&self, model: &str, effort: &str) -> String {
        if self.kind != "agy" || !EFFORTS.contains(&effort) {
            return model.into();
        }
        let base = split_effort(model).0;
        let known = |m: &String| self.models.as_ref().is_none_or(|a| a.contains(m));
        if base.is_empty() {
            let end = format!("-{effort}");
            return self.models.iter().flatten().find(|m| m.ends_with(&end)).cloned().unwrap_or_default();
        }
        upto(effort).map(|e| format!("{base}-{e}")).find(known).unwrap_or_else(|| model.into())
    }

    /// 이 AI 의 모델들, 센 것부터.
    pub fn ladder(&self) -> Vec<String> {
        names(if self.conf["ladder"].is_array() { &self.conf["ladder"] } else { &self.row()["ladder"] })
    }

    /// 한도가 차면 넘어갈 다음 모델(큰 것부터). 없으면 None.
    pub fn next_down(&self, model: &str) -> Option<String> {
        let ladder = self.ladder();
        let m = model.to_lowercase();
        let i = ladder.iter().position(|x| x.to_lowercase() == m || (m.starts_with("claude-") && m.contains(&x.to_lowercase())))?;
        ladder.get(i + 1).cloned()
    }
}

/// 모델을 고르는 자리. 대화와 나누기는 기다리는 사람이 있어 빨리 답하는 모델이 먼저다.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Seat {
    Work,
    Talk,
    Plan,
}

impl Seat {
    fn role(self) -> &'static str {
        match self {
            Seat::Work => "",
            Seat::Talk => "talk",
            Seat::Plan => "plan",
        }
    }
}

/// 모델 이름과 그 끝에 붙은 노력.
pub fn split_effort(model: &str) -> (&str, &str) {
    let low = model.to_lowercase();
    match EFFORTS.iter().find(|e| low.ends_with(&format!("-{e}"))) {
        Some(e) => (&model[..model.len() - e.len() - 1], e),
        None => (model, ""),
    }
}

/// 고른 노력부터 아래로.
fn upto(effort: &str) -> impl Iterator<Item = &'static &'static str> {
    let n = EFFORTS.iter().position(|e| *e == effort).map_or(0, |i| i + 1);
    EFFORTS[..n].iter().rev()
}

/// 끝까지 만들고 써 보고 고치는 일(완주)을 맡길 만큼 센 모델인가. 집안 이름은 cards.json 의 finish.
pub fn finishes(model: &str) -> bool {
    is_one_of(model, &DATA.finish)
}

/// 모델 이름에 이 낱말들 가운데 하나가 들었나.
fn is_one_of(model: &str, words: &[String]) -> bool {
    let low = model.to_lowercase();
    low.split(|c: char| !c.is_ascii_alphabetic()).any(|w| words.iter().any(|f| f == w))
}

/// 모델 한 칸: 이름 하나 또는 좋은 차례의 목록.
fn names(v: &Value) -> Vec<String> {
    let list = if v.is_array() { v.as_array().cloned().unwrap_or_default() } else { vec![v.clone()] };
    list.iter().map(st).filter(|s| !s.is_empty()).map(String::from).collect()
}

/// good 을 {일의 종류: 0~1} 로. 목록이면 모두 1.
fn weights(v: &Value) -> HashMap<String, f64> {
    let known = |k: &str| TRAITS.contains(&k);
    match v {
        Value::Array(a) => a.iter().map(st).filter(|k| known(k)).map(|k| (k.to_string(), 1.0)).collect(),
        Value::Object(o) => o.iter().filter(|(k, w)| known(k) && num(w) > 0.0).map(|(k, w)| (k.clone(), num(w).min(1.0))).collect(),
        _ => HashMap::new(),
    }
}

/// 내 컴퓨터의 모델은 이름에 적힌 크기로 등급을 짐작한다.
fn local_level(model: &str) -> Option<i64> {
    if let Some(c) = SIZE.captures(model) {
        let b: f64 = c[1].parse().unwrap_or(0.0);
        return Some(if b >= 60.0 {
            3
        } else if b >= 12.0 {
            2
        } else {
            1
        });
    }
    SMALL.is_match(model).then_some(1)
}

/// 화면에 보일 카드(설정 > AI).
pub fn public(ai: &Ai, model: &str) -> Value {
    let c = ai.card(model);
    let cost = match ai.auth {
        Auth::Subscription => "subscription",
        Auth::Key => "key",
        Auth::Local => "local",
    };
    let mut goods: Vec<(String, f64)> = ai.goods(model).into_iter().filter(|x| x.1 >= 0.5).collect();
    goods.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| TRAITS.iter().position(|t| *t == a.0).cmp(&TRAITS.iter().position(|t| *t == b.0))));
    json!({
        "card": {"web": c.web, "tools": c.tools, "see": c.see, "hear": c.hear, "hands": c.hands, "context": c.context, "level": c.level,
                 "local": ai.auth == Auth::Local, "cost": cost},
        "good": goods.iter().take(4).map(|g| super::words::trait_name(&g.0)).collect::<Vec<_>>(),
    })
}
