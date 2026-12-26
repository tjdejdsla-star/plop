//! 이어 하기(server/talkctx.py). 같은 대화를 잇는 동안에는 AI 가 앞에서 받은 것을 기억하므로, 아직 보내지 않은 것과 달라진 것만 보낸다.
use crate::prelude::*;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

/// 이 시간 안에 이어 말하면 같은 대화다.
pub(super) const KEEP: f64 = 30.0 * 60.0;
/// 이 시간 안에 이어진 말은 방금 답한 AI 가 받는다. 찾아 둔 것과 말투가 이어진다.
const STAY: f64 = 10.0 * 60.0;
/// 처음보다 이만큼 불어나거나 이만큼 오갔으면 새 대화로 연다(길수록 느리고 한도를 많이 쓴다).
const GROW: i64 = 24_000;
const TURNS: i64 = 24;
const SEEN: usize = 600;
/// 앞서 나눈 말은 이보다 오래되면 건네지 않는다.
const RECENT: f64 = 3.0 * 86400.0;

const WHOLE: &str = "[지금 plop 현황 - 앞 대화 내용과 다르면 이것이 맞다]";
const CHANGED: &str = "[plop 현황에서 달라진 것 - 나머지는 앞에서 받은 현황 그대로다]";
const SAID: &str = "[앞서 나눈 대화 - 오래된 것부터. 이번 말이 여기에 이어질 때만 쓴다]";
const MISSED: &str = "[그 사이 다른 자리에서 나눈 대화 - 오래된 것부터]";
/// 지시문의 {status} 자리에 들어갈 말. 지시문을 늘 같은 글로 두면 이어 하는 대화에 다시 보내지 않아도 된다.
pub(super) const STATUS_AT: &str = "받은 말 바로 앞의 [지금 plop 현황]";

/// AI 하나와 하는 대화(한 판).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Session {
    pub engine: String,
    sid: Option<String>,
    at: f64,
    turns: i64,
    ctx: i64,
    ctx0: i64,
    /// 이미 보낸 줄의 지문
    seen: Vec<String>,
    status: Option<Vec<String>>,
    jobs: Vec<String>,
    /// 이 대화에 건넨 기억의 번호. 그 가운데 잊은 것이 생기면 새 대화로 연다
    pub me: Vec<i64>,
    /// 이 판이 마지막으로 본 답의 번호. 그 뒤에 다른 AI 와 나눈 말만 건넨다
    pub last: Option<i64>,
}

/// 한 자리의 대화에 대해 기억하는 것(kv talk_session…). 찾아볼 말처럼 다른 AI 가 한 번 답하고 돌아와도 AI 마다 하던 판을 잇는다.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Desk {
    /// 마지막에 답한 AI 의 판
    #[serde(flatten)]
    now: Session,
    /// 그 앞에 답하던 AI 들의 판
    rest: Vec<Session>,
    /// 이 대화에서 사람이 고른 AI
    chosen: Option<String>,
}

pub(super) fn mark(text: &str) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    head(&sha256_hex(flat.as_bytes()), 8)
}

/// 자리마다 대화를 따로 잇는다. 다른 일 이야기가 섞이면 엉뚱하게 알아듣고 문맥도 커진다.
pub(super) fn key(here: &Value) -> String {
    match () {
        _ if here["many"].is_string() => format!("talk_session:many:{}", st(&here["many"])),
        _ if here["thread"].is_i64() => format!("talk_session:thread:{}", here["thread"]),
        _ if here["job"].is_i64() => format!("talk_session:job:{}", here["job"]),
        _ if here["room"].is_string() => format!("talk_session:room:{}", st(&here["room"]).split_whitespace().collect::<String>().to_lowercase()),
        _ => "talk_session".into(),
    }
}

impl Desk {
    pub fn load(s: &Store, key: &str) -> Desk {
        serde_json::from_value(s.get(key)).unwrap_or_default()
    }

    fn save(self, s: &Store, key: &str) {
        s.set(key, serde_json::to_value(self).unwrap_or_default());
    }

    /// 사람이 고른 AI. 고르지 않았거나 그 뒤로 오래 쉬었으면 None.
    pub fn chosen(&self) -> Option<&str> {
        self.chosen.as_deref().filter(|_| now() - self.now.at < KEEP)
    }

    /// 이 대화에서 방금 답한 AI. 없거나 그 뒤로 쉬었으면 빈 글.
    pub fn lately(&self) -> &str {
        let on = self.now.sid.is_some() && now() - self.now.at < STAY;
        if on {
            &self.now.engine
        } else {
            ""
        }
    }

    /// 이 대화의 바로 앞 답. 오래됐으면 None.
    pub fn last(&self) -> Option<i64> {
        self.now.last.filter(|_| now() - self.now.at < KEEP)
    }

    /// 이 AI 와 이어 갈 판. 오래됐거나 다 찼으면 None(새 판).
    pub fn resume(&self, engine: &str) -> Option<(Session, String)> {
        let mine = std::iter::once(&self.now).chain(&self.rest).find(|x| x.engine == engine)?;
        Some((mine.clone(), mine.resume()?))
    }

    /// 다른 AI 와 하던, 아직 이을 수 있는 판들.
    fn others(self, engine: &str) -> Vec<Session> {
        std::iter::once(self.now).chain(self.rest).filter(|x| x.engine != engine && x.sid.is_some() && now() - x.at < KEEP).collect()
    }

    /// 답한 판을 맨 앞에 둔다. 답하는 동안 다른 AI 가 답했을 수 있어 다시 읽고 적는다.
    pub fn put(s: &Store, key: &str, mine: Session, chosen: Option<String>) {
        let rest = Desk::load(s, key).others(&mine.engine);
        Desk { now: mine, rest, chosen }.save(s, key);
    }

    /// 이 AI 와 하던 판만 놓는다(이어 갈 대화가 사라졌다).
    pub fn drop(s: &Store, key: &str, engine: &str, chosen: Option<String>) {
        let mut rest = Desk::load(s, key).others(engine);
        let first = if rest.is_empty() { Session { at: now(), ..Default::default() } } else { rest.remove(0) };
        Desk { now: first, rest, chosen }.save(s, key);
    }
}

impl Session {
    pub fn new(engine: &str) -> Session {
        Session { engine: engine.into(), ..Default::default() }
    }

    /// 이어 갈 대화 번호. 오래됐거나 다 찼으면 None(새 대화).
    fn resume(&self) -> Option<String> {
        let full = self.turns >= TURNS || (self.ctx0 > 0 && self.ctx - self.ctx0 >= GROW);
        self.sid.clone().filter(|_| now() - self.at < KEEP && !full)
    }

    /// 답이 온 뒤의 기록. reply 는 방금 한 답의 번호.
    pub fn end(&mut self, sid: String, usage: &Value, calls: i64, reply: i64) {
        self.sid = Some(sid);
        self.last = Some(reply);
        self.at = now();
        self.turns += 1;
        let from = self.seen.len().saturating_sub(SEEN);
        self.seen.drain(..from);
        let read: i64 = ["input_tokens", "cache_read", "cache_write"].iter().map(|k| int(&usage[*k])).sum();
        self.ctx = if int(&usage["ctx"]) > 0 { int(&usage["ctx"]) } else { read / calls.max(1) };
        if self.ctx0 == 0 {
            self.ctx0 = self.ctx;
        }
    }

    /// 아직 보내지 않은 줄만 남긴다. 남은 줄이 있으면 그 덩이의 제목도 함께 둔다.
    pub fn unsent(&mut self, text: &str) -> String {
        let mut out: Vec<String> = vec![];
        for (title, lines) in blocks(text) {
            let mut keep: Vec<&str> = vec![];
            for l in lines.iter().filter(|l| !l.trim().is_empty()) {
                let m = mark(l);
                if !self.seen.contains(&m) {
                    self.seen.push(m);
                    keep.push(l);
                }
            }
            if !keep.is_empty() {
                out.push(title.into_iter().chain(keep).collect::<Vec<_>>().join("\n"));
            }
        }
        out.join("\n\n")
    }

    /// 방금 오간 말은 이 대화에 이미 있다. 스레드의 앞선 흐름으로 다시 보내지 않게 적어 둔다.
    pub fn said(&mut self, q: &str, ans: &str) {
        for (who, t) in [("사용자", q), ("plop", ans)] {
            self.seen.push(mark(&format!("{who}: {}", head(&one_line(t), 260))));
        }
    }

    /// 처음에는 현황 전체, 그다음부터는 앞 차례와 달라진 줄만.
    pub fn status(&mut self, text: &str) -> String {
        static JOB: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"^- (?:하는 중|차례를 기다림|사용자 답을 기다림|멈춤|확인 기다리는 카드): (.+?)(?: \[| / |$)").unwrap());
        let rows: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
        let old = self.status.replace(rows.iter().map(|l| mark(l)).collect());
        let jobs = rows.iter().filter_map(|l| JOB.captures(l)).map(|c| head(&c[1], 60)).collect();
        let before = std::mem::replace(&mut self.jobs, jobs);
        let whole = format!("{WHOLE}\n{}\n\n", text.trim());
        let Some(old) = old else { return whole };
        let clock = rows.iter().find(|l| l.starts_with("- 지금 시각")).copied().unwrap_or("");
        let changed: Vec<&str> = rows.iter().filter(|l| !old.contains(&mark(l)) && !l.starts_with("- 지금 시각")).copied().collect();
        let gone: Vec<String> = before.into_iter().filter(|j| !text.contains(j.as_str())).collect();
        if changed.is_empty() && gone.is_empty() {
            return format!("[plop 현황은 앞과 같다] {}\n\n", clock.trim_start_matches("- "));
        }
        if changed.len() > 6.max(rows.len() / 2) {
            return whole;
        }
        let gone = (!gone.is_empty()).then(|| format!("- 이제 목록에 없는 것: {}", gone.join(", ")));
        let lines: Vec<String> = changed.into_iter().map(String::from).chain(gone).chain([clock.to_string()]).collect();
        format!("{CHANGED}\n{}\n\n", lines.join("\n"))
    }
}

/// [제목] 줄마다 한 덩이.
fn blocks(text: &str) -> Vec<(Option<&str>, Vec<&str>)> {
    static HEAD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*\[[^\]\n]{2,120}\]\s*$").unwrap());
    let mut out: Vec<(Option<&str>, Vec<&str>)> = vec![(None, vec![])];
    for line in text.lines() {
        if HEAD.is_match(line) {
            out.push((Some(line.trim()), vec![]));
        } else if let Some(last) = out.last_mut() {
            last.1.push(line);
        }
    }
    out
}

/// 새 대화로 열 때 함께 건네는, 이번 말 바로 앞까지 나눈 말. 가까운 말일수록 길게("그거", "1번"은 대개 바로 앞을 가리킨다).
/// after 는 이어 하는 판이 마지막으로 본 답의 번호: 그 뒤에 오간 말만 건넨다(대개 없다).
pub(super) fn recent(s: &Store, me: i64, after: Option<i64>) -> String {
    const LINES: usize = 10;
    const TOTAL: usize = 3600;
    let t = now();
    let since = (t - RECENT).max(num(&s.get("talk_new_at")));
    let rows = s.q(
        "SELECT id,role,text,at,att FROM talk WHERE id<? AND id>? AND at>=? AND text!='' AND done=1 AND failed=0 ORDER BY id DESC LIMIT ?",
        (me, after.unwrap_or(0), since, LINES as i64 * 3),
    );
    let (mut lines, mut left, mut first) = (vec![], TOTAL, true);
    for r in rows {
        let mine = r.s("role") == "me";
        let inside = crate::threads::of(s, "talk", r.i("id")).is_some();
        if inside && t - r.f("at") > 3600.0 {
            continue; // 다른 스레드의 지난 이야기
        }
        let room = match (first, mine) {
            (true, true) => 300,
            (true, false) => 1400,
            (false, true) => 260,
            (false, false) => 380,
        };
        first &= mine;
        let att = r.os("att").map(|a| format!(" ({a})")).unwrap_or_default();
        let place = if inside { "(다른 스레드 안에서)" } else { "" };
        let line = format!("{}{}{place}: {}{att}", ago(r.f("at"), t), if mine { "사용자" } else { "plop" }, squeeze(r.s("text"), room));
        let n = line.chars().count();
        if n > left || lines.len() >= LINES {
            break;
        }
        left -= n;
        lines.push(line);
    }
    if lines.is_empty() {
        return String::new();
    }
    lines.reverse();
    format!("{}\n{}\n\n", if after.is_some() { MISSED } else { SAID }, lines.join("\n"))
}

fn ago(at: f64, t: f64) -> String {
    match () {
        _ if t - at < 3600.0 => String::new(),
        _ if day(at) == day(t) => fmt("(%H:%M) ", at),
        _ if day(at) == day(t - 86400.0) => fmt("(어제 %H:%M) ", at),
        _ => fmt("(%m-%d %H:%M) ", at),
    }
}

/// 긴 글은 앞 3분의 2와 뒤 3분의 1만 남긴다.
fn squeeze(text: &str, n: usize) -> String {
    let t = text.lines().map(|l| l.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n");
    let len = t.chars().count();
    if len <= n {
        return t;
    }
    let tail: String = t.chars().skip(len - n / 3).collect();
    format!("{} … {}", head(&t, n * 2 / 3).trim_end(), tail.trim_start())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_changed_is_sent_again() {
        let mut a = Session::new("claude");
        let first = a.status("- 하는 중: 표지 [작업]\n- 지금 시각: 10:00");
        assert!(first.starts_with(WHOLE));
        assert_eq!(a.status("- 하는 중: 표지 [작업]\n- 지금 시각: 10:01"), "[plop 현황은 앞과 같다] 지금 시각: 10:01\n\n");
        let next = a.status("- 끝냄 오늘 10:02: 목차\n- 지금 시각: 10:02");
        assert!(next.starts_with(CHANGED) && next.contains("이제 목록에 없는 것: 표지"), "{next}");
        assert_eq!(a.unsent("[제목]\n- 하나\n- 둘"), "[제목]\n- 하나\n- 둘");
        assert_eq!(a.unsent("[제목]\n- 하나\n- 셋"), "[제목]\n- 셋");
    }

    #[test]
    fn a_long_or_old_talk_starts_over() {
        let mut a = Session::new("claude");
        a.end("s1".into(), &json!({"ctx": 5000}), 1, 2);
        assert_eq!(a.resume().as_deref(), Some("s1"));
        a.end("s1".into(), &json!({"ctx": 5000 + GROW}), 1, 4);
        assert_eq!(a.resume(), None);
    }

    #[test]
    fn each_ai_keeps_its_own_talk() {
        let room = crate::result::files::tests::room();
        let (s, key) = (&room.app().store, "talk_session");
        let said = |who: &str, sid: &str, reply| {
            let mut a = Desk::load(s, key).resume(who).map_or_else(|| Session::new(who), |x| x.0);
            a.end(sid.into(), &json!({"ctx": 5000}), 1, reply);
            Desk::put(s, key, a, None);
        };
        said("claude", "c", 2);
        said("gemini", "g", 4);
        said("claude", "c", 6);
        let desk = Desk::load(s, key);
        let (gemini, sid) = desk.resume("gemini").unwrap();
        assert!((sid.as_str(), gemini.last, gemini.turns) == ("g", Some(4), 1));
        assert_eq!(desk.resume("claude").unwrap().0.turns, 2);
        Desk::drop(s, key, "claude", None);
        let desk = Desk::load(s, key);
        assert!(desk.resume("claude").is_none() && desk.resume("gemini").is_some());
    }

    #[test]
    fn long_words_keep_both_ends() {
        assert_eq!(squeeze("가나다", 5), "가나다");
        assert_eq!(squeeze("가나다라마바사아자차", 6), "가나다라 … 자차");
    }
}
