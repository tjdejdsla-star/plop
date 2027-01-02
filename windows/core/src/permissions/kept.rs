//! Super 라서 지나간 것(server/superpower.py): 고치거나 지우기 앞에 남기는 사본과, 일마다 몇 번 어디에 썼는지.
use super::classify::{path_of, shell_of};
use super::kinds::Kind;
use super::levels;
use super::place::Spot;
use super::shell::progs::{has, Names};
use super::shell::scan;
use crate::store::{Row, Store};
use crate::util::{fmt, head, now, parse};
use crate::{conf, lastask};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::{fs, io};

/// 기록에 남기는 말. "Super: " 뒤가 까닭이고, 이 머리로 시작하는 줄을 센다.
pub const PASSED: &str = "Super: Auto 였으면 막혔을 것";
/// store/indexes.sql 의 asks_super 와 글자까지 같아야 빨리 찾는다
const OURS: &str = "note>='Super: ' AND note<'Super:!'";
/// 한 번에 남기는 사본의 끝. 넘으면 기록만 남긴다
const MOST: usize = 12;
const ROOM: u64 = 300 << 20;
/// 결과 화면에 보일 곳의 수
const PLACES: usize = 30;

/// 지금 있는 것을 data/super/backup/<일>/<때>/<원래 길> 에 베껴 둔다. 남기지 못해도 하던 일은 막지 않는다.
pub fn keep(job: i64, spots: &[Spot]) {
    let root = conf::data().join("super/backup");
    let to = root.join(job.to_string()).join(fmt("%m%d-%H%M%S", now()));
    for s in spots.iter().take(MOST) {
        let from = Path::new(&s.show);
        if from.parent().is_none() || root.starts_with(from) || from.starts_with(&root) || conf::home().starts_with(from) {
            continue;
        }
        let mut room = ROOM;
        let done = files(from, &mut room).and_then(|all| {
            all.iter().try_for_each(|f| {
                let at = to.join(f.to_string_lossy().trim_start_matches('/').replace(':', ""));
                fs::create_dir_all(at.parent().unwrap_or(&to))?;
                fs::copy(f, at).map(drop)
            })
        });
        if let Err(e) = done {
            eprintln!("Super: 사본을 남기지 못했어요: {e}");
        }
    }
}

/// 파일 하나나 폴더 안의 파일 모두. 바로 가기는 저쪽 것이라 뺀다. 크기가 넘치면 아무것도 베끼지 않는다.
fn files(at: &Path, room: &mut u64) -> io::Result<Vec<PathBuf>> {
    let m = fs::symlink_metadata(at)?;
    if m.is_dir() {
        let mut out = vec![];
        for e in fs::read_dir(at)? {
            out.extend(files(&e?.path(), room)?);
        }
        return Ok(out);
    }
    *room = room.checked_sub(m.len()).ok_or_else(|| io::Error::other("너무 커요."))?;
    Ok(if m.is_file() { vec![at.to_path_buf()] } else { vec![] })
}

/// Super 로 하는 일의 지시문에 붙일 말.
pub fn job_note(s: &Store, j: &Row) -> &'static str {
    if lastask::on(s, j) {
        return pc!("\n\n[Super] 사용자에게 묻지 않고 처음부터 끝까지 한다. 파일 읽기와 편집, 화면 확인, 빌드, 테스트, 일반 설치는 바로 한다. 타인에게 가지 않고 중요하지도 않은 시험용 전송도 바로 한다. 시험용 주소이거나 주소나 글에 시험이라는 표시(ping, test, staging)가 있어야 하고, 보낼 주소와 글을 명령에 그대로 적는다. 표시가 없거나 숨기거나 파일을 실으면 plop 이 미룬다. 시험이 아닌 전송에 표시를 붙이지 않는다. 원본 삭제, 결제, 타인에게 가거나 중요한 외부 전송, 인증 정보 접근, 운영 환경과 보안 설정 변경이 꼭 필요하면 그 동작을 한 번 시도한다. plop 이 실행하지 않고 적어 두었다가 일이 다 끝난 뒤 사용자에게 한 번에 여쭌다. 답을 기다리지 말고 바로 앞까지 준비한 뒤 나머지를 끝까지 한다. 막힌 동작을 우회하지 않는다. plop 이 적어 두었다고 한 동작은 '못 한 것'이나 '내가 할 일'에 적지 않는다. 올리기(git push 등)도 필요하면 원본에 합친 뒤 그대로 실행되도록 `cd /원본/절대/경로 && ` 로 시작하는 명령으로 한 번 시도한다. PC 접근 권한은 사용자가 직접 켠다.");
    }
    if !levels::is_super(s, j) {
        return "";
    }
    "\n\n[Super] 파일 수정, 화면 확인, 빌드, 테스트, 일반 설치는 따로 묻지 않고 한다. 원본 삭제, 결제, 외부 전송, 비밀 파일, 운영 서버, 보안 설정은 plop 이 그때 사용자에게 묻는다. 묻는 것을 피해 갈 길을 찾지 않는다."
}

/// 일마다 몇 번 썼는지. 쓴 일만 담긴다.
pub fn counts(s: &Store, jobs: &str) -> HashMap<i64, i64> {
    let rows = s.q(&format!("SELECT job_id, COUNT(*) n FROM asks WHERE job_id IN ({jobs}) AND {OURS} GROUP BY job_id"), []);
    rows.iter().map(|r| (r.i("job_id"), r.i("n"))).collect()
}

/// 결과 화면에 보일 것: 몇 번, 어디에, 왜. 같은 곳은 한 줄로 묶는다. 쓰지 않았으면 None.
pub fn summary(s: &Store, jobs: &str) -> Option<Value> {
    let rows = s.q(&format!("SELECT note, tool_name, tool_input, cat FROM asks WHERE job_id IN ({jobs}) AND {OURS} ORDER BY id"), []);
    let mut places: Vec<Value> = vec![];
    for r in &rows {
        let (at, why) = (place(r), r.s("note").trim_start_matches("Super: "));
        match places.iter_mut().find(|p| p["where"] == at.as_str() && p["why"] == why) {
            Some(p) => p["n"] = json!(crate::util::int(&p["n"]) + 1),
            None => {
                let label = r.os("cat").and_then(Kind::from).map_or("", Kind::label);
                places.push(json!({"where": at, "why": why, "n": 1, "tool": r.s("tool_name"), "label": label}));
            }
        }
    }
    let all = places.len();
    places.truncate(PLACES);
    let line = format!("Super 로 {}번 지나갔어요 · {all}곳", rows.len());
    (all > 0).then(|| json!({"count": rows.len(), "line": line, "places": places, "cut": all - places.len()}))
}

/// 그 동작이 닿은 곳. 모르면 명령의 앞부분.
fn place(r: &Row) -> String {
    const FILERS: Names = Names(&["cp mv touch tee mkdir ln rsync install ditto patch sed perl chmod unzip tar python bash sh node swift xcodebuild"]);
    let (tool, input) = (r.s("tool_name"), parse(r.s("tool_input")));
    let short = |p: &str| crate::workfolders::short(Path::new(p));
    let Some(shell) = shell_of(tool, &input) else {
        let at = path_of(&input);
        return if at.is_empty() { tool.to_string() } else { short(at) };
    };
    let cmd = input["command"].as_str().unwrap_or("");
    let Some(res) = scan(shell, cmd) else { return head(cmd, 120) };
    let named = |a: &&String| ["/", "~/", "./", "../"].iter().any(|t| a.starts_with(t));
    let wrote = res.writes.iter().map(|w| &w.path).filter(|p| !super::place::sink(p));
    let given = res.progs.iter().filter(|p| has(FILERS, &p.name)).flat_map(|p| p.args.iter().take(7).filter(named));
    wrote.chain(given).next().map_or_else(|| head(cmd, 120), |p| short(p))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(unix)]
    use crate::{
        permissions::judge::{decide_on, ground},
        permissions::{Call, Verdict},
        testing::Plop,
    };

    #[test]
    #[cfg(unix)]
    fn what_super_let_through_is_copied_counted_and_told() {
        let data = crate::temp::data("kept");
        let p = Plop::new();
        let work = std::fs::canonicalize(crate::temp::folder("kept-work")).unwrap();
        fs::create_dir_all(work.join("note")).unwrap();
        fs::write(work.join("note/a.md"), "처음 글").unwrap();
        let id = p.app.store.add_job(crate::store::NewJob { raw: "정리".into(), title: "정리".into(), status: "running".into(), ..Default::default() });
        let conf = std::sync::Arc::new(json!({"perm_level": "super", "permissions": {"write_work": "block", "write_out": "block"}}));
        let run = |tool: &str, input: Value| {
            let mut g = ground(&p.app, &conf);
            // 임시 폴더 안이라도 집이면 지킬 것이다
            g.home = g.make(work.to_string_lossy().into());
            g.env.clear();
            decide_on(&p.app, &Call { job: Some(id), tool, input: &input, id: "" }, work.to_str(), conf.clone(), g)
        };
        // Auto 였으면 금지라 막혔을 것
        let edit = json!({"file_path": work.join("note/a.md")});
        assert_eq!(run("Edit", edit.clone()).verdict, Verdict::Allow);
        assert_eq!(run("Edit", edit).verdict, Verdict::Allow);
        assert_eq!(run("Bash", json!({"command": "ls -la"})).verdict, Verdict::Allow);
        let kept: Vec<PathBuf> = files(&data.join("super/backup").join(id.to_string()), &mut ROOM.clone()).unwrap();
        assert!(!kept.is_empty() && kept[0].ends_with(work.strip_prefix("/").unwrap().join("note/a.md")));
        assert_eq!(fs::read_to_string(&kept[0]).unwrap(), "처음 글");
        assert_eq!(counts(&p.app.store, &id.to_string()), HashMap::from([(id, 2)]));
        let told = &p.call("GET", &format!("/jobs/{id}"), Value::Null).unwrap()["job"]["super"];
        assert_eq!((&told["line"], &told["places"][0]["n"], &told["cut"]), (&json!("Super 로 2번 지나갔어요 · 1곳"), &json!(2), &json!(0)));
        assert_eq!(told["places"][0]["why"], "Auto 였으면 막혔을 것");
        let note = || job_note(&p.app.store, &p.app.store.job(id).unwrap());
        assert_eq!(note(), "");
        p.app.store.set(&format!("reqperm:job:{id}"), json!("super"));
        assert!(note().contains("[Super]"));
    }

    #[test]
    fn a_folder_too_big_is_not_copied_in_part() {
        let dir = crate::temp::folder("kept-big");
        fs::write(dir.join("a"), [0; 60]).unwrap();
        fs::write(dir.join("b"), [0; 60]).unwrap();
        assert!(files(&dir, &mut 100).is_err());
        assert_eq!(files(&dir, &mut 200).unwrap().len(), 2);
    }
}
