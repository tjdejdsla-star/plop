//! 고를 수 있는 모델의 목록(server/aiops.py): GET /models, 다시 찾기, 이름으로 더하기.
//! 목록은 AI 마다 물어야 알아 여섯 시간마다 적어 둔다. 앞에 있다가 사라진 모델은 old 로 남겨, 쓰던 사람이 까닭을 안다.
use super::*;
use crate::pieces::safely;
use crate::prelude::{bad, Map, Res, Router, Rq};
use crate::store::Store;
use std::sync::atomic::{AtomicBool, Ordering};

const LIST: &str = "models_cache";
const OWN: &str = "models_custom";
const EVERY: f64 = 6.0 * 3600.0;
const TRY: Duration = Duration::from_secs(90);
/// 한 AI 의 모델, 사라진 것, 이름으로 더한 것의 수
const MOST: usize = 60;
const MOST_OLD: usize = 10;
const MOST_OWN: usize = 20;

#[derive(Default)]
struct Busy(AtomicBool);

/// 모델 목록에 음성 합성·전사·검색 전용 모델이 섞인다. 크기(예: 360M)만으로 대화 모델을 빼지 않는다.
pub(crate) fn writes(id: &str) -> bool {
    let id = id.trim().to_ascii_lowercase();
    let name = id.rsplit('/').next().unwrap_or_default();
    !name.is_empty()
        && !id.contains("embed")
        && !name.starts_with("phonon-")
        && !name.starts_with("phonon_")
        && !name.contains("text-to-speech")
        && !name.contains("speech-to-text")
        && !name.split(['-', '_', '.', ':']).any(|part| matches!(part, "tts" | "whisper" | "rerank" | "reranker"))
}

fn fits(id: &str) -> bool {
    (1..=80).contains(&id.len()) && id.chars().all(|c| c.is_ascii_alphanumeric() || "._:/[]-".contains(c)) && !id.starts_with('-')
}

/// 한 AI 의 줄들: 지금 있는 것 다음에 사라진 것. 목록을 받지 못했으면 앞의 것을 그대로 둔다.
fn rows(ids: Vec<String>, before: &Value) -> Vec<Value> {
    let had = |old: bool| before.as_array().into_iter().flatten().filter(move |m| old || m["old"] != true).map(|m| st(&m["id"]).to_string());
    let mut now: Vec<String> = if ids.is_empty() { had(false).collect() } else { ids };
    now.retain(|m| writes(m));
    now.dedup();
    now.truncate(MOST);
    let gone: Vec<String> = had(true).filter(|m| writes(m) && !now.contains(m)).take(MOST_OLD).collect();
    now.iter().map(|m| json!({"id": m, "label": m})).chain(gone.iter().map(|m| json!({"id": m, "label": m, "old": true}))).collect()
}

/// 사용자가 이름으로 더한 모델.
pub fn own(app: &A, engine: &str) -> Vec<String> {
    app.store.get(OWN)[engine].as_array().into_iter().flatten().filter_map(|m| m.as_str().map(String::from)).collect()
}

/// 쓸 수 있는 AI 모두에게 다시 묻는다. 프로그램마다 몇 초씩 걸려 한꺼번에 묻는다.
fn refresh(app: &A) -> Value {
    let before = app.store.get(LIST)["engines"].take();
    let asks: Vec<_> = all().into_iter().map(|e| std::thread::spawn(move || e.available().then(|| (e.name().to_string(), e.models())))).collect();
    let got = asks.into_iter().filter_map(|t| t.join().ok().flatten());
    let engines: Map<String, Value> = got.map(|(name, ids)| (name.clone(), json!(rows(ids, &before[&name])))).collect();
    app.store.set(LIST, json!({"at": now(), "engines": engines}));
    listing(&app.store)
}

fn listing(s: &Store) -> Value {
    let mut kept = s.get(LIST);
    let mut models = kept["engines"].as_object_mut().map(std::mem::take).unwrap_or_default();
    for (name, ids) in s.get(OWN).as_object().into_iter().flatten() {
        let list = models.entry(name).or_insert_with(|| json!([]));
        let has = |id: &Value| list.as_array().into_iter().flatten().any(|m| m["id"] == *id);
        let more: Vec<Value> = ids.as_array().into_iter().flatten().filter(|id| !has(id)).map(|id| json!({"id": id, "label": id, "custom": true})).collect();
        if let Some(l) = list.as_array_mut() {
            l.extend(more);
        }
    }
    // 다음 새로고침까지 남아 있는 옛 목록에도 같은 기준을 적용한다. 저장한 내용은 건드리지 않는다.
    for list in models.values_mut().filter_map(Value::as_array_mut) {
        list.retain(|m| writes(st(&m["id"])));
    }
    json!({"models": models, "at": kept["at"]})
}

/// 때가 되면 뒤에서 다시 묻는다.
pub fn tick(app: &A) {
    if cfg!(test) || now() - num(&app.store.get(LIST)["at"]) < EVERY || app.of::<Busy>().0.swap(true, Ordering::AcqRel) {
        return;
    }
    let app = app.clone();
    crate::app::App::thread("모델 목록", move || {
        safely("engines", "모델 목록 보기", || drop(refresh(&app)));
        app.of::<Busy>().0.store(false, Ordering::Release);
    });
}

/// 그 모델로 아주 짧게 한 번 불러 본다. 안 되면 까닭.
fn try_model(app: &A, e: &E, id: &str) -> Result<(), String> {
    if !e.available() {
        return Err(pc!("그 AI 를 이 PC 에서 쓸 수 없어요.").into());
    }
    let req = Req { model: id.into(), limit: TRY, light: true, ..Req::new(Role::Plan, "ok 라고만 답해 주세요.") };
    let out = quiet(app, e.as_ref(), &req);
    let why = head(&one_line(&out.why), 120);
    match out.ok() {
        true => Ok(()),
        false if why.is_empty() => Err("그 모델로 답을 받지 못했어요.".into()),
        false => Err(format!("그 모델로 답을 받지 못했어요: {why}")),
    }
}

/// 이름으로 더하거나(on 이 false 면) 뺀다.
fn custom(app: &A, rq: &Rq) -> Res {
    let d = rq.json()?;
    let (name, id, on) = (st(&d["engine"]), st(&d["id"]).trim(), d["on"] != false);
    let Some(e) = get(name) else { return bad(404, "그런 AI 는 없어요.") };
    if !fits(id) {
        return bad(400, "모델 이름은 글자·숫자·.-_:/[] 로 80자까지예요.");
    }
    if on {
        if !writes(id) {
            return bad(400, "대화할 수 있는 모델을 골라 주세요.");
        }
        if let Err(why) = try_model(app, &e, id) {
            return bad(400, why);
        }
    }
    {
        let _g = app.store.lock();
        let mut ids = own(app, name);
        ids.retain(|m| m != id);
        ids.extend(on.then(|| id.to_string()));
        let from = ids.len().saturating_sub(MOST_OWN);
        let mut all = app.store.get(OWN).as_object().cloned().unwrap_or_default();
        all.insert(name.into(), json!(ids[from..]));
        all.retain(|_, v| v.as_array().is_some_and(|l| !l.is_empty()));
        app.store.set(OWN, Value::Object(all));
    }
    let mut out = listing(&app.store);
    out["ok"] = json!(true);
    Ok(out.into())
}

pub fn routes(r: &mut Router) {
    r.get("/models", |app, _| Ok(listing(&app.store).into()));
    r.post("/models/refresh", |app, _| Ok(refresh(app).into()));
    r.post("/models/custom", custom);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::conf;
    use crate::engines::tests::model_server;
    use crate::testing::Plop;

    /// 진짜 AI 는 끄고 가짜 모델 서버 하나만 둔 plop.
    fn with_server(answers: Vec<Value>) -> Plop {
        let p = Plop::new();
        crate::temp::data("menu");
        let (base, _) = model_server(answers);
        let off = json!({"off": true});
        conf::save(json!({"engines": {"claude": off, "codex": off, "gemini": off, "local": off, "home": {"type": "openai", "base_url": base}}})).unwrap();
        assert!(local::Local::new("home", set::conf_of("home")).answers());
        p
    }

    #[test]
    fn old_speech_choices_do_not_resurface() {
        let p = with_server(vec![]);
        let saved = json!({"at": 1, "engines": {"home": [{"id":"phonon-40m-multilingual"}, {"id":"google/gemma-4-26b-a4b"}]}});
        p.store().set(LIST, saved.clone());
        assert_eq!(listing(&p.store())["models"]["home"], json!([{"id":"google/gemma-4-26b-a4b"}]));
        assert_eq!(p.store().get(LIST), saved);
    }

    #[test]
    fn a_model_that_left_is_kept_as_old() {
        let p = with_server(vec![]);
        p.store().set(LIST, json!({"at": 1, "engines": {"home": [{"id": "gone", "label": "gone"}, {"id": "text-embed", "label": "x"}]}}));
        let out = p.call("POST", "/models/refresh", Value::Null).unwrap();
        assert_eq!(out["models"]["home"], json!([{"id": "tiny", "label": "tiny"}, {"id": "gone", "label": "gone", "old": true}]));
        assert!(num(&out["at"]) > 1.0);
        assert_eq!(rows(vec![], &json!([{"id": "a", "label": "a"}])), [json!({"id": "a", "label": "a"})]);
    }

    #[test]
    fn a_name_is_added_only_after_it_answered() {
        let p = with_server(vec![json!({"content": "ok"})]);
        let add = |id: &str, on: bool| p.call("POST", "/models/custom", json!({"engine": "home", "id": id, "on": on}));
        assert_eq!(add("my/model:7b", true).unwrap()["models"]["home"], json!([{"id": "my/model:7b", "label": "my/model:7b", "custom": true}]));
        let mut row = json!({"ok": true});
        choices::decorate(&p.app, &get("home").unwrap(), &mut row);
        assert_eq!(row["models"], json!(["tiny", "my/model:7b"]));
        assert_eq!(add("my/model:7b", false).unwrap()["models"].get("home"), None);
        assert_eq!((add("bad name", true), add("-x", true)), (Err(400), Err(400)));
        assert_eq!(p.call("POST", "/models/custom", json!({"engine": "none", "id": "x"})), Err(404));
    }
}
