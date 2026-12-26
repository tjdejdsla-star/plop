//! plop 밖에서 글로 읽는 현황(server/status.py). 화면을 열지 않은 다른 AI 도 무엇이 되고 있는지 알게 한다.
//!
//! `GET /status.txt` 가 답하고, 작업실의 파일(`status_file`, 기본 `플롭-현황.md`)에도 적어 둔다. plop 에 대한 의견은 `feedback_file` 에 모은다.
//! 제목과 요약 한 줄까지만 적는다. 받은 글의 원문과 결과물 내용은 적지 않는다.
use crate::prelude::*;
use parking_lot::Mutex;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// 바뀐 것이 없어도 새로 적는 사이(예약과 사용량은 소리 없이 바뀐다)
const STALE: Duration = Duration::from_secs(300);

fn told(app: &A) -> String {
    let sessions = crate::sessions::told().map(|s| format!("\n\n{s}")).unwrap_or_default();
    format!("{}{sessions}\n", crate::talk::status::so_far(app, true))
}

fn opinions(rows: &[Value]) -> String {
    let mut out = String::from("# plop 피드백\n\nplop 안에서 plop 자체(화면, 앱, 기능)에 대해 남긴 말을 모은 곳입니다. plop 을 만드는 쪽에서 읽어 갑니다.\n");
    for (status, name) in [("new", "새로 들어옴"), ("taken", "가져가서 고치는 중"), ("done", "끝남")] {
        let rows: Vec<&Value> = rows.iter().filter(|f| f["status"] == status).collect();
        if rows.is_empty() {
            continue;
        }
        out += &format!("\n## {name} ({}개)\n\n", rows.len());
        for f in rows {
            out += &format!("- [{}] {} {}: {}\n", f["id"], st(&f["day"]), st(&f["at"]), one_line(st(&f["text"])));
            if truthy(&f["note"]) {
                out += &format!("  - 답: {}\n", one_line(st(&f["note"])));
            }
        }
    }
    out
}

/// 마지막으로 적은 때와 글. 같은 글은 다시 적지 않는다.
#[derive(Default)]
struct Wrote {
    turn: u64,
    at: Option<Instant>,
    last: HashMap<PathBuf, String>,
}

impl Wrote {
    fn put(&mut self, room: &Path, name: &str, text: String, stamp: &str) {
        let at = room.join(conf::expand(name));
        if self.last.get(&at) == Some(&text) || !at.parent().is_some_and(Path::is_dir) {
            return;
        }
        match write_file(&at, format!("{text}{stamp}").as_bytes()) {
            Ok(()) => drop(self.last.insert(at, text)),
            Err(e) => crate::note!("현황 글을 적지 못했어요: {e}"),
        }
    }

    fn write(&mut self, app: &A, room: &Path) {
        let (c, at) = (conf::get(), fmt("%Y-%m-%d %H:%M", now()));
        if let Some(name) = c["status_file"].as_str().filter(|n| !n.is_empty()) {
            self.put(room, name, format!("plop 현황\n\n{}", told(app)), &format!("\n({at} 에 적음. 더 새로운 것은 plop 서버의 /status.txt)\n"));
        }
        let rows = app.store.feedback_list(None, 30.0, 200);
        if let Some(name) = c["feedback_file"].as_str().filter(|n| !n.is_empty() && !rows.is_empty()) {
            self.put(room, name, opinions(&rows), "");
        }
    }
}

fn tick(app: &A) {
    let wrote = app.of::<Mutex<Wrote>>();
    let (mut w, turn) = (wrote.lock(), app.store.turns());
    if conf::is_copy() || (w.turn == turn && w.at.is_some_and(|t| t.elapsed() < STALE)) {
        return;
    }
    (w.turn, w.at) = (turn, Some(Instant::now()));
    w.write(app, &conf::workshop_dir());
}

fn r_text(app: &A, _: &Rq) -> Res {
    Ok(Reply::Text(format!("plop 현황 ({})\n\n{}", fmt("%Y-%m-%d %H:%M", now()), told(app))))
}

pub const PIECE: Piece = Piece { name: "status", routes: |r| r.get("/status.txt", r_text), every: 30, tick, ..Piece::NONE };

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::NewJob;
    use crate::testing::Plop;

    #[test]
    fn another_ai_can_read_what_is_going_on() {
        crate::temp::data("status");
        let p = Plop::new();
        let s = &p.app.store;
        let add = |title: &str| s.add_job(NewJob { raw: "비밀 원문".into(), title: title.into(), cat: "code".into(), ..Default::default() });
        let (on, next, broken) = (add("표지 만들기"), add("차례 만들기"), add("소리 넣기"));
        s.x("UPDATE jobs SET status='running',step=2 WHERE id=?", [on]);
        s.x("UPDATE jobs SET status='queued' WHERE id=?", [next]);
        s.x("UPDATE jobs SET status='failed',error='소리 파일이 없어요' WHERE id=?", [broken]);
        s.add_feedback("글씨가\n작아요", "web");
        let (room, mut w) = (crate::temp::folder("status-room"), Wrote::default());
        w.write(&p.app, &room);
        let read = |name: &str| std::fs::read_to_string(room.join(name)).unwrap();
        let said = read("플롭-현황.md");
        for want in ["- 하는 중: 표지 만들기 [작업]", "- 차례를 기다림: 차례 만들기", "- 멈춤: 소리 넣기 [받음] (까닭: 소리 파일이 없어요)", "/status.txt)"]
        {
            assert!(said.contains(want), "{want}\n{said}");
        }
        assert!(!said.contains("비밀 원문"));
        assert!(read("플롭-피드백.md").contains("## 새로 들어옴 (1개)\n\n- [1] "), "{}", read("플롭-피드백.md"));
        std::fs::remove_file(room.join("플롭-피드백.md")).unwrap();
        w.write(&p.app, &room);
        assert!(!room.join("플롭-피드백.md").exists(), "같은 글은 다시 적지 않는다");
    }
}
