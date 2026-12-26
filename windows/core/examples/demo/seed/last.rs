//! 다 채운 뒤의 마무리: 화면이 늘어놓는 차례와 파일의 때를 지어낸 시각에 맞추고, 켠 뒤에 저절로 달라질 것을 미리 끝낸다.
use crate::world::World;
use plop_core::prelude::*;
use plop_core::{pieces, threads};
use std::fs::File;
use std::path::Path;
use std::time::{Duration, UNIX_EPOCH};

/// 대화는 번호 차례로 보인다. 프로젝트마다 채워 뒤섞인 번호를 말한 때의 차례로 다시 매긴다.
pub fn in_time(w: &World) {
    w.s().script(
        "CREATE TEMP TABLE turn AS SELECT id AS was, ROW_NUMBER() OVER (ORDER BY at, id) AS now FROM talk;
         UPDATE talk SET extra=json_set(extra, '$.reply_to', (SELECT now FROM turn WHERE was=json_extract(extra, '$.reply_to')))
           WHERE json_valid(extra) AND json_extract(extra, '$.reply_to') IS NOT NULL;
         UPDATE thread_items SET ref=-(SELECT now FROM turn WHERE was=ref) WHERE kind='talk';
         UPDATE thread_items SET ref=-ref WHERE kind='talk';
         UPDATE jobs SET talk_id=(SELECT now FROM turn WHERE was=talk_id) WHERE talk_id IS NOT NULL;
         UPDATE memos SET talk_id=(SELECT now FROM turn WHERE was=talk_id) WHERE talk_id IS NOT NULL;
         UPDATE talk SET id=-(SELECT now FROM turn WHERE was=id);
         UPDATE talk SET id=-id;
         DROP TABLE turn;",
    );
}

/// 스레드가 내 차례나 새 결과가 된 순간의 한 줄을 그때의 시각으로 대화에 남긴다.
pub fn news(w: &World) {
    w.s().del("flow_news"); // 채우는 동안 저절로 적힌 것
    let moved = w.s().q("SELECT id,updated FROM threads WHERE state!='hidden' AND archived_at IS NULL AND deleted_at IS NULL ORDER BY updated,id", []);
    for t in moved {
        clock::stand_at(t.f("updated"));
        threads::inbox::add_news(w.s(), t.i("id"));
    }
}

/// 파일의 때를 지어낸 시각으로 적는다. 화면은 파일이 적힌 때를 읽어 보인다.
pub fn stamp(file: &Path, at: f64) -> std::io::Result<()> {
    File::options().write(true).open(file)?.set_modified(UNIX_EPOCH + Duration::from_secs_f64(at))
}

/// 때를 따로 적지 않은 파일(저장소 안의 것)은 이틀 앞에 적은 것으로 둔다.
pub fn files(dir: &Path, now: f64) {
    let fresh = Duration::from_secs(600);
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten().filter(|e| e.file_name() != ".git") {
        let Ok(kind) = e.file_type() else { continue };
        if kind.is_dir() {
            files(&e.path(), now);
        } else if kind.is_file() && e.metadata().and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|d| d < fresh)) {
            let _ = stamp(&e.path(), now - 2.0 * 86_400.0);
        }
    }
}

/// 켜고 몇 초 뒤에야 달라지는 것(놓친 예약의 물음, 깨어 있기)을 미리 끝내, 주소를 적은 때부터 화면이 그대로다.
pub fn ticks(app: &A) {
    for p in pieces::PIECES.iter().filter(|p| (1..=20).contains(&p.every)) {
        pieces::safely(p.name, "채운 뒤", || (p.tick)(app));
    }
}
