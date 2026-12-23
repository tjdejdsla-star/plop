//! plop 지우기: 답을 먼저 보내고, 설치 파일이 둔 지우는 프로그램을 부른다. 그 프로그램이 plop 을 끝내고 지운다.
use super::{busy, installed};
use crate::os::proc;
use crate::prelude::*;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// Mac 의 plop 은 앱 하나라 다른 앱처럼 지운다.
const NOT_HERE: &str = if cfg!(target_os = "macos") {
    "응용 프로그램 폴더의 plop 을 휴지통으로 옮기면 지워져요"
} else {
    "원본에서 바로 도는 plop 이라 여기서 지울 수 없어요"
};

/// 두 번 눌러도 한 번만 지운다.
#[derive(Default)]
struct Leaving(AtomicBool);

pub fn remove(app: &A, rq: &Rq) -> Res {
    crate::direct::here(rq, true)?;
    let Some(keep) = rq.json()?["keep"].as_bool() else {
        return bad(400, "keep 는 true 또는 false 여야 해요.");
    };
    let Some(exe) = installed() else {
        return bad(409, NOT_HERE);
    };
    if busy(app).is_some() {
        return bad(409, "새 판으로 바꾸는 중이에요. 끝나면 다시 눌러 주세요");
    }
    if !app.of::<Leaving>().0.swap(true, Ordering::Relaxed) {
        let a = app.clone();
        App::thread("지우기", move || {
            std::thread::sleep(Duration::from_secs(1)); // 누른 화면에 답이 먼저 가게
            let mut cmd = Command::new(exe.with_file_name("uninstall.exe"));
            cmd.arg("/S").args((!keep).then_some("/PURGE"));
            if let Err(e) = proc::leave(&mut cmd) {
                note!("지우는 프로그램을 켜지 못했어요: {e}");
                a.of::<Leaving>().0.store(false, Ordering::Relaxed);
            }
        });
    }
    Ok(json!({"ok": true, "started": "remove"}).into())
}
