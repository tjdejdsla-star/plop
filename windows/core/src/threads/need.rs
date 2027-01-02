//! 내 차례: 이 스레드에서 지금 사람이 할 것 하나. 허락, 고르기, 시안, 올리기, 폰에서 할 것, 세워 둔 일, 멈춘 일, 원본에 못 합친 것, 건너뛴 일 차례로 본다.
//! 허락과 고르기와 올리기의 카드 모양은 turn/card 가 만든다.
use super::page::{Page, ACTIVE};
use super::stopped;
use super::text::{plain, rx};
use crate::ship::KIND as SHIP;
use crate::site::{self, landed};
use crate::store::{outlives, Row, Store};
use crate::turn::card::{is_ship, of as card};
use crate::turn::missed;
use crate::util::*;
use crate::work::hold;
use crate::{choice, drafts, lastask};
use serde_json::{json, Value};

rx!(ASKING, r"(주세요|주실래요|봐요|보세요|돼요|되나요|할까요|볼까요|드려요)[.!?]?\s*$");
rx!(CHECK_WORD, r"\s*(을|를)?\s*(확인|점검|살펴보기|보기)\s*(하기|해 주세요|해주세요)?\s*$");
rx!(CHECKING, r"(확인|점검)\s*하기$");

/// 일이 시안을 내고 남긴 확인 부탁의 제목. 시안 카드가 따로 보인다.
const PICK_TITLE: &str = "시안 고르기";

/// 사람이 할 것 하나. 없으면 Null.
pub fn need(s: &Store, page: &Page, jobs: &[&Row]) -> Value {
    let live = jobs.iter().any(|j| ACTIVE.contains(&j.s("status")));
    let asks = open_asks(page, jobs);
    let last = || jobs.last().filter(|_| !live);
    ask(&asks, jobs)
        .or_else(|| asks.iter().find(|a| a.s("kind") == lastask::KIND))
        .or_else(|| asks.iter().find(|a| a.s("kind") == choice::KIND && choice::required(&a.json("more"))))
        .or_else(|| asks.iter().find(|a| a.s("kind") == choice::KIND))
        .map(|a| {
            if lastask::merge_only(a) {
                if let Some(pick) = jobs.iter().find(|j| j.i("id") == a.i("job_id")).and_then(|j| draft(page, std::slice::from_ref(j))) {
                    return pick;
                }
            }
            card(s, a)
        })
        .or_else(|| draft(page, jobs))
        .or_else(|| ship(&asks, jobs).map(|a| card(s, a)))
        .or_else(|| page.family(jobs).iter().find_map(|j| page.phone.get(j)?.first()).map(crate::phone::need))
        .or_else(|| jobs.iter().rev().find_map(|j| hold::need(j).filter(|(need, at)| !page.closed.has(st(&need["ref"]), *at))).map(|(need, _)| need))
        .or_else(|| last().and_then(|j| stuck(s, page, j)))
        .or_else(|| jobs.iter().rev().filter(|_| !live).find_map(|j| landed::need(j.i("id"), page.landed.get(&j.i("id"))?, &page.closed)))
        .or_else(|| last().and_then(|j| missed::need(page, j)))
        .unwrap_or(Value::Null)
}

/// 합치기 물음은 옛 화면의 것이다. 카드는 자리의 기록에서 만든다(site/landed).
fn open_asks<'a>(page: &'a Page, jobs: &[&Row]) -> Vec<&'a Row> {
    let t = now();
    let mut out: Vec<&Row> = page
        .family(jobs)
        .iter()
        .filter_map(|i| page.asks.get(i))
        .flatten()
        .filter(|a| a.of("expires").is_none_or(|e| t < e) && a.s("kind") != site::ASK)
        .collect();
    out.sort_by_key(|a| a.i("id"));
    out.dedup_by_key(|a| a.i("id"));
    out
}

fn status_of<'a>(jobs: &[&'a Row], id: i64) -> &'a str {
    jobs.iter().find(|j| j.i("id") == id).map_or("", |j| j.s("status"))
}

/// 허락 카드.
fn ask<'a, 'b>(asks: &'b [&'a Row], jobs: &[&Row]) -> Option<&'b &'a Row> {
    asks.iter().find(|a| {
        let over = ["done", "canceled"].contains(&status_of(jobs, a.i("job_id"))) && !a.b("blocking") && !outlives(a);
        ![choice::KIND, lastask::KIND].contains(&a.s("kind")) && !is_ship(a) && !over
    })
}

/// 시안 여럿 가운데 고르기.
fn draft(page: &Page, jobs: &[&Row]) -> Option<Value> {
    // 이어 하는 동안에는 고를 수 없으니 앞 시안을 내린다
    jobs.iter().rev().filter(|j| !ACTIVE.contains(&j.s("status"))).find_map(|j| {
        let rec = page.drafts.get(&j.i("id")).filter(|r| r["state"] == "open")?;
        if page.closed.has(&format!("job:{}", j.i("id")), j.f("finished")) {
            return None;
        }
        let picks = drafts::picks(j.i("id"), rec);
        let first = picks.first()?;
        let mut text = drafts::ask_text(picks.len());
        if let Some(group) = first["group"].as_str() {
            text = format!("{group} · {text}");
        }
        let mut need = json!({"kind": "pick", "text": text, "acts": [], "open": "drafts", "ref": format!("job:{}", j.i("id")), "step": PICK_TITLE});
        if rec["items"].as_array().is_some_and(|v| v.len() > picks.len()) {
            need["grouped"] = json!(true);
        }
        if let Some(look) = choice::pics::look(&picks) {
            need["look"] = json!(look);
        }
        // 하나뿐이면 견줄 것이 없으니 그림과 단추 하나로 여쭙는다
        if let [one] = picks.as_slice() {
            let line: Vec<&str> = ["label", "sub"].iter().filter_map(|k| one[k].as_str()).collect();
            need["line"] = json!(line.join(" · "));
            need["acts"] = json!([{"id": one["id"], "label": "이걸로 하기", "call": one["call"]}]);
            if truthy(&one["pic"]) {
                need["show"] = json!([one["pic"]]);
            }
        }
        need["picks"] = json!(picks);
        Some(need)
    })
}

/// 다 만든 것을 올릴지. 이어서 고치는 동안에는 묻지 않는다.
fn ship<'a, 'b>(asks: &'b [&'a Row], jobs: &[&Row]) -> Option<&'b &'a Row> {
    asks.iter().find(|a| is_ship(a) && (a.b("blocking") || !ACTIVE.contains(&status_of(jobs, a.i("job_id")))))
}

/// 끝난 일이 남긴 "괜찮은지 봐 주세요" 한 장. 답이 없어도 일은 끝났으므로 내 차례로 올리지 않고 결과에 한 줄로 둔다.
/// 그 뒤에 새 일을 맡겼거나 같은 일을 다시 돌렸으면 지나간 것이다.
pub fn look(s: &Store, page: &Page, j: &Row) -> Option<Value> {
    let (run, fin) = (j.f("created").max(j.f("started")), j.f("finished"));
    let mut rows: Vec<&Row> = page.mine.get(&j.i("id")).into_iter().flatten().collect();
    rows.sort_by_key(|r| -r.i("id"));
    rows.into_iter()
        .filter(|r| r.s("kind") == "check" && r.s("title") != PICK_TITLE)
        .filter(|r| run <= r.f("created") + 1.0 && fin <= r.f("created") + 2.0 && j.s("status") != "failed")
        .filter(|r| !waits_to_ship(s, r.i("job_id")))
        .find_map(check_line)
}

/// 아직 올리지 않은 결과를 써 보라고 부탁하지 않는다.
fn waits_to_ship(s: &Store, job: i64) -> bool {
    s.one("SELECT status FROM asks WHERE job_id=? AND kind=? ORDER BY id DESC LIMIT 1", (job, SHIP)).is_some_and(|a| a.s("status") != "allowed")
}

/// 확인 부탁 한 줄. 볼 것도 갈 곳도 없으면 적지 않는다.
fn check_line(r: &Row) -> Option<Value> {
    let (det, title) = (r.json("detail"), r.s("title"));
    let first = plain(r.s("note").split(" | ").next().unwrap_or(""), Some(240));
    let how = if truthy(&det) { st(&det["where"]["how"]) } else { &first };
    if how.is_empty() && !truthy(&det["show"]) {
        return None;
    }
    let asked = det["text"].as_str().filter(|t| !t.is_empty()).map(String::from).unwrap_or_else(|| ask_sentence("", title));
    let text = if asked.is_empty() { plain(title, Some(60)) } else { asked };
    Some(json!({"id": "look", "state": "doc", "text": text, "line": how, "acts": []}))
}

/// 멈춘 일. 닫은 뒤에 다시 멈췄으면 다시 뜬다.
fn stuck(s: &Store, page: &Page, j: &Row) -> Option<Value> {
    if page.closed.has(&format!("job:{}", j.i("id")), j.f("finished")) {
        return None;
    }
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
}
