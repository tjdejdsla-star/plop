//! 일 하나의 완주 기록(표 finish_log)과 그 기록으로 만든 표. 한 줄씩 더하기만 한다: 어디서 꺼지거나 멈춰도 다시 읽어 그 자리에서 잇는다.
use super::snap::Snap;
use super::table::{Claim, Crit, Do, Table};
use crate::app::A;
use crate::store::Store;
use crate::util::*;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::{Arc, Weak};

/// 기준마다 마지막으로 본 것.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Seen {
    /// pass, fail, unsure, wrong(기준이 틀림), odd(두 AI 의 판정이 갈림)
    pub r: String,
    pub how: String,
    /// 본 AI 들의 이름
    pub who: Vec<String>,
    /// 확인하며 찍은 사진의 길
    pub shot: String,
}

/// 두 AI 의 판정이 갈린 기준: 안 된다고 한 까닭과 통과라고 한 대화들.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Odd {
    pub how: String,
    pub ok: Vec<String>,
}

/// 담아 둔 판 하나.
#[derive(Clone, Debug, Default)]
pub struct Made {
    pub snap: Snap,
    pub said: String,
    /// 사람에게 전하는 글이라고 표시했나
    pub told: bool,
}

pub struct Look {
    pub ver: i64,
    pub who: Vec<String>,
}

/// 화면과 글에 쓸 기준 한 줄.
pub struct Line<'a> {
    pub no: usize,
    pub key: &'a str,
    pub text: &'a str,
    pub crit: &'a Crit,
}

pub struct Book {
    pub jid: i64,
    pub t: Table,
    /// 마지막 줄의 번호와 꼴
    pub n: i64,
    pub last: String,
    brief: String,
    pub text: BTreeMap<String, String>,
    pub why: BTreeMap<String, Seen>,
    pub odd: BTreeMap<String, Odd>,
    pub made: BTreeMap<i64, Made>,
    /// 지금 파일들이 있는 판. 고치는 동안의 파일은 어느 판도 아니다
    pub disk: Option<i64>,
    /// 고치면 나아질 것
    pub better: Vec<String>,
    /// 고칠 때마다 한 것의 첫 문장
    pub tries: Vec<String>,
    pub looks: Vec<Look>,
    /// 하는 단계의 덧붙인 것
    pub arg: Value,
    /// 만드는 대화의 이름과, 노력을 올린 대화인가
    pub maker: String,
    pub up: bool,
    /// 마지막으로 들은 말 [차례, 글]
    pub heard: Value,
    /// 말씀하신 끝낼 때
    pub until: Option<f64>,
    pub last_words: String,
    /// 고치기 전에 파일을 되돌렸나
    pub undone: bool,
    /// 고치면서 다듬기도 맡겼나
    pub also: bool,
    /// 이어서 하기를 눌러, 대화에 남겨 두던 몫도 쓴다
    pub pushed: bool,
    /// 오래 걸린다고 알렸나
    pub long: bool,
    /// 하신 말씀인 기준
    pub words: BTreeSet<String>,
    /// 마지막으로 말씀하신 때
    pub since: f64,
}

fn read<T: for<'a> Deserialize<'a>>(v: &Value) -> Option<T> {
    serde_json::from_value(v.clone()).ok()
}

fn words(v: &Value) -> impl Iterator<Item = &str> {
    v.as_array().into_iter().flatten().filter_map(Value::as_str)
}

impl Book {
    fn open(s: &Store, jid: i64) -> Book {
        let mut b = Book {
            jid,
            t: Table::new(),
            n: 0,
            last: String::new(),
            brief: String::new(),
            text: BTreeMap::new(),
            why: BTreeMap::new(),
            odd: BTreeMap::new(),
            made: BTreeMap::new(),
            disk: None,
            better: vec![],
            tries: vec![],
            looks: vec![],
            arg: Value::Null,
            maker: String::new(),
            up: false,
            heard: Value::Null,
            until: None,
            last_words: String::new(),
            undone: false,
            also: false,
            pushed: false,
            long: false,
            words: BTreeSet::from(["0".to_string()]),
            since: 0.0,
        };
        for r in s.q("SELECT n, at, data FROM finish_log WHERE job_id=? ORDER BY n", [jid]) {
            b.take(r.i("n"), r.f("at"), &parse(r.s("data")));
        }
        b
    }

    fn take(&mut self, n: i64, at: f64, e: &Value) {
        let (t, step) = (st(&e["t"]), self.t.step.as_ref().map(|s| s.job));
        (self.n, self.last) = (n, t.into());
        if ["done", "fault"].contains(&t) && !self.t.waits_for(e) {
            return; // 멈춘 뒤에 늦게 온 답
        }
        let had: BTreeSet<String> = self.t.crits.keys().cloned().collect();
        self.t.apply(e);
        for (k, x) in e["text"].as_object().into_iter().flatten() {
            if self.t.crits.contains_key(k) && (t == "say" || !had.contains(k)) {
                self.text.insert(k.clone(), st(x).into());
            }
        }
        if let Some(until) = e["until"].as_f64().filter(|_| ["more", "done"].contains(&t)) {
            self.until = Some(until);
        }
        if ["plan", "say"].contains(&t) && !truthy(&e["ok"]) {
            (self.since, self.long) = (at, false);
        }
        self.mark(t, e);
        if e["snap"].is_object() {
            let ver = int(&e["ver"]);
            self.made.insert(ver, Made { snap: read(&e["snap"]).unwrap_or_default(), said: st(&e["said"]).into(), told: e["told"] == true });
            self.disk = Some(ver);
        }
        if let Some(step) = step.filter(|_| t == "done") {
            self.came(step, e);
        }
        if !st(&e["final"]).is_empty() && ["done", "final"].contains(&t) {
            self.last_words = st(&e["final"]).into();
        }
    }

    fn mark(&mut self, t: &str, e: &Value) {
        match t {
            "say" if truthy(&e["ok"]) => {
                for k in words(&e["ok"]) {
                    self.why.insert(k.into(), Seen { r: "pass".into(), how: "직접 보고 좋다고 하셨어요".into(), ..Seen::default() });
                }
            }
            "say" => {
                if truthy(&e["heard"]) {
                    self.heard = e["heard"].clone();
                }
                self.last_words.clear();
                self.better.clear();
                for k in e["add"].as_array().into_iter().flatten().map(|p| st(&p[0])) {
                    self.words.insert(k.into());
                    self.why.remove(k);
                }
            }
            "open" => self.last_words.clear(),
            "long" => self.long = true,
            "go" => self.pushed |= e["by"] == "user",
            "begin" => {
                (self.arg, self.also) = (e["arg"].clone(), truthy(&e["notes"]));
                if Do::of(st(&e["do"])).is_some_and(Do::works) {
                    (self.disk, self.undone) = (None, truthy(&e["undone"]));
                    if e["who"] != self.maker.as_str() {
                        (self.up, self.maker) = (truthy(&e["up"]), st(&e["who"]).into());
                    }
                }
            }
            "put" => self.disk = e["ver"].as_i64(),
            _ => {}
        }
    }

    fn came(&mut self, step: Do, e: &Value) {
        match step {
            Do::Look => {
                self.why.extend(read::<BTreeMap<String, Seen>>(&e["why"]).unwrap_or_default());
                self.odd = read(&e["odd"]).unwrap_or_default();
                if truthy(&e["better"]) {
                    self.better = read(&e["better"]).unwrap_or_default();
                }
                self.looks.push(Look { ver: self.t.ver, who: read(&e["who"]).unwrap_or_default() });
            }
            Do::Fix => self.tries.push(st(&e["did"]).into()),
            _ => {}
        }
    }

    /// 기준들. 1번은 늘 하신 말씀이다. 다른 AI 가 덧붙였다가 말씀과 어긋나 뺀 기준은 없다.
    pub fn rows(&self) -> Vec<Line<'_>> {
        let gone = |k: &str| !self.words.contains(k) && self.why.get(k).is_some_and(|w| w.r == "wrong");
        let mut keys: Vec<(&String, &Crit)> = self.t.crits.iter().filter(|(k, _)| !gone(k)).collect();
        keys.sort_by_key(|(k, _)| k.parse::<i64>().unwrap_or(i64::MAX));
        keys.into_iter().enumerate().map(|(i, (key, crit))| Line { no: i + 1, key, text: self.text.get(key).map_or("", |t| t), crit }).collect()
    }

    /// (통과한 기준의 수, 모두 몇 개)
    pub fn tally(&self) -> (usize, usize) {
        let rows = self.rows();
        (rows.iter().filter(|r| r.crit.claim == Some(Claim::Pass)).count(), rows.len())
    }

    pub fn new_key(&self, more: usize) -> String {
        let last = self.t.crits.keys().filter_map(|k| k.parse::<usize>().ok()).max().unwrap_or(0);
        (last + 1 + more).to_string()
    }

    /// 화면과 AI 에게 보일 번호 → 기준.
    pub fn numbers(&self) -> BTreeMap<usize, String> {
        self.rows().iter().map(|r| (r.no, r.key.to_string())).collect()
    }

    pub fn no(&self, key: &str) -> usize {
        self.rows().iter().find(|r| r.key == key).map_or(0, |r| r.no)
    }

    /// 아직 해 본 적 없는, 새로 하신 말씀뿐인가. 그러면 고칠 것이 아니라 할 것이다.
    pub fn unheard<S: AsRef<str>>(&self, keys: &[S]) -> bool {
        keys.iter().all(|k| !self.why.contains_key(k.as_ref()))
    }

    /// 사용자가 직접 봐야 아는 기준.
    pub fn yours(&self) -> Vec<String> {
        self.rows().iter().filter(|r| r.crit.claim == Some(Claim::Human)).map(|r| r.key.to_string()).collect()
    }

    /// 지금 고치고 있는 기준.
    pub fn fixing(&self) -> Vec<&str> {
        words(&self.arg[0]).collect()
    }

    /// 지금 판에 담아 둔 것.
    pub fn now(&self) -> Option<&Made> {
        self.made.get(&self.t.ver)
    }

    /// 목록에 보일 한 줄.
    fn glance(&self) -> String {
        let (ok, all) = self.tally();
        let step = self.t.step.as_ref().map(|s| s.job);
        let new = step == Some(Do::Fix) && self.unheard(&self.fixing());
        let doing = if new { "words" } else { step.map_or("", Do::name) };
        json!({"ok": ok, "all": all, "round": self.t.rounds, "do": doing, "end": self.t.end.as_deref().unwrap_or("")}).to_string()
    }
}

/// 일마다의 기록. 일꾼과 화면이 하나를 함께 본다.
pub type Shared = Arc<Mutex<Book>>;

#[derive(Default)]
struct Books(Mutex<HashMap<i64, Weak<Mutex<Book>>>>);

/// 자물쇠는 늘 저장소, 기록의 차례로 잡는다.
pub fn book(app: &A, jid: i64) -> Shared {
    let _g = app.store.lock();
    let books = app.of::<Books>();
    let mut books = books.0.lock();
    if let Some(b) = books.get(&jid).and_then(Weak::upgrade) {
        return b;
    }
    let b = Arc::new(Mutex::new(Book::open(&app.store, jid)));
    books.retain(|_, b| b.strong_count() > 0);
    books.insert(jid, Arc::downgrade(&b));
    b
}

/// 완주로 한 적이 있는 일의 기록. 없으면 None.
pub fn kept(app: &A, jid: i64) -> Option<Shared> {
    app.store.one("SELECT 1 FROM finish_log WHERE job_id=? LIMIT 1", [jid]).map(|_| book(app, jid))
}

/// 지금 도는 일의 기록.
pub fn open_now(app: &A, jid: i64) -> Option<Shared> {
    app.of::<Books>().0.lock().get(&jid).and_then(Weak::upgrade)
}

/// 줄을 먼저 적고 표에 더한다.
pub fn add(app: &A, b: &Shared, e: &Value) {
    let s = &app.store;
    let _g = s.lock();
    let (jid, told) = {
        let mut b = b.lock();
        let (n, at) = (b.n + 1, now());
        s.x("INSERT INTO finish_log(job_id,n,at,data) VALUES(?,?,?,?)", (b.jid, n, at, e.to_string()));
        b.take(n, at, e);
        let brief = b.glance();
        let new = brief != b.brief;
        b.brief.clone_from(&brief);
        (b.jid, new.then_some(brief))
    };
    if let Some(brief) = told {
        s.update_job(jid, json!({"finish": brief}));
    }
}
