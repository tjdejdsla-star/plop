//! 붙인 것이 놓이는 곳: 꾸러미(자료 폴더의 bundle/<이름>), 받은 MCP 서버(extend/mcp/<이름>.json), 내 스킬(bundle/mine).
//! 꾸러미는 Claude 플러그인 꼴이라 Claude 에게는 폴더째, 다른 AI 에게는 스킬 파일의 자리로 준다.
use crate::os;
use crate::prelude::*;
use crate::threads::text::rx;
use parking_lot::Mutex;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

/// 받은 폴더마다 어디서 왔는지 적어 두는 파일
pub const NOTE: &str = ".plop-source.json";
pub const MINE: &str = "mine";
const SKIP: [&str; 5] = [".git", "node_modules", "__pycache__", ".DS_Store", NOTE];
const FILES: usize = 3000;

rx!(ABOUT, r"(?m)^description:\s*(.+)$");

/// 붙인 꾸러미 하나.
pub struct Pack {
    pub name: String,
    pub dir: PathBuf,
    /// 받은 곳, 필요한 권한, 하는 일(NOTE 파일)
    pub note: Value,
}

/// 받은 MCP 서버 하나.
pub struct Server {
    pub name: String,
    pub conf: Value,
    pub note: Value,
}

pub fn root() -> PathBuf {
    conf::data().join("bundle")
}

pub fn servers_dir() -> PathBuf {
    conf::data().join("extend").join("mcp")
}

fn names(dir: &Path) -> Vec<String> {
    let mut out: Vec<String> = fs::read_dir(dir).into_iter().flatten().flatten().filter_map(|e| e.file_name().into_string().ok()).collect();
    out.sort();
    out
}

/// 밖에서 온 이름을 폴더 이름으로 쓸 수 있는 글자만으로.
pub fn safe_name(name: &str, taken: impl Fn(&str) -> bool) -> String {
    let kept: String = name.trim().chars().map(|c| if c.is_ascii_alphanumeric() || "_.-".contains(c) { c } else { '-' }).collect();
    let mut base = kept.split('-').filter(|p| !p.is_empty()).collect::<Vec<_>>().join("-");
    base = head(base.trim_matches(['-', '.', '_']), 36);
    if base.is_empty() || !crate::paths::name(&base) {
        base = format!("item-{}", head(&base, 30)).trim_end_matches('-').into();
    }
    let mut n = base.clone();
    for i in 2.. {
        if !taken(&n) {
            break;
        }
        n = format!("{base}-{i}");
    }
    n
}

pub fn packs() -> Vec<Pack> {
    let read = |name: String| {
        let dir = root().join(&name);
        let note = parse(&fs::read_to_string(dir.join(NOTE)).ok()?);
        (name != MINE && note["received"] == true).then_some(Pack { name, dir, note })
    };
    names(&root()).into_iter().filter_map(read).collect()
}

pub fn servers() -> Vec<Server> {
    let read = |file: String| {
        let name = file.strip_suffix(".json")?.to_string();
        let note = parse(&fs::read_to_string(servers_dir().join(&file)).ok()?);
        note["server"].is_object().then(|| Server { name, conf: note["server"].clone(), note })
    };
    names(&servers_dir()).into_iter().filter_map(read).collect()
}

/// 열쇠가 들어가는 칸. 파일에는 이름만 두고 값은 이 PC 의 열쇠 보관소에 둔다.
const KEYED: [&str; 2] = ["env", "headers"];

fn key_of(name: &str) -> String {
    format!("mcp-{name}")
}

/// 서버의 설정에서 열쇠가 든 칸을 떼어 낸다 → 떼어 낸 것.
pub fn take_keys(server: &mut Value) -> Map<String, Value> {
    let mut take = |k: &str| server.as_object_mut()?.shift_remove(k).filter(truthy).map(|v| (k.to_string(), v));
    KEYED.iter().filter_map(|k| take(k)).collect()
}

pub fn keep_keys(name: &str, keys: Map<String, Value>) -> Result<(), String> {
    if keys.is_empty() {
        return Ok(());
    }
    os::secret_set(&key_of(name), Value::Object(keys).to_string().as_bytes())
}

/// 받은 서버를 적는다. 같은 이름이면 바꾼다.
pub fn keep_server(name: &str, server: &Value, mut note: Value) -> Result<(), String> {
    let mut conf = server.clone();
    keep_keys(name, take_keys(&mut conf))?;
    (note["server"], note["name"]) = (conf, json!(name));
    let text = serde_json::to_vec_pretty(&note).map_err(|e| e.to_string())?;
    write_file(&servers_dir().join(format!("{name}.json")), &text).map_err(|e| format!("추가한 항목을 저장하지 못했어요: {e}"))
}

/// 받은 서버를 켤 때의 설정: 떼어 둔 열쇠를 다시 끼운다.
pub fn with_keys(s: &Server) -> Value {
    let mut conf = s.conf.clone();
    let kept = os::secret_get(&key_of(&s.name)).and_then(|v| serde_json::from_slice::<Value>(&v).ok()).unwrap_or_default();
    for (k, v) in kept.as_object().into_iter().flatten() {
        conf[k] = v.clone();
    }
    conf
}

pub fn drop_server(name: &str) -> Result<(), String> {
    os::secret_del(&key_of(name));
    os::trash(&servers_dir().join(format!("{name}.json")))
}

// ---------------------------------------------------------------- 파일
/// 폴더 안의 파일 모두 (안에서의 자리, 진짜 자리). 바로 가기는 밖을 가리킬 수 있어 뺀다.
pub fn files(dir: &Path) -> io::Result<Vec<(String, PathBuf)>> {
    fn walk(dir: &Path, inside: &str, out: &mut Vec<(String, PathBuf)>) -> io::Result<()> {
        let mut here: Vec<_> = fs::read_dir(dir)?.flatten().filter_map(|e| Some((e.file_name().into_string().ok()?, e))).collect();
        here.sort_by(|a, b| a.0.cmp(&b.0));
        let (mut dirs, mut plain) = (vec![], vec![]);
        for (name, e) in here.into_iter().filter(|(n, _)| !SKIP.contains(&n.as_str())) {
            let kind = e.file_type()?;
            if kind.is_dir() {
                dirs.push((name, e.path()));
            } else if kind.is_file() {
                plain.push((format!("{inside}{name}"), e.path()));
            }
        }
        out.extend(plain);
        if out.len() > FILES {
            return Err(io::Error::other("파일이 너무 많아요."));
        }
        dirs.iter().try_for_each(|(name, at)| walk(at, &format!("{inside}{name}/"), out))
    }
    let mut out = vec![];
    walk(dir, "", &mut out)?;
    Ok(out)
}

pub fn copy(from: &Path, to: &Path) -> io::Result<()> {
    for (inside, file) in files(from)? {
        let at = to.join(inside);
        at.parent().map_or(Ok(()), fs::create_dir_all)?;
        fs::copy(file, at)?;
    }
    Ok(())
}

/// 폴더 통째의 확인 값.
pub fn seal(dir: &Path) -> io::Result<String> {
    let mut h = Sha256::new();
    for (inside, file) in files(dir)? {
        h.update(inside.as_bytes());
        h.update([0]);
        h.update(fs::read(file)?);
        h.update([0]);
    }
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// 받은 뒤로 손대지 않았나. 일이 이 폴더의 글을 바꿔 다음 일에게 시키는 길을 막는다.
pub fn untouched(p: &Pack) -> bool {
    static SEEN: LazyLock<Mutex<HashMap<PathBuf, (String, bool)>>> = LazyLock::new(Mutex::default);
    let Ok(all) = files(&p.dir) else { return false };
    let want = st(&p.note["sha256"]);
    // 크기와 고친 때가 그대로면 다시 읽지 않는다
    let face = all.iter().filter_map(|(n, f)| f.metadata().ok().map(|m| format!("{n}{}{:?}", m.len(), m.modified().ok()))).collect::<String>() + want;
    let face = sha256_hex(face.as_bytes());
    if let Some((_, ok)) = SEEN.lock().get(&p.dir).filter(|(f, _)| *f == face) {
        return *ok;
    }
    let ok = want.is_empty() || seal(&p.dir).is_ok_and(|s| s == want);
    SEEN.lock().insert(p.dir.clone(), (face, ok));
    ok
}

/// 폴더 안의 스킬 파일들.
pub fn skill_files(dir: &Path) -> Vec<PathBuf> {
    files(dir).unwrap_or_default().into_iter().filter(|(n, _)| n == "SKILL.md" || n.ends_with("/SKILL.md")).map(|(_, f)| f).collect()
}

// ---------------------------------------------------------------- 내 스킬
/// 내 스킬 하나: 일에 붙이도록 켰나, 어디 있나.
pub struct Skill {
    pub name: String,
    pub on: bool,
    pub dir: PathBuf,
}

impl Skill {
    pub fn about(&self) -> String {
        about(&self.dir.join("SKILL.md"))
    }
}

/// 스킬 파일이 스스로 적은 하는 일.
pub fn about(file: &Path) -> String {
    let text = fs::read_to_string(file).unwrap_or_default();
    ABOUT.captures(&head(&text, 4000)).map(|c| c[1].trim().trim_matches(['"', '\'']).to_string()).unwrap_or_default()
}

pub fn mine_dir() -> PathBuf {
    root().join(MINE)
}

fn own_skills() -> PathBuf {
    conf::ai_home().join(".claude").join("skills")
}

/// 내가 Claude Code 에 만들어 둔 스킬과, 일에 붙이려고 옮겨 둔 것.
pub fn skills() -> Vec<Skill> {
    let (on, own) = (mine_dir().join("skills"), own_skills());
    let mut all: Vec<String> = [&on, &own].into_iter().flat_map(|d| names(d)).filter(|n| crate::paths::name(n) && !n.starts_with('.')).collect();
    all.sort();
    all.dedup();
    let place = |n: &String| [&on, &own].into_iter().map(|d| d.join(n)).find(|d| d.join("SKILL.md").is_file());
    all.iter().filter_map(|n| place(n).map(|dir| Skill { name: n.clone(), on: on.join(n).join("SKILL.md").is_file(), dir })).collect()
}

/// 일에 붙이거나(옮겨 담기) 뗀다. 원래 스킬 폴더는 그대로 둔다.
pub fn use_skill(name: &str, on: bool) -> io::Result<()> {
    let to = mine_dir().join("skills").join(name);
    if to.is_dir() {
        fs::remove_dir_all(&to)?;
    }
    if on {
        copy(&own_skills().join(name), &to)?;
        write_plugin(&mine_dir(), MINE, "내가 만든 스킬")?;
    } else if names(&mine_dir().join("skills")).is_empty() && mine_dir().is_dir() {
        fs::remove_dir_all(mine_dir())?;
    }
    Ok(())
}

/// 옮겨 둔 뒤에 고친 스킬은 새 글로 다시 담는다.
pub fn freshen() {
    let at = |d: &Path| d.join("SKILL.md").metadata().and_then(|m| m.modified()).ok();
    for s in skills().iter().filter(|s| s.on) {
        let own = own_skills().join(&s.name);
        if at(&own).zip(at(&s.dir)).is_some_and(|(new, had)| new > had) {
            if let Err(e) = use_skill(&s.name, true) {
                note!("고친 스킬을 다시 담지 못했어요: {e}");
            }
        }
    }
}

/// Claude 플러그인이라는 표시.
pub fn write_plugin(dir: &Path, name: &str, about: &str) -> io::Result<()> {
    let me = json!({"name": name, "version": today(), "description": about});
    write_file(&dir.join(".claude-plugin").join("plugin.json"), &serde_json::to_vec_pretty(&me)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_from_outside_become_plain_folder_names() {
        let free = |_: &str| false;
        for (from, to) in [("My Pack!", "My-Pack"), ("../../x", "x"), ("한글만", "item"), ("CON", "item-CON"), ("", "item"), ("a.b_c", "a.b_c")] {
            assert_eq!(safe_name(from, free), to, "{from}");
        }
        assert_eq!(safe_name("a", |n| n == "a" || n == "a-2"), "a-3");
    }

    #[test]
    fn keys_of_a_server_never_reach_the_file() {
        crate::temp::data("pack");
        let given = json!({"command": "npx", "env": {"API_KEY": "sk-secret"}});
        keep_server("maps", &given, json!({"needs": "run"})).unwrap();
        let text = fs::read_to_string(servers_dir().join("maps.json")).unwrap();
        assert!(text.contains("npx") && !text.contains("secret") && !text.contains("API_KEY"));
        assert_eq!(with_keys(&servers()[0]), given);
        os::secret_del("mcp-maps");
    }

    #[test]
    fn a_folder_that_was_changed_after_it_came_is_not_used() {
        crate::temp::data("pack");
        let dir = root().join("tool");
        write_file(&dir.join("skills/a/SKILL.md"), b"one").unwrap();
        let sum = seal(&dir).unwrap();
        write_file(&dir.join(NOTE), json!({"received": true, "sha256": sum}).to_string().as_bytes()).unwrap();
        assert!(untouched(&packs()[0]));
        write_file(&dir.join("skills/a/SKILL.md"), b"changed").unwrap();
        assert!(!untouched(&packs()[0]));
    }

    #[test]
    fn my_skill_is_carried_along_and_the_original_stays() {
        crate::temp::data("pack");
        let own = own_skills().join("tidy");
        write_file(&own.join("SKILL.md"), "---\nname: tidy\ndescription: \"정리하는 법\"\n---\n".as_bytes()).unwrap();
        assert_eq!(skills().iter().map(|s| (s.name.as_str(), s.on, s.about())).collect::<Vec<_>>(), [("tidy", false, "정리하는 법".to_string())]);
        use_skill("tidy", true).unwrap();
        assert!(skills()[0].on && mine_dir().join(".claude-plugin/plugin.json").is_file());
        std::thread::sleep(std::time::Duration::from_millis(20));
        write_file(&own.join("SKILL.md"), b"---\nname: tidy\ndescription: new\n---\n").unwrap();
        freshen();
        assert_eq!(skills()[0].about(), "new");
        use_skill("tidy", false).unwrap();
        assert!(!mine_dir().exists() && own.join("SKILL.md").is_file());
    }

    #[cfg(unix)]
    #[test]
    fn a_link_that_points_outside_is_left_out() {
        let (dir, to) = (crate::temp::folder("pack-link"), crate::temp::folder("pack-to"));
        std::os::unix::fs::symlink("/etc/passwd", dir.join("SKILL.md")).unwrap();
        fs::write(dir.join("a.md"), "a").unwrap();
        copy(&dir, &to).unwrap();
        assert!(to.join("a.md").is_file() && !to.join("SKILL.md").exists());
    }
}
