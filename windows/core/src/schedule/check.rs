//! 돌리기 전에 살피기(server/schedule.py _precheck): 파일이나 페이지가 바뀌었을 때만 한다.
use super::row::Booked;
use crate::outside;
use crate::prelude::*;
use std::path::{Path, PathBuf};
use std::time::{Duration, UNIX_EPOCH};

/// 견줄 페이지의 가장 큰 크기
const PAGE: u64 = 8 << 20;
/// 페이지의 답을 기다리는 시간
const PATIENCE: Duration = Duration::from_secs(15);

pub const SKIP: &str = "변경된 내용이 없어 이번 실행을 건너뜀";

pub fn key(id: i64) -> String {
    format!("sched:ck:{id}")
}

/// 이번 차례를 할까. 처음은 견줄 것이 없으니 하고, 읽지 못하면 바뀌지 않은 것으로 본다. 페이지를 읽느라 오래 걸릴 수 있다.
pub fn changed(app: &A, b: &Booked) -> bool {
    if !b.checks.any() {
        return true;
    }
    let (s, key) = (&app.store, key(b.id));
    let old = s.get(&key);
    let mut new = Map::new();
    if let Some(file) = &b.checks.file {
        new.insert("file".into(), json!(file_mark(&place(file))));
    }
    if let Some(url) = &b.checks.url {
        new.insert("url".into(), page_mark(url).map_or(old["url"].clone(), Value::from));
    }
    let same = !new.is_empty() && new.iter().all(|(k, v)| old[k] == *v);
    s.set(&key, Value::Object(new));
    // 메일을 살피는 조각이 없으면 새 메일이 있는지 알 수 없으니 그냥 한다
    b.checks.mail || old.is_null() || !same
}

/// 홈 폴더를 뜻하는 ~ 를 편다.
fn place(file: &str) -> PathBuf {
    match file.strip_prefix("~/").or_else(|| file.strip_prefix("~\\")) {
        Some(rest) => conf::home().join(rest),
        None => file.into(),
    }
}

/// 파일이면 바뀐 때와 크기, 폴더면 그 안에서 가장 나중에 바뀐 때.
fn file_mark(path: &Path) -> String {
    let time = |p: &Path| p.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis());
    let Ok(meta) = path.metadata() else { return "none".into() };
    let inner = std::fs::read_dir(path).into_iter().flatten().flatten().take(2000);
    let last = inner.filter(|e| !e.file_name().to_string_lossy().starts_with('.')).map(|e| time(&e.path())).max();
    format!("{}:{}", time(path).max(last.unwrap_or(0)), meta.len())
}

fn page_mark(url: &str) -> Option<String> {
    let ask = outside::agent(5, PATIENCE).get(url).config().timeout_global(Some(PATIENCE)).build();
    let mut page = ask.call().ok().filter(|r| r.status().is_success())?;
    let text = page.body_mut().with_config().limit(PAGE).read_to_vec().ok()?;
    Some(sha256_hex(&text))
}
