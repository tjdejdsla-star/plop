//! 사용자가 자기 plop 에만 더한 찾는 손(<자료>/mine/seek.py). plop 과 함께 나가지 않는다.
//! plop 은 누구나 쓰게 열어 둔 창구만 쓴다. 그 밖의 곳을 어떻게 찾고 읽을지는 이 손을 둔 사람이 정한다.
//!
//! 표준 입력으로 {"do": …} 하나를 주고 표준 출력으로 JSON 하나를 받는다.
//!   sites                                  → [이 손이 맡는 사이트]
//!   find  {kind, queries, seconds, claude} → {hits: {곳: [{title, url, say, date, heat, note}]}, missed: {곳: 까닭}}
//!   read  {urls, seconds}                  → {주소: {title, text} | 못 읽은 까닭}
//!   shots {urls}                           → {주소: {title, pictures: [그림 주소]}}
use super::find::Got;
use super::rank::Hit;
use super::{host, left, within};
use crate::conf;
use crate::os::proc;
use crate::prelude::*;
use std::path::PathBuf;
use std::process::Command;
use std::time::{Duration, Instant};

/// (제목, 글)이나 못 읽은 까닭
type Page = Result<(String, String), String>;

const SHORT: Duration = Duration::from_secs(20);

pub struct Hand {
    python: PathBuf,
    file: PathBuf,
    sites: Vec<String>,
}

impl Hand {
    pub fn new() -> Option<Hand> {
        let file = conf::data().join("mine").join("seek.py");
        if !file.is_file() {
            return None;
        }
        let mut hand = Hand { python: proc::find("python3", &[]).or_else(|| proc::find("python", &[]))?, file, sites: vec![] };
        hand.sites = hand.ask(json!({"do": "sites"}), SHORT)?.as_array()?.iter().map(|s| st(s).to_string()).collect();
        Some(hand)
    }

    /// 이 손이 맡는 곳인가.
    pub fn may(&self, url: &str) -> bool {
        let host = host(url);
        self.sites.iter().any(|s| within(&host, s))
    }

    fn ask(&self, order: Value, limit: Duration) -> Option<Value> {
        let said = proc::output(Command::new(&self.python).arg(&self.file), Some(order.to_string().as_bytes()), limit);
        let got = said.as_ref().map(|o| parse(&o.out)).unwrap_or_default();
        if got.is_null() {
            note!("더해 둔 찾는 손이 답하지 않았어요: {}", said.map_or_else(|e| e.to_string(), |o| tail(&o.err, 300)));
            return None;
        }
        Some(got)
    }

    pub fn find(&self, kind: &str, queries: &[String], claude: Option<String>, end: Instant) -> Result<Got, String> {
        let limit = left(end);
        let order = json!({"do": "find", "kind": kind, "queries": queries, "seconds": limit.as_secs(), "claude": claude});
        let said = self.ask(order, limit + Duration::from_secs(5)).ok_or("답을 받지 못했어요")?;
        let hit = |h: &Value| {
            let of = Hit::new(st(&h["title"]), st(&h["url"])).say(st(&h["say"])).on(st(&h["date"]));
            of.hot(num(&h["heat"]), st(&h["note"]).into())
        };
        let hits = said["hits"].as_object().into_iter().flatten();
        let missed = said["missed"].as_object().into_iter().flatten();
        Ok(Got {
            hits: hits.map(|(place, l)| (place.clone(), l.as_array().into_iter().flatten().map(hit).collect())).collect(),
            missed: missed.map(|(place, why)| (place.clone(), st(why).into())).collect(),
        })
    }

    pub fn read(&self, urls: &[String], limit: Duration) -> Vec<(String, Page)> {
        let said = self.ask(json!({"do": "read", "urls": urls, "seconds": limit.as_secs()}), limit + Duration::from_secs(5)).unwrap_or_default();
        let of = |url: &String| match &said[url] {
            Value::String(why) => Err(why.clone()),
            page if page.is_object() => Ok((st(&page["title"]).into(), st(&page["text"]).into())),
            _ => Err("읽지 못했어요".into()),
        };
        urls.iter().map(|u| (u.clone(), of(u))).collect()
    }

    /// (주소, 제목, 그림 주소들)
    pub fn shots(&self, urls: &[&String]) -> Vec<(String, String, Vec<String>)> {
        let said = if urls.is_empty() { None } else { self.ask(json!({"do": "shots", "urls": urls}), SHORT * 2) }.unwrap_or_default();
        let list = |v: &Value| v.as_array().into_iter().flatten().map(|u| st(u).to_string()).collect();
        said.as_object().into_iter().flatten().map(|(url, x)| (url.clone(), st(&x["title"]).into(), list(&x["pictures"]))).collect()
    }
}
