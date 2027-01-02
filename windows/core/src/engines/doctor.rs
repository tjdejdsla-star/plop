//! AI 하나의 사정(server/aiops.py): 진단 글, 실행 파일과 인자 바꾸기, 구독 대신 다른 열쇠로 돌리기.
use super::*;
use crate::conf;
use crate::os::proc;
use crate::prelude::{bad, Bad, Res, Router, Rq};
use crate::threads::text::rx;

const MOST_ARGS: usize = 20;

rx!(SECRETISH, r"(?i)sk-[A-Za-z0-9]|(key|token|secret|password)\s*=");
// 허락과 울타리를 푸는 인자. 이것으로 plop 의 확인을 지나칠 수 있다
rx!(
    LOOSENS,
    r"(?i)^(--?(dangerously|yolo|permission|allow|disallow|settings|setting-|add-dir|sandbox|bypass|full-auto|ask-for-approval|approval|mcp|config|plugin|strict)|-[csay]$)"
);

fn known(name: &str) -> Result<Value, Bad> {
    set::confs().remove(name).ok_or(Bad::new(404, "그런 AI 는 없어요."))
}

/// `--version` 의 첫 줄. 답하지 않으면 None.
pub(super) fn version(place: &str) -> Option<String> {
    let p = find::program(&find::Look { name: "", env: "", dirs: Vec::new, inside: Vec::new }, place)?;
    let out = proc::output(p.command().arg("--version").current_dir(conf::home()), None, Duration::from_secs(10)).ok()?;
    let said = if out.out.trim().is_empty() { &out.err } else { &out.out };
    (out.code == 0).then(|| head(said.trim().lines().next().unwrap_or("").trim(), 80)).filter(|l| !l.is_empty())
}

/// 그 AI 의 프로그램이 이 판 이상인가. 알 수 없으면 아니다.
pub fn at_least(e: &dyn Engine, least: [u32; 3]) -> bool {
    e.place().as_deref().and_then(version).as_deref().and_then(numbers).is_some_and(|have| have >= least)
}

/// "2.1.355 (Claude Code)", "codex-cli 0.180.0" 에서 판의 세 수.
pub(super) fn numbers(said: &str) -> Option<[u32; 3]> {
    let word = said.split_whitespace().find(|w| w.starts_with(|c: char| c.is_ascii_digit()))?;
    let mut n = word.split(['.', '-', '+']).map(|n| n.parse().ok());
    Some([n.next()??, n.next()??, n.next()??])
}

// ---------------------------------------------------------------- 진단
fn lines(app: &A, name: &str, c: &Value) -> Vec<String> {
    let (s, e) = (&app.store, get(name));
    let mut out = vec![format!("AI: {name} ({}){}", st(&c["type"]), if truthy(&c["off"]) { " · 꺼 둠" } else { "" })];
    let place = e.as_ref().and_then(|e| e.place());
    out.push(format!("경로: {}", place.as_deref().unwrap_or("찾지 못했어요")));
    if let Some(p) = place.as_deref().filter(|p| std::path::Path::new(p).is_file()) {
        out.push(format!("판: {}", version(p).as_deref().unwrap_or("알 수 없어요")));
    }
    let args = set::extra_args(c);
    if !st(&c["bin"]).is_empty() || !args.is_empty() {
        out.push(format!("바꾼 실행: {} {}", c["bin"].as_str().unwrap_or("(기본)"), args.join(" ")).trim_end().into());
    }
    if let Some(key) = c["via"]["key"].as_str() {
        let base = c["via"]["base_url"].as_str().map(|b| format!(" · {b}")).unwrap_or_default();
        out.push(format!("다른 키로 실행: 키 이름 {key}{base}"));
    }
    let link = link::of_engine(&link::state(app), name).map(|l| st(&l["say"]).to_string()).filter(|s| !s.is_empty());
    let can = if e.is_some_and(|e| e.available()) { "쓸 수 있음" } else { "쓸 수 없음" };
    out.push(format!("상태: {}", link.unwrap_or_else(|| can.into())));
    if let Some(r) = s.one("SELECT COUNT(*) n, SUM(ok) good FROM runs WHERE engine=? AND started>?", (name, now() - 86400.0)).filter(|r| r.i("n") > 0) {
        out.push(format!("최근 하루 실행: {}번 · 성공 {}번", r.i("n"), r.i("good")));
    }
    let bad = s.one("SELECT id,error FROM jobs WHERE engine=? AND IFNULL(error,'')<>'' ORDER BY IFNULL(finished,0) DESC LIMIT 1", [name]);
    let last = bad.map(|r| format!("일 #{} · {}", r.i("id"), head(&one_line(r.s("error")), 160)));
    out.push(format!("마지막 오류: {}", last.as_deref().unwrap_or("없어요")));
    out
}

/// 사용자가 남에게 보여 줄 글이라 비밀과 집 폴더의 자리를 가린다.
fn diag(app: &A, rq: &Rq) -> Res {
    let c = known(rq.s(0))?;
    let home = conf::home().to_string_lossy().into_owned();
    let text = crate::store::scrub(&lines(app, rq.s(0), &c).join("\n"), 0).replace(&home, "~");
    Ok(json!({"engine": rq.s(0), "lines": text.lines().collect::<Vec<_>>(), "text": text}).into())
}

// ---------------------------------------------------------------- 실행 파일과 인자
fn shown(name: &str) -> Value {
    let c = set::conf_of(name);
    let found = get(name).and_then(|e| e.place());
    json!({"cmd": c["bin"], "args_extra": set::extra_args(&c), "found": found})
}

/// 한 AI 의 설정에서 이 칸들만 바꾼다. Null 이면 지운다.
fn put(app: &A, name: &str, patch: Value) -> Result<(), Bad> {
    let mut engines = conf::get()["engines"].as_object().cloned().unwrap_or_default();
    let mine = engines.entry(name).or_insert_with(|| json!({}));
    for (k, v) in patch.as_object().into_iter().flatten() {
        mine[k] = v.clone();
    }
    if let Some(m) = mine.as_object_mut() {
        m.retain(|_, v| !v.is_null());
    }
    conf::save(json!({"engines": engines})).map_err(|e| Bad::new(400, format!("설정에 넣지 못했어요: {}", head(&e, 120))))?;
    find::forget();
    super::warm::close(app); // 앞의 설정으로 켜 둔 것
    app.store.changed();
    Ok(())
}

fn args_of(v: &Value) -> Result<Vec<String>, Bad> {
    let list: Option<Vec<String>> = v.as_array().and_then(|l| l.iter().map(|a| a.as_str().map(String::from)).collect());
    let fits = |a: &String| (1..=200).contains(&a.chars().count()) && !a.contains(['\n', '\r', '\0']);
    let Some(list) = list.filter(|l| l.len() <= MOST_ARGS && l.iter().all(fits)) else { return bad(400, "args_extra 는 글 20개까지의 목록이에요.") };
    if list.iter().any(|a| SECRETISH.is_match(a)) {
        return bad(400, "인자에 키 같은 값이 보여요. 키는 키 보관소에 넣고 via 로 이어 주세요.");
    }
    if list.iter().any(|a| LOOSENS.is_match(a)) {
        return bad(400, "권한이나 샌드박스를 바꾸는 인자는 넣을 수 없어요.");
    }
    Ok(list)
}

fn set_run(app: &A, rq: &Rq) -> Res {
    let (name, d) = (rq.s(0), rq.json()?);
    let c = known(name)?;
    let mut patch = json!({});
    if d.get("args_extra").is_some() {
        let list = args_of(&d["args_extra"])?;
        patch["args_extra"] = if list.is_empty() { Value::Null } else { json!(list) };
    }
    if let Some(cmd) = d.get("cmd").filter(|cmd| **cmd != c["bin"]) {
        patch["bin"] = match st(cmd).trim() {
            "" => Value::Null,
            cmd => {
                let path = conf::expand(cmd);
                if !path.is_absolute() || !path.is_file() {
                    return bad(400, format!("실행할 수 있는 파일이 아니에요: {}", head(cmd, 200)));
                }
                let place = path.to_string_lossy().into_owned();
                if version(&place).is_none() {
                    return bad(400, format!("{} --version 이 답하지 않아요.", path.file_name().unwrap_or_default().to_string_lossy()));
                }
                json!(place)
            }
        };
    }
    put(app, name, patch)?;
    Ok(shown(name).into())
}

// ---------------------------------------------------------------- 다른 열쇠로 돌리기
/// {key, base_url?} 로 켜고 {"on": false} 로 끈다. 설정에는 키의 이름만 남는다.
fn set_via(app: &A, rq: &Rq) -> Res {
    let (name, d) = (rq.s(0), rq.json()?);
    let c = known(name)?;
    if !["claude_code", "codex"].contains(&st(&c["type"])) {
        return bad(400, "이 AI는 아직 다른 키로 실행할 수 없어요(Claude Code·Codex 만 돼요).");
    }
    let via = if d["on"] == false {
        Value::Null
    } else {
        let (key, base) = (st(&d["key"]), st(&d["base_url"]).trim());
        if crate::keybox::value(key).is_none() {
            return bad(400, "키 보관소에 그 이름의 키가 없어요.");
        }
        if !base.is_empty() && !more::fits(base, true) {
            return bad(400, pc!("base_url 은 https:// 주소(또는 이 PC 안의 http://127.0.0.1)여야 해요."));
        }
        json!({"key": key, "base_url": Some(base).filter(|b| !b.is_empty())})
    };
    put(app, name, json!({"via": via}))?;
    Ok(json!({"ok": true, "via": via}).into())
}

pub fn routes(r: &mut Router) {
    r.get("/engines/{s}/diag", diag);
    r.get("/engines/{s}/run", |_, rq| known(rq.s(0)).map(|_| shown(rq.s(0)).into()));
    r.post("/engines/{s}/run", set_run);
    r.post("/engines/{s}/via", set_via);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engines::tests::fake;
    use crate::testing::Plop;

    fn home() -> Plop {
        let p = Plop::new();
        crate::temp::data("doctor");
        p
    }

    #[test]
    fn an_argument_that_loosens_the_rules_is_refused() {
        for bad in [
            "--dangerously-skip-permissions",
            "--permission-mode",
            "-c",
            "--config",
            "--mcp-config=x",
            "--sandbox",
            "--add-dir",
            "--settings",
            "sk-abc",
            "token=abc",
            "a\nb",
            "",
        ] {
            assert!(args_of(&json!([bad])).is_err(), "{bad}");
        }
        assert_eq!(args_of(&json!(["--verbose", "--model-timeout", "30"])).unwrap().len(), 3);
        assert!(args_of(&json!("--verbose")).is_err() && args_of(&json!(vec!["a"; 21])).is_err());
    }

    #[test]
    fn another_program_is_taken_only_when_it_answers() {
        let p = home();
        let fake = fake("fake_claude.py");
        let set = |d: Value| p.call("POST", "/engines/claude/run", d);
        assert_eq!(set(json!({"cmd": conf::data().join("none").to_string_lossy()})), Err(400));
        assert_eq!(set(json!({"cmd": "claude"})), Err(400));
        assert_eq!(set(json!({"args_extra": ["--debug-file"]})).unwrap()["args_extra"], json!(["--debug-file"]));
        let out = set(json!({"cmd": fake}));
        assert!(out == Err(400) || st(&out.unwrap()["cmd"]) == fake);
        assert_eq!(set(json!({"cmd": "", "args_extra": []})).unwrap()["cmd"], Value::Null);
        assert_eq!(p.call("GET", "/engines/none/run", Value::Null), Err(404));
    }

    #[test]
    fn a_borrowed_key_is_named_but_never_shown() {
        let p = home();
        crate::keybox::put(p.store(), &json!({"name": "work-key", "value": "sk-very-secret"})).unwrap();
        let set = |name: &str, d: Value| p.call("POST", &format!("/engines/{name}/via"), d);
        assert_eq!(set("claude", json!({"key": "none"})), Err(400));
        assert_eq!(set("claude", json!({"key": "work-key", "base_url": "http://api.example"})), Err(400));
        assert_eq!(set("gemini", json!({"key": "work-key"})), Err(400));
        let out = set("claude", json!({"key": "work-key", "base_url": "https://api.example"})).unwrap();
        assert_eq!(out["via"], json!({"key": "work-key", "base_url": "https://api.example"}));
        assert_eq!(set::via(&set::conf_of("claude")).unwrap().key, "sk-very-secret");
        let said = p.call("GET", "/engines/claude/diag", Value::Null).unwrap();
        assert!(st(&said["text"]).contains("work-key") && !format!("{said}{}", conf::get()).contains("secret"));
        assert_eq!(set("claude", json!({"on": false})).unwrap()["via"], Value::Null);
        assert!(set::via(&set::conf_of("claude")).is_none());
        crate::os::secret_del("keybox/work-key");
    }
}
