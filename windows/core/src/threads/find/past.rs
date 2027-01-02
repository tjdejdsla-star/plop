//! plop 이 한 일, 나눈 대화, 진행 기록과 메모에서 찾기(server/find.py plop, history_search.py).
use super::day_text;
use super::query::Ask;
use crate::result::files;
use crate::store::{Row, Store};
use crate::threads::page::select;
use crate::threads::{handed, job_topic, text, who};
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
            if files::seen(r.s("path")).is_some() {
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
        .find(|j| files::seen(j.s("path")).is_some_and(|f| f.path == file))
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
        let mut d = json!({"id": r.i("id"), "role": r.s("role"), "text": r.s("text"), "at": *at as i64, "day": day_text(*at)});
        if let Some(t) = threads.get(&r.i("id")) {
            d["thread"] = json!(t);
        }
        d
    };
    let mut items: Vec<_> = hits.iter().take(limit).map(item).collect();
    // 전달한 곳은 글 끝의 표시로 찾으므로, 이름을 붙인 다음에 표시를 걷고 줄인다.
    crate::result::passed::present(s, &mut items);
    for it in &mut items {
        let said = text::bubble(st(&it["text"]));
        it["text"] = json!(head(&one_line(handed::bare(&said)), 160));
    }
    answer(items, hits.len(), &ask.words)
}

/// 일의 진행 기록과 링크 메모.
pub fn notes(s: &Store, ask: &Ask, limit: usize) -> Value {
    let jobs = s.q("SELECT id,title,notes FROM jobs WHERE IFNULL(notes,'') NOT IN ('','[]') ORDER BY id DESC LIMIT 2000", []);
    let mut hits: Vec<(usize, f64, Value)> = vec![];
    for j in &jobs {
        let raw = j.s("notes");
        if !ask.words.is_empty() && !raw.contains("연결된 도구 '") && !raw.contains("mcp__") && score(raw, &ask.words) == 0 {
            continue;
        }
        for n in j.json("notes").as_array().into_iter().flatten() {
            let (text, at) = (text::display_note(st(&n["t"])), num(&n["at"]));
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
        s.add_talk("me", "숙소 후보를 찾아 줘\n(맡긴 곳: plop 일 #1) (프로젝트: 제주 사흘)", true, json!({}));
        let found = &talk(&s, &read("숙소"), 5)["items"][0];
        assert_eq!(found["text"], "「표지」에서 맡겼어요 숙소 후보를 찾아 주세요.", "보낸 곳을 표시하고 내부 번호와 프로젝트 꼬리표는 뺀다");
        assert_eq!(found["role"], "hub");
        assert_eq!(found["from"]["title"], "표지");
        assert_eq!(notes(&s, &ask, 5)["items"][0]["text"], "여행 사진을 골랐어요");
        let job = s.add_job(crate::store::NewJob { title: "자료 찾기".into(), ..Default::default() });
        s.note_quiet(job, "자동 허용: 연결된 도구 'wiki' 쓰기 (search_pages)");
        assert_eq!(notes(&s, &read("페이지"), 5)["items"][0]["text"], "페이지 찾기");
        assert_eq!(jobs(&s, &read("어제 여행"), 5)["total"], 0);
    }
}
