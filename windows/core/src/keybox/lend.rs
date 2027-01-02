//! 일마다 주는 가짜 표, 빌려줘도 되는지(허락·한도·쉬는 중), 쓴 기록(server/keylend.py).
//!
//! 표는 켜져 있는 동안 기억에만 둔다. plop 이 꺼지면 일도 함께 꺼지므로 다시 켰을 때 살아 있을 표가 없다.
use super::shelf::{self, Key};
use crate::lastask;
use crate::permissions::plain;
use crate::prelude::*;
use crate::store::NewAsk;
use parking_lot::Mutex;
use std::collections::{HashMap, HashSet};

const MARK: &str = "plop_vt_";
const LIFE: f64 = 12.0 * 3600.0;
/// 허락을 기다리는 시간(초). 넘으면 이번 요청은 실패한다
const ASK_WAIT: f64 = 600.0;
/// 잔액이 없다고 답한 키가 쉬는 시간
pub const REST: f64 = 6.0 * 3600.0;

/// 일 하나에 준 표.
struct Ticket {
    text: String,
    until: f64,
    /// 이 일이 끝날 때까지 빌려 쓰기로 한 키
    allowed: HashSet<String>,
}

#[derive(Default)]
pub struct Lent {
    tickets: Mutex<HashMap<i64, Ticket>>,
    /// 같은 알림을 자꾸 보내지 않게: 무엇을 언제 알렸는지
    said: Mutex<HashMap<String, f64>>,
}

pub fn looks_like_ticket(t: &str) -> bool {
    t.strip_prefix(MARK).is_some_and(|r| (20..=80).contains(&r.len()))
}

/// 빌려줄 수 있는 키: 쓸 수 있는 곳이 정해진 것만.
fn lendable(s: &Store) -> Vec<(String, Key)> {
    shelf::all(s).into_iter().filter(|(_, k)| !k.hosts.is_empty()).collect()
}

/// 일을 맡은 AI 에게 줄 환경 변수. 빌려줄 키가 없으면 빈 것.
pub fn env(app: &A, jid: i64) -> Vec<(String, String)> {
    if lendable(&app.store).is_empty() {
        return vec![];
    }
    let lent = app.of::<Lent>();
    let mut all = lent.tickets.lock();
    let t = all.entry(jid).or_insert_with(|| Ticket { text: format!("{MARK}{}", token(43)), until: 0.0, allowed: HashSet::new() });
    t.until = now() + LIFE;
    vec![("PLOP_VAULT_URL".into(), format!("{}/keybox/use", app.url())), ("PLOP_VAULT_TICKET".into(), t.text.clone())]
}

/// 일이 끝났다. 표와 허락을 거둔다.
pub fn end(app: &A, jid: i64) {
    app.of::<Lent>().tickets.lock().remove(&jid);
}

/// PowerShell 은 환경 변수를 다르게 읽는다.
const POWER: &str = if cfg!(target_os = "macos") { "" } else { "- PowerShell 에서는 $env:PLOP_VAULT_URL, $env:PLOP_VAULT_TICKET 으로 읽어요.\n" };

/// 지시문 끝에 붙일 한 단락(빌려줄 키가 있을 때만).
pub fn note(app: &A) -> String {
    let keys = lendable(&app.store);
    let Some((first, _)) = keys.first() else { return String::new() };
    let list: Vec<String> = keys.iter().take(8).map(|(n, k)| format!("{n}({})", k.hosts[0])).collect();
    format!(
        "\n\n# 키 보관소\n이 {} 의 키 보관소에서 빌려 쓸 수 있는 키: {}.\n\
         - 키 값은 볼 수 없고 볼 필요도 없어요. 그 API 를 부를 땐 주소의 'https://<원래 곳>' 을 '$PLOP_VAULT_URL/<키 이름>' 으로 바꾸고, 키를 넣는 자리(Authorization: Bearer, x-api-key, x-goog-api-key, ?key=)에 $PLOP_VAULT_TICKET 을 넣어요. 예: curl \"$PLOP_VAULT_URL/{first}/v1/models\" -H \"Authorization: Bearer $PLOP_VAULT_TICKET\"\n\
         {POWER}- SDK 는 base_url 을 \"$PLOP_VAULT_URL/<키 이름>\" 으로, api_key 를 $PLOP_VAULT_TICKET 으로 주면 돼요.\n\
         - 처음 쓸 때 사용자에게 허락 카드가 뜨니 답이 올 때까지 기다려요. 보관소에 없는 키를 찾으려고 파일·{}·환경을 뒤지지 마요.",
        pc!("PC"),
        list.join(", "),
        pc!("자격 증명 관리자")
    )
}

/// 표를 가진 일. 하는 중이 아니면 없다.
pub fn job_of(app: &A, ticket: &str) -> Option<i64> {
    let jid = app.of::<Lent>().tickets.lock().iter().find(|(_, t)| t.text == ticket && t.until > now()).map(|(j, _)| *j)?;
    app.store.job(jid).filter(|j| j.s("status") == "running").map(|_| jid)
}

/// 빌린 키로 보내려는 요청 하나.
pub struct Want {
    pub method: String,
    pub host: String,
    pub path: String,
    /// 머리말과 주소 뒤 물음과 보내는 글을 사람이 읽을 글로
    pub text: String,
    /// 그것들의 지문
    pub print: String,
    /// 카드에 적을 보내는 것. 값은 옮기지 않고 얼마나 보내는지만 적는다
    pub sent: String,
}

impl Want {
    fn line(&self) -> String {
        format!("{} {}{}", self.method, self.host, head(&self.path, 120))
    }

    fn url(&self) -> String {
        format!("{} https://{}{}", self.method, self.host, self.path)
    }
}

/// 하는 동안 묻지 않는 일이면 이 요청 하나를 마지막 카드에 적어 둔다.
fn later(app: &A, j: &Row, name: &str, w: &Want) -> Result<String, Bad> {
    const KIND: &str = "키";
    if j.s("kind") == "review" || crate::permissions::trying(app, j.i("id")) {
        return bad(403, "검토 중에는 키를 빌려 쓸 수 없어요.");
    }
    let input = json!({"key": name, "host": w.host, "method": w.method, "path": w.path, "sent": w.print});
    if lastask::take(&app.store, j, KIND, &input, "/") {
        return Ok("once".into());
    }
    let (title, line, detail) = (format!("{name} 키를 빌려줄까요?"), w.line(), format!("{}\n{}", w.url(), w.text));
    let redo = format!("앞서 막힌 바로 그 요청({}, 보내는 글까지 같게)", w.url());
    let deed = lastask::Deed { title: &title, line: &line, detail: &detail, out: true, redo: &redo, ..lastask::Deed::new(KIND, &input, "/") };
    bad(403, lastask::defer(app, j, &deed).0)
}

/// 이번 요청에 빌려줘도 되는가. 처음이면 허락 카드를 띄우고 답을 기다린다.
pub fn allow(app: &A, jid: i64, name: &str, k: &Key, want: &Want) -> Result<(), Bad> {
    if k.empty_at.is_some_and(|t| now() - t < REST) {
        return bad(402, format!("'{name}' 키는 잔액이 부족해 잠시 사용을 멈췄어요."));
    }
    if k.limit > 0 && month(&app.store, name).0 >= k.limit {
        let (title, text) = (format!("{name} 키가 이번 달 한도에 도달했어요"), format!("한도 {}번. 키 보관소에서 한도를 바꿀 수 있어요.", k.limit));
        say_once(app, &format!("limit-{name}"), &title, &text, 86400.0);
        return bad(429, format!("'{name}' 키가 이번 달 한도({}번)에 도달했어요.", k.limit));
    }
    let lent = app.of::<Lent>();
    let had = lent.tickets.lock().get(&jid).is_some_and(|t| t.allowed.contains(name));
    match k.ask.as_str() {
        "always" => Ok(()),
        "once" => ask(app, jid, name, k, want).map(|_| ()),
        _ if had => Ok(()),
        _ => {
            if ask(app, jid, name, k, want)? != "once" {
                if let Some(t) = lent.tickets.lock().get_mut(&jid) {
                    t.allowed.insert(name.into());
                }
            }
            Ok(())
        }
    }
}

/// 허락 카드. 허락했으면 덧붙인 말(once, always)을 준다.
fn ask(app: &A, jid: i64, name: &str, k: &Key, want: &Want) -> Result<String, Bad> {
    let s = &app.store;
    let doer = s.job(jid);
    if let Some(j) = doer.as_ref().filter(|j| lastask::on(s, j)) {
        return later(app, j, name, want);
    }
    let (from, once) = (label(s, jid), k.ask == "once");
    let (host, what) = (&want.host, want.line());
    let more = json!({
        "say": format!("'{from}'{} {name} 키로 {host} 에 요청을 보내려 해요.", if jong(&from) { "이" } else { "가" }),
        "does": ["키 값은 AI에게 보이지 않고 plop 이 대신 넣어서 보내요.", format!("보내는 곳: {host}")],
        "if_yes": if once { "이번만".to_string() } else { format!("이 일이 끝날 때까지 {name} 키를 빌려 써요.") },
        "if_no": "이 요청은 실패하고, AI 는 키 없이 할 수 있는 길로 이어 가요.",
        "detail": format!("{}\n{}", want.url(), want.text), "key": name, "once": once,
        "why": plain::doing(doer.as_ref()), "to": host, "sent": want.sent,
    });
    let id = s.add_ask(NewAsk {
        kind: "키".into(),
        title: format!("{name} 키를 빌려줄까요"),
        what: what.clone(),
        from,
        job: Some(jid),
        timeout: Some(ASK_WAIT),
        cat: Some("secret".into()),
        why: Some(if once { "이 키는 쓸 때마다 묻도록 해 두었어요." } else { "키 보관소의 키를 이 일에서 처음 써요." }.into()),
        more,
        ..NewAsk::default()
    });
    let a = s.wait_ask(id, ASK_WAIT + 5.0).ok_or_else(|| Bad::new(403, "허용 여부를 기다리다 시간이 지났어요"))?;
    match a.s("status") {
        "allowed" if once => Ok("once".into()),
        "allowed" => {
            let note = a.s("note").to_string();
            if note == "always" {
                shelf::edit(s, name, |k| k.ask = "always".into());
            }
            Ok(note)
        }
        "denied" => bad(403, "허용하지 않았어요"),
        _ => bad(403, "허용 여부를 기다리다 시간이 지났어요"),
    }
}

/// 카드와 기록에 쓸 일의 이름: 스레드 이름이 있으면 그것.
pub fn label(s: &Store, jid: i64) -> String {
    let j = s.job(jid);
    let thread = j.as_ref().and_then(|j| j.oi("thread_id")).and_then(|t| s.one("SELECT title FROM threads WHERE id=?", [t]));
    let title = thread.map(|t| t.s("title").to_string()).filter(|t| !t.is_empty()).or_else(|| j.map(|j| j.s("title").to_string()));
    head(&title.filter(|t| !t.is_empty()).unwrap_or_else(|| "일".into()), 40)
}

pub fn say_once(app: &A, what: &str, title: &str, text: &str, every: f64) {
    {
        let lent = app.of::<Lent>();
        let mut said = lent.said.lock();
        if said.get(what).is_some_and(|t| now() - t < every) {
            return;
        }
        said.insert(what.into(), now());
    }
    app.store.notify("alert", title, text, json!({"level": 3, "open": "keys", "nid": format!("key-{what}")}));
}

// ---------------------------------------------------------------- 쓴 기록
pub const TABLE: &str = "CREATE TABLE IF NOT EXISTS key_uses(id INTEGER PRIMARY KEY, at REAL, job INTEGER, key TEXT, host TEXT, path TEXT, \
     method TEXT, code INTEGER, tin INTEGER DEFAULT 0, tout INTEGER DEFAULT 0, ms INTEGER DEFAULT 0, note TEXT); \
     CREATE INDEX IF NOT EXISTS key_uses_at ON key_uses(key, at);";

/// 한 번 쓴 것. 보낸 글과 받은 글은 남기지 않는다.
#[derive(Default, Clone)]
pub struct Use {
    pub job: i64,
    pub key: String,
    pub host: String,
    pub path: String,
    pub method: String,
    /// 받은 답의 번호. 0 은 보내지 못함
    pub code: u16,
    pub tin: i64,
    pub tout: i64,
    pub ms: i64,
    pub note: String,
}

impl Use {
    pub fn record(&self, s: &Store) {
        s.ins(
            "INSERT INTO key_uses(at,job,key,host,path,method,code,tin,tout,ms,note) VALUES(?,?,?,?,?,?,?,?,?,?,?)",
            (now(), self.job, &self.key, &self.host, head(&self.path, 200), &self.method, self.code, self.tin, self.tout, self.ms, head(&self.note, 120)),
        );
    }
}

/// 이번 달에 쓴 횟수와 토큰(넣은 것, 나온 것).
fn month(s: &Store, name: &str) -> (i64, i64, i64) {
    let from = crate::usage::month_start();
    let r = s.one("SELECT COUNT(*) n, SUM(tin) i, SUM(tout) o FROM key_uses WHERE key=? AND at>=? AND code>0 AND code<500", (name, from));
    r.map(|r| (r.i("n"), r.i("i"), r.i("o"))).unwrap_or_default()
}

/// 키 화면의 한 줄에 더할 것: 이번 달, 최근에 쓴 일, 마지막.
pub fn stats(s: &Store, name: &str, k: &Key) -> Value {
    let (n, tin, tout) = month(s, name);
    let rows = s.q("SELECT job, MAX(at) at, COUNT(*) n FROM key_uses WHERE key=? GROUP BY job ORDER BY at DESC LIMIT 5", [name]);
    let recent: Vec<Value> = rows.iter().map(|r| json!({"job": r.i("job"), "title": label(s, r.i("job")), "at": r.f("at"), "n": r.i("n")})).collect();
    let mut out = json!({"month": {"n": n, "tin": tin, "tout": tout}, "last": last(k, recent.first()), "recent": recent});
    if let Some(t) = k.empty_at.map(|t| t + REST).filter(|t| *t > now()) {
        out["paused_until"] = json!(t);
    }
    out
}

fn last(k: &Key, recent: Option<&Value>) -> Value {
    let (used, at) = (k.used.unwrap_or(0.0), recent.map_or(0.0, |r| num(&r["at"])));
    if used.max(at) == 0.0 {
        return json!({"at": null, "say": "아직 쓴 적 없어요"});
    }
    match recent {
        Some(r) if at >= used - 120.0 => json!({"at": at, "job": r["job"], "title": r["title"], "say": format!("마지막 {} · {}", when(at), st(&r["title"]))}),
        _ => json!({"at": used, "say": format!("마지막 {}", when(used))}),
    }
}

/// "오늘 14:05", "어제 14:05", "12월 3일 14:05"
fn when(at: f64) -> String {
    let day = match day(now()).as_str() {
        d if d == day(at) => "오늘".to_string(),
        _ if day(now() - 86400.0) == day(at) => "어제".into(),
        _ => fmt("%-m월 %-d일", at),
    };
    format!("{day} {}", hm(at))
}
