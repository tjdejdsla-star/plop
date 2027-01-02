//! 스레드 여럿을 물음 몇 번으로 한꺼번에 읽은 자료(server/thread_read.py). 순서와 표시 뜻은 flow·card 가 정한다.
//!
//! 목록, 프로젝트 카드, 알림함, 작업실이 모두 `Page::read` 하나로 읽는다. 스레드가 수백 개여도 물음 수는 같다.
use crate::site::landed::KEY as LANDED;
use crate::store::{decode_job, Row, Store};
use crate::turn::{close::Closed, missed};
use crate::util::*;
use crate::work::hold;
use serde_json::Value;
use std::collections::{HashMap, HashSet};

/// 하고 있거나 기다리는 일
pub const ACTIVE: [&str; 3] = ["running", "planning", "queued"];
/// 줄 화면 끝에 보일 "지금까지"(가벼운 AI 가 묶어 적은 것)
pub const SOFAR: &str = "flow_sofar:";

/// 긴 글과 첨부 원문은 상세에서만 읽는다.
const JOBS: &str = "SELECT i.thread, i.ref, j.id, j.status, j.kind, j.title, j.summary, j.path, j.created, j.started, j.finished, j.error, \
    j.pick, j.engine, j.model, j.effort, j.session_id, j.report, j.parent, j.hold, j.finish, \
    CASE WHEN j.status IN ('running','planning') THEN j.notes END AS notes, \
    CASE WHEN j.status IN ('running','planning','queued') THEN j.plan END AS plan \
    FROM thread_items i LEFT JOIN jobs j ON j.id=i.ref WHERE i.kind='job' AND i.thread IN ({ids}) ORDER BY i.thread, i.ref";
const DETAIL_JOBS: &str =
    "SELECT i.thread, i.ref, j.* FROM thread_items i LEFT JOIN jobs j ON j.id=i.ref WHERE i.kind='job' AND i.thread IN ({ids}) ORDER BY i.thread, i.ref";
const LAST: &str = "SELECT t.id AS thread, i.kind, i.ref, a.role, a.text FROM threads t JOIN thread_items i ON i.rowid=(\
    SELECT rowid FROM thread_items WHERE thread=t.id ORDER BY at DESC, rowid LIMIT 1) \
    LEFT JOIN talk a ON i.kind!='job' AND a.id=i.ref WHERE t.id IN ({ids})";

/// 일마다 남아 있는 확인 부탁.
fn mine(s: &Store, jobs: &[i64]) -> HashMap<i64, Vec<Row>> {
    grouped(select(s, "SELECT * FROM mine WHERE status='open' AND job_id IN ({ids}) ORDER BY id DESC", jobs), "job_id")
}

/// `{ids}` 자리에 번호들을 넣어 묻는다. 800개씩 나눈다.
pub fn select<T: rusqlite::ToSql>(s: &Store, sql: &str, ids: &[T]) -> Vec<Row> {
    ids.chunks(800).flat_map(|part| s.q(&sql.replace("{ids}", &marks(part.len())), rusqlite::params_from_iter(part))).collect()
}

pub fn marks(n: usize) -> String {
    vec!["?"; n].join(",")
}

/// kv 여러 개를 한 번에.
pub fn kv_many(s: &Store, keys: &[String]) -> HashMap<String, Value> {
    select(s, "SELECT k,v FROM kv WHERE k IN ({ids})", keys).into_iter().map(|r| (r.s("k").to_string(), r.json("v"))).collect()
}

/// 일마다 고친 것이 원본에 들어갔는지.
pub fn landed(s: &Store, jobs: &[i64]) -> HashMap<i64, Value> {
    let keys: Vec<String> = jobs.iter().map(|i| format!("{LANDED}{i}")).collect();
    kv_many(s, &keys).into_iter().map(|(k, v)| (int(&Value::from(&k[LANDED.len()..])), v)).collect()
}

pub fn verification(s: &Store, jobs: &[i64]) -> HashMap<i64, Value> {
    let keys: Vec<_> = jobs.iter().map(|id| format!("verify:{id}")).collect();
    kv_many(s, &keys)
        .into_iter()
        .filter_map(|(k, v)| {
            let d = crate::work::trial::decision(&v);
            d.is_object().then_some((k.strip_prefix("verify:")?.parse().ok()?, d))
        })
        .collect()
}

fn grouped(rows: Vec<Row>, key: &str) -> HashMap<i64, Vec<Row>> {
    let mut out: HashMap<i64, Vec<Row>> = HashMap::new();
    for r in rows {
        out.entry(r.i(key)).or_default().push(r);
    }
    out
}

/// 끝난 자취가 남은 일만(다른 일과 합쳐져 거둔 일은 뺀다).
pub fn visible(j: &Row) -> bool {
    j.s("status") != "canceled" || j.b("summary") || j.b("path")
}

#[derive(Default)]
pub struct Page {
    /// 스레드마다 든 일(번호 순, 거둔 일도 든다)
    jobs: HashMap<i64, Vec<Row>>,
    /// 일마다 거느린 미션·검토
    kids: HashMap<i64, Vec<i64>>,
    /// 진행 중인 큰일의 아직 안 끝난 미션(새것 먼저)
    open: HashMap<i64, Vec<Row>>,
    pub asks: HashMap<i64, Vec<Row>>,
    pub mine: HashMap<i64, Vec<Row>>,
    pub drafts: HashMap<i64, Value>,
    /// 결과를 아직 열어 보지 않은 일
    pub fresh: HashSet<i64>,
    /// 지금 도는 AI(engine, model)
    pub runs: HashMap<i64, Row>,
    pub last: HashMap<i64, Row>,
    pub sofar: HashMap<i64, Value>,
    /// 답이 없어 건너뛴 물음(일마다, 나중 것부터)
    pub missed: HashMap<i64, Vec<Row>>,
    /// 고친 것이 원본에 들어갔는지(site/landed 가 적어 둔 것)
    pub landed: HashMap<i64, Value>,
    pub verification: HashMap<i64, Value>,
    /// X 로 내 차례에서 뺀 카드
    pub closed: Closed,
    /// 줄에 선 일이 기다리는 까닭 {일: 까닭}
    waits: Value,
    /// 폰에서 해 주기를 기다리는 부탁(일마다)
    pub phone: HashMap<i64, Vec<Value>>,
    /// 일이 아니라 스레드에 붙은 물음(바깥 신호, 내 기능의 제안)의 내 차례 카드
    pub asked: HashMap<i64, Value>,
}

impl Page {
    /// 목록에 필요한 것만.
    pub fn read(s: &Store, ids: &[i64]) -> Page {
        Page::load(s, ids, false)
    }

    /// 스레드 하나를 펼칠 때: 일의 모든 칸.
    pub fn detail(s: &Store, id: i64) -> Page {
        Page::load(s, &[id], true)
    }

    /// 결과 화면 하나를 그릴 때: 이 일의 것만.
    pub fn of_job(s: &Store, job: i64) -> Page {
        let kids: Vec<i64> = s.children(job).iter().map(|k| k.i("id")).collect();
        let family: Vec<i64> = [job].into_iter().chain(kids.iter().copied()).collect();
        Page {
            landed: landed(s, &[job]),
            verification: verification(s, &[job]),
            missed: missed::read(s, &family),
            mine: mine(s, &[job]),
            kids: HashMap::from([(job, kids)]),
            ..Page::default()
        }
    }

    fn load(s: &Store, ids: &[i64], detail: bool) -> Page {
        let mut p = Page::default();
        if ids.is_empty() {
            return p;
        }
        let _g = s.lock(); // 읽는 동안 일이 바뀌어 앞뒤가 어긋나지 않게
        p.read_jobs(s, ids, detail);
        p.read_status(s);
        p.waits = crate::work::waits::all(s);
        p.asked = crate::signals::needs(s, ids);
        p.asked.extend(crate::addons::needs(s, ids));
        p.asked.extend(crate::extend::needs(s, ids));
        let mut last = select(s, LAST, ids);
        let mut lines: Vec<_> = last.iter().map(|r| serde_json::json!({"id":r.i("ref"), "role":r.s("role"), "text":r.s("text")})).collect();
        crate::result::passed::present(s, &mut lines);
        for (r, line) in last.iter_mut().zip(lines) {
            if line["from"].is_object() || line["reply_from"].is_object() {
                r.set("text", line["text"].clone());
            }
        }
        p.last = last.into_iter().map(|r| (r.i("thread"), r)).collect();
        let many: Vec<String> = p.jobs.iter().filter(|(_, v)| v.len() > 1).map(|(t, _)| format!("{SOFAR}{t}")).collect();
        p.sofar = kv_many(s, &many).into_iter().map(|(k, v)| (int(&Value::from(&k[SOFAR.len()..])), v)).collect();
        p
    }

    fn read_jobs(&mut self, s: &Store, ids: &[i64], detail: bool) {
        let rows = select(s, if detail { DETAIL_JOBS } else { JOBS }, ids);
        for r in rows.into_iter().filter(|r| !r.v("id").is_null()) {
            self.jobs.entry(r.i("thread")).or_default().push(if detail { decode_job(r) } else { r });
        }
        let all = self.all();
        for r in select(s, "SELECT id,parent FROM jobs WHERE parent IN ({ids}) ORDER BY id", &all) {
            self.kids.entry(r.i("parent")).or_default().push(r.i("id"));
        }
        let big: Vec<i64> = self.each().filter(|j| j.s("kind") == "project" && ACTIVE.contains(&j.s("status"))).map(|j| j.i("id")).collect();
        self.open = grouped(select(s, "SELECT * FROM jobs WHERE parent IN ({ids}) AND status IN ('running','queued') ORDER BY id DESC", &big), "parent");
    }

    fn read_status(&mut self, s: &Store) {
        let own = self.all();
        let family: Vec<i64> = own.iter().chain(self.kids.values().flatten()).copied().collect();
        self.asks = grouped(select(s, "SELECT * FROM asks WHERE status='pending' AND job_id IN ({ids}) ORDER BY id", &family), "job_id");
        self.missed = missed::read(s, &family);
        self.closed = Closed::read(s);
        self.phone = crate::phone::waiting(s);
        self.mine = mine(s, &own);
        let keys: Vec<String> = own.iter().map(|i| format!("drafts:{i}")).collect();
        self.drafts = kv_many(s, &keys).into_iter().map(|(k, v)| (int(&Value::from(&k["drafts:".len()..])), v)).collect();
        self.landed = landed(s, &own);
        self.verification = verification(s, &own);
        self.fresh = select(s, "SELECT DISTINCT job_id FROM done WHERE fresh=1 AND job_id IN ({ids})", &own).iter().map(|r| r.i("job_id")).collect();
        let running: Vec<i64> = self.each().filter(|j| j.s("status") == "running").map(|j| j.i("id")).collect();
        for r in select(s, "SELECT job_id,engine,model FROM runs WHERE ok IS NULL AND job_id IN ({ids}) ORDER BY started DESC, id", &running) {
            self.runs.entry(r.i("job_id")).or_insert(r);
        }
    }

    /// 읽어 둔 일 하나.
    pub fn job(&self, id: i64) -> Option<&Row> {
        self.each().find(|j| j.i("id") == id)
    }

    fn each(&self) -> impl Iterator<Item = &Row> {
        self.jobs.values().flatten()
    }

    fn all(&self) -> Vec<i64> {
        let mut ids: Vec<i64> = self.each().map(|j| j.i("id")).collect();
        ids.sort_unstable();
        ids.dedup();
        ids
    }

    /// 줄에 선 일이 왜 기다리나.
    pub fn why(&self, job: i64) -> Option<&str> {
        // 답한 직후에는 대기열을 다시 살피기 전이라도 방금 닫은 질문을 되살리지 않는다.
        self.waits[job.to_string()]
            .as_str()
            .filter(|why| *why != super::lay::WAITING || self.asks.get(&job).is_some_and(|asks| asks.iter().any(|a| crate::choice::required(&a.json("more")))))
    }

    /// 이 스레드의 일 모두(거둔 것도).
    pub fn raw(&self, thread: i64) -> &[Row] {
        self.jobs.get(&thread).map(Vec::as_slice).unwrap_or(&[])
    }

    /// 이 스레드에서 보일 일.
    pub fn jobs(&self, thread: i64) -> Vec<&Row> {
        self.raw(thread).iter().filter(|j| visible(j)).collect()
    }

    pub fn kids(&self, job: i64) -> &[i64] {
        self.kids.get(&job).map(Vec::as_slice).unwrap_or(&[])
    }

    fn open(&self, job: i64) -> &[Row] {
        self.open.get(&job).map(Vec::as_slice).unwrap_or(&[])
    }

    /// 큰일이면 지금 하는 미션들.
    pub fn working(&self, job: i64) -> impl Iterator<Item = &Row> {
        self.open(job).iter().filter(|k| k.s("status") == "running")
    }

    /// 남은 일이 모두 사용자가 이어서 하기를 눌러야 움직이는 것인가. 큰일은 미션으로 본다.
    pub fn rests(&self, thread: i64) -> bool {
        let rests = |j: &Row| match self.open(j.i("id")) {
            [] => hold::yours(j),
            kids => kids.iter().all(hold::yours),
        };
        let mut left = self.raw(thread).iter().filter(|j| ACTIVE.contains(&j.s("status"))).peekable();
        left.peek().is_some() && left.all(rests)
    }

    /// 일 번호와 그 일이 거느린 미션 번호. 미션의 확인 카드도 그 스레드의 것이다.
    pub fn family(&self, jobs: &[&Row]) -> Vec<i64> {
        jobs.iter().map(|j| j.i("id")).chain(jobs.iter().flat_map(|j| self.kids(j.i("id")).iter().copied())).collect()
    }

    /// 이 스레드를 대표하는 일: 도는 것, 기다리는 것, 가장 나중 것 차례.
    pub fn latest(&self, thread: i64) -> Option<&Row> {
        self.raw(thread)
            .iter()
            .filter(|j| !(j.s("status") == "canceled" && j.v("summary").is_null() && j.v("path").is_null()))
            .max_by_key(|j| (j.s("status") == "running", ["planning", "queued"].contains(&j.s("status")), j.i("id")))
    }

    /// 안 끝난 일에 답을 기다리는 확인 카드가 있나.
    pub fn waiting(&self, thread: i64) -> bool {
        self.raw(thread).iter().any(|j| !["done", "canceled"].contains(&j.s("status")) && self.asks.contains_key(&j.i("id")))
    }

    pub fn by_id(&self, thread: i64, job: i64) -> Option<&Row> {
        self.raw(thread).iter().find(|j| j.i("id") == job)
    }
}
