//! AI 도구(Claude Code, Codex)에 달아 둔 MCP 서버: 읽기, 지금 상태, 일마다 고르기.
//! 설정의 주소와 명령에는 열쇠가 섞여 있을 수 있다. 화면과 기록에는 이름과 상태만 준다.
use super::{connect, pack, Live};
use crate::engines::{self, GATE};
use crate::os::proc;
use crate::prelude::*;
use crate::threads::text::rx;
use std::path::Path;
use std::time::Duration;

/// 상태를 알아 두고 쓰는 시간(초)
const FRESH: f64 = 300.0;
const ASK: Duration = Duration::from_secs(120);
/// 밖에서 온 설정이 쓰지 못하는 이름: plop 자신의 통로
pub const OURS: [&str; 2] = [GATE, "plop"];

rx!(LINE, r"^\s*(.+?):\s+(.*?)\s+-\s+(\S+)\s*(.*)$");
rx!(SCOPE, r"^(project:\S[^\n]{0,59}|(thread|engine|job):\S{1,60})$"); // 프로젝트 이름에는 빈칸이 있을 수 있다
rx!(TABLE, r#"(?m)^\s*\[mcp_servers\.(?:"([^"\]]+)"|([A-Za-z0-9_\-]+))\]"#);

/// 이름마다 지금 어떤지 알아 둔 것.
#[derive(Default)]
pub struct Status {
    pub at: f64,
    pub busy: bool,
    pub error: Option<&'static str>,
    /// (이름, 상태). 아직 알아보지 않았으면 None
    pub rows: Option<Vec<(String, &'static str)>>,
}

/// 사용자가 달아 둔 서버 하나.
pub struct Mine {
    pub name: String,
    pub conf: Value,
    /// 그 폴더의 일에만 붙는 것이면 폴더
    pub folder: Option<String>,
}

/// Claude Code 에 단 것: 모두에 단 것 다음에 폴더마다 단 것.
pub fn of_claude() -> Vec<Mine> {
    let all = std::fs::read_to_string(conf::ai_home().join(".claude.json")).map(|t| parse(&t)).unwrap_or_default();
    let read = |from: &Value, folder: Option<&String>| -> Vec<Mine> {
        let list = from["mcpServers"].as_object().into_iter().flatten().filter(|(k, v)| !OURS.contains(&k.as_str()) && v.is_object());
        list.map(|(k, v)| Mine { name: k.clone(), conf: v.clone(), folder: folder.cloned() }).collect()
    };
    let mut out = read(&all, None);
    out.extend(all["projects"].as_object().into_iter().flatten().flat_map(|(path, p)| read(p, Some(path))));
    out
}

/// 이 폴더에서 하는 일에 붙는 것. 같은 이름이면 그 폴더에 단 것이 먼저다.
pub fn at(cwd: &Path) -> Map<String, Value> {
    let bare = |p: &str| p.replace('\\', "/").trim_end_matches('/').to_string();
    let here = bare(&cwd.to_string_lossy());
    of_claude().into_iter().filter(|m| m.folder.as_ref().is_none_or(|f| bare(f) == here)).map(|m| (m.name, m.conf)).collect()
}

/// Codex 의 설정에 단 것의 이름.
pub fn of_codex() -> Vec<String> {
    let text = std::fs::read_to_string(conf::ai_home().join(".codex").join("config.toml")).unwrap_or_default();
    TABLE.captures_iter(&text).filter_map(|c| c.get(1).or(c.get(2)).map(|m| m.as_str().to_string())).collect()
}

/// `claude mcp list` 의 글에서 이름과 상태만. 가운데의 주소와 명령은 버린다.
pub fn read_status(said: &str) -> Vec<(String, &'static str)> {
    let state = |s: &str| {
        let has = |words: &[&str]| words.iter().any(|w| s.contains(w));
        match () {
            _ if has(&["needs auth", "authenticat"]) => "login",
            _ if has(&["not configured"]) => "install",
            _ if has(&["fail", "error", "✗"]) => "broken",
            _ if has(&["connected", "✔", "✓"]) => "ready",
            _ => "broken",
        }
    };
    let row = |line: &str| LINE.captures(line).map(|c| (head(c[1].trim(), 80), state(&format!("{} {}", &c[3], &c[4]).to_lowercase())));
    said.lines().filter_map(row).collect()
}

/// 알아 둔 것이 오래되었으면 뒤에서 다시 알아본다.
pub fn refresh(app: &A, force: bool) {
    let old = |s: &Status| s.rows.is_none() || now() - s.at > FRESH;
    let live = app.of::<Live>();
    if !(force || old(&live.servers.lock())) {
        return;
    }
    let app = app.clone();
    App::thread("mcp-status", move || {
        crate::pieces::safely("extend", "MCP 상태 보기", || look(&app));
    });
}

/// 지금 알아보게 하고, 답을 기다리는 사람이 있어 limit 까지만 기다린다.
pub fn wait(app: &A, limit: Duration) {
    let began = now();
    refresh(app, true);
    let live = app.of::<Live>();
    while live.servers.lock().at < began && now() - began < limit.as_secs_f64() {
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// 지금 알아본다. 서버를 하나씩 켜 보는 물음이라 몇 초에서 몇십 초가 걸린다. 이미 알아보는 중이면 그 답을 쓴다.
pub fn look(app: &A) {
    let live = app.of::<Live>();
    if std::mem::replace(&mut live.servers.lock().busy, true) {
        return;
    }
    let (mut got, first) = std::thread::scope(|t| {
        let first = t.spawn(|| if cfg!(test) { None } else { engines::claude_opens(ASK) });
        (ask(), first.join().ok().flatten())
    });
    let (tools, shut) = first.unwrap_or_default();
    for row in got.iter_mut().flatten().filter(|r| shut.contains(&r.0)) {
        row.1 = "login";
    }
    crate::connectors::listed(&app.store, got.as_deref().map_err(|e| *e));
    crate::connectors::met(&app.store, "claude", &tools, &shut);
    {
        let mut s = live.servers.lock();
        s.busy = false;
        s.at = now();
        s.error = got.as_ref().err().copied();
        s.rows = Some(got.unwrap_or_default());
    }
    connect::settle(app);
    app.store.changed();
}

fn ask() -> Result<Vec<(String, &'static str)>, &'static str> {
    // 시험에서는 진짜 프로그램을 부르지 않는다. 시험이 상태를 바로 넣는다
    let mut cmd = if cfg!(test) { None } else { engines::claude_command(&["mcp", "list"]) }.ok_or(pc!("이 PC 에서 Claude Code 를 찾지 못했어요."))?;
    match proc::output(&mut cmd, None, ASK) {
        Ok(o) if o.ok() => Ok(read_status(&o.out)),
        Ok(_) => Err("Claude Code 가 MCP 상태를 알려 주지 못했어요."),
        Err(_) => Err("Claude Code 를 켜지 못했어요."),
    }
}

/// 아는 상태. 모르면 None.
pub fn state_of(app: &A, name: &str) -> Option<&'static str> {
    app.of::<Live>().servers.lock().rows.as_ref()?.iter().find(|(n, _)| n == name).map(|(_, s)| *s)
}

// ---------------------------------------------------------------- 일마다 고르기
/// 끈 서버의 이름.
pub fn off() -> Vec<String> {
    words(&conf::get()["job_kit"]["mcp_off"])
}

pub fn words(v: &Value) -> Vec<String> {
    v.as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect()
}

/// 범위에서 고른 것 (쓰기, 빼기).
pub fn picked(scope: &str) -> (Vec<String>, Vec<String>) {
    let p = &conf::get()["job_kit"]["mcp_pick"][scope];
    (words(&p["use"]), words(&p["skip"]))
}

/// 이 컴퓨터에 달아 둔 서버와 받은 서버의 이름 모두.
pub fn names() -> Vec<String> {
    let mut all: Vec<String> = of_claude().into_iter().map(|m| m.name).chain(of_codex()).chain(pack::servers().into_iter().map(|p| p.name)).collect();
    all.sort();
    all.dedup();
    all
}

/// 고를 수 있는 서버 모두와 이 범위에서 고른 값.
pub fn pick_view(scope: &str) -> Value {
    let names = names();
    let ((used, skipped), off) = (picked(scope), off());
    let choice = |n: &String| match (used.contains(n), skipped.contains(n)) {
        (true, _) => json!(true),
        (_, true) => json!(false),
        _ => Value::Null,
    };
    json!({"scope": scope, "items": names.iter().map(|n| json!({"name": n, "use": choice(n), "off": off.contains(n)})).collect::<Vec<_>>()})
}

/// 이름이 바뀐 프로젝트에서 고른 것을 새 이름으로. 새 이름에서 고른 것이 있으면 그것을 둔다.
pub fn project_renamed(from: &str, to: &str) -> Result<(), String> {
    let mut all = conf::get()["job_kit"]["mcp_pick"].as_object().cloned().unwrap_or_default();
    let Some(picked) = all.shift_remove(&format!("project:{from}")) else { return Ok(()) };
    all.entry(format!("project:{to}")).or_insert(picked);
    conf::patch("job_kit", json!({"mcp_pick": all}))
}

/// 이 범위에서 쓰기(true), 빼기(false), 고르지 않음(null).
pub fn pick(scope: &str, name: &str, want: Option<bool>) -> Result<Value, Bad> {
    if !SCOPE.is_match(scope) {
        return bad(400, "scope 는 project:<이름>·thread:<번호>·engine:<이름>·job:<번호> 예요.");
    }
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 80 {
        return bad(400, "MCP 이름이 필요해요.");
    }
    let (mut used, mut skipped) = picked(scope);
    used.retain(|n| n != name);
    skipped.retain(|n| n != name);
    match want {
        Some(true) => used.push(name.into()),
        Some(false) => skipped.push(name.into()),
        None => {}
    }
    let mut all = conf::get()["job_kit"]["mcp_pick"].as_object().cloned().unwrap_or_default();
    let now = json!({"use": used, "skip": skipped});
    if used.is_empty() && skipped.is_empty() {
        all.shift_remove(scope);
    } else {
        all.insert(scope.into(), now.clone());
    }
    conf::patch("job_kit", json!({"mcp_pick": all})).map_err(|e| Bad::new(500, e))?;
    Ok(json!({"scope": scope, "pick": now}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_names_and_states_are_kept_from_the_list() {
        let said = "Checking MCP server health...\n\nclaude.ai Notion: https://mcp.notion.com/mcp - ✓ Connected\nnotes: npx -y notes --key sk-secret - ✗ Failed to connect\n\
                    linear: https://mcp.linear.app/mcp (HTTP) - ! Needs authentication\nold: x - ? Not configured\n";
        let got = read_status(said);
        assert_eq!(
            got.iter().map(|(n, s)| (n.as_str(), *s)).collect::<Vec<_>>(),
            [("claude.ai Notion", "ready"), ("notes", "broken"), ("linear", "login"), ("old", "install")]
        );
        assert!(!format!("{got:?}").contains("secret"));
    }

    #[test]
    fn a_server_of_one_folder_stays_in_that_folder() {
        crate::temp::data("servers");
        let own = json!({"mcpServers": {"notes": {"command": "a"}, "plop": {"command": "x"}}, "projects": {"/work/shop": {"mcpServers": {"notes": {"command": "b"}, "db": {"command": "c"}}}}});
        write_file(&conf::ai_home().join(".claude.json"), own.to_string().as_bytes()).unwrap();
        assert_eq!(json!(at(Path::new("/work/blog"))), json!({"notes": {"command": "a"}}));
        assert_eq!(json!(at(Path::new("/work/shop/"))), json!({"notes": {"command": "b"}, "db": {"command": "c"}}));
    }

    #[test]
    fn codex_tables_are_read_by_name() {
        crate::temp::data("servers");
        let toml = "model = \"x\"\n[mcp_servers.docs]\ncommand = \"a\"\n[mcp_servers.docs.env]\nKEY = \"v\"\n[mcp_servers.\"my tool\"]\nurl = \"b\"\n";
        write_file(&conf::ai_home().join(".codex/config.toml"), toml.as_bytes()).unwrap();
        assert_eq!(of_codex(), ["docs", "my tool"]);
    }

    #[test]
    fn a_choice_belongs_to_one_scope() {
        crate::temp::data("servers");
        assert_eq!(pick("project:여행", "notes", Some(false)).unwrap()["pick"], json!({"use": [], "skip": ["notes"]}));
        assert_eq!(pick("project:여행", "notes", Some(true)).unwrap()["pick"], json!({"use": ["notes"], "skip": []}));
        assert_eq!(picked("project:여행").0, ["notes"]);
        pick("project:여행", "notes", None).unwrap();
        assert_eq!(conf::get()["job_kit"]["mcp_pick"], json!({}));
        assert_eq!(pick("모두", "notes", None).unwrap_err().code, 400);
        assert_eq!(pick("job:1", " ", None).unwrap_err().code, 400);
    }
}
