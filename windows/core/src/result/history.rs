//! 지난 결과 사진은 오늘의 보고 순번으로 열지 않는다. 원본 위치는 저장소 안에만 남긴다.
use super::files::{self, Found};
use super::{shots, show};
use crate::store::{Row, Store};
use crate::util::{int, st};
use serde_json::{json, Value};

pub(crate) const SNAP: &str = "roundlog:";

fn original(j: &Row, report: &Value, item: &Value) -> Option<Found> {
    let id = j.i("id");
    let url = st(&item["url"]);
    if url == format!("/jobs/{id}/file") {
        files::seen(j.s("path"))
    } else if url == format!("/done/{id}/explain") {
        show::explain(j.s("path"))
    } else {
        let n = url.strip_prefix(&format!("/done/{id}/show/"))?.parse::<usize>().ok()?;
        files::seen(st(&report["show_files"][n]["path"]))
    }
}

pub(crate) fn remember(j: &Row, report: &Value, items: &[Value]) -> Value {
    let mut images = json!({});
    for (i, item) in items.iter().enumerate().filter(|(_, m)| m["kind"] == "image") {
        if let Some(f) = original(j, report, item).filter(|f| f.kind == "image") {
            images[i.to_string()] = json!({"path":files::relative(&f.path),"stamp":files::stamp(&f.path)});
        }
    }
    images
}

pub(crate) fn link(row: &Row, snap: &mut Value) {
    // 닫힌 시안은 사본으로 열고, 사본이 없는 옛 전후 사진은 drafts::pin 에서 거른다.
    let archived = snap["drafts"]["live"] == false || snap["drafts"]["state"] == "closed";
    let Some(items) = snap.get_mut("show").and_then(Value::as_array_mut) else { return };
    let job = row.i("job_id");
    let done = row.i("id");
    for (i, m) in items.iter_mut().enumerate() {
        let url = format!("/done/{job}/round/{done}/image/{i}");
        if m["kind"] == "image" && (m["url"] == format!("/jobs/{job}/file") || st(&m["url"]).starts_with(&format!("/done/{job}/"))) {
            m["url"] = json!(url);
            if let Some(photo) = m.as_object_mut() {
                photo.remove("thumb");
            }
        } else if !archived && m["kind"] == "pair" && !st(&m["name"]).is_empty() {
            for side in ["before", "after"] {
                if st(&m[side]).starts_with(&format!("/done/{job}/shot/")) {
                    m[side] = json!(format!("{url}?side={side}"));
                }
            }
        }
    }
}

pub(super) fn get(s: &Store, job: i64, done: i64, index: usize, side: Option<&str>) -> Option<Found> {
    let row = s.one("SELECT path FROM done WHERE id=? AND job_id=?", [done, job])?;
    let snap = s.get(&format!("{SNAP}{done}"));
    if int(&snap["job"]) != job {
        return None;
    }
    let item = snap["show"].as_array()?.get(index)?;
    if item["kind"] == "pair" {
        let side = side.filter(|k| matches!(*k, "before" | "after"))?;
        let (_, stamp) = st(&item[side]).split_once("?v=")?;
        let pairs = shots::of(s, &[job]).remove(&job)?;
        let pair = pairs.into_iter().find(|p| p.name == st(&item["name"]))?;
        let file = if side == "before" { pair.before? } else { pair.after };
        return (files::stamp(&file.path) == stamp.parse::<u64>().ok()?).then_some(file);
    }
    if item["kind"] != "image" || side.is_some() {
        return None;
    }
    let saved = &snap["images"][index.to_string()];
    if !saved.is_null() {
        let f = files::seen(st(&saved["path"]))?;
        return (f.kind == "image" && Some(files::stamp(&f.path)) == saved["stamp"].as_u64()).then_some(f);
    }
    // 위치를 남기기 전의 보고. 그때 대표 파일 또는 이 일 번호가 붙은 결과 사진만 찾는다.
    let name = st(&item["name"]);
    if let Some(f) = files::seen(row.s("path")).filter(|f| f.kind == "image" && files::name(&f.path) == name) {
        return Some(f);
    }
    if !name.starts_with(&format!("플롭-{job}-")) || name.contains(['/', '\\', ':']) {
        return None;
    }
    let path = crate::conf::drafts_dir().join(name);
    files::seen(&files::relative(&path)).filter(|f| f.kind == "image" && files::name(&f.path) == name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::{handle, Peer, Reply, Rq};

    #[test]
    fn earlier_photo_survives_new_report_and_cannot_cross_jobs() {
        let dir = files::tests::room();
        let plop = crate::testing::Plop::new();
        let s = plop.store();
        let (a, b) = ("작업실/drafts/앞사진.png", "작업실/drafts/뒷사진.png");
        let draw = |path: &str, name: &str| std::fs::write(dir.join(path), [b"\x89PNG\r\n\x1a\n".as_slice(), name.as_bytes()].concat()).unwrap();
        draw(a, "first");
        draw(b, "second");
        let report = json!({"show_files":[{"path":a}]});
        let job = s.ins("INSERT INTO jobs(title,raw,status,report,created,finished) VALUES('사진','사진','done',?,10,20)", [report.to_string()]);
        let done = s.ins("INSERT INTO done(job_id,title,summary,path,at) VALUES(?,'사진','첫 장',?,20)", (job, a));
        let t = s.ins("INSERT INTO threads(title,state,created,updated) VALUES('사진','open',10,20)", ());
        s.x("INSERT INTO thread_items(kind,ref,thread,at) VALUES('job',?,?,10)", (job, t));
        // 앞 차례 카드의 사진 주소와, 그 주소로 열리는 파일
        let earlier = || {
            let cards = plop.call("GET", &format!("/threads/{t}?steps=3&cards=3"), Value::Null).unwrap();
            let old = cards["items"].as_array().unwrap().iter().find(|m| m["kind"] == "result" && m["latest"] == false).unwrap();
            assert!(!old.to_string().contains("작업실/"));
            let url = st(&old["show"][0]["url"]).to_string();
            let file = match handle(&plop.app, Rq::new("GET", &url, Default::default(), Default::default(), Peer::Phone("시험".into()))) {
                Reply::File(f) => Some(f.path),
                _ => None,
            };
            (url, file)
        };
        crate::threads::again(s, &s.job(job).unwrap(), "둘째 장", true);
        s.x("UPDATE jobs SET report=?,finished=40 WHERE id=?", (json!({"show_files":[{"path":b}]}).to_string(), job));
        s.x("INSERT INTO done(job_id,title,summary,path,at) VALUES(?,'사진','둘째 장',?,40)", (job, b));
        // 이어 시키면 그때의 사진을 따로 담아 둔다
        let (url, file) = earlier();
        assert_eq!(url, format!("/jobs/{job}/draft/turn-{done}-0"));
        assert!(std::fs::read(file.unwrap()).unwrap().ends_with(b"first"));
        // 담아 두기 전의 보고는 그 차례의 원본을 연다
        let original = files::real(&dir.join(a)).unwrap();
        let key = format!("{SNAP}{done}");
        let mut old = s.get(&key);
        old["show"][0]["url"] = json!(format!("/done/{job}/show/0"));
        s.set(&key, old.clone());
        assert_eq!(earlier(), (format!("/done/{job}/round/{done}/image/0"), Some(original.clone())));
        assert!(get(s, job + 1, done, 0, None).is_none());
        assert!(get(s, job, done, 1, None).is_none());
        // 이번 보고에는 없는 7번 사진. 앞의 시안을 치워도 원래 두 번째인 사진이 열린다.
        let mut mixed = old.clone();
        mixed["show"][0]["url"] = json!(format!("/done/{job}/show/7"));
        mixed["show"].as_array_mut().unwrap().insert(0, json!({"kind":"page","url":format!("/done/{job}/show/6")}));
        mixed["images"] = json!({"1":old["images"]["0"]});
        s.set(&key, mixed);
        assert_eq!(earlier(), (format!("/done/{job}/round/{done}/image/1"), Some(original.clone())));
        s.set(&key, old.clone());
        // 원본이 다른 사진으로 바뀌었으면 그것을 지난 사진이라고 하지 않는다
        draw(a, "again");
        std::fs::File::options().write(true).open(&original).unwrap().set_modified(std::time::UNIX_EPOCH).unwrap();
        assert!(earlier().1.is_none());
        // 위치도 적기 전의 보고는 이름으로 찾는다
        old["images"] = Value::Null;
        s.set(&key, old.clone());
        assert_eq!(earlier().1, Some(original));
        old["show"][0]["name"] = json!("없는사진.png");
        s.set(&key, old);
        assert!(earlier().1.is_none());
    }
}
