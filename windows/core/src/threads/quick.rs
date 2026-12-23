//! 빠른 말(server/quick.py): 저장한 부탁을 고치고, 차례를 바꾸고, 눌러서 바로 맡긴다. 저장한 글은 / 목록(menu)과 같은 것이다.
use super::menu::{add, keep, norm, remove, snippets};
use crate::prelude::*;
use crate::talk;
use std::collections::HashMap;
use std::sync::LazyLock;

/// 되풀이한 부탁을 찾아보는 동안(초).
const LOOK_BACK: f64 = 30.0 * 86400.0;
const NONE: &str = "그 빠른 말이 없어요.";

pub fn routes(r: &mut Router) {
    r.get("/quick", |app, _| Ok(json!({"items": snippets(&app.store), "suggest": repeated(&app.store)}).into()));
    r.post("/quick", |app, rq| {
        let d = rq.json()?;
        if st(&d["text"]).trim().is_empty() {
            return bad(400, "말이 비어 있어요.");
        }
        Ok(add(&app.store, st(&d["text"]), "", st(&d["project"]))?.into())
    });
    r.post("/quick/order", order);
    r.post("/quick/{s}", edit);
    r.post("/quick/{s}/delete", |app, rq| if remove(&app.store, rq.s(0)) { ok() } else { bad(404, NONE) });
    r.post("/quick/{s}/run", run);
}

fn edit(app: &A, rq: &Rq) -> Res {
    let (s, d) = (&app.store, rq.body()?);
    let _one = s.lock();
    let mut all = snippets(s);
    let Some(it) = all.iter_mut().find(|x| x["id"] == rq.s(0)) else { return bad(404, NONE) };
    if let Some(text) = d.get("text") {
        let text = head(st(text).trim(), 2000);
        if text.is_empty() {
            return bad(400, "말이 비어 있어요.");
        }
        it["name"] = json!(head(text.lines().next().unwrap_or(""), 30));
        it["text"] = json!(text);
    }
    if let (Some(project), Some(it)) = (d.get("project"), it.as_object_mut()) {
        match head(&one_line(st(project)), 80) {
            p if p.is_empty() => it.shift_remove("project"),
            p => it.insert("project".into(), json!(p)),
        };
    }
    let out = it.clone();
    keep(s, all);
    Ok(out.into())
}

/// 적지 않은 것은 뒤에 그대로 둔다.
fn order(app: &A, rq: &Rq) -> Res {
    let (s, d) = (&app.store, rq.json()?);
    let Some(ids) = d["ids"].as_array() else { return bad(400, "ids 는 목록이에요.") };
    let _one = s.lock();
    let mut all = snippets(s);
    all.sort_by_key(|x| ids.iter().position(|i| *i == x["id"]).unwrap_or(ids.len()));
    keep(s, all.clone());
    Ok(json!({"items": all}).into())
}

/// 화면에서 그 말을 적어 보낸 것과 똑같이 맡긴다.
fn run(app: &A, rq: &Rq) -> Res {
    let d = rq.json()?;
    let Some(it) = snippets(&app.store).into_iter().find(|x| x["id"] == rq.s(0)) else { return bad(404, NONE) };
    let mut body = Map::from_iter([("text".to_string(), it["text"].clone())]);
    if !it["project"].is_null() {
        body.insert("room".into(), it["project"].clone());
    }
    body.extend(["perm", "site"].into_iter().filter(|k| d[*k].is_string()).map(|k| (k.to_string(), d[k].clone())));
    talk::send(app, rq, body)
}

/// 요즘 두 번 넘게 되풀이했고 아직 저장하지 않은 부탁.
fn repeated(s: &Store) -> Vec<Value> {
    static MARK: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"^(?:[-*•·]+|\d{1,2}[.)])\s*").expect("고정 정규식"));
    let have: Vec<String> = snippets(s).iter().map(|x| norm(st(&x["text"]))).collect();
    let said = "SELECT raw FROM jobs WHERE created>? AND raw IS NOT NULL AND IFNULL(kind,'') IN ('','quick') AND parent IS NULL";
    let mut times: HashMap<String, usize> = HashMap::new();
    for r in s.q(said, [now() - LOOK_BACK]) {
        let line = one_line(r.s("raw"));
        let t = MARK.replace(&line, "").into_owned();
        // 표의 줄이나 구분선처럼 글자보다 기호가 많은 것은 말이 아니다
        let letters = t.chars().filter(|c| c.is_alphabetic()).count() * 2 >= t.chars().filter(|c| !c.is_whitespace()).count();
        if letters && (4..=80).contains(&t.chars().count()) && !t.starts_with('[') && !have.contains(&norm(&t)) {
            *times.entry(t).or_default() += 1;
        }
    }
    let mut top: Vec<(String, usize)> = times.into_iter().filter(|(_, n)| *n >= 2).collect();
    top.sort_by(|a, b| (b.1, &a.0).cmp(&(a.1, &b.0)));
    top.into_iter().take(3).map(|(t, n)| json!({"text": t, "n": n})).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::NewJob;
    use crate::testing::{without_english, Plop};

    #[test]
    fn a_quick_word_is_kept_changed_and_put_in_order() {
        let p = Plop::new();
        let ask = |path: &str, body: Value| p.call("POST", path, body);
        let a = ask("/quick", json!({"text": "메일 정리해 줘"})).unwrap();
        let b = ask("/quick", json!({"text": "숙소 찾아 줘\n조식 포함", "project": "여행"})).unwrap();
        assert_eq!((&b["name"], &b["project"]), (&json!("숙소 찾아 줘"), &json!("여행")));
        assert_ne!(a["id"], b["id"]);
        assert_eq!(ask("/quick", json!({"text": " "})), Err(400));
        let list = ask("/quick/order", json!({"ids": [a["id"]]})).unwrap();
        assert_eq!((&list["items"][0]["id"], &list["items"][1]["id"]), (&a["id"], &b["id"]));
        let c = ask(&format!("/quick/{}", st(&b["id"])), json!({"text": "맛집 찾아 줘", "project": ""})).unwrap();
        assert_eq!((&c["name"], &c["project"]), (&json!("맛집 찾아 줘"), &Value::Null));
        assert_eq!(p.call("GET", "/snippets", Value::Null).unwrap()["items"][1]["text"], "맛집 찾아 줘");
        assert!(ask(&format!("/quick/{}/delete", st(&a["id"])), Value::Null).is_ok());
        assert_eq!(ask(&format!("/quick/{}/run", st(&a["id"])), Value::Null), Err(404));
        assert_eq!(ask("/quick/order", json!({"ids": "a"})), Err(400));
    }

    #[test]
    fn a_quick_word_is_handed_in_like_a_typed_one() {
        let p = Plop::new();
        let id = p.call("POST", "/quick", json!({"text": "표를 만들어 줘", "project": "여행"})).unwrap()["id"].clone();
        let out = p.call("POST", &format!("/quick/{}/run", st(&id)), json!({"perm": "read"})).unwrap();
        assert_eq!(out["perm"]["level"], "read");
        let said = p.store().one("SELECT text FROM talk WHERE role='me' ORDER BY id DESC LIMIT 1", []).unwrap();
        assert_eq!(said.s("text"), "표를 만들어 줘\n(프로젝트: 여행)");
    }

    #[test]
    fn what_was_asked_again_and_again_is_offered() {
        let p = Plop::new();
        let s = p.store();
        for raw in ["1. 메일 정리해 줘", "메일 정리해 줘", "숙소 찾아 줘", "| --- | --- |", "| --- | --- |"] {
            s.add_job(NewJob { raw: raw.into(), title: raw.into(), ..Default::default() });
        }
        assert_eq!(p.call("GET", "/quick", Value::Null).unwrap()["suggest"], json!([{"text": "메일 정리해 줘", "n": 2}]));
        add(s, "메일 정리해 줘!", "", "").unwrap();
        assert_eq!(p.call("GET", "/quick", Value::Null).unwrap()["suggest"], json!([]));
        assert_eq!(without_english([NONE, "말이 비어 있어요.", "ids 는 목록이에요."]), [""; 0]);
    }
}
