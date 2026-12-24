//! plop 이 한 일, 나눈 대화, 진행 기록과 메모에서 찾기(server/find.py plop, history_search.py).
use super::day_text;
use super::query::Ask;
use crate::store::{Row, Store};
use crate::threads::page::select;
use crate::threads::show::result_file;
use crate::threads::{job_topic, who};
use crate::util::*;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::Path;

/// 글에 낱말이 몇 개 들었나.
fn score(text: &str, words: &[String]) -> usize {
    let text = text.to_lowercase();
    words.iter().filter(|w| text.contains(&w.to_lowercase())).count()
}

/// 많이 맞은 것, 새것 차례로.
fn rank<T>(hits: &mut [(usize, f64, T)]) {
    hits.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.total_cmp(&a.1)));
}

fn answer(items: Vec<Value>, total: usize, words: &[String]) -> Value {
    json!({"items": items, "total": total, "words": words})
}

/// 끝낸 일과 결과.
pub fn jobs(s: &Store, ask: &Ask, limit: usize) -> Value {
    let words: Vec<String> = ask.words.iter().filter(|w| *w != "플롭").cloned().collect();
    let raw = if words.is_empty() { "NULL" } else { "raw" }; // 때만 물었으면 맡긴 글을 읽지 않는다
    let rows = s.q(
        &format!(
            "SELECT id,title,summary,path,finished,created,topic,cat,engine,model,effort,pick,{raw} AS raw FROM jobs WHERE status='done' AND IFNULL(kind,'') NOT IN ('mission','review','quick') \
             ORDER BY finished DESC, id LIMIT 600"
        ),
        [],
    );
    let mut hits: Vec<(usize, f64, &Row)> = rows
        .iter()
        .map(|r| (score(&format!("{} {} {}", r.s("title"), r.s("raw"), r.s("summary")), &words), r.of("finished").unwrap_or(r.f("created")), r))
        .filter(|(n, at, _)| (words.is_empty() || *n > 0) && ask.since.is_none_or(|t| *at >= t) && ask.until.is_none_or(|t| *at < t))
        .collect();
    rank(&mut hits);
    let item = |(_, at, r): &(usize, f64, &Row)| {
        let mut d = json!({"id": r.i("id"), "title": r.s("title"), "at": *at as i64, "day": day_text(*at)});
        if r.b("summary") {
            d["summary"] = json!(head(r.s("summary"), 160));
        }
        if let Some(project) = project(s, r) {
            d["project"] = json!(project);
        }
        who::fill(&mut d, &who::meta(r));
        if r.b("path") {
            d["path"] = json!(r.s("path"));
            if result_file(r.s("path")).is_some() {
                d["url"] = json!(format!("/jobs/{}/file", r.i("id")));
            }
        }
        d
    };
    let mut out = answer(hits.iter().take(limit).map(item).collect(), hits.len(), &words);
    out["when"] = json!(ask.when);
    out
}

/// 찾은 파일이 어느 일의 결과이면 그 일의 프로젝트.
pub fn owner(s: &Store, file: &Path) -> Option<String> {
    let name = file.file_name()?.to_string_lossy();
    s.q("SELECT id,path,topic,cat FROM jobs WHERE path LIKE ? ORDER BY id DESC LIMIT 5", [format!("%{name}")])
        .iter()
        .find(|j| result_file(j.s("path")).is_some_and(|f| f.path == file))
        .and_then(|j| project(s, j))
}

fn project(s: &Store, j: &Row) -> Option<String> {
    job_topic(s, j).or(j.os("cat").map(String::from)).filter(|p| !p.is_empty())
}

/// 나눈 대화.
pub fn talk(s: &Store, ask: &Ask, limit: usize) -> Value {
    let rows = s.q("SELECT id,role,text,at FROM talk ORDER BY id DESC LIMIT 4000", []);
    let mut hits: Vec<(usize, f64, &Row)> =
        rows.iter().map(|r| (score(r.s("text"), &ask.words), r.f("at"), r)).filter(|h| ask.words.is_empty() || h.0 > 0).collect();
    rank(&mut hits);
    let ids: Vec<i64> = hits.iter().take(limit).map(|h| h.2.i("id")).collect();
    let threads: HashMap<i64, i64> =
        select(s, "SELECT ref,thread FROM thread_items WHERE kind='talk' AND ref IN ({ids})", &ids).iter().map(|r| (r.i("ref"), r.i("thread"))).collect();
    let item = |(_, at, r): &(usize, f64, &Row)| {
        let mut d = json!({"id": r.i("id"), "role": r.s("role"), "text": head(&one_line(r.s("text")), 160), "at": *at as i64, "day": day_text(*at)});
        if let Some(t) = threads.get(&r.i("id")) {
            d["thread"] = json!(t);
        }
        d
    };
    answer(hits.iter().take(limit).map(item).collect(), hits.len(), &ask.words)
}

/// 일의 진행 기록과 링크 메모.
pub fn notes(s: &Store, ask: &Ask, limit: usize) -> Value {
    let jobs = s.q("SELECT id,title,notes FROM jobs WHERE IFNULL(notes,'') NOT IN ('','[]') ORDER BY id DESC LIMIT 2000", []);
    let mut hits: Vec<(usize, f64, Value)> = vec![];
    for j in jobs.iter().filter(|j| ask.words.is_empty() || score(j.s("notes"), &ask.words) > 0) {
        for n in j.json("notes").as_array().into_iter().flatten() {
            let (text, at) = (st(&n["t"]), num(&n["at"]));
            let hit = score(text, &ask.words);
            if hit > 0 || ask.words.is_empty() {
                hits.push((hit, at, json!({"kind": "job", "job": j.i("id"), "title": j.s("title"), "text": head(&one_line(text), 160)})));
            }
        }
    }
    for m in s.try_q("SELECT * FROM memos ORDER BY id DESC LIMIT 2000", []).unwrap_or_default() {
        let hit = score(&["title", "summary", "body", "intent", "program", "tags", "source", "url"].map(|k| m.s(k)).join(" "), &ask.words);
        if hit > 0 || ask.words.is_empty() {
            let title = m.os("title").filter(|t| !t.is_empty()).unwrap_or(m.s("url"));
            hits.push((hit, m.f("created"), json!({"kind": "memo", "id": m.i("id"), "title": title, "text": head(&one_line(m.s("summary")), 160)})));
        }
    }
    rank(&mut hits);
    let total = hits.len();
    let items = hits
        .into_iter()
        .take(limit)
        .map(|(_, at, mut d)| {
            if let Some(m) = (d["kind"] == "memo").then(|| s.one("SELECT * FROM memos WHERE id=?", [d["id"].as_i64()])).flatten() {
                d["memo"] = crate::memo::public(s, &m, false);
            }
            if at > 0.0 {
                d["at"] = json!(at as i64);
                d["day"] = json!(day_text(at));
            }
            d
        })
        .collect();
    answer(items, total, &ask.words)
}

#[cfg(test)]
mod tests {
    use super::super::query::read;
    use super::*;
    use crate::store::memory_store;

    #[test]
    fn past_work_and_words_are_found_together() {
        let s = memory_store();
        s.ins("INSERT INTO jobs(title,raw,summary,status,created,finished,plan,notes,topic,engine) VALUES('표지','여행 책자 표지','파란 표지예요','done',1,?,'[]','[{\"t\":\"여행 사진을 골랐어요\",\"at\":5}]','제주 사흘','claude')", [now()]);
        s.add_talk("me", "여행 어디로 갈까", true, json!({}));
        let ask = read("여행");
        let work = &jobs(&s, &ask, 5)["items"][0];
        assert_eq!((&work["title"], &work["project"], &work["ai"]), (&json!("표지"), &json!("제주 사흘"), &json!("claude")));
        assert_eq!(talk(&s, &ask, 5)["total"], 1);
        assert_eq!(notes(&s, &ask, 5)["items"][0]["text"], "여행 사진을 골랐어요");
        assert_eq!(jobs(&s, &read("어제 여행"), 5)["total"], 0);
    }
}
