//! 보낸 알림과 보내지 않은 알림을 한 줄씩 남긴다(server/pushlog.py, data/push-log.jsonl). 왜 안 왔는지 볼 수 있게.
//! 기기 번호와 열쇠, 알림 전문은 적지 않는다. 30일이 지나면 지운다.
use super::plan::Event;
use crate::prelude::*;
use parking_lot::Mutex;
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;

pub const KEEP_DAYS: i64 = 30;
const DAY: f64 = 86400.0;

#[derive(Default)]
pub struct Journal {
    /// 마지막으로 오래된 것을 지운 때
    swept: Mutex<f64>,
}

fn file() -> PathBuf {
    conf::data().join("push-log.jsonl")
}

fn first_day(days: i64) -> String {
    day(now() - (days - 1).max(0) as f64 * DAY)
}

impl Journal {
    /// 끝난 일이 며칠 만에 한꺼번에 몰려도 파일만 길어진다. 화면에는 묶은 수를 보인다.
    pub fn add(&self, ev: &Event, key: Option<&str>, thread: Option<i64>, devices: usize, why: &str) {
        if ev.kind == "clear" {
            return;
        }
        let from = [st(&ev.extra["agent"]), &ev.kind].into_iter().find(|s| !s.is_empty()).unwrap_or("");
        let text = if ev.kind == "msg" || ev.title.is_empty() { &ev.text } else { &ev.title };
        let row = json!({"at": fmt("%Y-%m-%d %H:%M:%S", now()), "kind": ev.kind, "level": ev.level(), "key": key.map(|k| head(k, 120)), "thread": thread,
            "src": head(from, 40), "title": cut(&one_line(text.lines().next().unwrap_or("")), 60), "sent": devices > 0, "why": why, "devices": devices});
        let mut swept = self.swept.lock();
        if now() - *swept > DAY {
            *swept = now();
            sweep();
        }
        let wrote = std::fs::OpenOptions::new().create(true).append(true).open(file()).and_then(|mut f| writeln!(f, "{row}"));
        if let Err(e) = wrote {
            note!("알림 기록을 저장하지 못했어요: {e}");
        }
    }

    /// 요 며칠의 셈과 최근 50줄(새 것 먼저).
    pub fn summary(&self, days: i64) -> Value {
        let _one = self.swept.lock();
        let edge = first_day(days);
        let (mut by, mut why): (BTreeMap<String, Value>, BTreeMap<String, i64>) = Default::default();
        let mut recent = std::collections::VecDeque::new();
        for r in rows().filter(|r| head(st(&r["at"]), 10) >= edge) {
            let sent = r["sent"] == true;
            let kinds = by.entry(head(st(&r["at"]), 10)).or_insert_with(|| json!({}));
            let one = &mut kinds[st(&r["kind"])];
            if one.is_null() {
                *one = json!({"sent": 0, "skip": 0});
            }
            let k = if sent { "sent" } else { "skip" };
            one[k] = (int(&one[k]) + 1).into();
            if !sent {
                *why.entry(st(&r["why"]).to_string()).or_default() += 1;
            }
            recent.push_front(r);
            recent.truncate(50);
        }
        let mut why: Vec<(String, i64)> = why.into_iter().collect();
        why.sort_by_key(|(_, n)| -n);
        let why: Map<String, Value> = why.into_iter().map(|(k, n)| (k, n.into())).collect();
        json!({"days": by, "why": why, "recent": recent})
    }
}

fn rows() -> impl Iterator<Item = Value> {
    let lines = std::fs::File::open(file()).ok().map(|f| BufReader::new(f).lines().map_while(Result::ok));
    lines.into_iter().flatten().map(|l| parse(&l)).filter(Value::is_object)
}

fn sweep() {
    let edge = first_day(KEEP_DAYS);
    let old = rows().take(1).any(|r| head(st(&r["at"]), 10) < edge);
    if old {
        let kept: String = rows().filter(|r| head(st(&r["at"]), 10) >= edge).map(|r| format!("{r}\n")).collect();
        if let Err(e) = write_file(&file(), kept.as_bytes()) {
            note!("오래된 알림 기록을 지우지 못했어요: {e}");
        }
    }
}
