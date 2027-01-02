//! 잠금 화면과 다이내믹 아일랜드의 진행 표시(Live Activity)를 앱이 닫혀 있는 동안에도 맞춘다(server/livepush.py).
//!
//! Apple 은 앱을 낸 사람의 열쇠로 보낸 것만 받고, 글을 잠글 수 없어 중계로도 보내지 않는다. 그래서 자료 폴더의
//! secrets/AuthKey_<번호>.p8 과 설정 apns {team_id, topic} 이 있는 plop 만 한다. 없으면 앱이 뒤로 갈 때 스스로 닫는다.
use crate::os::proc;
use crate::prelude::*;
use crate::{app::App, models, pieces};
use aws_lc_rs::rand::SystemRandom;
use aws_lc_rs::signature::{EcdsaKeyPair, ECDSA_P256_SHA256_FIXED_SIGNING};
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use base64::Engine;
use parking_lot::Mutex;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

/// 앱이 알려 준 번호들(kv): [{token, env, at, sent, shown}]
const TOKENS: &str = "push:live";
/// 한 번호에 이보다 자주 보내지 않는다. 자주 고치면 Apple 이 늦춰 보낸다(초)
const GAP: f64 = 4.0;
/// 하는 일이 없어지고 이만큼 지나야 닫는다. 바로 다음 일로 이어지면 그대로 둔다(초)
const REST: f64 = 10.0;
/// 끝났다고 보인 뒤 닫힐 때까지(초)
const CLOSE: i64 = 20;
/// 진행 표시는 길어야 이만큼 살아 있다(초)
const KEEP: f64 = 12.0 * 3600.0;
/// Apple 은 표를 20분에서 1시간 사이에 새로 만들라고 한다(초)
pub(super) const PASS: f64 = 40.0 * 60.0;

#[derive(Default)]
struct Live {
    on: Mutex<bool>,
    seen: Mutex<Seen>,
    pass: Mutex<Option<(f64, String)>>,
}

/// 앞서 보인 것.
#[derive(Default)]
struct Seen {
    title: String,
    /// 하는 일이 없어진 때
    idle: Option<f64>,
    /// 급한 것이 바뀌었는지 볼 값: 모습과 내 차례의 수
    stage: Value,
}

// ---------------------------------------------------------------- Apple
pub(super) struct Apple {
    key: PathBuf,
    pub(super) kid: String,
    team: String,
    pub(super) topic: String,
}

fn kid(p: &Path) -> Option<String> {
    let id = p.file_name()?.to_str()?.strip_prefix("AuthKey_")?.strip_suffix(".p8")?;
    id.bytes().all(|b| b.is_ascii_alphanumeric()).then(|| id.to_string())
}

impl Apple {
    pub(super) fn here() -> Option<Apple> {
        let set = conf::get()["apns"].clone();
        let (team, topic) = (st(&set["team_id"]).to_string(), st(&set["topic"]).to_string());
        let files = std::fs::read_dir(conf::data().join("secrets")).ok()?.flatten().map(|e| e.path());
        let (key, kid) = files.filter_map(|p| kid(&p).map(|k| (p, k))).min()?;
        (!team.is_empty() && !topic.is_empty()).then_some(Apple { key, kid, team, topic })
    }

    /// 이 열쇠를 쥐었다는 표(JWT).
    pub(super) fn pass(&self, at: f64) -> Option<String> {
        let part = |v: Value| URL_SAFE_NO_PAD.encode(v.to_string());
        let said = format!("{}.{}", part(json!({"alg": "ES256", "kid": self.kid})), part(json!({"iss": self.team, "iat": at as i64})));
        let pem = std::fs::read_to_string(&self.key).ok()?;
        let der = STANDARD.decode(pem.lines().filter(|l| !l.starts_with("-----")).map(str::trim).collect::<String>()).ok()?;
        let pair = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &der).ok()?;
        let sign = pair.sign(&SystemRandom::new(), said.as_bytes()).ok()?;
        Some(format!("{said}.{}", URL_SAFE_NO_PAD.encode(sign)))
    }

    /// 한 번 보낸다. 받은 번호(200 이면 됨)와 안 된 까닭. Apple 은 HTTP/2 로만 받아 curl 에 맡긴다.
    fn send(&self, pass: &str, t: &Value, what: &Value, urgent: bool) -> (i64, String) {
        let host = if t["env"] == "sandbox" { "api.sandbox.push.apple.com" } else { "api.push.apple.com" };
        // 표는 명령 줄에 보이지 않게 표준 입력으로 준다
        let heads = format!(
            "authorization: bearer {pass}\napns-topic: {}.push-type.liveactivity\napns-push-type: liveactivity\napns-priority: {}\napns-expiration: {}\n",
            self.topic,
            if urgent { 10 } else { 5 },
            now() as i64 + 600
        );
        let mut curl = Command::new("curl");
        curl.args(["-sS", "--http2", "--max-time", "15", "-H", "@-", "-w", "\n%{http_code}", "--data-binary", &what.to_string()]);
        curl.arg(format!("https://{host}/3/device/{}", st(&t["token"])));
        match proc::output(&mut curl, Some(heads.as_bytes()), Duration::from_secs(25)) {
            Ok(o) => {
                let (said, code) = o.out.rsplit_once('\n').unwrap_or(("", ""));
                (code.trim().parse().unwrap_or(0), st(&parse(said)["reason"]).to_string())
            }
            Err(e) => (0, e.to_string()),
        }
    }
}

fn post(app: &A, t: &Value, what: &Value, urgent: bool) -> (i64, String) {
    let Some(apple) = Apple::here() else { return (0, "키 없음".into()) };
    let (live, at) = (app.of::<Live>(), now());
    let mut kept = live.pass.lock();
    if kept.as_ref().is_none_or(|(made, _)| at - made > PASS) {
        *kept = apple.pass(at).map(|p| (at, p));
    }
    let Some((_, pass)) = kept.clone() else { return (0, "키를 읽지 못함".into()) };
    drop(kept);
    apple.send(&pass, t, what, urgent)
}

// ---------------------------------------------------------------- 보일 것
fn short(v: &Value, n: usize) -> String {
    cut(&one_line(st(v)), n)
}

/// 답을 기다리는 것 가운데 하나: (묻는 말, 막고 있는 일)
fn asked(state: &Map<String, Value>) -> Vec<(String, i64)> {
    let list = |k: &str| state.get(k).and_then(Value::as_array).cloned().unwrap_or_default();
    let title = |a: &Value| ["title", "what", "say"].iter().map(|k| short(&a[k], 60)).find(|t| !t.is_empty());
    let cards = list("asks").into_iter().filter(|a| a["status"].is_null() || a["status"] == "pending");
    let mut out: Vec<(String, i64)> = cards.map(|a| (title(&a).unwrap_or_else(|| "내 차례예요".into()), int(&a["job"]["id"]).max(int(&a["job_id"])))).collect();
    let said = list("msgs").into_iter().filter(|m| m["from"] == "agent" && m["waiting"] == true && !truthy(&m["status"]));
    out.extend(said.map(|m| (short(&json!(st(&m["text"]).trim().lines().next().unwrap_or("답을 기다리는 말")), 48), 0)));
    out
}

/// 앱의 진행 표시가 읽는 모양(PlopLiveSnapshot). 하는 일이 없으면 None: 물음만 있을 때는 알림이 따로 간다.
/// 그 일을 막고 있는 물음이면 묻는 말이 앞에 오고, 다른 물음은 수로만 센다.
fn look(state: &Map<String, Value>, at: f64) -> Option<Value> {
    let running: Vec<&Value> = state.get("jobs")?.as_array()?.iter().filter(|j| j["status"] == "running").collect();
    let waits = asked(state);
    let held = |j: &Value| waits.iter().find(|(_, job)| *job > 0 && *job == int(&j["id"]));
    let j = running.iter().find(|j| held(j).is_some()).or(running.first())?;
    let plan: Vec<_> = crate::store::progress_steps(j["plan"].as_array().map_or(&[], Vec::as_slice)).collect();
    let step = plan.iter().position(|p| p["s"] == "c");
    let engine = [&j["engine"], step.map_or(&Value::Null, |i| &plan[i]["engine"])].into_iter().map(st).find(|e| !e.is_empty());
    let count = state.get("inbox").map_or(0, |b| int(&b["count"]));
    let title = short(&j["title"], 60);
    let mut out = json!({"phase": "running", "jobTitle": title, "stepTitle": "", "stepCurrent": 0, "stepTotal": 0,
                         "activeCount": running.len(), "askCount": count, "updatedAt": at as i64});
    if let Some(e) = engine {
        out["agentName"] = json!(models::family(e, ""));
    }
    if let Some((what, _)) = held(j).or(waits.first()) {
        out["askTitle"] = json!(what);
    }
    if let Some((what, _)) = held(j) {
        (out["phase"], out["jobTitle"], out["stepTitle"]) = (json!("waitingAsk"), json!(what), json!(title));
        return Some(out);
    }
    let doing = Some(short(&j["now"], 60)).filter(|t| !t.is_empty());
    out["stepTitle"] = json!(doing.or(step.map(|i| crate::threads::text::step_name(st(&plan[i]["t"])))).unwrap_or_default());
    if let Some(i) = step.filter(|_| plan.len() >= 2) {
        (out["stepCurrent"], out["stepTotal"]) = (json!(i + 1), json!(plan.len()));
    }
    Some(out)
}

// ---------------------------------------------------------------- 보내기
fn tokens(s: &Store, at: f64) -> Vec<Value> {
    let all = s.get(TOKENS).as_array().cloned().unwrap_or_default();
    all.into_iter().filter(|t| at - num(&t["at"]) < KEEP).collect()
}

/// 번호 하나를 고쳐 적는다. 보내는 사이에 새로 들어온 번호는 그대로 둔다. to 가 없으면 지운다.
fn keep(s: &Store, token: &Value, to: Option<Value>) {
    let _g = s.lock();
    let mut all = tokens(s, now());
    match (all.iter().position(|t| t["token"] == *token), to) {
        (Some(i), Some(t)) => all[i] = t,
        (Some(i), None) => drop(all.remove(i)),
        (None, _) => return,
    }
    s.set(TOKENS, all);
}

type Send<'a> = &'a dyn Fn(&Value, &Value, bool) -> (i64, String);

/// 번호 하나에 보낸다. 이미 그 모습이거나 방금 보냈으면 두고, 없어진 번호는 버린다. 아직 못 보냈으면 true.
fn tell(s: &Store, mut t: Value, what: &Value, mark: &str, urgent: bool, send: Send) -> bool {
    let at = now();
    if t["shown"] == mark {
        return false;
    }
    if at - num(&t["sent"]) < GAP {
        return true;
    }
    let (mut code, mut why) = send(&t, what, urgent);
    if why == "BadDeviceToken" {
        // 개발용으로 깐 앱과 스토어에서 받은 앱은 받는 곳이 다르다
        t["env"] = json!(if t["env"] == "sandbox" { "production" } else { "sandbox" });
        (code, why) = send(&t, what, urgent);
    }
    let token = t["token"].clone();
    if code == 410 || ["Unregistered", "BadDeviceToken", "ExpiredToken"].contains(&why.as_str()) {
        keep(s, &token, None);
        return false;
    }
    t["sent"] = json!(at);
    if code == 200 {
        t["shown"] = json!(mark);
    } else {
        note!("진행 표시를 보내지 못했어요: {code} {why}");
    }
    keep(s, &token, Some(t));
    code != 200
}

/// 한 번 견주고, 달라졌으면 보낸다. 더 볼 것이 남았으면 true.
fn turn(app: &A, send: Send) -> bool {
    let (s, live, at) = (&app.store, app.of::<Live>(), now());
    let mut seen = live.seen.lock();
    let Some(new) = look(&crate::state::full(app), at) else {
        if at - *seen.idle.get_or_insert(at) < REST {
            return true;
        }
        let title = Some(seen.title.as_str()).filter(|t| !t.is_empty()).unwrap_or("일을 마쳤어요");
        let end = json!({"phase": "finished", "jobTitle": title, "stepTitle": "끝났어요", "stepCurrent": 1, "stepTotal": 1,
                         "activeCount": 0, "askCount": 0, "updatedAt": at as i64});
        let what = json!({"aps": {"timestamp": at as i64, "event": "end", "content-state": end, "dismissal-date": at as i64 + CLOSE}});
        let left = tokens(s, at).into_iter().filter(|t| tell(s, t.clone(), &what, "end", true, send)).count();
        if left == 0 {
            s.del(TOKENS); // 닫힌 표시의 번호는 다시 쓰지 않는다
            *seen = Seen::default();
        }
        return left > 0;
    };
    let stage = json!([new["phase"], new["askCount"]]);
    let urgent = seen.stage != stage;
    *seen = Seen { title: st(&new["jobTitle"]).into(), idle: None, stage };
    let mark = {
        let mut same = new.clone();
        same.as_object_mut().map(|o| o.remove("updatedAt"));
        sha256_hex(same.to_string().as_bytes())
    };
    let what = json!({"aps": {"timestamp": at as i64, "event": "update", "content-state": new, "stale-date": at as i64 + 900}});
    tokens(s, at).into_iter().filter(|t| tell(s, t.clone(), &what, &mark, urgent, send)).count() > 0
}

/// 번호가 있는 동안만 도는 스레드.
pub fn start(app: &A) {
    let live = app.of::<Live>();
    let mut on = live.on.lock();
    if *on || tokens(&app.store, now()).is_empty() || Apple::here().is_none() {
        return;
    }
    *on = true;
    let app = app.clone();
    App::thread("진행 표시", move || {
        let live = app.of::<Live>();
        while !app.closing() {
            let mut more = false;
            pieces::safely("push", "진행 표시", || more = turn(&app, &|t, what, urgent| post(&app, t, what, urgent)));
            {
                let mut on = live.on.lock();
                if tokens(&app.store, now()).is_empty() {
                    *on = false;
                    return;
                }
            }
            // 몰려오는 바뀜은 묶는다
            std::thread::sleep(Duration::from_secs_f64(if more { GAP } else { 1.0 }));
            let mut woken = more;
            app.store.wait_for(30.0, || std::mem::replace(&mut woken, true).then_some(()));
        }
    });
}

/// 앱이 띄운 진행 표시의 번호를 받는다. 맡아 고칠 수 있는가를 답하면, 못 할 때는 앱이 뒤로 가며 스스로 닫는다.
pub fn register(app: &A, d: &Value) -> bool {
    if Apple::here().is_none() {
        return false;
    }
    let (s, at) = (&app.store, now());
    {
        let _g = s.lock();
        let token = st(&d["token"]).to_lowercase();
        let mut all: Vec<Value> = tokens(s, at).into_iter().filter(|t| t["token"] != token.as_str()).collect();
        let env = if d["env"] == "sandbox" { "sandbox" } else { "production" };
        all.push(json!({"token": token, "env": env, "at": at, "sent": 0, "shown": ""}));
        let old = all.len().saturating_sub(6);
        s.set(TOKENS, all.split_off(old));
    }
    start(app);
    s.changed();
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Plop;
    use aws_lc_rs::signature::{KeyPair, UnparsedPublicKey, ECDSA_P256_SHA256_FIXED};

    fn state(v: Value) -> Map<String, Value> {
        v.as_object().cloned().unwrap()
    }

    #[test]
    fn live_progress_counts_only_the_current_round() {
        let plan = json!([{"t":"처음","s":"d"}, {"t":"이전","s":"d","followup":1},
                          {"t":"읽기","s":"c","followup":2}, {"t":"쓰기","s":"d","followup":2},
                          {"t":"확인","s":"w","followup":2}]);
        let got = look(&state(json!({"jobs":[{"status":"running","plan":plan}]})), 1.0).unwrap();
        assert_eq!(json!([got["stepCurrent"], got["stepTotal"], got["stepTitle"]]), json!([1, 3, "읽기"]));
    }

    #[test]
    fn it_shows_the_running_job_and_what_holds_it() {
        let plan = json!([{"t": "읽기", "s": "d"}, {"t": "고치기", "s": "c", "engine": "agy"}, {"t": "보기", "s": "w"}]);
        let jobs = json!([{"id": 3, "title": "메뉴판 고치기", "status": "running", "plan": plan, "engine": "claude"}, {"id": 4, "title": "줄 선 일", "status": "queued"}]);
        let got = look(&state(json!({"jobs": jobs, "asks": [], "inbox": {"count": 2}})), 100.0).unwrap();
        let want = json!({"phase": "running", "jobTitle": "메뉴판 고치기", "stepTitle": "고치기", "stepCurrent": 2, "stepTotal": 3,
                          "activeCount": 1, "askCount": 2, "updatedAt": 100, "agentName": "claude"});
        assert_eq!(got, want);

        // 다른 일의 물음은 수로만, 이 일을 막은 물음은 앞에
        let ask = |job: i64| json!([{"title": "이 폴더에 써도 될까요?", "job_id": job, "status": "pending"}]);
        let other = look(&state(json!({"jobs": jobs, "asks": ask(9)})), 100.0).unwrap();
        assert_eq!((&other["phase"], &other["jobTitle"]), (&json!("running"), &json!("메뉴판 고치기")));
        let held = look(&state(json!({"jobs": jobs, "asks": ask(3)})), 100.0).unwrap();
        let said = json!([held["phase"], held["jobTitle"], held["stepTitle"], held["askTitle"]]);
        assert_eq!(said, json!(["waitingAsk", "이 폴더에 써도 될까요?", "메뉴판 고치기", "이 폴더에 써도 될까요?"]));
        assert!(look(&state(json!({"jobs": [{"id": 4, "status": "queued"}], "asks": ask(4)})), 100.0).is_none(), "하는 일이 없으면 띄우지 않는다");
    }

    /// 열쇠와 설정이 있는 plop, 그리고 그 열쇠의 짝.
    fn ready(name: &str) -> (Plop, Vec<u8>) {
        crate::temp::data(name);
        let der = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &SystemRandom::new()).unwrap();
        let pair = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, der.as_ref()).unwrap();
        let pem = format!("-----BEGIN PRIVATE KEY-----\n{}\n-----END PRIVATE KEY-----\n", STANDARD.encode(der.as_ref()));
        write_file(&conf::data().join("secrets").join("AuthKey_ABC1234567.p8"), pem.as_bytes()).unwrap();
        conf::save(json!({"apns": {"team_id": "TEAM000000", "topic": "app.example"}})).unwrap();
        (Plop::new(), pair.public_key().as_ref().to_vec())
    }

    #[test]
    fn the_pass_is_signed_with_the_key_of_the_app() {
        let (_plop, public) = ready("live-pass");
        let apple = Apple::here().unwrap();
        let pass = apple.pass(1000.0).unwrap();
        let (said, sign) = pass.rsplit_once('.').unwrap();
        let sign = URL_SAFE_NO_PAD.decode(sign).unwrap();
        UnparsedPublicKey::new(&ECDSA_P256_SHA256_FIXED, public).verify(said.as_bytes(), &sign).unwrap();
        let parts: Vec<Value> = said.split('.').map(|p| serde_json::from_slice(&URL_SAFE_NO_PAD.decode(p).unwrap()).unwrap()).collect();
        assert_eq!(parts, [json!({"alg": "ES256", "kid": "ABC1234567"}), json!({"iss": "TEAM000000", "iat": 1000})]);
    }

    #[test]
    fn it_is_sent_once_for_each_change_and_closed_when_the_work_is_over() {
        let (plop, _) = ready("live-turn");
        let (app, s) = (&plop.app, &plop.app.store);
        *app.of::<Live>().on.lock() = true; // 진짜로 보내는 스레드는 띄우지 않는다
        let sent = Mutex::new(vec![]);
        let answer = Mutex::new((200, String::new()));
        let send = |t: &Value, what: &Value, urgent: bool| {
            let aps = &what["aps"];
            sent.lock().push(json!([t["env"], aps["event"], aps["content-state"]["jobTitle"], urgent]));
            answer.lock().clone()
        };
        let took = || std::mem::take(&mut *sent.lock());
        let later = || {
            s.set(
                TOKENS,
                tokens(s, now())
                    .into_iter()
                    .map(|mut t| {
                        t["sent"] = json!(0);
                        t
                    })
                    .collect::<Vec<_>>(),
            )
        };

        let id = s.add_job(crate::store::NewJob { title: "메뉴판".into(), raw: "메뉴판".into(), ..Default::default() });
        s.update_job_quiet(id, json!({"status": "running"}));
        assert!(register(app, &json!({"token": "AB".repeat(32), "env": "production"})));
        assert!(!turn(app, &send));
        assert_eq!(took(), [json!(["production", "update", "메뉴판", true])]);
        assert!(!turn(app, &send) && took().is_empty(), "같은 모습은 다시 보내지 않는다");

        s.update_job_quiet(id, json!({"title": "메뉴판 새로"}));
        assert!(turn(app, &send) && took().is_empty(), "방금 보냈으면 미룬다");
        later();
        *answer.lock() = (400, "BadDeviceToken".into());
        assert!(!turn(app, &send));
        assert_eq!(took().iter().map(|r| r[0].clone()).collect::<Vec<_>>(), ["production", "sandbox"], "받는 곳을 바꿔 한 번 더");
        assert!(tokens(s, now()).is_empty(), "없어진 번호는 버린다");

        *answer.lock() = (200, String::new());
        register(app, &json!({"token": "cd".repeat(32), "env": "sandbox"}));
        turn(app, &send);
        s.update_job_quiet(id, json!({"status": "done", "finished": now()}));
        later();
        assert!(turn(app, &send) && took().len() == 1, "막 끝났으면 다음 일로 이어질 수 있어 기다린다");
        app.of::<Live>().seen.lock().idle = Some(now() - REST);
        assert!(!turn(app, &send));
        assert_eq!((took(), tokens(s, now()).len()), (vec![json!(["sandbox", "end", "메뉴판 새로", true])], 0));
    }

    #[test]
    fn without_a_key_the_app_closes_it_by_itself() {
        crate::temp::data("live-none");
        let plop = Plop::new();
        assert!(!register(&plop.app, &json!({"token": "ab".repeat(32)})));
        assert!(tokens(&plop.app.store, now()).is_empty());
    }
}
