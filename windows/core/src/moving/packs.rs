//! 받아 붙인 것: 꾸러미(bundle/<이름>)와 내 스킬(bundle/mine), 받은 MCP 서버(extend/mcp). 놓이는 자리와 모양은 두 plop 이 같다(extend/pack.rs).
use super::files::Ledger;
use super::old::Old;
use super::report::Line;
use crate::extend;
use crate::prelude::*;
use std::fs;
use std::path::Path;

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

/// 주소나 폴더로 받아 붙인 것인가. 옛 plop 이 골라 둔 목록에서 받은 것에는 이 표시가 없고, 새 plop 은 그런 것을 일에 붙이지 않는다.
fn received(bundle: &Path, name: &str) -> bool {
    fs::read_to_string(bundle.join(name).join(extend::NOTE)).is_ok_and(|t| parse(&t)["received"] == true)
}

fn skills(bundle: &Path) -> Vec<String> {
    let dir = bundle.join(extend::MINE).join("skills");
    inside(&dir, true).into_iter().filter(|n| dir.join(n).join("SKILL.md").is_file()).collect()
}

pub fn bring(old: &Old, to: &mut Ledger) -> Result<Vec<Line>, String> {
    let bundle = old.dir.join("bundle");
    let got: Vec<String> = inside(&bundle, true).into_iter().filter(|n| received(&bundle, n)).collect();
    let mine = skills(&bundle);
    for name in got.iter().map(String::as_str).chain((!mine.is_empty()).then_some(extend::MINE)) {
        to.folder(&bundle.join(name), &format!("bundle/{name}"), 0, junk)?;
    }
    let servers = servers(&old.dir.join("extend").join("mcp"), to)?;
    Ok(vec![
        Line::named("받아 붙인 꾸러미", got, ""),
        Line::named("일에 붙이는 내 스킬", mine, ""),
        Line::named("받은 MCP 서버", servers, "서버에 적혀 있던 키는 이 컴퓨터의 열쇠 보관소로 옮겼어요."),
    ])
}

/// 옛 파일에는 서버의 키가 그대로 적혀 있다. 새 plop 의 파일에는 적지 않고 열쇠 보관소에 둔다.
fn servers(dir: &Path, to: &mut Ledger) -> Result<Vec<String>, String> {
    let mut out = vec![];
    for file in inside(dir, false) {
        let Some(name) = file.strip_suffix(".json") else { continue };
        let mut note = fs::read_to_string(dir.join(&file)).map(|t| parse(&t)).unwrap_or_default();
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

/// 새 plop 이 쓰지 않아 두고 오는 꾸러미.
pub fn left(old: &Old) -> Vec<String> {
    let bundle = old.dir.join("bundle");
    inside(&bundle, true).into_iter().filter(|n| n != extend::MINE && !received(&bundle, n)).collect()
}
