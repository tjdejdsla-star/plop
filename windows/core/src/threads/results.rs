//! 차례마다의 결과 카드(server/roundlog.py, cardrole.py, nextact.py): 일이 한 차례 끝날 때마다 진행 줄 대신 카드 한 장.
use super::flow::{self, NEW_DAYS};
use super::page::{kv_many, Page, ACTIVE};
use super::process::{changes, files, fit, missed_of, preview, process, split_missed, HEAD_MAX};
use super::rounds::{self, History, Round};
use super::show;
use super::text::{overlap, plain, report, rx};
use super::who;
use crate::result::words::say;
use crate::store::{Row, Store};
use crate::util::*;
use serde_json::{json, Map, Value};
use std::collections::{HashMap, HashSet};

/// kv: 앞 차례의 보고(다음 차례가 jobs.report 를 덮기 전에 남긴 것)
pub(super) use crate::result::history::SNAP;
const CHANGES_MAX: usize = 4;
const POINTS_MAX: usize = 4;
/// 요약과 이만큼 겹치면 같은 말이다
const SAME: f64 = 0.55;
/// 옛 화면의 카드에 두는 단추 수
const BUTTONS: usize = 3;
const PLAN_BUILD: &str = "위에서 정리한 기획·설계 그대로 이제 실제로 만들어 줘. 다 만들면 무엇을 만들었는지 알려 줘.";

rx!(PLAN, r"(설계|기획|계획|구상|방안|전략|로드맵|청사진|개편안|개선안|제안)(안|서)?\s*(짜기|세우기|잡기|하기|정리|작성|만들기)?$");
rx!(BUILT, r"(넣었|넣고|적용했|적용됐|고쳤|올렸|반영했|붙였|바꿨|바꾸었|구현했|설치했|들어갔|되게 했|있게 했)");
rx!(PLAN_WORD, r"(기획|설계|계획|구상|방안|초안|시안|청사진|로드맵)");
rx!(LIMIT, r"(?i)quota|rate.?limit|usage limit|limit|한도|사용량");
rx!(URL, r#"https?://[^\s<>()\[\]"'`]+"#);
rx!(LOCAL, r"(?i)^https?://(localhost|127\.|0\.0\.0\.0|\[?::1)");

/// 요약과 같은 말인 "바뀐 것"은 뺀다.
fn card_changes(all: impl Iterator<Item = Value>, head: &str) -> Vec<Value> {
    all.filter(|c| overlap(st(&c["after"]), head) < SAME).take(CHANGES_MAX).collect()
}

fn own_changes(rep: &Value, head: &str) -> Vec<Value> {
    card_changes(changes(rep).map(|c| json!({"before": st(&c["before"]), "after": st(&c["after"])})), head)
}

/// 결과 카드의 표: 요약 다음으로 알아야 할 것(이름, 내용). 핵심 줄이 없던 옛 보고는 바뀐 것과 더 알아둘 것으로 채운다.
pub fn points(rep: &Value, head: &str) -> Vec<Value> {
    let list = |k: &str| rep[k].as_array().into_iter().flatten();
    let mut got: Vec<(String, String)> =
        list("points").map(|p| (st(&p["name"]).into(), st(&p["text"]).into())).filter(|p: &(String, String)| !p.1.is_empty()).collect();
    if got.is_empty() {
        got = changes(rep).take(CHANGES_MAX).map(|c| ("달라진 점".into(), say(st(&c["after"])))).collect();
        got.extend(list("more").map(|m| ("참고".into(), st(m).into())));
    }
    got.retain(|p| overlap(&p.1, head) < SAME);
    let mut last = String::new();
    let shown = got.into_iter().take(POINTS_MAX).map(|(name, text)| {
        let again = name == last; // 같은 이름이 이어지면 첫 줄에만
        last.clone_from(&name);
        json!({"name": if again { "" } else { &name }, "text": text})
    });
    shown.collect()
}

/// 카드에 더 싣는 것: 과정, 셋에서 자르지 않은 단추 모두.
#[derive(Clone, Copy)]
pub struct How {
    pub process: bool,
    pub all: bool,
}

/// 이 스레드의 결과 카드 모두.
pub fn items(s: &Store, page: &Page, t: &Row, jobs: &[&Row], h: &History, how: How) -> Vec<Value> {
    let own: Vec<&Row> = jobs.iter().filter(|j| !j.b("parent")).copied().collect();
    let keys: Vec<String> = own.iter().flat_map(|j| h.done.get(&j.i("id")).into_iter().flatten()).map(|r| format!("{SNAP}{}", r.i("id"))).collect();
    let mut snaps = kv_many(s, &keys);
    for row in h.done.values().flatten() {
        if let Some(snap) = snaps.get_mut(&format!("{SNAP}{}", row.i("id"))) {
            super::stale::prepare(s, row, snap);
        }
    }
    let mut out: Vec<Value> = own.iter().flat_map(|j| of_job(s, page, j, h, &snaps, how)).collect();
    let new: HashSet<i64> = own.iter().flat_map(|j| h.done.get(&j.i("id")).into_iter().flatten()).filter(|r| is_new(t, r)).map(|r| r.i("id")).collect();
    for it in out.iter_mut().filter(|it| new.contains(&int(&it["done"]))) {
        it["fresh"] = json!(true);
    }
    out
}

/// 아직 보지 않은 결과인가. 화면은 그 가운데 맨 앞 것의 처음부터 보여 준다.
fn is_new(t: &Row, row: &Row) -> bool {
    let at = row.f("at");
    row.b("fresh") && t.of("seen_at").is_none_or(|seen| at > seen) && now() - at < NEW_DAYS * 86400.0
}

fn of_job(s: &Store, page: &Page, j: &Row, h: &History, snaps: &HashMap<String, Value>, how: How) -> Vec<Value> {
    let id = j.i("id");
    let Some(rows) = h.done.get(&id) else { return vec![] };
    let rounds = h.rounds(j);
    let title = flow::title(j);
    // 검토 중인 후속 답은 이미 jobs.report에 있다. done의 마지막 행은 지난 요청의 결과다.
    // 진행 줄이 새 답을 한 번 그리므로 예전 자리는 저장된 내용만 읽는다.
    let previewing = super::finish::early(j).is_some();
    let mut out = vec![];
    for (k, row) in rows.iter().enumerate() {
        let latest = k + 1 == rows.len() && !previewing;
        let gap = |r: &Round| r.end.map_or(f64::INFINITY, |e| (e - row.f("at")).abs());
        let round = rounds.iter().filter(|r| gap(r) < 2.0).min_by(|a, b| gap(a).total_cmp(&gap(b)));
        let mut it = json!({"kind": "result", "job": id, "done": row.i("id"), "at": row.f("at"), "born": j.f("created"), "latest": latest, "round": round.map_or(k + 1, |r| r.i)});
        it["t"] = json!(round.map_or(title.clone(), |r| rounds::name(r, &title)));
        if let Some(Round { start, end: Some(end), .. }) = round {
            it["took"] = json!(h.took(id, *start, *end));
        }
        let since = if k > 0 { rows[k - 1].f("at") } else { 0.0 };
        if latest {
            now_card(s, page, j, row, since, how, &mut it);
        } else {
            past_card(row, snaps.get(&format!("{SNAP}{}", row.i("id"))).unwrap_or(&Value::Null), &mut it);
        }
        let mut meta = who::meta(j);
        if !latest {
            meta.retain(|k, _| k == "ai");
        }
        who::fill(&mut it, &meta);
        if truthy(&it["head"]) || truthy(&it["show"]) {
            out.push(it);
        }
    }
    out
}

/// 지금 보고로 만드는 마지막 차례의 카드.
fn now_card(s: &Store, page: &Page, j: &Row, row: &Row, since: f64, how: How, it: &mut Value) {
    let rep = report(j);
    let summary = row.s("summary");
    let head = plain(if truthy(&rep["head"]) { st(&rep["head"]) } else { summary.split(" · ").next().unwrap_or("") }, Some(200));
    let shown = crate::result::show::list(s, j, &rep);
    let card = show::for_card(&shown);
    it["points"] = json!(points(&rep, &head));
    it["changes"] = json!(own_changes(&rep, &head));
    if ACTIVE.contains(&j.s("status")) {
        snapshot(s, j); // 다음 차례가 끝나면 보고가 덮이므로 이 차례 것을 남겨 둔다
    } else {
        let mut next = next(page, j, row, &rep);
        if j.s("status") == "done" {
            crate::ship::button(s, j.i("id"), &mut next);
        }
        page.closed.skim(j.i("id"), j.f("finished"), &mut next);
        next.truncate(if how.all { next.len() } else { BUTTONS });
        if !next.is_empty() {
            it["next"] = json!(next);
        }
    }
    let missed = missed_of(&rep, summary);
    if !missed.is_empty() {
        it["missed"] = json!(missed);
    }
    let (list, preview) = (files(j.i("id"), row.s("path"), &card), preview(row.s("path")));
    if !list.is_empty() {
        it["files"] = json!(list);
    }
    if !preview.is_empty() {
        it["preview"] = json!(preview);
    }
    it["head"] = json!(fit(&head, HEAD_MAX));
    it["show"] = json!(card);
    if ACTIVE.contains(&j.s("status")) {
        held(&s.get(&format!("{SNAP}{}", row.i("id"))), it); // 다음 시안을 만드는 동안에도 앞 시안을 연다
    }
    if how.process {
        it["process"] = process(s, j, &rep, since, row.f("at"));
    }
}

/// 그 차례의 시안과 파일을 남겨 둔 그대로 싣는다.
fn held(snap: &Value, it: &mut Value) {
    if snap["drafts"].is_object() {
        (it["drafts"], it["files"], it["show"]) = (snap["drafts"].clone(), snap["files"].clone(), snap["show"].clone());
        it.as_object_mut().map(|x| x.shift_remove("preview"));
        crate::drafts::pin(it);
    }
}

/// 남겨 둔 보고로 만드는 앞 차례의 카드.
fn past_card(row: &Row, snap: &Value, it: &mut Value) {
    held(snap, it);
    let summary = row.s("summary");
    let head = plain(if truthy(&snap["head"]) { st(&snap["head"]) } else { summary.split(" · ").next().unwrap_or("") }, Some(200));
    it["points"] = json!(points(snap, &head));
    let changes = card_changes(snap["changes"].as_array().into_iter().flatten().cloned(), &head);
    if !changes.is_empty() {
        it["changes"] = json!(changes);
    }
    if let Some(shown) = snap["show"].as_array().filter(|s| !s.is_empty() && !snap["drafts"].is_object()) {
        it["show"] = json!(show::for_card(shown));
    }
    let missed = split_missed(summary).1;
    if !missed.is_empty() {
        it["missed"] = json!(missed);
    }
    it["head"] = json!(fit(&head, HEAD_MAX));
}

/// 이 일의 마지막 끝냄에 지금 보고를 붙여 둔다(다음 차례가 덮기 전에 한 번).
pub fn snapshot(s: &Store, j: &Row) {
    let id = j.i("id");
    let Some(row) = s.one("SELECT id, at, summary FROM done WHERE job_id=? ORDER BY at DESC, id DESC LIMIT 1", [id]) else { return };
    let key = format!("{SNAP}{}", row.i("id"));
    if !s.get(&key).is_null() {
        return;
    }
    let rep = report(j);
    let head = if truthy(&rep["head"]) { st(&rep["head"]) } else { row.s("summary").split(" · ").next().unwrap_or("") };
    let mut list = crate::result::show::list(s, j, &rep);
    let mut snap = Map::new();
    crate::drafts::snapshot(s, j, &mut snap, &mut list);
    let list = show::for_card(&list);
    snap.insert("images".into(), crate::result::history::remember(j, &rep, &list));
    snap.insert("show".into(), Value::Array(list));
    crate::drafts::hold(s, j, row.i("id"), &mut snap);
    snap.insert("at".into(), json!(now()));
    snap.insert("job".into(), json!(id));
    snap.insert("head".into(), json!(head));
    snap.insert("points".into(), json!(points(&rep, head)));
    snap.insert("changes".into(), json!(own_changes(&rep, head)));
    s.set(&key, Value::Object(snap));
}

/// 끝난 진행 줄(같은 일·같은 차례)을 결과 카드로 바꾼다. 짝이 없으면 때 자리에 끼운다.
pub fn place(items: Vec<Value>, results: Vec<Value>) -> Vec<Value> {
    let mut left: Vec<Option<Value>> = results.into_iter().map(Some).collect();
    let mut out = vec![];
    for it in items {
        let mine = |r: &Option<Value>| r.as_ref().is_some_and(|r| r["job"] == it["job"] && int(&r["round"]) == int(&it["round"]).max(1));
        let hit = if it["kind"] == "step" && it["s"] == "d" { left.iter().position(mine) } else { None };
        match hit.and_then(|i| left[i].take()) {
            Some(mut r) => {
                for k in ["took", "ai", "model", "effort", "failed"] {
                    if r[k].is_null() && !it[k].is_null() {
                        r[k] = it[k].clone();
                    }
                }
                out.push(r);
            }
            None => out.push(it),
        }
    }
    let mut rest: Vec<Value> = left.into_iter().flatten().collect();
    rest.sort_by(|a, b| num(&a["at"]).total_cmp(&num(&b["at"])));
    for r in rest {
        let at = out.iter().position(|o| o["at"].as_f64().is_some_and(|a| a > num(&r["at"]))).unwrap_or(out.len());
        out.insert(at, r);
    }
    out
}

/// 결과를 보고 바로 누를 단추들. 작성칸이 늘 있는 화면이라 "이어서 말하기"는 뺀다.
fn next(page: &Page, j: &Row, row: &Row, rep: &Value) -> Vec<Value> {
    let id = j.i("id");
    let file = crate::result::files::seen(row.s("path"));
    let title = j.s("title").trim();
    let head = one_line(if truthy(&rep["head"]) { st(&rep["head"]) } else { row.s("summary") });
    let said = if truthy(&rep["said"]) { st(&rep["said"]) } else { j.s("result_text") };
    let broken = truthy(&rep["broken"]) || (said.trim().is_empty() && file.is_none() && head.is_empty()) || j.i("rate") == -1;
    let plan = PLAN.is_match(title) && !(BUILT.is_match(&head) && !PLAN_WORD.is_match(&head));
    let more: Vec<(&str, &str)> =
        rep["next"].as_array().into_iter().flatten().map(|n| (st(&n["label"]), st(&n["text"]))).filter(|(l, _)| !l.is_empty()).take(2).collect();
    let mut cand: Vec<(i64, Value)> = vec![];
    if broken {
        let limit = LIMIT.is_match(&format!("{head} {}", crate::util::head(said, 400)));
        cand.push((95, json!({"id": "rerun", "label": if limit { "다른 AI로 다시 하기" } else { "다시 하기" }, "do": "rerun"})));
    }
    if plan && !more.iter().any(|(l, _)| PLAN.is_match(l) || l.contains("만들")) {
        cand.push((85, json!({"id": "build", "label": "이대로 만들기", "do": "follow", "text": PLAN_BUILD})));
    }
    for (i, (label, text)) in more.iter().enumerate() {
        let text = if text.is_empty() { label } else { text };
        cand.push((80 - 18 * i as i64, json!({"id": format!("next{}", i + 1), "label": cut(label, 14), "do": "follow", "text": cut(text, 300)})));
    }
    if let Some(m) = page.mine.get(&id).and_then(|m| m.first()) {
        cand.push((72, json!({"id": "mine", "label": "확인할 것 보기", "do": "mine", "mine": format!("m{}", m.i("id"))})));
    }
    match file.filter(|_| !broken) {
        Some(f) => {
            cand.push((66, json!({"id": "open", "label": open_label(f.kind), "do": "open"})));
            if ["image", "pdf", "html", "video"].contains(&f.kind) || (f.kind == "text" && !truthy(&rep["changes"])) {
                cand.push((18, json!({"id": "share", "label": "다른 앱으로 보내기", "do": "share"})));
            }
        }
        None => {
            if let Some(url) = only_link(said).filter(|_| !broken) {
                cand.push((64, json!({"id": "link", "label": "링크 열기", "do": "link", "url": url})));
            }
        }
    }
    cand.push((40, json!({"id": "write", "label": "이어서 말하기", "do": "write"})));
    if !broken {
        cand.push((12, json!({"id": "redo", "label": "AI 바꿔 다시 하기", "do": "redo"})));
    }
    dock(cand)
}

fn open_label(kind: &str) -> &'static str {
    match kind {
        "image" => "크게 보기",
        "html" => "화면 열기",
        "pdf" | "text" => "문서 열기",
        "video" => "영상 보기",
        _ => "열어 보기",
    }
}

/// 말 속에 열어 볼 링크가 뚜렷하게 하나면 그것.
fn only_link(text: &str) -> Option<String> {
    let mut urls: Vec<&str> =
        URL.find_iter(text).map(|m| m.as_str().trim_end_matches(['.', ',', ';', ':', '!', '?', ')', '」', '』'])).filter(|u| !LOCAL.is_match(u)).collect();
    urls.dedup();
    let first = urls.first()?.to_string();
    urls.iter().all(|u| **u == first).then_some(first)
}

/// 앞의 둘은 카드 아래 단추 자리(dock), 나머지는 작은 줄(row)로.
fn dock(mut cand: Vec<(i64, Value)>) -> Vec<Value> {
    cand.sort_by_key(|c| -c.0);
    let small = |b: &Value| ["share", "talk", "redo"].contains(&st(&b["do"]));
    let (row, big): (Vec<Value>, Vec<Value>) = cand.into_iter().map(|c| c.1).partition(small);
    let mut out: Vec<Value> = big.into_iter().chain(row).collect();
    let mut docked = 0;
    for b in &mut out {
        let on = docked < 2 && !small(b);
        docked += on as i32;
        b["place"] = json!(if on { "dock" } else { "row" });
    }
    if let Some(b) = out.first_mut() {
        b["primary"] = json!(true);
    }
    out.retain(|b| b["do"] != "write");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_finished_step_becomes_its_card() {
        let items = vec![json!({"kind": "step", "s": "d", "job": 1, "round": 1, "took": 5, "at": 1.0}), json!({"kind": "talk", "at": 9.0})];
        let out = place(items, vec![json!({"kind": "result", "job": 1, "round": 1, "at": 1.0}), json!({"kind": "result", "job": 2, "round": 1, "at": 5.0})]);
        assert_eq!(out.iter().map(|i| st(&i["kind"])).collect::<Vec<_>>(), ["result", "result", "talk"]);
        assert_eq!(out[0]["took"], 5);
    }

    #[test]
    fn only_results_i_have_not_seen_are_new() {
        let s = crate::store::memory_store();
        let t = crate::threads::open(&s, None, "표");
        let j = s.ins("INSERT INTO jobs(title,status,created,finished,plan,notes) VALUES('표','done',1,?,'[]','[]')", [now()]);
        crate::threads::attach(&s, "job", j, t);
        let ended = |ago: f64| s.x("INSERT INTO done(job_id,at,title,summary,fresh) VALUES(?,?,'표','표를 만들었어요',1)", (j, now() - ago));
        let new = || {
            let (t, page) = (crate::threads::card::must(&s, t).unwrap(), Page::detail(&s, t));
            let (jobs, how) = (page.jobs(t.i("id")), How { process: false, all: false });
            items(&s, &page, &t, &jobs, &History::read(&s, &jobs), how).iter().map(|i| i["fresh"] == true).collect::<Vec<_>>()
        };
        ended(8.0 * 86400.0);
        ended(60.0);
        assert_eq!(new(), [false, true], "한 주가 지난 것은 새것이 아니다");
        crate::threads::edit::seen(&s, t);
        assert_eq!(new(), [false, false]);
        ended(-1.0);
        assert_eq!(new(), [false, false, true]);
    }

    #[test]
    fn an_old_report_still_fills_the_table() {
        let old = json!({"changes": [{"before": "", "after": "표를 새로 그림"}, {"before": "", "after": "일정을 표로 모았어요"}], "more": ["다음 주에 한 번 더 바뀌어요."]});
        let got = points(&old, "일정을 표로 모았어요.");
        assert_eq!(got.iter().map(|p| st(&p["name"])).collect::<Vec<_>>(), ["달라진 점", "참고"], "{got:?}");
    }

    #[test]
    fn the_first_button_is_the_main_one() {
        let b = dock(vec![
            (66, json!({"id": "open", "do": "open"})),
            (18, json!({"id": "share", "do": "share"})),
            (40, json!({"id": "write", "do": "write"})),
            (12, json!({"id": "redo", "do": "redo"})),
        ]);
        assert_eq!(b.iter().map(|x| st(&x["id"])).collect::<Vec<_>>(), ["open", "share", "redo"]);
        assert_eq!((&b[0]["place"], &b[0]["primary"], &b[1]["place"]), (&json!("dock"), &json!(true), &json!("row")));
    }

    #[test]
    fn one_link_can_be_opened() {
        assert_eq!(only_link("여기 https://a.kr/x. 또 https://a.kr/x"), Some("https://a.kr/x".into()));
        assert_eq!(only_link("https://a.kr http://localhost:3000"), Some("https://a.kr".into()));
        assert_eq!(only_link("https://a.kr https://b.kr"), None);
    }
}
