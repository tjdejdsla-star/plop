//! 앞 차례의 카드에 남겨 둔 것 가운데 이제 열리지 않는 것을 뺀다. 치운 시안과 그림이 빈 칸으로 남지 않게.
use super::text::report;
use crate::prelude::*;
use crate::result::{files, shots};
use std::cell::LazyCell;

/// 앞 파일이 빠져도 사진 주소는 저장했을 때의 순번을 써야 한다.
pub(super) fn prepare(s: &Store, row: &Row, snap: &mut Value) {
    crate::result::history::link(row, snap);
    prune(s, snap);
}

/// 남겨 둔 보고에서 파일이 사라진 시안·파일·볼 것을 뺀다.
fn prune(s: &Store, snap: &mut Value) {
    let Some(j) = s.job(int(&snap["job"])) else { return };
    let (id, rep) = (j.i("id"), report(&j));
    let pairs = LazyCell::new(|| shots::of(s, &[id]).remove(&id).unwrap_or_default());
    let opens = |v: &Value| match address(id, st(if v["kind"] == "pair" { &v["after"] } else { &v["url"] })) {
        Some(("draft", at)) => crate::drafts::opens(s, id, at),
        Some(("show", at)) => at.parse::<usize>().is_ok_and(|n| files::seen(st(&rep["show_files"][n]["path"])).is_some()),
        Some(("round", _)) if v["kind"] == "pair" => pairs.iter().any(|p| p.name == st(&v["name"])),
        Some(("shot", at)) => at.trim_end_matches('a').parse::<usize>().is_ok_and(|n| n < pairs.len()),
        _ => true, // 모르는 주소는 그대로 둔다
    };
    for k in ["files", "show"] {
        if let Some(list) = snap.get_mut(k).and_then(Value::as_array_mut) {
            list.retain(opens);
        }
    }
    let Some(items) = snap.get_mut("drafts").and_then(|d| d.get_mut("items")?.as_array_mut()) else { return };
    items.retain(|i| opens(&i["file"]));
    if items.is_empty() {
        snap["drafts"] = Value::Null;
    }
}

/// 이 일의 파일을 여는 주소면 무엇의 몇 번째인지.
fn address(id: i64, url: &str) -> Option<(&str, &str)> {
    let at = url.split('?').next()?;
    let mine = ["jobs", "done"].iter().find_map(|k| at.strip_prefix(&format!("/{k}/{id}/")))?;
    let (what, rest) = mine.split_once('/')?;
    Some((what, rest.split('/').next()?))
}

#[cfg(test)]
mod tests {
    use super::super::results::SNAP;
    use super::*;
    use crate::result::files::tests::{room, Room};
    use crate::store::NewJob;

    fn made(id: i64) -> Vec<String> {
        ["A.html", "B.html"].map(String::from).into_iter().chain(["전", "후"].map(|side| format!("플롭-{id}-{side}-첫 화면.jpg"))).collect()
    }

    /// 시안 둘과 전후 사진 한 벌을 낸 차례에 남겨 둔 보고.
    fn left(id: i64) -> Value {
        let file = |k: &str| json!({"url": format!("/jobs/{id}/draft/{k}"), "kind": "html"});
        let items = ["A", "B"].map(|k| json!({"key": k, "name": k, "file": file(k)}));
        let show = json!([{"kind": "page", "url": format!("/done/{id}/show/7")}, {"kind": "pair", "after": format!("/done/{id}/shot/0a?v=1")}]);
        json!({"job": id, "head": "시안을 만들었어요.", "drafts": {"job": id, "round": 1, "items": items}, "show": show})
    }

    /// 그 차례 뒤에 한 번 더 이어 한 일과 그 스레드.
    fn followed(app: &A, work: &Room) -> (i64, i64) {
        let s = &app.store;
        let id = s.add_job(NewJob { title: "포스터".into(), raw: "포스터 시안 두 개".into(), status: "running".into(), ..Default::default() });
        let thread = crate::threads::place(s, id, &json!({}));
        let end = |text: &str| {
            let j = s.job(id).unwrap();
            let mut d = crate::result::digest(&j, text);
            d.fin.text = Some(text.into());
            s.finish_job(id, d.fin);
            s.update_job(id, json!({"report": d.report}));
        };
        end("요약: 시안을 만들었어요.");
        assert!(s.requeue_followup(&s.job(id).unwrap(), "다시 만들어 줘", None, json!({})));
        end("요약: 새로 만들었어요.");
        let first = s.one("SELECT id FROM done WHERE job_id=? ORDER BY at, id LIMIT 1", [id]).unwrap().i("id");
        s.set(&format!("{SNAP}{first}"), left(id));
        let item = |k: &str| json!({"key": k, "path": format!("작업실/drafts/{k}.html")});
        s.set(&format!("drafts:{id}"), json!({"round": 1, "state": "again", "items": [item("A"), item("B")]}));
        for name in made(id) {
            std::fs::write(work.join("작업실/drafts").join(name), b"\xff\xd8\xff").unwrap();
        }
        (id, thread)
    }

    /// 앞 차례의 카드: 스레드의 것과 대화방의 것.
    fn cards(app: &A, id: i64, thread: i64) -> [Value; 2] {
        let peer = crate::http::Peer::Phone("t".into());
        let rq = Rq::new("GET", &format!("/threads/{thread}?steps=3&cards=3"), Default::default(), Default::default(), peer);
        let Reply::Json(all) = crate::http::handle(app, rq) else { panic!("스레드가 열리지 않는다") };
        let past = all["items"].as_array().unwrap().iter().find(|i| i["kind"] == "result" && i["round"] == 1).unwrap();
        let told = super::super::told::earlier(&app.store, &[&app.store.job(id).unwrap()]);
        [past.clone(), told[0]["card"].clone()]
    }

    #[test]
    fn earlier_photos_keep_their_addresses_in_both_views() {
        let work = room();
        let app = work.app();
        let (id, thread) = followed(&app, &work);
        let s = &app.store;
        let first = s.one("SELECT id FROM done WHERE job_id=? ORDER BY at, id LIMIT 1", [id]).unwrap().i("id");
        let key = format!("{SNAP}{first}");
        let mut snap = s.get(&key);
        // 첫 요청에는 시안이 없었다. 다음 요청에서 처음 만든 사진의 파일 시각이
        // Windows에서 요청 시각보다 조금 앞서더라도 두 화면 모두 사본이 열려야 한다.
        let start = num(&s.get(crate::state::ROUNDS)[id.to_string()][0]["at"]);
        let tick = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs_f64(start - 0.050);
        for name in made(id).iter().filter(|name| name.ends_with(".jpg")) {
            let file = std::fs::File::options().write(true).open(work.join("작업실/drafts").join(name)).unwrap();
            file.set_modified(tick).unwrap();
        }
        let pairs = shots::of(s, &[id]).remove(&id).unwrap();
        let pair = &shots::public(id, &pairs)[0];
        snap["show"][1] = json!({"kind":"pair","name":pair["name"],"before":pair["before"],"after":pair["after"]});
        s.set(&key, snap);
        for card in cards(&app, id, thread) {
            for side in ["before", "after"] {
                assert_eq!(card["show"][0][side], format!("/done/{id}/round/{first}/image/1?side={side}"));
            }
        }
        // 시안과 함께 사본을 남긴 사진은 다음 차례에 원본을 치워도 그 사본을 연다.
        let mut snap = s.get(&key);
        snap["drafts"]["state"] = json!("closed");
        s.set(&key, snap.clone());
        for card in cards(&app, id, thread) {
            assert!(!truthy(&card["show"]), "닫힌 시안에 새 차례 사진이 섞였다");
        }
        crate::drafts::hold(s, &s.job(id).unwrap(), first, snap.as_object_mut().unwrap());
        let saved = snap["show"][1].clone();
        for side in ["before", "after"] {
            assert!(st(&saved[side]).starts_with(&format!("/jobs/{id}/draft/turn-{first}-")));
        }
        for name in made(id).iter().filter(|name| name.ends_with(".jpg")) {
            std::fs::rename(work.join("작업실/drafts").join(name), work.join("작업실").join(name)).unwrap();
        }
        s.set(&key, snap);
        for card in cards(&app, id, thread) {
            assert_eq!(card["show"][0], saved);
        }
    }

    #[test]
    fn what_was_put_away_leaves_the_earlier_cards() {
        let work = room();
        let app = work.app();
        let (id, thread) = followed(&app, &work);
        let count = |c: &Value| [&c["drafts"]["items"], &c["show"]].map(|v| v.as_array().map_or(0, Vec::len));
        for card in cards(&app, id, thread) {
            assert_eq!(count(&card), [2, 1], "열리는 것만 보인다: {card}");
        }
        for name in made(id) {
            std::fs::rename(work.join("작업실/drafts").join(&name), work.join("작업실").join(&name)).unwrap();
        }
        for card in cards(&app, id, thread) {
            assert_eq!((count(&card), st(&card["head"])), ([0, 0], "시안을 만들었어요."), "말은 남는다: {card}");
        }
    }

    #[test]
    fn an_address_it_does_not_know_stays() {
        let s = crate::store::memory_store();
        let id = s.add_job(NewJob { title: "표".into(), raw: "표".into(), status: "done".into(), ..Default::default() });
        let files = json!([{"name": "글.md"}, {"url": "https://a.kr/x"}, {"url": format!("/jobs/{id}/file")}]);
        let mut snap = json!({"job": id, "files": files});
        snap["files"].as_array_mut().unwrap().push(json!({"url": format!("/jobs/{id}/draft/A")}));
        prune(&s, &mut snap);
        assert_eq!(snap, json!({"job": id, "files": files}), "없는 시안만 빠진다");
        let mut none = Value::Null;
        prune(&s, &mut none);
        assert!(none.is_null());
    }
}
