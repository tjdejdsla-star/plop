//! 자료 파일이 깨져 열리지 않을 때. 깨진 것은 옆에 남겨 두고 가장 새 백업에서 잇는다. 백업도 없으면 빈 기록으로 시작한다.
use super::Store;
use crate::feed::Bus;
use crate::util::*;
use rusqlite::ErrorCode;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

impl Store {
    /// 연 저장소와, 고쳐서 열었다면 사용자에게 알릴 말.
    pub fn open_or_mend(path: &Path, bus: Arc<Bus>) -> rusqlite::Result<(Store, Option<String>)> {
        match Store::open(path, bus.clone()) {
            Err(e) if matches!(e.sqlite_error_code(), Some(ErrorCode::NotADatabase | ErrorCode::DatabaseCorrupt)) && set_aside(path) => {}
            done => return done.map(|s| (s, None)),
        }
        let from = crate::backup::rescue(path);
        let say = match from {
            Some(at) => {
                let day = fmt("%Y-%m-%d %H:%M", at);
                format!("대화·일 기록이 깨져 있어 {day} 백업에서 이었어요. 깨진 파일은 자료 폴더에 남겨 두었어요.")
            }
            None => "대화·일 기록이 깨져 있어 새로 시작했어요. 깨진 파일은 자료 폴더에 남겨 두었어요.".into(),
        };
        crate::note!("{say}");
        Ok((Store::open(path, bus)?, Some(say)))
    }
}

/// 딸린 파일(-wal, -shm)도 함께 치운다. 남으면 새 파일에 옛 조각이 섞인다.
/// 윈도우는 열려 있는 파일의 이름을 바꾸지 못한다. 막 끝나는 plop 이나 백신이 놓을 때까지 3초쯤 기다려 본다.
fn set_aside(path: &Path) -> bool {
    let to = path.with_file_name(format!("plop-깨진기록-{}.db", fmt("%Y%m%d-%H%M%S", now())));
    let with = |p: &Path, tail: &str| std::path::PathBuf::from(format!("{}{tail}", p.display()));
    let moved = |tail: &str| std::fs::rename(with(path, tail), with(&to, tail));
    (0..30).any(|n| {
        std::thread::sleep(Duration::from_millis(100 * u64::from(n > 0)));
        let _ = (moved("-wal"), moved("-shm"));
        moved("").is_ok()
    })
}

#[cfg(test)]
mod tests {
    use crate::app::App;
    use crate::store::NewJob;
    use crate::temp;

    /// 상태를 만들며 띄운 스레드까지 plop 을 놓을 때까지 기다린다.
    fn close(app: crate::app::A) {
        let left = std::sync::Arc::downgrade(&app);
        drop(app);
        (0..300).find(|_| left.strong_count() == 0 || (std::thread::sleep(std::time::Duration::from_millis(50)), false).1);
    }

    fn problems(app: &crate::app::A) -> String {
        crate::state::full(app)["problems"].to_string()
    }

    #[test]
    fn a_broken_record_is_kept_aside_and_the_last_backup_goes_on() {
        let data = temp::data("mend");
        let rt = tokio::runtime::Builder::new_current_thread().build().unwrap();
        let open = || App::new(rt.handle().clone()).unwrap();
        let app = open();
        app.store.add_job(NewJob { title: "여행 계획".into(), ..Default::default() });
        crate::backup::make(&app, "시험").unwrap();
        close(app);
        std::fs::write(data.join("plop.db"), "이것은 저장소가 아니다".repeat(400)).unwrap();
        let app = open();
        assert_eq!(app.store.one("SELECT title FROM jobs", []).unwrap().s("title"), "여행 계획");
        assert!(problems(&app).contains("백업에서 이었어요"), "{}", problems(&app));
        close(app);
        std::fs::remove_dir_all(data.join("backups")).unwrap();
        std::fs::write(data.join("plop.db"), "이것도 아니다".repeat(400)).unwrap();
        let app = open();
        assert!(app.store.n("SELECT COUNT(*) FROM jobs", []) == 0 && problems(&app).contains("새로 시작했어요"));
        let kept = std::fs::read_dir(&data).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().starts_with("plop-깨진기록-")).count();
        assert!(kept >= 1);
    }
}
