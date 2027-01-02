//! 지켜보는 것마다 켜고 끄기와 하는 일, 믿는 곳. 설정 파일의 "signals" 위에 화면에서 고친 것(kv)을 덮는다.
use super::Live;
use crate::connectors;
use crate::prelude::*;

pub const IDS: [&str; 6] = ["server", "page", "github", "calendar", "mail", "hook"];
/// GitHub 에서 볼 수 있는 일: 실행 실패, 새 이슈, 내게 배정, 리뷰 부탁
pub const EVENTS: [&str; 4] = ["fail", "issue", "assigned", "review"];
/// 화면에서 고친 것
const CONF: &str = "signals_conf";

pub fn label(id: &str) -> &'static str {
    match id {
        "server" => "서버가 멈추면",
        "page" => "페이지가 바뀌면",
        "github" => "GitHub 에 일이 생기면",
        "calendar" => "일정이 다가오면",
        "mail" => "새 메일이 오면",
        _ => "다른 앱이 알리면",
    }
}

/// 카드와 기록에 쓰는 짧은 이름.
pub fn short(id: &str) -> &'static str {
    match id {
        "server" => "서버",
        "page" => "페이지",
        "github" => "GitHub",
        "calendar" => "캘린더",
        "mail" => "메일",
        _ => "외부 알림",
    }
}

/// 하는 일 한 문장. servers 는 지켜보는 서버의 이름들.
pub fn about(id: &str, run: bool, servers: &[String]) -> String {
    let then = if run { "바로 맡겨요" } else { "먼저 물어봐요" };
    match id {
        "server" if servers.is_empty() => format!("지켜볼 서버를 추가하면 1분 넘게 응답이 없을 때 스레드를 열고 {then}."),
        "server" => format!("{} 서버가 1분 넘게 응답이 없으면 스레드를 열고 {then}.", servers.iter().take(4).cloned().collect::<Vec<_>>().join("·")),
        "github" => {
            // 남이 쓴 글은 '바로 맡기기'여도 묻기만 한다(issues.rs)
            let then = if run { "바로 맡겨요. 다른 사람이 쓴 글은 먼저 물어봐요" } else { then };
            format!(
                "내 저장소의 기본 브랜치에서 검사가 실패한 채 해결되지 않거나 다른 사람이 이슈·PR을 요청하면 스레드를 열고 {then}. 다른 AI나 사람이 고치고 있으면 시작하지 않아요."
            )
        }
        "page" => "원하는 대로 바뀌면 폰으로 알려요. 신청하거나 사지는 않아요.".into(),
        "calendar" => format!("곧 시작하는 일정이 있으면 미리 스레드를 열고 {then}."),
        "mail" => format!("답이나 할 일이 있는 메일이 오면 스레드를 열고 {then}. 메일을 보내지는 않아요."),
        _ => format!("단축어나 다른 앱이 plop 에 알리면 스레드를 열고 {then}."),
    }
}

/// 지켜보는 것 하나의 설정.
pub struct Source {
    pub on: bool,
    /// 묻지 않고 바로 맡기나
    pub run: bool,
    pub raw: Value,
}

impl Source {
    pub fn every(&self) -> f64 {
        num(&self.raw["every"]).max(20.0)
    }

    /// 이 말이 들어 있을 때만. 비었으면 모두.
    pub fn only(&self) -> Vec<String> {
        words(&self.raw["only"])
    }

    pub fn events(&self) -> Vec<&'static str> {
        EVENTS.into_iter().filter(|e| self.raw["events"].as_array().is_none_or(|l| l.iter().any(|x| x == e))).collect()
    }

    pub fn per_min(&self) -> i64 {
        int(&self.raw["per_min"]).clamp(1, 600)
    }

    pub fn passes(&self, texts: &[&str]) -> bool {
        let (only, all) = (self.only(), texts.join(" ").to_lowercase());
        only.is_empty() || only.iter().any(|w| all.contains(&w.to_lowercase()))
    }
}

fn words(v: &Value) -> Vec<String> {
    v.as_array().into_iter().flatten().filter_map(Value::as_str).map(String::from).collect()
}

fn basic(id: &str) -> Value {
    match id {
        "server" => json!({"on": true, "do": "ask", "every": 60, "targets": []}),
        "github" => json!({"on": true, "do": "ask", "every": 600, "days": 14, "max_repos": 10, "quiet_min": 60, "events": EVENTS}),
        "page" => json!({"on": true, "do": "ask", "every": 60}),
        // 한 일정을 두 번쯤 보게 되어, 한 번 읽지 못해도 놓치지 않는다
        "calendar" => json!({"on": false, "do": "ask", "every": 3600, "ahead": 120}),
        "mail" => json!({"on": false, "do": "ask", "every": 1800}),
        _ => json!({"on": true, "do": "ask", "per_min": 20}),
    }
}

pub fn read(s: &Store, id: &str) -> Source {
    let mut raw = basic(id);
    if id == "github" && truthy(&s.get("born")) {
        raw["on"] = json!(false); // 새로 깐 plop 은 묻지 않고 저장소를 들여다보지 않는다. 예전 자료를 옮겨 왔으면 쓰던 대로
    }
    for over in [&conf::get()["signals"][id], &saved(s)["sources"][id]] {
        for (k, v) in over.as_object().into_iter().flatten() {
            raw[k] = v.clone();
        }
    }
    Source { on: truthy(&raw["on"]), run: raw["do"] == "run", raw }
}

/// 화면에서 고친 것 모두.
pub fn saved(s: &Store) -> Value {
    match s.get(CONF) {
        v if v.is_object() => v,
        _ => json!({}),
    }
}

pub fn save(s: &Store, change: impl FnOnce(&mut Value)) {
    let _one = s.lock();
    let mut all = saved(s);
    change(&mut all);
    s.set(CONF, all);
    s.changed();
}

/// 이미 본 것을 적어 두는 자리.
pub fn seen_key(id: &str) -> String {
    format!("signals_seen:{id}")
}

/// 화면에서 고른 대로 바꾼다: {"on", "do", "only", "events", "per_min"} 가운데 온 것만.
pub fn set(app: &A, id: &str, d: &Value) -> Result<(), Bad> {
    let Some(id) = IDS.into_iter().find(|k| *k == id) else { return bad(404, "그런 신호는 없어요.") };
    let s = &app.store;
    let on = d["on"].as_bool();
    if let Some(why) = connectors::find(id).filter(|_| on == Some(true)).and_then(|k| k.shut(s)) {
        connectors::learn(app);
        return bad(409, why);
    }
    let was = read(s, id).on;
    save(s, |all| {
        let mut one = Map::new();
        if let Some(on) = on {
            one.insert("on".into(), json!(on));
        }
        if ["ask", "run"].contains(&st(&d["do"])) {
            one.insert("do".into(), d["do"].clone());
        }
        if d["only"].is_array() {
            let only: Vec<String> = words(&d["only"]).iter().map(|w| head(&one_line(w), 40)).filter(|w| !w.is_empty()).take(20).collect();
            one.insert("only".into(), json!(only));
        }
        if let Some(l) = d["events"].as_array().filter(|_| id == "github") {
            one.insert("events".into(), json!(EVENTS.iter().filter(|e| l.iter().any(|x| x == *e)).collect::<Vec<_>>()));
        }
        if let Some(n) = d["per_min"].as_i64().filter(|_| id == "hook") {
            one.insert("per_min".into(), json!(n.clamp(1, 600)));
        }
        for (k, v) in one {
            all["sources"][id][k] = v;
        }
    });
    if on == Some(true) && !was {
        // 켤 때 이미 있던 것은 기준으로만 삼는다. 옛 실패로 한꺼번에 울리지 않게
        s.del(&seen_key(id));
        app.of::<Live>().last.lock().remove(id);
    }
    if on == Some(false) {
        super::forgive(app, id);
    }
    Ok(())
}

/// 믿는 곳: 여기서 온 신호만 '바로 맡기기'가 된다. "*" 는 모두.
pub fn allowed(s: &Store, id: &str) -> Vec<String> {
    let over = saved(s);
    let picked = [&over["allow"][id], &conf::get()["signals"]["allow"][id]].into_iter().find(|v| v.is_array()).map(words);
    let all = ["server", "calendar", "hook"].contains(&id);
    picked.unwrap_or_else(|| if all { vec!["*".into()] } else { vec![] }).into_iter().take(200).collect()
}

/// 믿는 곳에 넣거나 뺀다. 이름이 비었거나 모르는 신호면 false.
pub fn allow(s: &Store, id: &str, who: &str, add: bool) -> bool {
    let who = head(&one_line(who), 200).to_lowercase();
    if !IDS.contains(&id) || who.is_empty() {
        return false;
    }
    let mut list = allowed(s, id);
    list.retain(|x| x.to_lowercase() != who);
    if add {
        list.push(who);
    }
    save(s, |all| all["allow"][id] = json!(list));
    true
}

/// 믿는 곳에서 왔나. GitHub 은 로그인한 계정의 저장소를 저절로 믿는다.
pub fn trusted(app: &A, id: &str, who: &str) -> bool {
    let who = who.to_lowercase();
    let mine = app.of::<Live>().github.lock().as_ref().map(|u| u.to_lowercase());
    if id == "github" && mine.is_some_and(|m| who.split('/').next() == Some(m.as_str())) {
        return true;
    }
    allowed(&app.store, id).iter().any(|a| {
        let a = a.to_lowercase();
        alike(&a, &who) || (a.starts_with('@') && who.contains('@') && who.ends_with(&a))
    })
}

/// `*` 와 `?` 를 아는 견주기: "team/*"
fn alike(pattern: &str, text: &str) -> bool {
    let p = regex::escape(pattern).replace(r"\*", ".*").replace(r"\?", ".");
    regex::Regex::new(&format!("^(?s:{p})$")).is_ok_and(|r| r.is_match(text))
}
