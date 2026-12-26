//! 하루 정리에 담는 것(server/daily.py build, text). AI 를 쓰지 않고 저장소에 있는 것만 모은다. 받은 글과 결과물의 내용은 적지 않는다.
use crate::prelude::*;
use crate::schedule::{row, when};
use crate::{engines, notice};
use chrono::{Duration, NaiveDate, NaiveTime, Timelike};

/// 끝난 일 하나.
pub struct Done {
    pub at: String,
    pub title: String,
    pub summary: String,
    pub id: Option<i64>,
}

/// 기다리는 것.
#[derive(Default)]
pub struct Waiting {
    pub asks: Vec<String>,
    pub mine: Vec<String>,
    pub failed: Vec<String>,
    pub agents: i64,
    pub open: usize,
}

impl Waiting {
    /// 이름을 붙여 늘어놓을 세 가지.
    pub fn lists(&self) -> [(&'static str, &Vec<String>); 3] {
        [("확인 카드", &self.asks), ("확인할 것", &self.mine), ("멈춘 일", &self.failed)]
    }

    pub fn count(&self) -> i64 {
        self.lists().iter().map(|(_, l)| l.len() as i64).sum::<i64>() + self.agents
    }
}

/// 남은 한도 한 줄.
pub struct Left {
    pub name: &'static str,
    /// 남은 %. 아직 모르면 None
    pub pct: Option<i64>,
    /// 언제 풀리나
    pub reset: Option<f64>,
}

/// 내일까지의 예약.
pub struct Ahead {
    pub when: String,
    pub text: String,
    pub remind: bool,
}

pub struct Digest {
    pub day: NaiveDate,
    pub title: String,
    pub made: String,
    pub done: Vec<Done>,
    pub wait: Waiting,
    pub left: [Left; 2],
    /// 오늘 AI 마다 한 몫
    pub shares: Vec<(String, i64)>,
    pub ahead: Vec<Ahead>,
    /// 그날 소식을 보낸 곳과 수(많은 순)
    pub news: Vec<(String, i64)>,
    /// 소식을 하루 한 장으로 받기로 했나
    pub brief: bool,
}

fn titles(v: &Value, want: impl Fn(&Value) -> bool) -> Vec<String> {
    v.as_array().into_iter().flatten().filter(|x| want(x)).map(|x| cut(&one_line(st(&x["title"])), 60)).collect()
}

impl Digest {
    pub fn build(app: &A, now: f64) -> Digest {
        let s = &app.store;
        let wall = when::Zone::Here.wall(now);
        // 새벽에 만들면 어제를 정리한다
        let day = if wall.hour() < 5 { (wall - Duration::hours(5)).date() } else { wall.date() };
        let from = when::Zone::Here.epoch(day.and_time(NaiveTime::MIN));
        let to = when::Zone::Here.epoch((day + Duration::days(1)).and_time(NaiveTime::MIN));
        let state = Value::Object(crate::state::full(app));
        let agents = state["agents"].as_array().cloned().unwrap_or_default();
        let jobs = &state["jobs"];
        let wait = Waiting {
            asks: titles(&state["asks"], |_| true),
            mine: titles(&state["mine"], |m| !truthy(&m["done"])),
            failed: titles(jobs, |j| truthy(&j["failed"])),
            agents: agents.iter().filter(|a| a["id"] != "plop").map(|a| int(&a["waiting"])).sum(),
            open: jobs.as_array().into_iter().flatten().filter(|j| !truthy(&j["failed"]) && int(&j["step"]) < 4).count(),
        };
        let usage = &state["usage"];
        let left = |name, k: &str| Left {
            name,
            pct: usage[k].as_f64().map(|p| (100 - p as i64).max(0)),
            reset: usage[format!("{k}Reset")].as_str().and_then(|t| chrono::DateTime::parse_from_rfc3339(t).ok()).map(|t| t.timestamp() as f64),
        };
        let mut shares: Vec<(String, i64)> = usage["engines"].as_object().into_iter().flatten().map(|(k, v)| (engine(k), int(&v["runs"]))).collect();
        shares.sort_by_key(|(_, n)| -n);
        Digest {
            day,
            title: when::say::day(day),
            made: hm(now),
            done: done(s, from, to),
            wait,
            left: [left("5시간", "five"), left("이번 주", "week")],
            shares,
            ahead: ahead(s, now, from + 2.0 * 86400.0),
            news: news(s, from, to, &agents),
            brief: notice::prefs().news_view == "brief",
        }
    }

    /// 알릴 것이 하나도 없나.
    pub fn empty(&self) -> bool {
        let news = self.brief && !self.news.is_empty();
        self.done.is_empty() && self.wait.count() == 0 && self.ahead.is_empty() && self.wait.open == 0 && !news
    }

    pub fn day(&self) -> String {
        self.day.to_string()
    }

    /// 메신저로 보내는 글.
    pub fn text(&self) -> String {
        let mut out = vec![format!("하루 정리 · {}", self.title), String::new(), format!("끝난 일 {}개", self.done.len())];
        out.extend(self.done.iter().take(10).map(|d| format!("- {} {}", d.at, d.title)));
        if self.done.len() > 10 {
            out.push(format!("- 외 {}개", self.done.len() - 10));
        }
        if !self.news.is_empty() {
            out.extend([String::new(), format!("소식: {}", self.news_line(5))]);
        }
        let w = &self.wait;
        if w.count() > 0 || w.open > 0 {
            out.extend([String::new(), "기다리는 것".into()]);
            for (name, list) in w.lists().iter().filter(|(_, l)| !l.is_empty()) {
                let more = if list.len() > 3 { " 외" } else { "" };
                out.push(format!("- {name} {}개: {}{more}", list.len(), list[..list.len().min(3)].join(", ")));
            }
            if w.agents > 0 {
                out.push(format!("- 에이전트가 답을 기다리는 물음 {}개", w.agents));
            }
            if w.open > 0 {
                out.push(format!("- 아직 하는 중이거나 차례를 기다리는 일 {}개", w.open));
            }
        }
        let left = |l: &Left| format!("{} {}", l.name, l.pct.map_or("아직 모름".into(), |p| format!("{p}%")));
        out.extend([String::new(), "남은 한도".into(), format!("- {}, {}", left(&self.left[0]), left(&self.left[1]))]);
        if !self.shares.is_empty() {
            out.push(format!("- 오늘 한 몫: {}", self.share_line()));
        }
        if !self.ahead.is_empty() {
            out.extend([String::new(), "내일까지 예약".into()]);
            out.extend(self.ahead.iter().take(8).map(|a| format!("- {} {}{}", a.when, if a.remind { "알림 " } else { "" }, a.text)));
        }
        out.join("\n")
    }

    /// "학교 44, Claude Code 21 외 3곳"
    pub fn news_line(&self, top: usize) -> String {
        let named: Vec<String> = self.news.iter().take(top).map(|(k, n)| format!("{k} {n}")).collect();
        let more = self.news.len().saturating_sub(top);
        named.join(", ") + &if more > 0 { format!(" 외 {more}곳") } else { String::new() }
    }

    pub fn share_line(&self) -> String {
        self.shares.iter().take(4).map(|(k, n)| format!("{k} {n}번")).collect::<Vec<_>>().join(", ")
    }

    /// plop 이 글 대신 그리는 카드.
    pub fn card(&self) -> Value {
        let stat = |label: &str, n: i64| json!({"label": label, "value": n.to_string()});
        let last = &self.done[self.done.len().saturating_sub(3)..];
        json!({
            "v": 1, "title": self.title, "sub": "하루 정리",
            "stats": [stat("끝난 일", self.done.len() as i64), stat("기다림", self.wait.count()), stat("내일 예약", self.ahead.len() as i64)],
            "rows": last.iter().map(|d| json!({"time": d.at, "title": d.title})).collect::<Vec<_>>(),
            "open": {"label": "자세히", "path": format!("/daily/{}", self.day())},
        })
    }

    pub fn json(&self) -> Value {
        let left = |l: &Left| l.pct.map(|p| 100 - p);
        let w = &self.wait;
        json!({
            "day": self.day(), "title": self.title, "made": self.made,
            "done": self.done.iter().map(|d| json!({"at": d.at, "title": d.title, "summary": d.summary, "id": d.id})).collect::<Vec<_>>(),
            "wait": {"asks": w.asks, "mine": w.mine, "failed": w.failed, "agents": w.agents, "open": w.open}, "n_wait": w.count(),
            "usage": {"five": left(&self.left[0]), "week": left(&self.left[1]), "engines": self.shares.iter().map(|(k, n)| json!({"name": k, "runs": n})).collect::<Vec<_>>()},
            "ahead": self.ahead.iter().map(|a| json!({"when": a.when, "text": a.text, "remind": a.remind})).collect::<Vec<_>>(),
            "news": self.news, "brief": self.brief, "empty": self.empty(),
        })
    }
}

fn engine(name: &str) -> String {
    engines::get(name).map_or(name.into(), |e| e.label())
}

fn done(s: &Store, from: f64, to: f64) -> Vec<Done> {
    let short = |r: &Row, k: &str, n| cut(&one_line(r.s(k)), n);
    s.q("SELECT job_id, title, summary, at FROM done WHERE at>=? AND at<? ORDER BY at", (from, to))
        .iter()
        .map(|r| Done { at: hm(r.f("at")), title: short(r, "title", 60), summary: short(r, "summary", 140), id: r.oi("job_id") })
        .collect()
}

fn ahead(s: &Store, now: f64, to: f64) -> Vec<Ahead> {
    let soon = |b: &row::Booked| b.next.filter(|t| b.status == "on" && b.kind != row::DAILY && *t > now && *t < to);
    row::live(s)
        .iter()
        .filter_map(|b| soon(b).map(|t| Ahead { when: when::say::time(t, now), text: cut(&one_line(&b.text), 60), remind: b.kind == row::REMIND }))
        .collect()
}

/// 그날 소식 칸에 든 글 수. 답을 기다리는 것과 조용한 보고는 소식이 아니다.
fn news(s: &Store, from: f64, to: f64, agents: &[Value]) -> Vec<(String, i64)> {
    let label = |id: &str| agents.iter().find(|a| a["id"] == id).map_or(id.to_string(), |a| st(&a["label"]).to_string());
    s.q(
        "SELECT agent, COUNT(*) n FROM msgs WHERE dir='in' AND at>=? AND at<? AND quiet=0 AND IFNULL(level,0)!=5 AND kind NOT IN ('ask','reply')
         AND IFNULL(status,'') NOT IN ('waiting','settled') AND IFNULL(nid,'') NOT LIKE 'brief-%' GROUP BY agent ORDER BY n DESC, agent",
        (from, to),
    )
    .iter()
    .map(|r| (label(r.s("agent")), r.i("n")))
    .collect()
}
