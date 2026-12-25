//! 처음 안내에서 고르는 폴더: 이 컴퓨터의 AI 들이 요즘 쓴 곳을 보여 주고, 고른 것은 같은 이름의 프로젝트로 잇는다.
use crate::bring::chats;
use crate::prelude::*;
use crate::project::rules;
use crate::threads::projects;
use crate::workfolders::Ground;
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

const MOST: usize = 5;
/// 지난 30일에 이보다 많이 쓴 폴더는 미리 골라 둔다
const OFTEN: usize = 3;
const FRESH: Duration = Duration::from_secs(600);

#[derive(Default)]
struct Kept(parking_lot::Mutex<Option<(Instant, Value)>>);

pub fn used(app: &A) -> Value {
    let kept = app.of::<Kept>();
    let mut kept = kept.0.lock();
    if let Some((_, rows)) = kept.as_ref().filter(|(at, _)| at.elapsed() < FRESH) {
        return rows.clone();
    }
    let rows = most(&Ground::now(), chats::folders(now() - 30.0 * 86400.0));
    *kept = Some((Instant::now(), rows.clone()));
    rows
}

/// 많이 쓴 차례로 몇 곳. 일할 수 없는 곳과 plop 이 일하는 자리는 뺀다.
fn most(g: &Ground, used: Vec<(String, usize)>) -> Value {
    let mut n = HashMap::<PathBuf, usize>::new();
    for (path, times) in used {
        if let Some(p) = g.real(&path).filter(|p| p.is_dir() && g.safe(p, false) && !g.scratch(p)) {
            *n.entry(p).or_default() += times;
        }
    }
    let mut n: Vec<_> = n.into_iter().collect();
    n.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let row =
        |(p, n): (PathBuf, usize)| json!({"path": p.to_string_lossy(), "name": p.file_name().map(|f| f.to_string_lossy()), "count30": n, "picked": n > OFTEN});
    n.into_iter().take(MOST).map(row).collect()
}

/// 고른 폴더들. 하나라도 일할 수 없는 곳이면 까닭을 준다.
pub fn chosen(g: &Ground, v: &Value) -> Result<Vec<PathBuf>, Bad> {
    let one = |v: &Value| {
        let at = v.as_str().ok_or_else(|| Bad::new(400, "folders 는 폴더 경로 목록이어야 해요."))?;
        g.real(at).filter(|p| p.is_dir() && g.safe(p, false)).ok_or_else(|| Bad::new(400, format!("일할 수 없는 폴더예요: {at}")))
    };
    v.as_array().into_iter().flatten().take(20).map(one).collect()
}

/// 같은 이름의 프로젝트가 있으면 그것에, 없으면 만들어 묶는다. 이미 다른 폴더에 묶은 프로젝트는 그대로 둔다. 이은 이름들을 준다.
pub fn link(app: &A, dirs: &[PathBuf]) -> Result<Vec<String>, Bad> {
    let free = dirs.iter().filter(|d| rules::bound_to(d).is_none());
    let name = |d: &PathBuf| d.file_name().map(|n| nfc(&n.to_string_lossy()).into_owned());
    let mut linked = vec![];
    for (dir, name) in free.filter_map(|d| Some((d, name(d)?))) {
        let name = projects::touch(&app.store, &head(&name, 40), "on", "");
        if rules::own(&name)["dir"].is_null() {
            rules::save(app, &name, &json!({"dir": dir.to_string_lossy()}))?;
            linked.push(name);
        }
    }
    Ok(linked)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::Path;

    /// 시험마다 따로 쓰는 홈.
    fn home() -> Ground {
        let home = crate::result::files::real(&crate::temp::folder("home")).unwrap();
        Ground { work: home.join("plop"), shop: home.join("plop/_AI작업실"), home, ..Ground::now() }
    }

    fn make(at: PathBuf) -> PathBuf {
        fs::create_dir_all(&at).unwrap();
        at
    }

    #[test]
    fn folders_the_ais_used_lately_come_most_used_first() {
        let _data = crate::temp::data("first-used");
        let g = home();
        let (often, once) = (make(g.home.join("often")), make(g.home.join("once")));
        let kept = make(conf::ai_home().join(".claude/projects"));
        let chat = |name: &str, n: usize, cwd: &Path| {
            let line = json!({"type": "user", "cwd": cwd, "sessionId": "a", "message": {"role": "user", "content": "표를 고쳐 줘"}});
            (0..n).for_each(|n| fs::write(make(kept.join(name)).join(format!("{n}.jsonl")), format!("{line}\n")).unwrap());
        };
        chat("often", 5, &often);
        chat("once", 1, &once);
        chat("gone", 9, &g.home.join("gone"));
        chat("own", 9, &make(g.shop.join("draft")));
        let rows = most(&g, chats::folders(now() - 60.0));
        let seen: Vec<_> = rows.as_array().unwrap().iter().map(|r| (st(&r["name"]), int(&r["count30"]), r["picked"] == true)).collect();
        assert_eq!(seen, [("often", 5, true), ("once", 1, false)]);
    }

    #[test]
    fn a_chosen_folder_becomes_a_project_once() {
        let _data = crate::temp::data("first-folders");
        let (plop, g) = (crate::testing::Plop::new(), home());
        let shop = make(g.home.join("bread-shop"));
        let dirs = chosen(&g, &json!([shop.to_string_lossy()])).unwrap();
        assert_eq!(link(&plop.app, &dirs).unwrap().len(), 1);
        assert!(rules::bound_to(&dirs[0]).is_some());
        assert!(link(&plop.app, &dirs).unwrap().is_empty(), "이미 묶은 폴더는 그대로 둔다");
        assert!(chosen(&g, &json!(["/"])).is_err() && chosen(&g, &json!([3])).is_err() && chosen(&g, &Value::Null).unwrap().is_empty());
    }
}
