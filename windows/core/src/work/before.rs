//! 시작해도 되는지 묻는 카드(시작 전, server/brief.py). 새로 만드는 일 가운데 물을 만한 것만 시작하기 전에 무엇이 생기는지 보이고 한 번 묻는다.
//! 답할 때까지 그 일을 세워 두고, 나중에 하기로 하면 그만두고 맡긴 말을 메모에 담는다. 답 없이 기한이 지나면 맡긴 말대로 시작한다.
use super::missions::Mission;
use crate::lastask;
use crate::permissions::{plain, wait_min, START};
use crate::prelude::*;
use crate::store::NewAsk;
use crate::threads::text::rx;
use crate::usage::estimate::{self, Part};
use crate::voice;
use std::collections::HashSet;

pub const WAIT: &str = "시작해도 될지 답을 기다리는 중";
/// 단추를 누르지 않고 바꿀 점을 말해서 시작한 물음에 적는 말. 대화에 답으로 남기지 않는다
pub const TOLD: &str = "바꿀 점을 말해서 시작";
const GOAL: &str = "끝나면 생기는 것";
const BETTER: &str = "더 좋은 방법";
const MAKES: &str = "만들 것";
const TOOK: &str = "걸리는 시간";
/// 사람이 앞에 있을 때 들어오는 길. 예약과 신호, 메신저로 온 일은 묻느라 멈춰 서지 않는다
const FACED: [&str; 3] = ["hub", "phone", "shortcut"];
const LINE: usize = 80;
/// 길어도 이만큼(분)이면 묻지 않고 바로 한다. 설정 brief {"on": true, "short_min": 10}
const SHORT_MIN: f64 = 10.0;

rx!(NOW, r"바로\s*(해|시작|만들|진행)|묻지\s*(말|않)");
rx!(PLEASE, r"\s*줘(?:요)?$");
// 하는 일의 이름으로 끝난 제목과, 이미 토씨가 붙은 말
rx!(DOES, r"(?:만들|짜|넣|붙이|그리|쓰|바꾸|고치|옮기|하)기$");
rx!(TIED, r"(?:[을를이가은는에의도로]|에서|부터|까지)$");
// 더 좋은 방법이 없다는 말
rx!(NONE, r"^(?:따로\s*)?(?:없|보이지 않)\S*\.?$");

fn key(job: i64) -> String {
    format!("brief:{job}")
}

/// 카드에서 이미 '지금 하기'로 고른 일이라 다시 묻지 않는다.
pub fn chosen(s: &Store, job: i64) {
    s.set(&key(job), json!({"chosen": true}));
}

/// 아직 답하지 않은 일들.
pub fn unsaid(s: &Store) -> HashSet<i64> {
    s.q("SELECT job_id FROM asks WHERE status='pending' AND kind=? AND job_id IS NOT NULL", [START]).iter().map(|r| r.i("job_id")).collect()
}

/// 나누는 AI 가 적은 것(it)을 보고, 물을 만한 일이면 시작 전 물음을 세운다. 한 일에 한 번만.
/// 미션으로 나누기 앞에 불러야 앞선 미션이 답을 기다리지 않고 나서는 일이 없다.
pub fn ask(app: &A, job: i64, it: &Value, missions: &[Mission], review: bool) {
    let (s, cfg) = (&app.store, conf::get());
    let Some(j) = s.job(job) else { return };
    let entry = j.oi("entry_id").and_then(|e| s.entry(e)).unwrap_or_default();
    let faced = FACED.contains(&entry.s("src")) && !truthy(&s.get(&format!("reqcap:entry:{}", entry.i("id"))));
    if cfg["brief"]["on"] == false || it["make"] != true || !faced || lastask::on(s, &j) || !s.get(&key(job)).is_null() || NOW.is_match(j.s("raw")) {
        return;
    }
    let time = estimate::of(s, &parts(&j, missions, review));
    let better = said(&it["brief"]["better"]).filter(|b| !NONE.is_match(b));
    let big = j.s("size") == "heavy" || !missions.is_empty();
    let soon = time.hi <= cfg["brief"]["short_min"].as_f64().unwrap_or(SHORT_MIN) * 60.0;
    // 그림 한 장, 글 한 편처럼 파일 하나가 생기고 마는 일은 바로 시작한다
    if !big && (soon || better.is_none() && j.s("need") != "code") {
        return;
    }
    let goal = said(&it["brief"]["goal"]).unwrap_or_else(|| j.s("title").into());
    let rows = [Some(goal), better, said(&it["brief"]["scope"]), Some(time.text())];
    let rows: Vec<Value> = [GOAL, BETTER, MAKES, TOOK].iter().zip(rows).filter_map(|(k, v)| Some(json!({"k": k, "v": v?}))).collect();
    let (title, yes) = asking(j.s("title"));
    s.set(&key(job), json!({"asked": true}));
    s.add_ask(NewAsk {
        kind: START.into(),
        title,
        what: rows.iter().map(|r| format!("{}: {}", st(&r["k"]), st(&r["v"]))).collect::<Vec<_>>().join("\n"),
        from: j.s("title").into(),
        job: Some(job),
        timeout: Some(wait_min(&cfg) as f64 * 60.0),
        more: json!({"say": rows[0]["v"], "brief": rows, "yes_label": yes, "no_label": "나중에"}),
        ..NewAsk::default()
    });
}

fn said(v: &Value) -> Option<String> {
    let line = head(&one_line(st(v)), LINE);
    (!line.is_empty()).then(|| voice::polish(&line, true))
}

/// '출석 앱 만들기', '출석 앱 만들어 줘' → ('출석 앱을 만들까요?', '만들기')
pub fn asking(title: &str) -> (String, String) {
    let title = head(&one_line(title), LINE);
    let title = PLEASE.replace(title.trim_end_matches('.'), "");
    let title = plain::stem(&title).map_or(title.to_string(), |s| s + "기");
    let Some((what, act)) = title.rsplit_once(' ').filter(|_| DOES.is_match(&title)) else {
        return (format!("{title}, 시작할까요?"), "시작하기".into());
    };
    let bare = what.ends_with(crate::i18n::shape::hangul) && !TIED.is_match(what);
    let what = if bare { tie(what, "을", "를") } else { what.into() };
    (format!("{what} {}", plain::shall(act.trim_end_matches('기'))), act.into())
}

/// 물음 카드에 적을 (한 줄, 접어 둘 것). 한 줄에는 끝나면 무엇이 생기고 얼마나 걸리는지, 더 좋은 방법이 있으면 그것도.
pub fn words(more: &Value) -> (String, String) {
    let row = |k: &str| more["brief"].as_array().into_iter().flatten().find(|r| r["k"] == k).map_or("", |r| st(&r["v"]));
    let goal = if row(GOAL).is_empty() { st(&more["say"]) } else { row(GOAL) };
    let goal = if goal.is_empty() || goal.ends_with(['.', '!', '?']) { goal.to_string() } else { format!("{goal}.") };
    let took = match row(TOOK) {
        "" => String::new(),
        t => format!("{t}{} 걸려요.", if t.ends_with("이내") { "로" } else { "" }),
    };
    let line = [goal, took].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" ");
    let named = |k: &str| if row(k).is_empty() { String::new() } else { format!("{k}: {}", row(k)) };
    (format!("{line}\n{}", named(BETTER)).trim().into(), named(MAKES))
}

/// 물음이 떠 있는 일에 바꿀 점을 말했다. 바꿔서 시작하라는 말이다.
pub fn go(s: &Store, job: i64) {
    if let Some(a) = s.one("SELECT id FROM asks WHERE status='pending' AND kind=? AND job_id=?", (START, job)) {
        s.decide(a.i("id"), true, Some(TOLD));
    }
}

fn parts(j: &Row, missions: &[Mission], review: bool) -> Vec<Part> {
    let mut all: Vec<Part> = missions.iter().map(|m| Part { need: m.need.clone().unwrap_or_default(), after: m.after.clone(), ..Part::default() }).collect();
    if all.is_empty() {
        let engine = st(&j.json("pick")["engine"]).into();
        all.push(Part { engine, need: j.s("need").into(), size: j.s("size").into(), after: vec![] });
    }
    if review {
        all.push(Part { size: "review".into(), after: vec![all.len() - 1], ..Part::default() });
    }
    all
}

/// 지금은 시작하지 않는다. 어디에 담았는지 말한다.
pub fn put_aside(app: &A, job: i64) -> Option<String> {
    let s = &app.store;
    // 나눈 일은 미션이 하나도 나서지 않았을 때만
    let still = |j: &Row| match j.s("kind") {
        "project" => s.children(job).iter().all(|k| k.s("status") == "queued"),
        _ => ["planning", "queued"].contains(&j.s("status")),
    };
    let j = s.job(job).filter(still)?;
    super::cancel(app, job).then(|| {
        s.note_quiet(job, "나중에 하기로 하고 메모에 저장했어요.");
        crate::memo::put(app, j.s("raw"))
    })
}
