//! 적어 둔 동작 하나를 뒤에서 실행한다. 되었는지는 확인(check)으로 다시 본다.
use super::*;

const TICK: Duration = Duration::from_secs(2);

/// (됐나, 화면에 보일 말)
type Told = (bool, String);

fn secs(v: &Value, default: u64) -> Duration {
    Duration::from_secs(v.as_u64().unwrap_or(default))
}

/// 터미널 꾸밈 글자와 진행 표시 줄을 걷어 낸다.
fn plain(text: &str) -> String {
    static PAINT: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| regex::Regex::new(r"\x1b\[[0-9;?]*[A-Za-z]").expect("고정된 꼴"));
    let text = PAINT.replace_all(text, "");
    let lines: Vec<&str> = text.lines().map(|l| l.rsplit('\r').next().unwrap_or(l).trim()).filter(|l| !l.is_empty()).collect();
    let text = lines.join("\n");
    let skip = text.chars().count().saturating_sub(300);
    text.chars().skip(skip).collect()
}

/// 한 걸음. 되어 있으면 건너뛰는 것(unless)과 실패해도 되는 것(optional)은 객체로 적는다.
fn step(act: &Value, step: &Value) -> Result<String, String> {
    let done = step["unless"].is_object() && check(&step["unless"]) == "on";
    if done {
        return Ok(String::new());
    }
    let words = if step.is_object() { &step["run"] } else { step };
    let Some(mut cmd) = command(words) else { return Err("설정에 적힌 명령을 읽지 못했어요.".into()) };
    cmd.current_dir(act["cwd"].as_str().map_or_else(conf::home, conf::expand));
    let failed = |e: std::io::Error| match e.kind() {
        std::io::ErrorKind::TimedOut => "너무 오래 걸려 멈췄어요.".to_string(),
        _ => format!("실행하지 못했어요: {}", cut(&e.to_string(), 160)),
    };
    if truthy(&act["detach"]) {
        return os::proc::leave(&mut cmd).map(|_| String::new()).map_err(failed);
    }
    let o = os::proc::output(&mut cmd, None, secs(&act["timeout"], 300)).map_err(failed)?;
    let said = plain(&format!("{}\n{}", o.out, o.err));
    match o.ok() || truthy(&step["optional"]) {
        true => Ok(said),
        false => Err(said),
    }
}

fn act(how: &Value, act: &Value) -> Told {
    let mut said = String::new();
    for s in act["steps"].as_array().into_iter().flatten() {
        match step(act, s) {
            Ok(text) => said = text,
            Err(text) => return (false, text),
        }
    }
    let Some(want) = act["expect"].as_str() else { return (true, said) };
    let end = Instant::now() + secs(&act["wait"], 30);
    while check(how) != want {
        if Instant::now() >= end {
            let text = if said.is_empty() { "명령은 실행했지만 아직 상태가 바뀌지 않았어요.".into() } else { said };
            return (false, text);
        }
        std::thread::sleep(TICK);
    }
    (true, said)
}

/// 바로 답하고 뒤에서 한다. 끝나면 화면에 알린다.
pub fn start(app: &A, rq: &Rq) -> Res {
    let (id, action) = (rq.s(0).to_string(), rq.s(1).to_string());
    let Some(c) = find(&id).filter(|c| c["actions"][&action].is_object()) else { return bad(409, "그런 동작은 없어요.") };
    let panel = app.of::<Panel>();
    {
        let mut all = panel.doing.lock();
        let now = all.entry(id.clone()).or_default();
        if now.busy.is_some() {
            return bad(409, "지금 다른 동작을 하는 중이에요.");
        }
        now.busy = Some(action.clone());
    }
    let app = app.clone();
    App::thread("control", move || {
        let (ok, text) = act(&c["check"], &c["actions"][&action]);
        let last = json!({"at": fmt("%Y-%m-%d %H:%M", now()), "ok": ok, "text": text, "action": action});
        panel.doing.lock().insert(id, Doing { busy: None, last, seen: None });
        told(&app, true);
    });
    Ok(json!({"ok": true, "started": true}).into())
}
