//! 백업으로 되살리기(server/workmore.py restore). 도는 중에 기록을 바꾸면 하던 일과 어긋나서, 꺼내어 살펴만 두고 다음에 켤 때 바꾼다.
//! 지금 기록은 먼저 백업하고, 바꿀 때도 버리지 않고 자료 폴더에 남긴다. 설정은 백업에 키가 빠져 있어 되살리지 않는다.
use super::{make, ours, shelf, DATA, FOLDERS};
use crate::prelude::*;
use rusqlite::Connection;
use std::fs::{self, File};
use std::io;
use std::path::Path;

/// 되살릴 것을 꺼내 두는 자리. 다 꺼내고 살핀 뒤에야 READY 가 된다
const READY: &str = "restore";
const TAKING: &str = "restore.part";
const STOPPED: &str = "백업에서 복원한 작업이라 자동으로 시작하지 않았어요. '다시'를 누르면 이어서 진행해요.";

/// POST /backup/restore {name, confirm: true} · 마음이 바뀌면 {on: false}
pub fn restore(app: &A, rq: &Rq) -> Res {
    let (d, data) = (rq.json()?, conf::data());
    if d["on"] == false {
        clear(&data.join(READY));
        return Ok(json!({"ok": true, "restart": false, "say": "복원하지 않고 지금 기록을 그대로 쓸게요."}).into());
    }
    if d["confirm"] != true {
        return bad(400, "백업으로 복원하면 되돌리기 어려워서 confirm: true 가 있어야 해요.");
    }
    let name = st(&d["name"]);
    let from = shelf().join(name);
    if !ours(name) || !from.is_file() {
        return bad(404, "그 백업이 없어요.");
    }
    let taking = data.join(TAKING);
    clear(&taking);
    let took = take_out(&from, &taking).and_then(|parts| calm(&taking.join(DATA)).map(|_| parts));
    let restored = took.map_err(|e| {
        note!("백업을 열지 못했어요: {e}");
        clear(&taking);
        Bad::new(409, "그 백업의 기록을 읽지 못해 복원하지 않았어요. 다른 백업을 선택해 주세요.")
    })?;
    let before = make(app, "복원 전")?["name"].clone();
    clear(&data.join(READY));
    move_to(&taking, &data.join(READY)).map_err(|e| Bad::new(500, format!("복원할 파일을 준비하지 못했어요: {e}")))?;
    let say = format!(
        "plop 을 껐다가 다시 켜면 이 백업의 기록으로 열려요. 현재 상태는 {} 로 먼저 백업했어요. 설정은 백업에 키가 빠져 있어서 복원하지 않아요.",
        st(&before)
    );
    Ok(json!({"ok": true, "name": name, "before": before, "restored": restored, "restart": true, "say": say}).into())
}

/// 다시 켜면 바꿀 것을 꺼내 두었나.
pub fn is_waiting() -> bool {
    conf::data().join(READY).is_dir()
}

/// 꺼내 둔 사본이라 휴지통에 남길 것이 없다.
fn clear(dir: &Path) {
    if let Err(e) = fs::remove_dir_all(dir) {
        if e.kind() != io::ErrorKind::NotFound {
            note!("복원하려고 꺼낸 파일을 정리하지 못했어요: {e}");
        }
    }
}

/// 기록과 내 자료 폴더만 꺼낸다 → 꺼낸 것의 이름.
fn take_out(from: &Path, to: &Path) -> io::Result<Vec<String>> {
    let mut zip = zip::ZipArchive::new(File::open(from)?)?;
    let mut counts = [0; FOLDERS.len()];
    for i in 0..zip.len() {
        let mut f = zip.by_index(i)?;
        let Some(name) = f.enclosed_name().filter(|_| f.is_file()) else { continue };
        let folder = FOLDERS.iter().position(|d| name.starts_with(d));
        if folder.is_none() && name != Path::new(DATA) {
            continue;
        }
        let at = to.join(&name);
        fs::create_dir_all(at.parent().unwrap_or(to))?;
        io::copy(&mut f, &mut File::create(at)?)?;
        if let Some(n) = folder {
            counts[n] += 1;
        }
    }
    let folders = FOLDERS.iter().zip(counts).filter(|(_, n)| *n > 0).map(|(d, n)| format!("{d}/ {n}개"));
    Ok(std::iter::once(DATA.to_string()).chain(folders).collect())
}

/// 온전한 기록인지 보고, 그때 돌거나 기다리던 일을 멈춘 것으로 둔다. 그대로 두면 이미 끝난 일을 켜자마자 다시 한다.
fn calm(db: &Path) -> io::Result<()> {
    let open = || -> rusqlite::Result<bool> {
        let c = Connection::open_with_flags(db, rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE)?;
        let sound = c.query_row("PRAGMA quick_check", [], |r| r.get::<_, String>(0))? == "ok";
        c.execute("UPDATE jobs SET status='failed', error=? WHERE status IN ('running','queued','planning')", [STOPPED])?;
        c.execute("UPDATE asks SET status='expired' WHERE status='pending'", [])?;
        Ok(sound)
    };
    match open() {
        Ok(true) => Ok(()),
        Ok(false) => Err(io::Error::other("깨진 기록")),
        Err(e) => Err(io::Error::other(e)),
    }
}

/// 켜질 때 저장소를 열기 앞에: 되살리라고 해 둔 것이 있으면 바꾼다 → 알릴 말.
pub fn swap(data: &Path) -> Option<String> {
    let (ready, now) = (data.join(READY), data.join(DATA));
    let new = ready.join(DATA);
    if !new.is_file() {
        return None;
    }
    let failed = || Some("백업으로 복원하지 못했어요. plop 을 종료했다가 다시 실행해 주세요.".to_string());
    let old = match now.exists() {
        true => Some(crate::store::set_aside(&now, "되살리기전")),
        false => None,
    };
    if old == Some(None) {
        return failed();
    }
    if let Err(e) = move_to(&new, &now) {
        note!("복원할 기록을 옮기지 못했어요: {e}");
        old.flatten().map(|was| move_to(&was, &now));
        return failed();
    }
    for name in FOLDERS {
        if let Err(e) = copy_over(&ready.join(name), &data.join(name)) {
            note!("{name} 을 복원하지 못했어요: {e}");
        }
    }
    clear(&ready);
    Some("백업으로 복원했어요. 복원 전 기록은 자료 폴더에 남아 있어요. 그때 진행하던 작업은 중지된 상태이니 필요하면 '다시'를 눌러 주세요.".into())
}

/// 백업에 든 것만 덮어쓴다. 그 뒤에 생긴 파일은 그대로 둔다.
fn copy_over(from: &Path, to: &Path) -> io::Result<()> {
    if !from.is_dir() {
        return Ok(());
    }
    fs::create_dir_all(to)?;
    for e in fs::read_dir(from)?.flatten() {
        let (a, b) = (e.path(), to.join(e.file_name()));
        if a.is_dir() {
            copy_over(&a, &b)?;
        } else {
            fs::copy(&a, &b)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::NewJob;
    use crate::temp;
    use crate::testing::{close, without_english};

    fn call(app: &A, body: Value) -> Result<Value, (u16, String)> {
        let rq = Rq::new("POST", "/backup/restore", Default::default(), body.to_string().into(), crate::http::Peer::Phone("t".into()));
        match crate::http::handle(app, rq) {
            Reply::Json(v) => Ok(v),
            Reply::Code(code, v) => Err((code, st(&v["error"]).into())),
            _ => panic!("JSON 이 아닌 답"),
        }
    }

    fn titles(app: &A) -> Vec<String> {
        app.store.q("SELECT title, status FROM jobs ORDER BY id", []).iter().map(|r| format!("{} {}", r.s("title"), r.s("status"))).collect()
    }

    #[test]
    fn the_record_goes_back_when_plop_is_started_again() {
        let data = temp::data("restore");
        let rt = tokio::runtime::Builder::new_current_thread().build().unwrap();
        let open = || App::new(rt.handle().clone()).unwrap();
        let app = open();
        let note = data.join("memory").join("기억.md");
        write_file(&note, "처음".as_bytes()).unwrap();
        app.store.add_job(NewJob { title: "처음 일".into(), status: "queued".into(), ..Default::default() });
        let name = st(&make(&app, "시험").unwrap()["name"]).to_string();
        app.store.add_job(NewJob { title: "나중 일".into(), status: "done".into(), ..Default::default() });
        write_file(&note, "나중".as_bytes()).unwrap();
        write_file(&data.join("memory").join("새것.md"), b"new").unwrap();

        assert_eq!(call(&app, json!({"name": name})).unwrap_err().0, 400);
        assert_eq!(call(&app, json!({"name": "../config.json", "confirm": true})).unwrap_err().0, 404);
        let v = call(&app, json!({"name": name, "confirm": true})).unwrap();
        assert_eq!((&v["restart"], &v["restored"]), (&json!(true), &json!(["plop.db", "memory/ 1개"])));
        assert!(shelf().join(st(&v["before"])).is_file());
        assert_eq!(titles(&app).len(), 2, "켜져 있는 동안은 그대로다");
        close(app);

        let app = open();
        assert_eq!(titles(&app), ["처음 일 failed"], "그때 기다리던 일이 저절로 시작하지 않는다");
        assert!(app.store.n("SELECT COUNT(*) FROM talk WHERE text LIKE '백업으로 복원했어요.%'", []) == 1);
        assert_eq!((fs::read_to_string(&note).unwrap().as_str(), data.join("memory").join("새것.md").is_file()), ("처음", true));
        let kept = fs::read_dir(&data).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).any(|n| n.starts_with("plop-되살리기전-"));
        assert!(kept && !data.join(READY).exists());
        close(app);
        let app = open();
        assert_eq!(app.store.n("SELECT COUNT(*) FROM talk", []), 1, "한 번만 되살린다");
        close(app);
    }

    #[test]
    fn a_changed_mind_or_a_broken_backup_changes_nothing() {
        let data = temp::data("restore-no");
        let rt = tokio::runtime::Builder::new_current_thread().build().unwrap();
        let app = App::new(rt.handle().clone()).unwrap();
        app.store.add_job(NewJob { title: "내 일".into(), status: "done".into(), ..Default::default() });
        let name = st(&make(&app, "시험").unwrap()["name"]).to_string();
        call(&app, json!({"name": name, "confirm": true})).unwrap();
        assert_eq!(call(&app, json!({"on": false})).unwrap()["restart"], false);
        fs::write(shelf().join("plop-백업-20250101-000000.zip"), "압축이 아니다").unwrap();
        assert_eq!(call(&app, json!({"name": "plop-백업-20250101-000000.zip", "confirm": true})).unwrap_err().0, 409);
        assert!(swap(&data).is_none() && !data.join(TAKING).exists());
        assert_eq!(titles(&app), ["내 일 done"]);
    }

    #[test]
    fn what_people_see_has_english() {
        let said = [
            STOPPED,
            "복원하지 않고 지금 기록을 그대로 쓸게요.",
            "그 백업이 없어요.",
            "백업으로 복원하면 되돌리기 어려워서 confirm: true 가 있어야 해요.",
            "그 백업의 기록을 읽지 못해 복원하지 않았어요. 다른 백업을 선택해 주세요.",
            "plop 을 껐다가 다시 켜면 이 백업의 기록으로 열려요. 지금 모습은 plop.zip 로 먼저 백업해 뒀어요. 설정은 백업에 키가 빠져 있어서 되살리지 않아요.",
            "백업으로 복원하지 못했어요. plop 을 종료했다가 다시 실행해 주세요.",
            "백업으로 복원했어요. 복원 전 기록은 자료 폴더에 남아 있어요. 그때 진행하던 작업은 중지된 상태이니 필요하면 '다시'를 눌러 주세요.",
        ];
        assert_eq!(without_english(said), [""; 0]);
    }
}
