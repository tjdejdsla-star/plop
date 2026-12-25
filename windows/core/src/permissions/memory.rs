//! 한 번 허용한 것을 기억한다: 같은 종류는 다음부터(remembered), 일 하나 동안(job_grants), 딱 한 번(perm_pass).
use super::shell::progs::{self, git_args, has, plain};
use super::shell::Scan;
use super::words::secret;
use crate::store::Store;
use crate::util::{cut, day, now, sha256_hex};
use regex::Regex;
use serde_json::{json, Map, Value};
use std::sync::LazyLock;

const KEY: &str = "remembered";
const GRANTS: &str = "job_grants";
const PASS: &str = "perm_pass";
const PASS_TTL: f64 = 86_400.0;

fn table(store: &Store, key: &str) -> Map<String, Value> {
    store.get(key).as_object().cloned().unwrap_or_default()
}

/// 카드에 적어 둔 이름표(여럿이면 줄바꿈으로 이은 것)를 나눈다.
pub fn split(sig: &str) -> Vec<String> {
    sig.split('\n').filter(|s| !s.is_empty()).map(str::to_string).collect()
}

pub fn missing(store: &Store, sigs: &[String]) -> Vec<String> {
    let d = table(store, KEY);
    sigs.iter().filter(|s| !d.contains_key(*s)).cloned().collect()
}

pub fn known_all(store: &Store, sigs: &[String]) -> bool {
    !sigs.is_empty() && missing(store, sigs).is_empty()
}

pub fn touch(store: &Store, sigs: &[String]) {
    let _one = store.lock();
    let mut d = table(store, KEY);
    for s in sigs {
        if let Some(x) = d.get_mut(s).filter(|x| x.is_object()) {
            x["count"] = json!(x["count"].as_i64().unwrap_or(0) + 1);
            x["last"] = json!(now());
        }
    }
    store.set(KEY, Value::Object(d));
}

/// 허용한 것을 기억한다. ask 는 그 물음의 번호(unlearn). 새로 기억했으면 true.
pub fn add(store: &Store, sigs: &[String], title: &str, what: &str, cat: &str, ask: Option<i64>) -> bool {
    let _one = store.lock();
    let mut d = table(store, KEY);
    let before = d.len();
    for s in sigs.iter().filter(|s| !s.is_empty()) {
        if !d.contains_key(s) {
            let mut x = json!({"title": title, "what": cut(what, 160), "at": now(), "count": 0});
            if !cat.is_empty() {
                x["cat"] = json!(cat);
            }
            if let Some(ask) = ask {
                x["ask"] = json!(ask);
            }
            d.insert(s.clone(), x);
        }
    }
    let new = d.len() > before;
    store.set(KEY, Value::Object(d));
    new
}

/// 그 물음에 허용하며 새로 기억한 것을 지운다. 기억한 것이 없으면 false.
pub fn unlearn(store: &Store, ask: i64) -> bool {
    let _one = store.lock();
    let mut d = table(store, KEY);
    let before = d.len();
    d.retain(|_, v| v["ask"] != ask);
    let gone = d.len() < before;
    if gone {
        store.set(KEY, Value::Object(d));
    }
    gone
}

/// 하나를 잊는다. None 이면 모두.
pub fn forget(store: &Store, sig: Option<&str>) {
    let _one = store.lock();
    let mut d = if sig.is_some() { table(store, KEY) } else { Map::new() };
    if let Some(s) = sig {
        d.remove(s);
    }
    store.set(KEY, Value::Object(d));
}

pub fn listing(store: &Store) -> Value {
    let mut out: Vec<(String, Value)> = table(store, KEY)
        .into_iter()
        .map(|(k, v)| {
            let row = json!({"sig": k, "title": v["title"], "what": v["what"], "count": v["count"].as_i64().unwrap_or(0), "cat": v["cat"], "day": day(v["at"].as_f64().unwrap_or(0.0))});
            (k, row)
        })
        .collect();
    out.sort_by(|a, b| a.0.cmp(&b.0));
    Value::Array(out.into_iter().map(|(_, v)| v).collect())
}

/// 이 일 동안 허용해 둔 것인가.
pub fn granted(store: &Store, job: i64, sigs: &[String]) -> bool {
    let d = table(store, GRANTS);
    let have: Vec<&str> = d.get(&job.to_string()).and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).collect();
    !sigs.is_empty() && sigs.iter().all(|s| have.contains(&s.as_str()))
}

pub fn grant(store: &Store, job: i64, sigs: &[String]) {
    let _one = store.lock();
    let mut d = table(store, GRANTS);
    let mut cur: Vec<Value> = d.get(&job.to_string()).and_then(Value::as_array).cloned().unwrap_or_default();
    for s in sigs.iter().filter(|s| !s.is_empty()) {
        if !cur.iter().any(|x| x == s) {
            cur.push(json!(s));
        }
    }
    let over = cur.len().saturating_sub(200);
    d.insert(job.to_string(), json!(cur[over..]));
    // 오래된 일 것은 버린다(끝난 일에는 다시 쓰이지 않는다)
    let mut ids: Vec<i64> = d.keys().filter_map(|k| k.parse().ok()).collect();
    ids.sort_unstable();
    for k in ids.iter().take(ids.len().saturating_sub(100)) {
        d.remove(&k.to_string());
    }
    store.set(GRANTS, Value::Object(d));
}

fn pass_key(tool: &str, raw: &str) -> String {
    sha256_hex(format!("{tool}\n{raw}").as_bytes())[..20].to_string()
}

/// 사람이 "이번만 해도 돼요" 를 누른 동작이면 한 번 쓰고 지운다.
pub fn pass_take(store: &Store, tool: &str, raw: &str) -> bool {
    let _one = store.lock();
    let mut d = table(store, PASS);
    let Some(x) = d.remove(&pass_key(tool, raw)) else { return false };
    store.set(PASS, Value::Object(d));
    x["until"].as_f64().unwrap_or(0.0) > now()
}

/// 같은 동작을 다음에 한 번만 지나가게 한다. 언제까지인지 돌려준다.
pub fn pass_give(store: &Store, tool: &str, raw: &str, row: i64, job: Option<i64>) -> f64 {
    let _one = store.lock();
    let mut d = table(store, PASS);
    d.retain(|_, v| v["until"].as_f64().unwrap_or(0.0) > now());
    let until = now() + PASS_TTL;
    d.insert(pass_key(tool, raw), json!({"until": until, "row": row, "job": job}));
    while d.len() > 100 {
        let Some(k) = d.keys().next().cloned() else { break };
        d.shift_remove(&k);
    }
    store.set(PASS, Value::Object(d));
    until
}

/// 설치를 기억할 이름표: 무엇을 까는지까지 같아야 같은 것이다.
pub fn install_sigs(text: &str) -> Option<Vec<String>> {
    static NEVER: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)(^|[\s;&|('\x22])(rm|del|sudo|runas|kill|taskkill|remove-item)\b|\$\(|`|\b(iex|invoke-expression|eval)\b|\|").unwrap()
    });
    if NEVER.is_match(text) || text.split_whitespace().any(secret) {
        return None;
    }
    let res = super::shell::scan(super::shell::Shell::Bash, text)?;
    let mut names: Vec<String> = res
        .progs
        .iter()
        .filter(|p| !has(progs::QUIET, &p.name) && !progs::reads(p))
        .map(|p| {
            let rest = plain(&p.args);
            let mut what: Vec<&str> = rest.iter().skip(1).take(3).copied().collect();
            what.sort_unstable();
            format!("{} {} {}", p.name, rest.first().unwrap_or(&""), what.join(" ")).trim().to_string()
        })
        .collect();
    names.sort();
    names.dedup();
    (!names.is_empty()).then(|| vec![cut(&format!("설치:{}", names.join(" + ")), 300)])
}

/// 보내기를 기억할 이름표: 무엇으로 어디에 보내는지. 알 수 없으면 None(매번 묻기).
pub fn send_sigs(res: &Scan, hosts: &[String]) -> Option<Vec<String>> {
    let (mut out, mut used) = (vec![], vec![]);
    for p in &res.progs {
        let r = plain(&p.args);
        match p.name.as_str() {
            "git" => {
                let a = git_args(&p.args);
                let g = plain(&a);
                if g.first() == Some(&"push") {
                    // 힘으로 덮거나 지우며 올리는 것은 되돌릴 수 없어 기억하지 않는다
                    if a.iter().any(|x| x.starts_with("--force") || x == "-f" || x == "--delete" || x == "-d" || x == "--mirror" || x == "--prune")
                        || g.iter().skip(2).any(|x| x.starts_with([':', '+']))
                    {
                        return None;
                    }
                    out.push(format!("보내기:git push {}", g.get(1).unwrap_or(&"origin")));
                    used.push("git push".to_string());
                } else if matches!(g.first(), Some(&"remote") | Some(&"send-email")) {
                    return None;
                }
            }
            "gh" if r.len() >= 2 && matches!(r[0], "pr" | "issue" | "release") && r[1] != "delete" => {
                out.push(format!("보내기:gh {} {}", r[0], r[1]));
                used.push(format!("gh {}", r[0]));
            }
            "gh" if !progs::reads(p) => return None,
            "scp" | "sftp" | "rsync" | "pscp" => {
                let mut hs: Vec<String> = p.args.iter().filter_map(|a| super::web::remote_host(a)).collect();
                hs.sort();
                hs.dedup();
                if hs.is_empty() {
                    return None;
                }
                out.extend(hs.iter().map(|h| format!("보내기:{} → {h}", p.name)));
                used.push(p.name.clone());
            }
            n if has(progs::WEB, n) => {
                if hosts.is_empty() {
                    return None;
                }
                out.extend(hosts.iter().map(|h| format!("보내기:{n} → {h}")));
                used.push(n.to_string());
            }
            // 다른 컴퓨터에 들어가 명령을 내리거나 메일을 보내는 것은 기억하지 않는다
            n if has(progs::SEND, n) => return None,
            _ => {}
        }
    }
    if out.is_empty() {
        return None;
    }
    out.extend(
        super::command::parts(res)
            .into_iter()
            .filter(|x| !used.contains(x) && !has(progs::FILERS, x.split(' ').next().unwrap_or("")))
            .map(|x| format!("명령:{x}")),
    );
    Some(out)
}
