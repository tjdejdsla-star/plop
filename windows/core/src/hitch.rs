//! 앱이 보내는 화면 끊김 기록(server/perffield.py). 화면 이름과 숫자만 받는다: 그린 장, 늦은 장, 빠진 장, 가장 늦은 장(ms).
//! 자료의 perf/hitch.jsonl 에 한 묶음을 한 줄로 쌓는다.
use crate::prelude::*;
use parking_lot::Mutex;
use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::io::Write;
use std::path::PathBuf;

/// 이보다 커지면 앞 절반을 버린다(바이트)
const LIMIT: usize = 2 * 1024 * 1024;
const SCREENS: usize = 60;
/// 더해 모으는 숫자와, 하나에 받을 가장 큰 값
const COUNTS: [(&str, f64); 4] = [("frames", 1e6), ("late", 1e6), ("lost", 1e7), ("appLate", 1e6)];
static PEN: Mutex<()> = Mutex::new(());

fn path() -> PathBuf {
    conf::data().join("perf").join("hitch.jsonl")
}

/// 이름으로 쓸 글자만. 글이나 사람의 것이 섞여 들어오지 않게 한다.
fn name(v: &Value, most: usize) -> String {
    st(v).chars().filter(|c| c.is_ascii_alphanumeric() || "._:/-".contains(*c)).take(most).collect()
}

fn clean(d: &Value) -> Option<Value> {
    let rows = d["screens"].as_array()?.iter().take(SCREENS).filter_map(|s| {
        let mut row = json!({"name": name(&s["name"], 60), "worst": (num(&s["worst"]).clamp(0.0, 1e5) * 10.0).round() / 10.0});
        COUNTS.iter().for_each(|(k, most)| row[*k] = json!(num(&s[*k]).clamp(0.0, *most) as i64));
        (row["name"] != "" && row["frames"] != 0).then_some(row)
    });
    let rows: Vec<Value> = rows.collect();
    let hz = num(&d["hz"]).clamp(0.0, 1000.0) as i64;
    (!rows.is_empty()).then(|| json!({"at": now(), "build": name(&d["build"], 40), "device": name(&d["device"], 40), "hz": hz, "screens": rows}))
}

fn r_add(_: &A, rq: &Rq) -> Res {
    let Some(one) = clean(&rq.json()?) else { return bad(400, "끊김 기록이 비어 있어요.") };
    let (_pen, at) = (PEN.lock(), path());
    let put = || {
        fs::create_dir_all(at.parent().unwrap())?;
        let old = fs::read_to_string(&at).unwrap_or_default();
        if old.len() > LIMIT {
            let from = old.bytes().skip(LIMIT / 2).position(|b| b == b'\n').map_or(old.len(), |n| LIMIT / 2 + n + 1);
            fs::write(&at, &old[from..])?;
        }
        writeln!(fs::OpenOptions::new().create(true).append(true).open(&at)?, "{one}")
    };
    put().map_err(|e: std::io::Error| Bad::new(500, format!("끊김 기록을 남기지 못했어요: {e}")))?;
    ok()
}

/// ?days=3 → 빠진 장이 많은 화면부터.
fn r_list(_: &A, rq: &Rq) -> Res {
    let days = rq.q("days").and_then(|d| d.parse::<f64>().ok()).unwrap_or(3.0).clamp(0.01, 60.0);
    let since = now() - days * 86400.0;
    let (mut sum, mut devices) = (HashMap::<String, Value>::new(), BTreeSet::new());
    let text = fs::read_to_string(path()).unwrap_or_default();
    for one in text.lines().map(parse).filter(|r| num(&r["at"]) >= since) {
        devices.insert(format!("{} {}Hz {}", st(&one["device"]), one["hz"], st(&one["build"])));
        for s in one["screens"].as_array().into_iter().flatten() {
            let t = sum.entry(st(&s["name"]).into()).or_insert_with(|| json!({"name": s["name"], "worst": 0.0}));
            COUNTS.iter().for_each(|(k, _)| t[*k] = json!(int(&t[*k]) + int(&s[*k])));
            t["worst"] = json!(num(&t["worst"]).max(num(&s["worst"])));
        }
    }
    let mut screens: Vec<Value> = sum.into_values().collect();
    for t in &mut screens {
        let (lost, all) = (num(&t["lost"]), num(&t["frames"]) + num(&t["lost"]));
        t["lostPct"] = json!((1000.0 * lost / all.max(1.0)).round() / 10.0);
    }
    screens.sort_by(|a, b| num(&b["lost"]).total_cmp(&num(&a["lost"])).then(num(&b["worst"]).total_cmp(&num(&a["worst"]))));
    Ok(json!({"screens": screens, "devices": devices, "since": since}).into())
}

fn routes(r: &mut Router) {
    r.post("/perf/hitch", r_add);
    r.get("/perf/hitch", r_list);
}

pub const PIECE: Piece = Piece { name: "hitch", routes, ..Piece::NONE };

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Plop;

    #[test]
    fn a_screen_that_dropped_more_frames_comes_first() {
        crate::temp::data("hitch");
        let p = Plop::new();
        let one = |name: &str, frames: i64, lost: i64, worst: f64| json!({"name": name, "frames": frames, "late": 1, "lost": lost, "worst": worst});
        let send = |d: Value| p.call("POST", "/perf/hitch", d);
        assert_eq!(send(json!({"screens": [one("tab.flow", 0, 9, 1.0)]})), Err(400), "그린 것이 없으면 받지 않는다");
        let sent = json!({"build": "2.0.1 (1)", "device": "iPhone18,1", "hz": 120, "screens": [one("Job<x>", 100, 5, 41.26), one("tab.flow", 50, 9, 80.0)]});
        assert!(send(sent.clone()).is_ok() && send(sent).is_ok());
        let got = p.call("GET", "/perf/hitch", Value::Null).unwrap();
        let brief = |s: &Value| json!([s["name"], s["frames"], s["lost"], s["worst"], s["lostPct"]]);
        let brief: Vec<Value> = got["screens"].as_array().unwrap().iter().map(brief).collect();
        assert_eq!(brief, [json!(["tab.flow", 100, 18, 80.0, 15.3]), json!(["Jobx", 200, 10, 41.3, 4.8])]);
        assert_eq!(got["devices"], json!(["iPhone181 120Hz 2.0.11"]));
    }
}
