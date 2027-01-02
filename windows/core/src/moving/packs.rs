//! 붙인 것: 꾸러미(bundle/<이름>)와 내 스킬(bundle/mine), 받은 MCP 서버(extend/mcp). 놓이는 자리와 모양은 두 plop 이 같다(extend/pack.rs).
//! 옛 plop 이 싣고 있던 꾸러미와 그 목록에서 받은 것은, 무엇이고 어떤 일에 맞는지가 목록에만 적혀 있어 쪽지에 옮겨 적는다.
use super::files::Ledger;
use super::old::Old;
use super::report::Line;
use crate::extend;
use crate::prelude::*;
use std::fs;
use std::path::{Path, PathBuf};

const PLUGIN: &str = ".claude-plugin/plugin.json";

/// 꾸러미는 숨긴 이름의 파일까지가 한 벌이고, 받은 때의 확인 값과 같아야 일에 붙는다. 다시 만들어지는 것만 뺀다.
fn junk(name: &str) -> bool {
    [".git", "node_modules", "__pycache__", ".DS_Store"].contains(&name)
}

/// 폴더 안의 이름. 숨긴 것은 뺀다.
pub fn inside(dir: &Path, folders: bool) -> Vec<String> {
    let name = |e: fs::DirEntry| e.file_type().ok().filter(|t| t.is_dir() == folders).and_then(|_| e.file_name().into_string().ok());
    let mut all: Vec<String> = fs::read_dir(dir).into_iter().flatten().flatten().filter_map(name).filter(|n| !n.starts_with('.')).collect();
    all.sort();
    all
}

fn read(file: &Path) -> Value {
    fs::read_to_string(file).map(|t| parse(&t)).unwrap_or_default()
}

/// 주소나 폴더로 받아 붙인 것인가. 옛 plop 의 목록에서 온 것에는 이 표시가 없다.
fn received(bundle: &Path, name: &str) -> bool {
    read(&bundle.join(name).join(extend::NOTE))["received"] == true
}

fn skills(bundle: &Path) -> Vec<String> {
    let dir = bundle.join(extend::MINE).join("skills");
    inside(&dir, true).into_iter().filter(|n| dir.join(n).join("SKILL.md").is_file()).collect()
}

/// 옛 plop 의 목록(자료 폴더 곁의 bundle/bundle.json)에 있는 것 하나.
struct Listed {
    name: String,
    /// 플러그인 꼴의 폴더. MCP 서버면 없다
    dir: Option<PathBuf>,
    note: Value,
}

/// 목록의 것 가운데 이 컴퓨터에 있던 것. 저마다 켜야 쓰던 것(start_off)과, 일에는 붙지 않던 것(user_only)은 뺀다.
fn listed(old: &Old) -> Vec<Listed> {
    let shelf = old.dir.parent().unwrap_or(&old.dir).join("bundle");
    let (list, sums) = (read(&shelf.join("bundle.json")), read(&shelf.join("hashes.json")));
    let rules = &parse(&fs::read_to_string(old.dir.join("config.json")).unwrap_or_default())["job_kit"]["rules"];
    let one = |it: &Value| {
        let name = Some(st(&it["name"])).filter(|n| crate::paths::name(n) && it["user_only"] != true && it["start_off"] != true)?.to_string();
        let rule = [&rules[&name], &it["rule"]].into_iter().find(|r| truthy(r)).cloned()?;
        let mut note =
            json!({"received": true, "kind": it["kind"], "from": it["source"], "ver": it["ver"], "about": it["about"], "rule": rule, "needs": "run"});
        if it["server"].is_object() {
            note["server"] = it["server"].clone();
            return Some(Listed { name, dir: None, note });
        }
        let has = |d: &PathBuf| d.join(PLUGIN).is_file();
        let dir = [shelf.join("plugins"), old.dir.join("bundle")].map(|d| d.join(&name)).into_iter().find(has)?;
        let was = read(&dir.join(extend::NOTE));
        if was["received"] == true {
            return None;
        }
        // 글뿐인 것은 읽기만 하는 일에도 붙는다. 스스로 명령을 돌리는 것과 쓸 때마다 묻던 것은 아니다
        if it["ask"] != true && !["hooks", ".mcp.json"].iter().any(|f| dir.join(f).exists()) {
            note["needs"] = json!("read");
        }
        if !truthy(&note["about"]) {
            note["about"] = read(&dir.join(PLUGIN))["description"].clone();
        }
        // 받은 때의 확인 값을 그대로 잇는다. 그 뒤에 바뀐 것이면 새 plop 도 일에 붙이지 않는다
        note["sha256"] =
            [&was["sha256"], &sums[&name]["sha256"]].into_iter().find(|v| truthy(v)).cloned().or_else(|| extend::seal(&dir).ok().map(Value::from))?;
        Some(Listed { name, dir: Some(dir), note })
    };
    list["items"].as_array().into_iter().flatten().filter_map(one).collect()
}

/// 이 컴퓨터에 달아 둔 MCP 서버 가운데, 옛 plop 이 목록을 보고 맞는 일에만 붙이던 것: 이름 → 맞는 말.
pub fn rules(old: &Old) -> Map<String, Value> {
    /// 목록과 다른 이름으로 단 것
    const ALSO: [(&str, &str); 2] = [("blender", "blender-mcp"), ("xcode", "swift-lsp")];
    let list = read(&old.dir.parent().unwrap_or(&old.dir).join("bundle/bundle.json"));
    let find = |name: &str| list["items"].as_array()?.iter().find(|it| it["name"] == name).map(|it| it["rule"].clone()).filter(truthy);
    let listed = |n: &String| ALSO.iter().find(|(mine, _)| mine == n).map_or(n.clone(), |(_, there)| there.to_string());
    extend::server_names().into_iter().filter_map(|n| find(&listed(&n)).map(|rule| (n, rule))).collect()
}

pub fn bring(old: &Old, to: &mut Ledger) -> Result<Vec<Line>, String> {
    let bundle = old.dir.join("bundle");
    let got: Vec<String> = inside(&bundle, true).into_iter().filter(|n| received(&bundle, n)).collect();
    let mine = skills(&bundle);
    for name in got.iter().map(String::as_str).chain((!mine.is_empty()).then_some(extend::MINE)) {
        to.folder(&bundle.join(name), &format!("bundle/{name}"), 0, junk)?;
    }
    let servers = servers(&old.dir.join("extend").join("mcp"), to)?;
    let listed = listed(old);
    for l in &listed {
        let note = format!("{:#}", l.note);
        if let Some(dir) = &l.dir {
            to.folder(dir, &format!("bundle/{}", l.name), 0, |n| junk(n) || n == extend::NOTE)?;
            to.put(&format!("bundle/{}/{}", l.name, extend::NOTE), note.as_bytes())?;
        } else if !servers.contains(&l.name) {
            to.put(&format!("extend/mcp/{}.json", l.name), note.as_bytes())?;
        }
    }
    Ok(vec![
        Line::named("이전 plop 목록에 있던 패키지", listed.into_iter().map(|l| l.name).collect(), "맞는 작업에 이전처럼 자동으로 적용돼요."),
        Line::named("추가한 패키지", got, ""),
        Line::named("작업에 연결하는 내 스킬", mine, ""),
        Line::named("받은 MCP 서버", servers, "서버에 적혀 있던 키는 이 컴퓨터의 키 보관소로 옮겼어요."),
    ])
}

/// 옛 파일에는 서버의 키가 그대로 적혀 있다. 새 plop 의 파일에는 적지 않고 열쇠 보관소에 둔다.
fn servers(dir: &Path, to: &mut Ledger) -> Result<Vec<String>, String> {
    let mut out = vec![];
    for file in inside(dir, false) {
        let Some(name) = file.strip_suffix(".json") else { continue };
        let mut note = read(&dir.join(&file));
        if !note["server"].is_object() {
            continue;
        }
        let keys = extend::take_keys(&mut note["server"]);
        if to.put(&format!("extend/mcp/{file}"), format!("{note:#}").as_bytes())? > 0 {
            if !to.dry {
                extend::keep_keys(name, keys)?;
            }
            out.push(name.into());
        }
    }
    Ok(out)
}

/// 무엇인지 몰라 두고 오는 꾸러미.
pub fn left(old: &Old) -> Vec<String> {
    let (bundle, listed) = (old.dir.join("bundle"), listed(old));
    let known = |n: &String| n == extend::MINE || received(&bundle, n) || listed.iter().any(|l| l.name == *n);
    inside(&bundle, true).into_iter().filter(|n| !known(n) && bundle.join(n).join(PLUGIN).is_file()).collect()
}
