//! 알림 화면의 읽음 표시(server/notifseen.py). 폰과 PC 가 함께 쓴다. 한 곳에서 읽으면 어디서나 읽은 것이다.
//!
//! at 이 시각까지 온 것은 읽음, asks 는 시각이 없는 물음 가운데 읽은 번호, unread 는 일부러 안 읽음으로 둔 것,
//! opened 는 하나씩 연 것과 그때의 시각. 여러 기기가 보내도 뒤로 가지 않게 큰 쪽과 합친 것을 남긴다.
use crate::prelude::*;
use parking_lot::Mutex;
use std::collections::BTreeSet;
use std::sync::LazyLock;

pub const PIECE: Piece = Piece { name: "notifseen", routes, state, ..Piece::NONE };

const KEY: &str = "notif_seen";
const KEEP: usize = 300;
const KEEP_UNREAD: usize = 100;
const STAMP: &str = "%Y-%m-%d %H:%M:%S";
static AT: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"^\d{4}-\d\d-\d\d \d\d:\d\d(:\d\d)?$").expect("고정된 꼴"));
static NAME: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"^[a-z]{1,12}:[A-Za-z0-9_.-]{1,40}$").expect("고정된 꼴"));

/// 읽고 고쳐 쓰는 사이에 다른 기기의 것이 끼지 않게.
#[derive(Default)]
struct Writing(Mutex<()>);

#[derive(Clone, Default, PartialEq)]
struct Seen {
    at: Option<String>,
    asks: BTreeSet<i64>,
    unread: Vec<String>,
    opened: Map<String, Value>,
}

impl Seen {
    fn load(s: &Store) -> Seen {
        let v = s.get(KEY);
        let list = |k: &str| v[k].as_array().cloned().unwrap_or_default();
        Seen {
            at: v["at"].as_str().map(String::from),
            asks: list("asks").iter().filter_map(number).collect(),
            unread: list("unread").iter().map(st).filter(|k| NAME.is_match(k)).map(String::from).collect(),
            opened: v["opened"].as_object().cloned().unwrap_or_default(),
        }
    }

    fn json(&self) -> Value {
        let mut v = json!({"at": self.at, "asks": self.asks, "unread": self.unread});
        if !self.opened.is_empty() {
            v["opened"] = Value::Object(self.opened.clone());
        }
        v
    }

    fn save(&self, s: &Store) {
        s.set(KEY, self.json());
        s.changed();
    }

    /// 앞선 기기 시계가 미래를 보내면 새 알림이 모두 읽음이 되므로 지금보다 5분 뒤까지만 받는다.
    fn read_until(&mut self, at: &str, limit: &str) {
        let at = whole(at);
        let at = if at.as_str() > limit { limit.to_string() } else { at };
        let was = self.at.take().filter(|w| w.as_str() <= limit);
        self.at = Some(was.map_or(at.clone(), |w| w.max(at)));
    }

    fn open(&mut self, opened: &Map<String, Value>) {
        for (k, at) in opened {
            let at = whole(st(at));
            if st(self.opened.get(k).unwrap_or(&Value::Null)) < at.as_str() {
                self.opened.insert(k.clone(), at.into());
            }
        }
        // 모두 읽음보다 앞의 것은 따로 적어 둘 까닭이 없다
        let edge = self.at.clone().unwrap_or_default();
        self.opened.retain(|_, at| st(at) > edge.as_str());
        if self.opened.len() > KEEP {
            let mut all: Vec<(String, Value)> = std::mem::take(&mut self.opened).into_iter().collect();
            all.sort_by(|a, b| st(&a.1).cmp(st(&b.1)));
            self.opened = all.split_off(all.len() - KEEP).into_iter().collect();
        }
    }
}

fn number(v: &Value) -> Option<i64> {
    v.as_i64().or_else(|| v.as_str().filter(|s| s.bytes().all(|b| b.is_ascii_digit())).and_then(|s| s.parse().ok()))
}

fn whole(at: &str) -> String {
    let at = at.trim();
    if at.len() == 16 {
        format!("{at}:00")
    } else {
        at.to_string()
    }
}

fn state(app: &A, out: &mut Map<String, Value>) {
    out.insert(KEY.into(), Seen::load(&app.store).json());
}

fn routes(r: &mut Router) {
    r.get("/notif/seen", |app, _| Ok(Seen::load(&app.store).json().into()));
    r.post("/notif/seen", r_seen);
    r.post("/notif/unseen", r_unseen);
}

fn answer(seen: &Seen, more: Value) -> Res {
    let mut v = seen.json();
    for (k, x) in more.as_object().into_iter().flatten() {
        v[k] = x.clone();
    }
    v["ok"] = true.into();
    Ok(v.into())
}

fn r_seen(app: &A, rq: &Rq) -> Res {
    let b = rq.json()?;
    let list = |k: &str, why: &str| match &b[k] {
        Value::Null => Ok(vec![]),
        Value::Array(a) => Ok(a.clone()),
        _ => bad(400, why),
    };
    let asks = list("asks", "asks 는 번호 목록이어야 해요.")?;
    let keys = list("keys", "keys 는 글 목록이어야 해요.")?;
    let opened = match &b["opened"] {
        Value::Null => Map::new(),
        Value::Object(m) if m.len() <= KEEP && m.iter().all(|(k, at)| NAME.is_match(k) && AT.is_match(st(at))) => m.clone(),
        _ => return bad(400, "opened에는 알림 번호와 읽은 항목의 시각이 필요해요."),
    };
    let at = match &b["at"] {
        Value::Null => None,
        Value::String(s) if AT.is_match(s.trim()) => Some(s.clone()),
        _ => return bad(400, "at 은 'YYYY-MM-DD HH:MM:SS' 형식이어야 해요."),
    };
    let writing = app.of::<Writing>();
    let _one = writing.0.lock();
    let was = Seen::load(&app.store);
    let mut next = was.clone();
    if let Some(at) = at {
        next.read_until(&at, &fmt(STAMP, now() + 300.0));
    }
    next.asks.extend(asks.iter().filter_map(number));
    while next.asks.len() > KEEP {
        next.asks.pop_first();
    }
    next.unread.retain(|k| !keys.iter().any(|x| x == k));
    next.open(&opened);
    if next != was {
        next.save(&app.store);
    }
    answer(&next, json!({"changed": next != was}))
}

/// 알림 하나를 다시 안 읽음으로. 끝난 일이면 그 스레드도 새 결과로 되돌린다.
fn r_unseen(app: &A, rq: &Rq) -> Res {
    let b = rq.json()?;
    let key = st(&b["key"]).trim().to_string();
    if !NAME.is_match(&key) {
        return bad(400, "key 는 'done:123' 같은 형식이어야 해요.");
    }
    let writing = app.of::<Writing>();
    let _one = writing.0.lock();
    let mut seen = Seen::load(&app.store);
    let moved = fresh_again(&app.store, &key).is_some();
    let new = !seen.unread.contains(&key);
    if new {
        seen.unread.push(key);
        let extra = seen.unread.len().saturating_sub(KEEP_UNREAD);
        seen.unread.drain(..extra);
        seen.save(&app.store);
    } else if moved {
        app.store.changed();
    }
    answer(&seen, json!({"changed": new || moved, "inbox": moved}))
}

/// "thread:N", "done:일", "job:일" 이면 그 스레드의 마지막 끝난 일을 아직 보지 않은 것으로 한다.
fn fresh_again(s: &Store, key: &str) -> Option<()> {
    let (kind, n) = key.split_once(':')?;
    let n: i64 = n.parse().ok()?;
    let of = |job: i64| crate::threads::of(s, "job", job);
    let thread = match kind {
        "thread" => n,
        // 나눠 돈 일이면 부모 일의 스레드
        "done" | "job" => of(n).or_else(|| s.one("SELECT parent FROM jobs WHERE id=?", [n])?.oi("parent").and_then(of))?,
        _ => return None,
    };
    let last =
        s.one("SELECT d.job_id FROM done d JOIN thread_items i ON i.kind='job' AND i.ref=d.job_id WHERE i.thread=? ORDER BY d.at DESC LIMIT 1", [thread])?;
    s.x("UPDATE done SET fresh=1 WHERE job_id=?", [last.i("job_id")]);
    s.try_x("UPDATE threads SET seen_at=NULL WHERE id=?", [thread]).ok(); // 본 때를 적는 칸은 thread 조각이 만든다
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reading_never_goes_back_and_never_reaches_the_future() {
        let mut s = Seen::default();
        s.read_until("2026-01-02 10:00", "2026-01-03 00:00:00");
        assert_eq!(s.at.as_deref(), Some("2026-01-02 10:00:00"));
        s.read_until("2026-01-01 10:00:00", "2026-01-03 00:00:00");
        assert_eq!(s.at.as_deref(), Some("2026-01-02 10:00:00"));
        s.read_until("2030-01-01 10:00:00", "2026-01-03 00:00:00");
        assert_eq!(s.at.as_deref(), Some("2026-01-03 00:00:00"));
        s.at = Some("2031-01-01 00:00:00".into()); // 이미 미래로 굳은 값도 풀린다
        s.read_until("2026-01-02 11:00:00", "2026-01-03 00:00:00");
        assert_eq!(s.at.as_deref(), Some("2026-01-02 11:00:00"));
    }

    #[test]
    fn single_reads_older_than_read_all_are_dropped() {
        let mut s = Seen { at: Some("2026-01-02 00:00:00".into()), ..Seen::default() };
        let m = json!({"done:1": "2026-01-01 09:00", "done:2": "2026-01-02 09:00"});
        s.open(m.as_object().unwrap());
        assert_eq!(Value::Object(s.opened), json!({"done:2": "2026-01-02 09:00:00"}));
    }

    #[test]
    fn what_was_saved_comes_back_the_same() {
        let store = crate::store::memory_store();
        let s = Seen { at: None, asks: [3, 1].into(), unread: vec!["done:7".into()], opened: Map::new() };
        s.save(&store);
        assert!(Seen::load(&store) == s);
        assert_eq!(s.json(), json!({"at": null, "asks": [1, 3], "unread": ["done:7"]}));
    }

    #[test]
    fn unread_again_brings_the_result_back() {
        let store = crate::store::memory_store();
        crate::threads::tables(&store);
        let job = store.add_job(crate::store::NewJob { title: "일".into(), ..Default::default() });
        let thread = crate::threads::open(&store, None, "표 찾기");
        crate::threads::attach(&store, "job", job, thread);
        assert_eq!(fresh_again(&store, &format!("done:{job}")), None); // 끝난 것이 없다
        store.x("INSERT INTO done(job_id,title,at,fresh) VALUES(?,'일',1.0,0)", [job]);
        assert_eq!(fresh_again(&store, &format!("thread:{thread}")), Some(()));
        assert_eq!(store.n("SELECT fresh FROM done", []), 1);
        assert_eq!(fresh_again(&store, "msg:3"), None);
    }
}
