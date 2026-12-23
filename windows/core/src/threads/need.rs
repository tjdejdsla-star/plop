//! 내 차례(server/flow.py _need): 이 스레드에서 지금 사람이 할 것 하나. 허락, 시안 고르기, 올리기, 확인 부탁, 멈춘 일 차례로 본다.
use super::page::{Page, ACTIVE};
use super::{show, stopped};
use super::text::{plain, report, rx};
use crate::conf;
use crate::store::{Row, Store};
use crate::util::*;
use serde_json::{json, Value};

rx!(ASKING, r"(주세요|주실래요|봐요|보세요|돼요|되나요|할까요|볼까요|드려요)[.!?]?\s*$");
rx!(URLISH, r"(?i)^(https?://\S+|[a-z][a-z0-9+.-]{1,20}://\S*)$");
rx!(CHECK_WORD, r"\s*(을|를)?\s*(확인|점검|살펴보기|보기)\s*(하기|해 주세요|해주세요)?\s*$");
rx!(CHECKING, r"(확인|점검)\s*하기$");
rx!(HOST, r"(?i)^[a-z]+://(www\.)?");

/// 고르기 카드는 choice 가, 올리기 카드는 아래 ship 이 따로 본다.
const CHOICE: &str = "고르기";
const SHIP: &str = "올리기";
/// 일이 시안을 내고 남긴 확인 부탁의 제목. 시안 카드가 따로 보인다.
const PICK_TITLE: &str = "시안 고르기";

/// 사람이 할 것 하나. 없으면 Null.
pub fn need(s: &Store, page: &Page, jobs: &[&Row]) -> Value {
    let live = jobs.iter().any(|j| ACTIVE.contains(&j.s("status")));
    let asks = open_asks(page, jobs);
    ask(&asks, jobs)
        .or_else(|| choice(&asks))
        .or_else(|| draft(page, jobs))
        .or_else(|| ship(&asks, jobs))
        .or_else(|| (!live).then(|| check(s, page, jobs)).flatten())
        .or_else(|| (!live).then(|| stuck(s, jobs)).flatten())
        .unwrap_or(Value::Null)
}

fn open_asks<'a>(page: &'a Page, jobs: &[&Row]) -> Vec<&'a Row> {
    let t = now();
    let mut out: Vec<&Row> = page.family(jobs).iter().filter_map(|i| page.asks.get(i)).flatten().filter(|a| a.of("expires").is_none_or(|e| t < e)).collect();
    out.sort_by_key(|a| a.i("id"));
    out.dedup_by_key(|a| a.i("id"));
    out
}

fn status_of<'a>(jobs: &[&'a Row], id: i64) -> &'a str {
    jobs.iter().find(|j| j.i("id") == id).map_or("", |j| j.s("status"))
}

fn is_ship(a: &Row) -> bool {
    a.s("kind") == SHIP || truthy(&a.json("more")["ship"])
}

fn answer(id: &str, label: &str, ask: i64, allow: bool) -> Value {
    json!({"id": id, "label": label, "call": {"path": format!("/ask/{ask}"), "body": {"allow": allow}}})
}

fn note(a: &Row) -> Value {
    match plain(a.s("why"), Some(120)) {
        w if w.is_empty() => Value::Null,
        w => json!(w),
    }
}

/// 허락 카드.
fn ask(asks: &[&Row], jobs: &[&Row]) -> Option<Value> {
    let a = asks.iter().find(|a| {
        let over = ["done", "canceled"].contains(&status_of(jobs, a.i("job_id"))) && !a.b("blocking");
        a.s("kind") != CHOICE && !is_ship(a) && !over
    })?;
    let more = a.json("more");
    let label = |k: &str, or: &str| head(more[k].as_str().filter(|l| !l.is_empty()).unwrap_or(or), 12);
    let id = a.i("id");
    let acts = if a.b("mac") {
        vec![]
    } else {
        vec![answer("allow", &label("yes_label", "허용"), id, true), answer("deny", &label("no_label", "거절"), id, false)]
    };
    let text = more["say"].as_str().filter(|t| !t.is_empty()).unwrap_or(a.s("title"));
    Some(json!({"kind": "ask", "text": plain(text, Some(80)), "note": note(a), "acts": acts, "ref": format!("ask:{id}"), "step": "확인하기"}))
}

/// 일이 하다가 물은 것. 고르는 것마다 고르면 어떻게 되는지(sub)와 추천(rec)을 함께 보인다.
fn choice(asks: &[&Row]) -> Option<Value> {
    let a = asks.iter().find(|a| a.s("kind") == CHOICE)?;
    let (id, more) = (a.i("id"), a.json("more"));
    let best = more["rec"].as_i64().unwrap_or(0);
    let options = more["options"].as_array().into_iter().flatten().enumerate();
    let acts: Vec<Value> = options
        .map(|(n, o)| {
            let mut act = json!({"id": format!("o{n}"), "label": o["label"], "call": {"path": format!("/ask/{id}"), "body": {"pick": n}}});
            if truthy(&o["does"]) {
                act["sub"] = o["does"].clone();
            }
            if n as i64 == best {
                act["rec"] = json!(true);
            }
            act
        })
        .collect();
    let text = more["say"].as_str().filter(|t| !t.is_empty()).unwrap_or(a.s("title"));
    let why = a.os("why").filter(|w| !w.is_empty());
    Some(json!({"kind": "ask", "form": "choose", "text": text, "note": why, "acts": acts, "ref": format!("ask:{id}"), "step": "고르기", "job": a.v("job_id")}))
}

/// 시안 여럿 가운데 고르기.
fn draft(page: &Page, jobs: &[&Row]) -> Option<Value> {
    jobs.iter().rev().find_map(|j| {
        let rec = page.drafts.get(&j.i("id")).filter(|r| r["state"] == "open")?;
        let n = rec["items"].as_array().map(Vec::len).filter(|n| *n > 0)?;
        Some(json!({"kind": "pick", "text": format!("시안 {n}개 가운데 하나를 골라 주세요"), "acts": [], "open": "drafts", "ref": format!("job:{}", j.i("id")), "step": "시안 고르기"}))
    })
}

/// 다 만든 것을 올릴지.
fn ship(asks: &[&Row], jobs: &[&Row]) -> Option<Value> {
    let a = asks.iter().find(|a| is_ship(a) && (a.b("blocking") || !ACTIVE.contains(&status_of(jobs, a.i("job_id")))))?;
    let more = a.json("more");
    let what = plain(more["does"][0].as_str().filter(|t| !t.is_empty()).unwrap_or(a.s("what")), Some(60));
    let text = if what.is_empty() { "올릴까요?".to_string() } else { format!("올릴까요? {what}") };
    let id = a.i("id");
    let acts = [answer("ship", "올리기", id, true), answer("later", "나중에", id, false)];
    Some(json!({"kind": "ship", "text": text, "sub": text, "note": note(a), "acts": acts, "ref": format!("ask:{id}"), "step": "올리기"}))
}

/// 일이 남긴 확인 부탁. 그 뒤에 새 일을 맡겼거나 같은 일을 다시 돌렸으면 지나간 것이다.
fn check(s: &Store, page: &Page, jobs: &[&Row]) -> Option<Value> {
    let newest = |k: fn(&Row) -> f64| jobs.iter().map(|j| k(j)).fold(0.0, f64::max);
    let (run, fin) = (newest(|j| j.f("created").max(j.f("started"))), newest(|j| j.f("finished")));
    let mut rows: Vec<&Row> = jobs.iter().filter_map(|j| page.mine.get(&j.i("id"))).flatten().collect();
    rows.sort_by_key(|r| -r.i("id"));
    rows.into_iter()
        .filter(|r| r.s("kind") == "check" && r.s("title") != PICK_TITLE)
        .filter(|r| run <= r.f("created") + 1.0 && fin <= r.f("created") + 2.0 && status_of(jobs, r.i("job_id")) != "failed")
        .filter(|r| !waits_to_ship(s, r.i("job_id")))
        .find_map(|r| check_card(r, jobs))
}

/// 아직 올리지 않은 결과를 써 보라고 부탁하지 않는다.
fn waits_to_ship(s: &Store, job: i64) -> bool {
    s.one("SELECT status FROM asks WHERE job_id=? AND kind=? ORDER BY id DESC LIMIT 1", (job, SHIP)).is_some_and(|a| a.s("status") != "allowed")
}

/// 확인 부탁 한 장. 볼 것도 갈 곳도 없으면 내 차례로 올리지 않는다.
fn check_card(r: &Row, jobs: &[&Row]) -> Option<Value> {
    let det = r.json("detail");
    let job = r.i("job_id");
    let rep = jobs.iter().find(|j| j.i("id") == job).map_or(Value::Null, |j| report(j));
    let first = plain(r.s("note").split(" | ").next().unwrap_or(""), Some(240));
    let shown: Vec<Value> = det["show"].as_array().into_iter().flatten().filter(|s| s.is_object()).take(4).map(|s| show::fresh(job, &rep, s)).collect();
    let place = match &det["where"] {
        w if w.is_object() => w.clone(),
        _ if !truthy(&det) && !first.is_empty() => json!({"how": first}),
        _ => Value::Null,
    };
    if shown.is_empty() && !truthy(&place["how"]) {
        return None;
    }
    let title = r.s("title");
    let asked = det["text"].as_str().filter(|t| !t.is_empty()).map(String::from).unwrap_or_else(|| ask_sentence("", title));
    let text = if asked.is_empty() { plain(title, Some(60)) } else { asked };
    let sub = plain(title, Some(40));
    let id = format!("m{}", r.i("id"));
    let mut out = json!({
        "kind": "check", "text": text, "sub": if sub.is_empty() { &text } else { &sub },
        "acts": [{"id": "ok", "label": "좋아요", "call": {"path": format!("/mine/{id}"), "body": {"done": true}}}, {"id": "fix", "label": "고칠 곳 말하기", "open": "compose"}],
        "ref": format!("mine:{id}"), "step": plain(title, Some(24)),
    });
    if !shown.is_empty() {
        out["show"] = json!(shown);
    }
    if !place.is_null() {
        out["note"] = place["how"].clone();
        out["where"] = place;
    }
    Some(out)
}

/// 멈춘 일.
fn stuck(s: &Store, jobs: &[&Row]) -> Option<Value> {
    let j = jobs.last()?;
    stopped::of(s, j)?.card(j)
}

/// 무엇을 봐 달라는지 부탁하는 한 문장. '○○ 확인' 같은 제목 꼴이면 부탁으로 바꾼다.
pub fn ask_sentence(text: &str, name: &str) -> String {
    let s = plain(text, Some(200));
    if ASKING.is_match(&s) {
        return if s.ends_with(['.', '?', '!']) { s } else { format!("{s}.") };
    }
    let src = if s.is_empty() { plain(name, Some(60)) } else { s };
    let src = src.trim_matches([' ', ',', '.']);
    const SAY: [(&str, &str); 7] = [
        ("들어 보기", "들어 봐 주세요."),
        ("보기", "봐 주세요."),
        ("고르기", "골라 주세요."),
        ("듣기", "들어 주세요."),
        ("켜기", "켜 주세요."),
        ("해 보기", "해 봐 주세요."),
        ("하기", "해 주세요."),
    ];
    for (end, say) in SAY {
        if let Some(stem) = src.strip_suffix(end).filter(|stem| !stem.is_empty() && !CHECKING.is_match(src)) {
            let gap = if stem.ends_with(' ') { " " } else { "" };
            return format!("{}{gap}{say}", stem.trim_end());
        }
    }
    let base = CHECK_WORD.replace(src, "");
    let base = base.trim_matches([' ', ',', '.']);
    match base {
        "" => String::new(),
        b => format!("{b}{} 괜찮은지 봐 주세요.", if jong(b) { "이" } else { "가" }),
    }
}

/// 어디서(앱 이름이나 주소) 어떻게 → {how, label, url?}. 주소를 모르면 단추 없이 말만 보인다.
pub fn make_where(place: &str, how: &str) -> Value {
    let (place, how) = (plain(place, Some(80)), plain(how, Some(240)));
    if place.is_empty() && how.is_empty() {
        return Value::Null;
    }
    let mut out = json!({"how": if how.is_empty() { format!("{place}에서 봐 주세요.") } else { how }});
    let is_url = URLISH.is_match(&place);
    let cfg = conf::get();
    let known = cfg["flow"]["where_urls"].as_object().into_iter().flatten().find(|(k, _)| !k.is_empty() && place.contains(k.as_str()));
    let url = if is_url { place.clone() } else { known.map(|(_, v)| st(v).to_string()).unwrap_or_default() };
    if !url.is_empty() {
        let host = HOST.replace(&url, "").split('/').next().unwrap_or("").to_string();
        let name = if !place.is_empty() && !is_url { place } else { host };
        out["url"] = json!(url);
        out["label"] = json!(format!("{} 열기", if name.is_empty() { "열기" } else { &name }));
    } else if !place.is_empty() {
        out["label"] = json!(format!("{place} 열기"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles_turn_into_requests() {
        assert_eq!(ask_sentence("", "새 화면 확인"), "새 화면이 괜찮은지 봐 주세요.");
        assert_eq!(ask_sentence("", "색 고르기"), "색 골라 주세요.");
        assert_eq!(ask_sentence("눌러 봐 주세요", ""), "눌러 봐 주세요.");
        assert_eq!(ask_sentence("", ""), "");
    }

    #[test]
    fn a_place_becomes_a_button_only_with_an_address() {
        assert_eq!(
            make_where("https://www.shop.kr/a", ""),
            json!({"how": "https://www.shop.kr/a에서 봐 주세요.", "url": "https://www.shop.kr/a", "label": "shop.kr 열기"})
        );
        assert!(make_where("", "").is_null());
    }
}
