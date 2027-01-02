//! 맡긴 일이 plop 에게 다시 부탁하는 도구(server/plopcall.py): 하위 일, 일 상태, 예약, 다른 스레드에 묻기, 알림, 메일과 드라이브.
//! AI 프로그램에는 "plop" MCP 서버(mcp.rs)로 붙고, 그 서버가 여기의 /internal/plop/<도구> 를 부른다.
//!
//! 일마다 표를 하나씩 준다. 표는 기억에만 두고 그 일이 끝나면 거둔다. 새로 생기는 일은 맡긴 일과 같은 권한 단계로 돈다.
use super::{over, project_tag};
use crate::permissions::levels::{self, Level};
use crate::prelude::*;
use crate::store;
use crate::talk::{self, Line};
use crate::{google, schedule, threads, work};
use parking_lot::Mutex;
use std::collections::HashMap;

/// 일이 일을, 그 일이 또 일을 맡기는 깊이
const DEPTH: i64 = 2;
const KIDS: usize = 5;
const ASKS: i64 = 10;
const NEWS: i64 = 10;
/// 다른 스레드의 답을 기다리는 시간(초)
const ASK_WAIT: f64 = 120.0;

/// 저장된 계정으로 로그인하는 도구를 줄 수 있는 일인가.
pub fn signs_in(s: &Store, j: &Row) -> bool {
    #[cfg(target_os = "macos")]
    return crate::os::allow::control() && crate::lastask::on(s, j);
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (s, j);
        false
    }
}

/// 일마다 준 표.
#[derive(Default)]
struct Tickets(Mutex<HashMap<i64, Ticket>>);

#[derive(Default)]
struct Ticket {
    word: String,
    /// 이번 차례에 사용자의 Chrome 을 쥐여 주었나
    chrome: bool,
}

type Got = Result<Value, Bad>;

/// 부탁 하나: 어느 일이 무엇을.
pub(super) struct Turn<'a> {
    pub app: &'a A,
    pub job: &'a Row,
    pub d: &'a Value,
}

/// 이 일에 붙일 MCP 서버의 설정. 표가 들어 있으니 명령줄과 기록에 쓰지 않는다.
pub fn server(app: &A, jid: i64, chrome: bool) -> Option<Value> {
    if super::off() {
        return None;
    }
    let me = std::env::current_exe().ok()?;
    let ticket = {
        let tickets = app.of::<Tickets>();
        let mut all = tickets.0.lock();
        let t = all.entry(jid).or_insert_with(|| Ticket { word: token(48), chrome });
        t.chrome = chrome;
        t.word.clone()
    };
    // 이은 계정이 없으면 보내는 도구는 보이지 않게 한다: 도구가 적을수록 읽는 글이 준다
    let login = app.store.job(jid).is_some_and(|j| signs_in(&app.store, &j)).then_some("login");
    let sends = ["mail", "drive"].into_iter().filter(|k| google::ready(k)).chain(login).chain(chrome.then_some("chrome")).collect::<Vec<_>>().join(",");
    Some(json!({
        "command": me, "args": ["tools"],
        "env": {"PLOP_URL": app.url(), "PLOP_JOB_ID": jid.to_string(), "PLOP_TICKET": ticket, "PLOP_SENDS": sends},
    }))
}

pub fn end(app: &A, jid: i64) {
    app.of::<Tickets>().0.lock().remove(&jid);
}

fn call(app: &A, rq: &Rq) -> Res {
    if super::off() {
        return bad(403, "plop 도구가 꺼져 있어요.");
    }
    let jid = rq.header("x-plop-job").and_then(|j| j.parse().ok()).unwrap_or(0);
    let given = rq.header("x-plop-token").unwrap_or("");
    let fits = |t: &Ticket| sha256_hex(t.word.as_bytes()) == sha256_hex(given.as_bytes());
    let Some(chrome) = app.of::<Tickets>().0.lock().get(&jid).filter(|t| fits(t)).map(|t| t.chrome) else {
        return bad(401, "이 일의 키가 맞지 않아요.");
    };
    let Some(job) = app.store.job(jid).filter(|j| !over(j)) else { return bad(409, "끝난 일에서는 plop 도구를 쓸 수 없어요.") };
    let d = rq.json()?;
    let t = Turn { app, job: &job, d: &d };
    match rq.s(0) {
        "plop_delegate" => t.delegate(),
        "plop_job" => t.look(),
        "plop_stop" => t.stop(),
        "plop_later" => t.later(),
        "plop_ask_thread" => t.ask_thread(),
        "plop_notify" => t.notify(),
        "plop_login" => t.sign_in(),
        "plop_chrome" if chrome => crate::chrome::call(app, &job, &d),
        "plop_chrome" => bad(403, "이 일에는 사용자의 Chrome 을 쥐여 주지 않았다."),
        "plop_gmail_send" => google::gmail_send(app, jid, &d),
        _ => google::drive_upload(app, jid, &d),
    }
    .map(Into::into)
}

/// 도구를 쓴 자취: {"depth", "parent", "why", "kids": [], "asks", "news"}
fn trail(s: &Store, jid: i64) -> Value {
    match s.get(&format!("plop_job:{jid}")) {
        v if v.is_object() => v,
        _ => json!({}),
    }
}

pub(crate) fn assigned_by(s: &Store, jid: i64) -> Option<i64> {
    trail(s, jid)["parent"].as_i64().filter(|id| *id > 0 && *id != jid)
}

/// 다른 일이 맡긴 일이면 맡긴 까닭. 적지 않았으면 빈 글.
pub fn why(s: &Store, jid: i64) -> String {
    st(&trail(s, jid)["why"]).into()
}

impl Turn<'_> {
    fn s(&self) -> &Store {
        &self.app.store
    }

    fn id(&self) -> i64 {
        self.job.i("id")
    }

    /// 말풍선에 남길 것: 보낸 일과, 맡기거나 묻는 까닭
    fn handed(&self) -> Value {
        json!({"job": self.id(), "why": head(&one_line(st(&self.d["why"])), 120)})
    }

    fn thread(&self) -> Option<i64> {
        threads::of(self.s(), "job", self.id())
    }

    /// 이 일이 남긴 자취 하나.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub fn trail(&self, what: &str) -> Value {
        trail(self.s(), self.id())[what].take()
    }

    pub fn mark(&self, jid: i64, change: impl FnOnce(&mut Value)) {
        let _one = self.s().lock();
        let mut t = trail(self.s(), jid);
        change(&mut t);
        self.s().set(&format!("plop_job:{jid}"), t);
    }

    /// 일 하나에 정해 둔 횟수까지만. 넘으면 false.
    fn count(&self, what: &str, most: i64) -> bool {
        let mut ok = false;
        self.mark(self.id(), |t| {
            ok = int(&t[what]) < most;
            if ok {
                t[what] = json!(int(&t[what]) + 1);
            }
        });
        ok
    }

    fn delegate(&self) -> Got {
        let text = head(&one_line(st(&self.d["text"])), 4000);
        if text.chars().count() < 4 {
            return bad(400, "맡길 일(text)을 적어 주세요.");
        }
        let jobs = self.hand_down(&text)?;
        let note = if jobs.is_empty() { "맡기지 못했어요(일로 나뉘지 않음)." } else { "맡겼어요. plop_job 으로 상태를 봐요." };
        Ok(json!({"jobs": jobs, "thread": self.thread(), "note": note}))
    }

    /// 하위 일을 만든다. 깊이와 수에 한도가 있고, 맡긴 일보다 넓은 권한을 얻지 못한다.
    pub fn hand_down(&self, text: &str) -> Result<Vec<i64>, Bad> {
        let _one = self.s().lock();
        if !self.can_wait_for(0) {
            return bad(409, "이전 위임 기록이 서로를 가리켜서 새 일을 맡길 수 없어요.");
        }
        let mine = trail(self.s(), self.id());
        if int(&mine["depth"]) >= DEPTH {
            return bad(403, format!("하위 일은 {DEPTH}단계까지만 맡길 수 있어요. 이 일 안에서 끝내 주세요."));
        }
        if mine["kids"].as_array().is_some_and(|k| k.len() >= KIDS) {
            return bad(403, format!("일 하나에 하위 일은 {KIDS}개까지예요."));
        }
        let facts = levels::facts(self.s(), Some(self.job));
        let level = levels::effective(&conf::get(), self.s(), &facts).0;
        // 바깥에서 온 부탁이 낳은 일은 바깥에서 온 것으로 남긴다
        let from = self.job.oi("entry_id").and_then(|e| self.s().entry(e)).map(|e| e.s("src").to_string()).filter(|_| facts.outside);
        let line = Line {
            text: format!("{text}\n(맡긴 곳: plop 일 #{}){}", self.id(), project_tag(&self.d["project"])),
            src: from.unwrap_or_else(|| "hub".into()),
            mode: "task".into(),
            handed: self.handed(),
            here: json!({"thread": self.thread(), "perm": level.id(), "capped": true}),
            ..Line::default()
        };
        // 새 번호와 계보를 같은 잠금 안에서 적는다. 부모가 이미 끝난 상태여도
        // 스레드에 남은 마지막 일을 이어 쓰거나 카드에 대신 답할 수 없다.
        let (entry, kid) = talk::delegated(self.app, &line)?;
        if !self.can_wait_for(kid) {
            return bad(409, "자기 자신이나 앞에서 맡긴 일에는 다시 맡길 수 없어요.");
        }
        self.mark(kid, |t| (t["depth"], t["parent"], t["why"]) = (json!(int(&mine["depth"]) + 1), json!(self.id()), self.handed()["why"].take()));
        self.mark(self.id(), |t| {
            let mut kids = t["kids"].as_array().cloned().unwrap_or_default();
            kids.push(json!(kid));
            t["kids"] = json!(kids);
        });
        talk::start_delegated(self.app, entry, &line.here);
        Ok(vec![kid])
    }

    /// 예전 기록에 순환이 있어도 더 잇지 않는다. 형제끼리 서로 물어보는 경우도 막는다.
    pub(super) fn can_wait_for(&self, target: i64) -> bool {
        let s = self.s();
        let mut id = self.id();
        let mut seen = std::collections::HashSet::new();
        while id > 0 {
            if target == id || !seen.insert(id) {
                return false;
            }
            id = int(&trail(s, id)["parent"]);
        }
        let mut todo = vec![target];
        seen.clear();
        while let Some(id) = todo.pop() {
            if self.id() == id {
                return false;
            }
            if seen.insert(id) {
                let rec = s.get(&format!("left:{id}"));
                for (list, field) in [("waits", "to"), ("kids", "job")] {
                    todo.extend(rec[list].as_array().into_iter().flatten().filter_map(|v| v[field].as_i64()));
                }
            }
        }
        true
    }

    fn asked(&self) -> i64 {
        int(&self.d["n"])
    }

    fn mine(&self, n: i64) -> bool {
        int(&trail(self.s(), n)["parent"]) == self.id()
    }

    fn look(&self) -> Got {
        let n = self.asked();
        let near = |n: i64| n == self.id() || self.mine(n) || self.thread().is_some_and(|t| threads::of(self.s(), "job", n) == Some(t));
        let Some(j) = self.s().job(n).filter(|_| near(n)) else {
            return bad(404, "볼 수 있는 일이 아니에요(이 일·같은 스레드·내가 맡긴 일만).");
        };
        let mut out = json!({
            "n": n, "title": j.s("title"), "status": j.s("status"), "summary": head(j.s("summary"), 800), "error": head(j.s("error"), 300), "done": over(&j),
        });
        if let Some(why) = work::waits_for(self.app, n) {
            out["waits_for"] = json!(why); // 이 일이 끝나야 시작하는 것을 이 일이 기다리지 않게
        }
        Ok(out)
    }

    fn stop(&self) -> Got {
        let n = self.asked();
        if !self.mine(n) {
            return bad(403, "내가 맡긴 하위 일만 멈출 수 있어요.");
        }
        if !work::cancel(self.app, n) {
            return bad(409, "지금은 취소할 수 없어요.");
        }
        Ok(json!({"n": n, "stopped": true}))
    }

    /// 예약은 나중에 기본 단계로 돈다. 그보다 좁은 단계의 일이 예약으로 권한을 넓히지 못하게 한다.
    fn later(&self) -> Got {
        let (text, when) = (st(&self.d["text"]).trim(), st(&self.d["when"]).trim());
        if text.chars().count() < 2 || when.is_empty() {
            return bad(400, "무엇을(text)·언제(when) 둘 다 적어 주세요.");
        }
        let c = conf::get();
        let facts = levels::facts(self.s(), Some(self.job));
        if facts.outside || levels::effective(&c, self.s(), &facts).0 < levels::stored(&c).max(Level::Basic) {
            return bad(403, "이 일의 권한으로는 예약을 만들 수 없어요. 결과 글에 무엇을 언제 하면 좋은지 적어 두세요.");
        }
        let src = self.job.oi("entry_id").and_then(|e| self.s().entry(e)).map(|e| e.s("src").to_string()).unwrap_or_default();
        schedule::later(self.app, &head(text, 2000), when, &src, facts.capped)
    }

    fn ask_thread(&self) -> Got {
        let (thread, question) = (int(&self.d["thread"]), head(&one_line(st(&self.d["question"])), 1500));
        if thread == 0 || question.chars().count() < 2 {
            return bad(400, "스레드 번호(thread)와 질문(question)을 적어 주세요.");
        }
        if self.s().n("SELECT COUNT(*) FROM threads WHERE id=?", [thread]) == 0 {
            return bad(404, "그 스레드가 없어요.");
        }
        if !self.count("asks", ASKS) {
            return bad(403, format!("다른 스레드에는 일 하나에 {ASKS}번까지 물을 수 있어요."));
        }
        let line = Line {
            text: format!("[plop 일 #{} 이 묻는 말] {question}", self.id()),
            src: "hub".into(),
            mode: "ask".into(),
            handed: self.handed(),
            here: json!({"thread": thread, "capped": true}),
            ..Line::default()
        };
        let out = talk::take(self.app, line)?;
        let Some(reply) = out["talk"]["reply_id"].as_i64() else {
            return Ok(json!({"answer": null, "note": "그 스레드에서 답을 받지 못했어요."}));
        };
        let said = self.s().wait_for(ASK_WAIT, || self.s().one("SELECT text FROM talk WHERE id=? AND done=1", [reply]).map(|r| head(r.s("text"), 3000)));
        Ok(match said {
            Some(text) => json!({"answer": text}),
            None => json!({"answer": null, "note": "2분 안에 답이 오지 않았어요."}),
        })
    }

    fn sign_in(&self) -> Got {
        #[cfg(all(target_os = "macos", not(any(test, feature = "practice"))))]
        return super::signin::run(self, crate::os::mac_browser::Front::of);
        #[cfg(not(all(target_os = "macos", not(any(test, feature = "practice")))))]
        bad(403, "이 컴퓨터에서는 할 수 없어요.")
    }

    fn notify(&self) -> Got {
        let text = head(&one_line(st(&self.d["text"])), 600);
        if text.is_empty() {
            return bad(400, "알릴 글(text)이 비어 있어요.");
        }
        if !self.count("news", NEWS) {
            return bad(403, format!("알림은 일 하나에 {NEWS}번까지 보낼 수 있어요."));
        }
        // 하는 중에 알리는 말은 끝남이 아니라 소식이다
        let open = self.thread().map_or_else(|| format!("job:{}", self.id()), |t| format!("thread:{t}"));
        let more = json!({"level": store::NEWS, "open": open});
        self.s().notify("msg", self.job.s("title"), &text, more);
        Ok(json!({"ok": true}))
    }
}

pub fn routes(r: &mut Router) {
    r.post(
        "/internal/plop/{plop_delegate|plop_job|plop_stop|plop_later|plop_ask_thread|plop_notify|plop_login|plop_chrome|plop_gmail_send|plop_drive_upload}",
        call,
    );
}
