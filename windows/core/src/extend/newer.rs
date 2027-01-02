//! git 에서 받은 것에 새 판이 나왔는지 하루에 한 번 보고, 있으면 카드로 알린다. 업데이트를 누르면 새로 살펴본 뒤 다시 묻는다.
use super::card::{self, act};
use super::{pack, source, staged};
use crate::addons;
use crate::prelude::*;

const NEWS: &str = "extend_updates";
const CHECKED: &str = "extend_upd_at";
const DAY: f64 = 86400.0;
const CARD: &str = "updates";
pub const ONLY_GIT: &str = "git 에서 받은 것만 업데이트할 수 있어요.";

/// git 에서 받은 것 하나.
struct Taken {
    id: String,
    git: String,
    commit: String,
    paths: Vec<String>,
}

fn taken(s: &Store) -> Vec<Taken> {
    let one = |id: String, n: &Value| {
        let (git, commit) = (st(&n["git"]).to_string(), st(&n["commit"]).to_string());
        let paths = super::servers::words(&n["paths"]);
        (git.starts_with("https://") && !commit.is_empty()).then_some(Taken { id, git, commit, paths })
    };
    let packs = pack::packs().into_iter().filter_map(|p| one(format!("bundle:{}", p.name), &p.note));
    packs.chain(addons::load(s).iter().filter_map(|a| one(format!("addon:{}", a.id), &a.conf["source"]))).collect()
}

/// 새 판이 있는 것 {번호: {remote, have, at}}
pub fn waiting(s: &Store) -> Map<String, Value> {
    s.get(NEWS).as_object().cloned().unwrap_or_default()
}

pub fn daily(app: &A) {
    if now() - num(&app.store.get(CHECKED)) >= DAY {
        check(app, &source::newest);
    }
}

/// ask 는 저장소의 지금 커밋을 묻는 길.
pub fn check(app: &A, ask: &dyn Fn(&str) -> Option<String>) {
    let s = &app.store;
    s.set(CHECKED, now());
    let all = taken(s);
    let mut news = waiting(s);
    news.retain(|id, _| all.iter().any(|t| t.id == *id));
    for t in &all {
        // 닿지 못했으면 앞서 안 것을 그대로 둔다
        match ask(&t.git) {
            Some(newest) if newest != t.commit => {
                news.insert(t.id.clone(), json!({"remote": head(&newest, 12), "have": head(&t.commit, 12), "at": now()}));
            }
            Some(_) => drop(news.shift_remove(&t.id)),
            None => {}
        }
    }
    let had = waiting(s);
    s.set(NEWS, Value::Object(news.clone()));
    // 이미 알린 것만 남았으면 다시 알리지 않는다
    if news.iter().any(|(id, n)| had.get(id).is_none_or(|h| h["remote"] != n["remote"])) {
        tell(app, &news);
    }
    s.changed();
}

fn bare(id: &str) -> &str {
    id.split_once(':').map_or(id, |(_, n)| n)
}

fn tell(app: &A, news: &Map<String, Value>) {
    let names: Vec<&str> = news.keys().take(6).map(|id| bare(id)).collect();
    let mut acts: Vec<Value> = news
        .keys()
        .take(4)
        .enumerate()
        .map(|(i, id)| act(&format!("get_{i}"), &format!("{} 업데이트", head(bare(id), 16)), format!("/extend/{id}/update")))
        .collect();
    acts.push(act("later", "나중에", "/extend/updates/later".into()));
    card::open(
        app,
        card::New {
            kind: "update",
            about: CARD.into(),
            title: "업데이트가 있어요".into(),
            text: format!("추가한 항목 {}개에 새 버전이 있어요: {}", news.len(), names.join(", ")),
            sub: "업데이트를 누르면 먼저 확인한 뒤 적용할지 다시 물어봐요.".into(),
            acts: json!(acts),
            ..card::New::default()
        },
    );
}

pub fn later(s: &Store) {
    card::close(s, CARD, "업데이트는 나중에 할게요.", "dropped");
}

/// 이 항목은 새 판으로 바꿨거나 지웠다.
pub fn settle(s: &Store, id: &str) {
    let mut news = waiting(s);
    if news.shift_remove(id).is_some() {
        s.set(NEWS, Value::Object(news.clone()));
        if news.is_empty() {
            card::close(s, CARD, "업데이트를 모두 처리했어요.", "done");
        }
    }
}

/// 새 판을 받아 살펴본다.
pub fn fetch(app: &A, id: &str) -> Result<Value, Bad> {
    let Some(t) = taken(&app.store).into_iter().find(|t| t.id == id) else { return bad(404, ONLY_GIT) };
    staged::renew(app, &t.id, &t.git, &t.paths)
}
