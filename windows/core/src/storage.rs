//! 이 컴퓨터에 남은 자리와, plop 이 무엇에 얼마나 쓰는지(server/storage.py). 지워도 다시 만들어지는 것만 여기서 비운다.
use crate::os;
use crate::prelude::*;
use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};

/// 세는 데 이만큼 걸리면 거기까지만 센다
const PATIENCE: Duration = Duration::from_secs(4);
const RECORD: [&str; 3] = ["plop.db", "plop.db-wal", "plop.db-shm"];
/// 다시 만들면 되는 것: 줄인 그림, 미리 보기, 묶은 파일
const SPARE: [&str; 4] = [crate::result::thumbs::KEPT, crate::result::hwp::KEPT, "files/prev", "files/zip"];

fn size(at: &Path, until: Instant) -> u64 {
    let Ok(m) = fs::symlink_metadata(at) else { return 0 };
    if !m.is_dir() {
        return m.len();
    }
    fs::read_dir(at).into_iter().flatten().flatten().take_while(|_| Instant::now() < until).map(|e| size(&e.path(), until)).sum()
}

fn parts() -> Value {
    let (data, until) = (conf::data(), Instant::now() + PATIENCE);
    let sum = |names: &[&str]| names.iter().map(|n| size(&data.join(n), until)).sum::<u64>();
    let (record, spare, kept) = (sum(&RECORD), sum(&SPARE), sum(&["backups", "super"]));
    let files = sum(&["files"]).saturating_sub(sum(&SPARE[2..]));
    let rest = size(&data, until).saturating_sub(record + spare + kept + files);
    json!([
        {"id": "record", "label": "대화와 일 기록", "bytes": record},
        {"id": "files", "label": "받은 파일과 그림", "bytes": files},
        {"id": "backups", "label": "백업", "bytes": kept},
        {"id": "rest", "label": "기억, 도구, 그 밖의 것", "bytes": rest},
        {"id": "spare", "label": "미리 보기", "say": "비워도 볼 때 다시 만들어요", "bytes": spare, "clear": true},
    ])
}

fn show(_: &A, _: &Rq) -> Res {
    let pair = |(free, total): (u64, u64)| json!({"free": free, "total": total});
    let battery = os::battery().map(|(pct, plugged)| json!({"pct": pct, "plugged": plugged}));
    Ok(json!({"disk": os::disk(&conf::data()).map(pair), "memory": os::memory().map(pair), "battery": battery, "parts": parts()}).into())
}

fn clear(app: &A, rq: &Rq) -> Res {
    rq.body()?;
    if rq.s(0) != "spare" {
        return bad(404, "비울 수 있는 것이 아니에요.");
    }
    for at in SPARE.map(|n| conf::data().join(n)).iter().filter(|p| p.exists()) {
        fs::remove_dir_all(at).map_err(|e| Bad::new(500, format!("미리 보기를 다 비우지 못했어요: {e}")))?;
    }
    app.store.changed();
    ok()
}

pub const PIECE: Piece = Piece {
    name: "storage",
    routes: |r| {
        r.get("/storage", show);
        r.post("/storage/{s}/clear", clear);
    },
    ..Piece::NONE
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_can_be_made_again_is_cleared() {
        let data = crate::temp::data("storage");
        let p = crate::testing::Plop::new();
        fs::create_dir_all(data.join("files/prev")).unwrap();
        fs::write(data.join("files/prev/a.png"), [0; 900]).unwrap();
        fs::write(data.join("files/letter.txt"), [0; 300]).unwrap();
        let part = |id: &str| {
            let v = p.call("GET", "/storage", json!({})).unwrap();
            v["parts"].as_array().unwrap().iter().find(|x| x["id"] == id).map(|x| int(&x["bytes"])).unwrap()
        };
        assert!(part("spare") >= 900 && part("files") >= 300 && part("files") < 900);
        assert_eq!(p.call("POST", "/storage/files/clear", json!({})), Err(404));
        p.call("POST", "/storage/spare/clear", json!({})).unwrap();
        assert!(part("spare") == 0 && data.join("files/letter.txt").is_file());
    }
}
