//! 맡기기 묶음(server/presets.py): AI, 모델, 노력, 권한을 이름 하나로 저장해 두고 보낼 때 {"preset": 이름} 으로 고른다.
use crate::prelude::*;
use crate::{conf, engines, models, permissions::levels};

const KEY: &str = "presets";
const MOST: usize = 20;

pub(super) fn routes(r: &mut Router) {
    r.get("/presets", |app, _| Ok(json!({"items": all(&app.store)}).into()));
    r.post("/presets", save);
    r.post("/presets/{s}/delete", delete);
}

fn all(s: &Store) -> Vec<Value> {
    s.get(KEY).as_array().into_iter().flatten().filter(|x| truthy(&x["name"])).cloned().collect()
}

/// 고른 묶음으로 비어 있는 것을 채운다 → 묶음의 이름. 함께 보낸 것이 앞선다.
pub(super) fn fill(s: &Store, d: &mut Value) -> Result<Option<String>, Bad> {
    let Some(name) = d["preset"].as_str().filter(|n| !n.is_empty()).map(String::from) else { return Ok(None) };
    let Some(p) = all(s).into_iter().find(|x| x["name"] == name.as_str()) else { return bad(404, "저장된 맡기기 설정을 찾지 못했어요.") };
    let (engine, model) = (st(&p["engine"]), st(&p["model"]));
    // 다른 AI 를 함께 골랐으면 묶음의 모델은 그 AI 의 것이 아니다
    if ["", engine].contains(&st(&d["engine"])) {
        d["engine"] = if model.is_empty() { json!(engine) } else { json!(format!("{engine}:{model}")) };
        d["effort"] = p["effort"].clone();
    }
    if st(&d["perm"]).is_empty() {
        d["perm"] = p["perm"].clone();
    }
    Ok(Some(name))
}

/// 끝난 일의 방식 그대로({name, job}), 또는 적어 준 것({name, engine, model?, effort?, perm?})을 저장한다.
fn save(app: &A, rq: &Rq) -> Res {
    let (s, d) = (&app.store, rq.json()?);
    let name = head(&one_line(st(&d["name"])), 24);
    if name.is_empty() {
        return bad(400, "이름이 필요해요.");
    }
    let mut p = json!({"name": name, "at": now(), "engine": d["engine"], "model": d["model"], "effort": d["effort"], "perm": d["perm"]});
    if !d["job"].is_null() {
        let Some(j) = d["job"].as_i64().and_then(|id| s.job(id)) else { return bad(404, "그런 일이 없어요.") };
        let (level, from) = levels::effective(&conf::get(), s, &levels::facts(s, Some(&j)));
        // 늘 쓰는 단계는 넣지 않는다. 나중에 그 단계를 바꾸면 함께 바뀌어야 한다
        let own = ["job", "entry", "thread"].contains(&from).then(|| level.id());
        let perm = if d["perm"].is_string() { d["perm"].clone() } else { json!(own) };
        p = json!({"name": name, "at": now(), "engine": j.v("engine"), "model": j.v("model"), "effort": j.v("effort"), "perm": perm, "from_job": j.i("id")});
    }
    if engines::get(st(&p["engine"])).is_none() {
        return bad(400, "쓸 AI 를 알 수 없어요.");
    }
    p["perm"] = json!(levels::picked(&p["perm"]).map(|l| l.id()));
    if models::effort_label(st(&p["effort"])).is_empty() {
        p["effort"] = Value::Null;
    }
    if let Some(p) = p.as_object_mut() {
        p.retain(|_, v| !v.is_null() && v != "");
    }
    let _one = s.lock();
    let mut list = all(s);
    list.retain(|x| x["name"] != name.as_str());
    list.insert(0, p.clone());
    list.truncate(MOST);
    s.set(KEY, json!(list));
    s.changed();
    Ok(json!({"ok": true, "item": p}).into())
}

fn delete(app: &A, rq: &Rq) -> Res {
    let s = &app.store;
    let _one = s.lock();
    let (gone, left): (Vec<Value>, Vec<Value>) = all(s).into_iter().partition(|x| x["name"] == rq.s(0));
    if gone.is_empty() {
        return bad(404, "저장된 맡기기 설정을 찾지 못했어요.");
    }
    s.set(KEY, json!(left));
    s.changed();
    ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::NewJob;
    use crate::testing::{without_english, Plop};

    #[test]
    fn a_job_can_be_handed_in_the_way_another_was_done() {
        let p = Plop::new();
        let s = p.store();
        let id = s.add_job(NewJob { title: "표".into(), raw: "표".into(), ..Default::default() });
        s.update_job(id, json!({"engine": "claude", "model": "opus", "effort": "high"}));
        let item = p.call("POST", "/presets", json!({"name": "꼼꼼히", "job": id})).unwrap()["item"].clone();
        assert_eq!((&item["engine"], &item["model"], &item["effort"], &item["from_job"]), (&json!("claude"), &json!("opus"), &json!("high"), &json!(id)));
        assert!(item["perm"].is_null());
        let out = p.call("POST", "/capture", json!({"text": "그래프를 만들어 줘", "mode": "task", "preset": "꼼꼼히"})).unwrap();
        assert_eq!(out["preset"], "꼼꼼히");
        let j = s.job(int(&out["parts"][0]["id"])).unwrap();
        assert_eq!((j.s("want"), j.s("effort")), ("claude:opus", "high"));
        assert_eq!(p.call("POST", "/capture", json!({"text": "글", "preset": "없음"})), Err(404));
        assert_eq!(p.call("POST", "/presets/꼼꼼히/delete", Value::Null), Ok(json!({"ok": true})));
        assert_eq!(p.call("GET", "/presets", Value::Null).unwrap()["items"], json!([]));
    }

    #[test]
    fn an_ai_a_model_and_an_effort_are_kept_on_the_job() {
        let p = Plop::new();
        let send = |more: Value| {
            let mut d = json!({"text": "그래프를 만들어 줘", "mode": "task"});
            d.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
            let out = p.call_with("POST", "/capture", d, &[]).map_err(|(code, why)| (code, why.contains("다시 골라 주세요")))?;
            let j = p.store().job(int(&out["parts"][0]["id"])).unwrap();
            Ok((j.s("want").to_string(), j.s("effort").to_string()))
        };
        let is = |want: &str, effort: &str| Ok((want.to_string(), effort.to_string()));
        assert_eq!(send(json!({"engine": "claude", "model": "opus", "effort": "high"})), is("claude:opus", "high"));
        assert_eq!(send(json!({"engine": "claude"})), is("claude", ""));
        assert_eq!(send(json!({"effort": "high"})), is("", "high"), "AI 는 알아서, 노력만");
        assert_eq!(send(json!({"engine": "nope", "model": "x", "effort": "low"})), is("", "low"), "없어진 AI 여도 고른 노력은 남는다");
        assert_eq!(send(json!({"effort": "아주"})), Err((400, true)));
        assert_eq!(send(json!({"engine": "claude", "model": "gpt-9"})), Err((400, true)));
    }

    #[test]
    fn what_was_chosen_with_it_comes_first() {
        let s = crate::store::memory_store();
        s.set(KEY, json!([{"name": "가", "engine": "claude", "model": "opus", "effort": "high", "perm": "read"}]));
        let fill = |mut d: Value| fill(&s, &mut d).map(|_| d);
        assert_eq!(fill(json!({"preset": "가"})).unwrap(), json!({"preset": "가", "engine": "claude:opus", "effort": "high", "perm": "read"}));
        assert_eq!(fill(json!({"preset": "가", "engine": "gemini", "perm": "auto"})).unwrap(), json!({"preset": "가", "engine": "gemini", "perm": "auto"}));
    }

    #[test]
    fn a_way_without_a_known_ai_is_refused() {
        let p = Plop::new();
        let save = |body: Value| p.call("POST", "/presets", body);
        assert_eq!(save(json!({"engine": "claude"})), Err(400));
        assert_eq!(save(json!({"name": "가", "engine": "모름"})), Err(400));
        assert_eq!(save(json!({"name": "가", "job": 99})), Err(404));
        assert_eq!(save(json!({"name": "가", "engine": "claude", "perm": "엉뚱", "effort": "엉뚱"})).unwrap()["item"].as_object().unwrap().len(), 3);
        assert_eq!(p.call("POST", "/presets/없음/delete", Value::Null), Err(404));
        let said =
            ["저장된 맡기기 설정을 찾지 못했어요.", "이름이 필요해요.", "그런 일이 없어요.", "쓸 AI 를 알 수 없어요.", "저장된 맡기기 설정을 찾지 못했어요."];
        assert_eq!(without_english(said), [""; 0]);
    }
}
