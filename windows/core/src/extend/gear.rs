//! 일하는 AI 하나에 붙일 것 고르기: 꾸러미 폴더, MCP 서버, 그리고 AI 에게 알릴 말.
//! 좁은 범위에서 고른 것이 넓은 범위를 이긴다: AI → 프로젝트 → 스레드 → 일.
use super::pack::{self, Pack};
use super::{look, servers};
use crate::engines::Engine;
use crate::permissions::levels::{self, Level};
use crate::prelude::*;
use regex::Regex;
use std::path::{Path, PathBuf};

const SKILLS: usize = 8;
/// 일이 plop 에게 다시 부탁하는 서버의 이름
const PLOP: &str = "plop";
/// Codex 는 1분쯤 지나면 도구를 끊는다. plop 의 도구는 사용자의 답을 기다릴 때가 있다
const PATIENCE: u64 = 300;
/// 필요한 권한의 화면 말
pub const NEEDS: [(&str, &str); 3] = [("read", "읽기만"), ("write", "만들고 고치기"), ("run", "명령 실행하기")];

/// AI 프로그램이 제 방식으로 붙인다.
#[derive(Clone, Debug, Default)]
pub struct Gear {
    /// Claude 플러그인 꼴의 폴더
    pub packs: Vec<PathBuf>,
    /// 붙일 MCP 서버. 열쇠가 들어 있을 수 있어 명령줄과 기록에 쓰지 않는다
    pub servers: Map<String, Value>,
    /// 그 AI 의 설정에 있지만 이 일에서는 뺄 서버
    pub off: Vec<String>,
}

/// 필요한 권한의 화면 말.
pub fn need_word(need: &str) -> &'static str {
    NEEDS.iter().find(|(id, _)| *id == need).map_or("", |(_, w)| w)
}

/// 이 일의 사정.
struct Job<'a> {
    text: String,
    scopes: Vec<String>,
    reads_only: bool,
    level: &'static str,
    engine: &'a dyn Engine,
}

/// 이 일에 붙일 것과, 일 글에 덧붙일 말. chrome 은 plop 의 확장으로 사용자의 Chrome 을 쥐여 주나.
pub fn for_job(app: &A, j: &Row, engine: &dyn Engine, cwd: &Path, chrome: bool) -> (Gear, String) {
    if ["review", "quick"].contains(&j.s("kind")) {
        return (Gear::default(), String::new());
    }
    let facts = levels::facts(&app.store, Some(j));
    let level = levels::effective(&conf::get(), &app.store, &facts).0;
    let mut scopes = vec![format!("engine:{}", engine.name())];
    scopes.extend(Some(&facts.project).filter(|p| !p.is_empty()).map(|p| format!("project:{p}")));
    scopes.extend(facts.thread.map(|t| format!("thread:{t}")));
    scopes.push(format!("job:{}", j.i("id")));
    let text = format!("{}\n{}\n{}", j.s("title"), j.s("raw"), j.s("followup"));
    let (mut gear, mut note) = gather(&Job { text, scopes, reads_only: level == Level::Read, level: level.label(), engine }, cwd);
    // plop 자신의 화면은 docs/디자인.md 를 그대로 따른다(own.md)
    if crate::own::home(&app.store, j).is_none() {
        note += &look::told(&format!("{}\n{}\n{}", j.s("title"), j.s("raw"), j.s("followup")));
    }
    gear.servers = crate::project::servers(app, j, gear.servers);
    gear.servers.extend(crate::agents::server(app, j.i("id"), chrome).map(|s| (PLOP.to_string(), s)));
    (gear, note)
}

fn gather(job: &Job, cwd: &Path) -> (Gear, String) {
    let mut held = vec![];
    let skipped = servers::words(&conf::get()["job_kit"]["skip"]);
    let mut fits = |name: &str, note: &Value| {
        if skipped.iter().any(|s| s == name) || !matches(&note["rule"], &job.text) {
            return false;
        }
        let need = st(&note["needs"]);
        if job.reads_only && need != "read" {
            held.push(format!("{name} 는 '{}' 권한이 필요해 이 일({})에는 붙이지 않았어요", need_word(need), job.level));
            return false;
        }
        true
    };
    let packs: Vec<Pack> = pack::packs().into_iter().filter(|p| fits(&p.name, &p.note) && pack::untouched(p)).collect();
    let received: Vec<_> = pack::servers().into_iter().filter(|s| fits(&s.name, &s.note)).collect();
    pack::freshen();
    let mut dirs: Vec<PathBuf> = packs.into_iter().map(|p| p.dir).collect();
    dirs.extend(Some(pack::mine_dir()).filter(|d| d.join("skills").is_dir()));
    let mut gear = Gear { packs: dirs, ..Gear::default() };
    attach_servers(&mut gear, job, cwd, received);
    let mut note = String::new();
    if job.engine.kind() != "claude_code" {
        note += &skills_note(&gear.packs);
    }
    if !held.is_empty() {
        note += &format!("\n\n[못 붙인 것] {}", held[..held.len().min(4)].join("; "));
    }
    (gear, note)
}

/// 받을 때 정한 말에 이 일의 글이 맞나.
fn matches(rule: &Value, text: &str) -> bool {
    let rule = st(rule);
    rule.is_empty() || rule == "." || Regex::new(&format!("(?i){rule}")).is_ok_and(|re| re.is_match(text))
}

/// 제 설정을 스스로 읽는 AI(Codex, Gemini)에게는 받은 것과 고른 것만 더하고, 뺄 것은 이름으로 알린다.
fn attach_servers(gear: &mut Gear, job: &Job, cwd: &Path, received: Vec<pack::Server>) {
    let (mut skip, mut want) = (servers::off(), vec![]);
    // 맞는 일에만 붙이기로 한 것. 서버마다 프로그램이 하나씩 켜져서, 쓰지 않을 일에 붙이면 느려지기만 한다
    let ruled = &conf::get()["job_kit"]["rules"];
    skip.extend(ruled.as_object().into_iter().flatten().filter(|(_, rule)| !matches(rule, &job.text)).map(|(n, _)| n.clone()));
    for scope in &job.scopes {
        let (used, skipped) = servers::picked(scope);
        want.retain(|n| !skipped.contains(n));
        skip.retain(|n| !used.contains(n));
        want.extend(used);
        skip.extend(skipped);
    }
    let own = servers::at(cwd);
    if job.engine.kind() == "claude_code" {
        gear.servers.extend(own.clone());
    }
    gear.servers.extend(received.into_iter().map(|s| (s.name.clone(), pack::with_keys(&s))));
    for name in &want {
        let from = || own.get(name).cloned().or_else(|| pack::servers().into_iter().find(|s| s.name == *name).map(|s| pack::with_keys(&s)));
        if let Some(conf) = (!gear.servers.contains_key(name)).then(from).flatten() {
            gear.servers.insert(name.clone(), conf);
        }
    }
    gear.servers.retain(|n, _| !skip.contains(n) && !servers::OURS.contains(&n.as_str()));
    gear.off = skip;
}

/// 설정의 이름에 그대로 적을 수 있는 이름인가.
fn simple(n: &str) -> bool {
    n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// Codex 의 설정 꼴로: 붙일 것은 통째로, 뺄 것은 끄는 표시로.
pub fn for_codex(g: &Gear) -> Vec<(String, Value)> {
    let on = g.servers.iter().map(|(n, c)| (n.replace('.', "-"), c)).filter(|(n, _)| simple(n)).map(|(n, c)| {
        let mut own = json!({});
        for (from, to) in [("command", "command"), ("args", "args"), ("env", "env"), ("url", "url"), ("headers", "http_headers")] {
            if !c[from].is_null() {
                own[to] = c[from].clone();
            }
        }
        if n == PLOP {
            own["tool_timeout_sec"] = json!(PATIENCE);
        }
        (format!("mcp_servers.{n}"), own)
    });
    // Codex 가 모르는 이름을 끄려 하면 설정이 깨졌다고 한다
    let known = servers::of_codex();
    let off = g.off.iter().filter(|n| simple(n) && known.contains(n)).map(|n| (format!("mcp_servers.{n}.enabled"), json!(false)));
    on.chain(off).collect()
}

/// Agent Client Protocol 의 꼴로.
pub fn for_acp(g: &Gear) -> Value {
    let pairs = |v: &Value| -> Value { v.as_object().into_iter().flatten().map(|(k, v)| json!({"name": k, "value": v})).collect() };
    let one = |(name, c): (&String, &Value)| match c["url"].as_str() {
        Some(url) => json!({"type": if c["type"] == "sse" { "sse" } else { "http" }, "name": name, "url": url, "headers": pairs(&c["headers"])}),
        None => {
            json!({"name": name, "command": c["command"], "args": if c["args"].is_array() { c["args"].clone() } else { json!([]) }, "env": pairs(&c["env"])})
        }
    };
    g.servers.iter().map(one).collect()
}

/// Claude 밖의 AI 는 플러그인을 모른다. 스킬 파일의 자리를 알려 준다.
fn skills_note(packs: &[PathBuf]) -> String {
    let files: Vec<String> = packs.iter().flat_map(|d| pack::skill_files(d)).take(SKILLS).map(|f| format!("- {}", f.display())).collect();
    if files.is_empty() {
        return String::new();
    }
    format!("\n\n[꾸러미 스킬] 이 일에 맞는 쓰는 법 파일이다. 맞으면 먼저 읽고 따른다(아니면 무시).\n{}", files.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn job<'a>(engine: &'a dyn Engine, text: &str, reads_only: bool) -> Job<'a> {
        Job {
            text: text.into(),
            scopes: vec![format!("engine:{}", engine.name()), "project:여행".into(), "job:3".into()],
            reads_only,
            level: "Read only",
            engine,
        }
    }

    fn put(name: &str, note: Value) {
        write_file(&pack::servers_dir().join(format!("{name}.json")), note.to_string().as_bytes()).unwrap();
    }

    fn names(g: &Gear) -> Vec<&str> {
        g.servers.keys().map(String::as_str).collect()
    }

    #[test]
    fn a_job_gets_what_fits_its_words_and_its_level() {
        crate::temp::data("gear");
        put("maps", json!({"server": {"url": "https://maps.example/mcp"}, "rule": "지도|길", "needs": "read"}));
        put("shell", json!({"server": {"command": "x"}, "rule": ".", "needs": "run"}));
        let claude = crate::engines::get("claude").unwrap();
        let at = Path::new("/work");
        assert_eq!(names(&gather(&job(claude.as_ref(), "지도를 그려 줘", false), at).0), ["maps", "shell"]);
        assert_eq!(names(&gather(&job(claude.as_ref(), "표를 만들어 줘", false), at).0), ["shell"]);
        let (gear, note) = gather(&job(claude.as_ref(), "지도를 그려 줘", true), at);
        assert_eq!(names(&gear), ["maps"]);
        assert_eq!(note, "\n\n[못 붙인 것] shell 는 '명령 실행하기' 권한이 필요해 이 일(Read only)에는 붙이지 않았어요");
    }

    #[test]
    fn each_ai_gets_servers_in_its_own_shape() {
        crate::temp::data("gear");
        write_file(&conf::ai_home().join(".codex/config.toml"), b"[mcp_servers.old]\ncommand = \"x\"\n").unwrap();
        let mut servers = json!({"a.b": {"command": "x", "env": {"K": "v"}}, "web": {"url": "https://a.example", "headers": {"H": "v"}}});
        let g = Gear { servers: servers.as_object().cloned().unwrap(), off: vec!["old".into(), "unknown".into()], ..Gear::default() };
        assert_eq!(
            for_codex(&g),
            [
                ("mcp_servers.a-b".to_string(), json!({"command": "x", "env": {"K": "v"}})),
                ("mcp_servers.web".to_string(), json!({"url": "https://a.example", "http_headers": {"H": "v"}})),
                ("mcp_servers.old.enabled".to_string(), json!(false)),
            ]
        );
        assert_eq!(
            for_acp(&g),
            json!([
                {"name": "a.b", "command": "x", "args": [], "env": [{"name": "K", "value": "v"}]},
                {"type": "http", "name": "web", "url": "https://a.example", "headers": [{"name": "H", "value": "v"}]},
            ])
        );
        servers = json!({"plop": {"command": "plop", "args": ["tools"]}});
        let g = Gear { servers: servers.as_object().cloned().unwrap(), ..Gear::default() };
        assert_eq!(for_codex(&g), [("mcp_servers.plop".to_string(), json!({"command": "plop", "args": ["tools"], "tool_timeout_sec": PATIENCE}))]);
    }

    #[test]
    fn the_narrow_choice_wins_over_the_wide_one() {
        crate::temp::data("gear");
        let own = json!({"mcpServers": {"notes": {"command": "a"}, "db": {"command": "b"}}});
        write_file(&conf::ai_home().join(".claude.json"), own.to_string().as_bytes()).unwrap();
        conf::patch("job_kit", json!({"mcp_off": ["notes"]})).unwrap();
        let claude = crate::engines::get("claude").unwrap();
        let of = || gather(&job(claude.as_ref(), "정리", false), Path::new("/work")).0;
        assert_eq!(names(&of()), ["db"]);
        servers::pick("engine:claude", "db", Some(false)).unwrap();
        servers::pick("project:여행", "notes", Some(true)).unwrap();
        assert_eq!(names(&of()), ["notes"]);
        servers::pick("job:3", "db", Some(true)).unwrap();
        assert_eq!(names(&of()), ["notes", "db"]);
        let codex = crate::engines::get("codex").unwrap();
        let gear = gather(&job(codex.as_ref(), "정리", false), Path::new("/work")).0;
        assert!(names(&gear) == ["notes", "db"] && gear.off.is_empty());
    }

    #[test]
    fn a_server_with_a_rule_waits_for_a_job_it_fits() {
        crate::temp::data("gear");
        write_file(&conf::ai_home().join(".claude.json"), br#"{"mcpServers": {"kiln": {"command": "a"}, "db": {"command": "b"}}}"#).unwrap();
        conf::patch("job_kit", json!({"rules": {"kiln": "도자기|가마"}})).unwrap();
        let claude = crate::engines::get("claude").unwrap();
        let of = |text: &str| gather(&job(claude.as_ref(), text, false), Path::new("/work")).0;
        assert_eq!((names(&of("가마 온도표")), names(&of("정리"))), (vec!["kiln", "db"], vec!["db"]));
        assert_eq!(of("정리").off, ["kiln"], "제 설정을 스스로 읽는 AI 에게는 끄라고 알린다");
        servers::pick("job:3", "kiln", Some(true)).unwrap();
        assert_eq!(names(&of("정리")), ["kiln", "db"], "사람이 고른 것이 먼저다");
    }
}
