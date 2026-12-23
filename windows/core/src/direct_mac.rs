//! 이 Mac 의 권한을 보고, 켜는 자리를 연다(server/direct_mac.py 의 status 와 open_settings).
use super::here;
use crate::os::{self, mac_allow as allow};
use crate::prelude::*;

const PANE: &str = "x-apple.systempreferences:com.apple.preference.security?";

/// 앱을 대신 누르는 권한은 macOS 마다 이름이 다르고, 27.3 부터는 켜기 한 번으로 되지 않는다(quick).
fn control() -> (&'static str, bool) {
    match os::release() {
        v if v >= (27, 3) => ("시스템 및 앱 보호 기능 오버라이드", false),
        v if v >= (27, 0) => ("기기 제어 및 데이터 접근", true),
        _ => ("손쉬운 사용", true),
    }
}

/// 자동화는 앱마다 따로라 쓸 때 macOS 가 묻는다. 여기서는 모른다고 비워 둔다.
pub fn access(_: &A, rq: &Rq) -> Res {
    here(rq, false)?;
    let (name, quick) = control();
    Ok(json!({"files": allow::folders(), "accessibility": allow::control(), "screen": allow::screen(), "automation": [],
        "control": {"name": name, "quick": quick}, "pid": std::process::id()})
    .into())
}

/// 아직 묻지 않은 것은 macOS 가 묻게 하고, 이미 답한 것은 고치는 자리를 연다.
pub fn act(_: &A, rq: &Rq) -> Res {
    here(rq, true)?;
    let v = rq.json()?;
    if v["action"] != "settings" {
        return bad(400, "아직 Google 계정은 이을 수 없어요.");
    }
    let quick = control().1;
    let pane = match st(&v["pane"]) {
        "files" if allow::folders().is_none() => {
            App::thread("폴더 권한", allow::ask_folders); // 답을 고를 때까지 돌아오지 않는다
            return ok();
        }
        "files" => "Privacy_FilesAndFolders",
        // 27.3 부터 이 주소는 보조 기술의 목록으로 간다. 새 목록으로 바로 가는 주소는 없어 그 위를 연다
        "accessibility" if !quick => "Privacy",
        "accessibility" => {
            allow::ask_control();
            "Privacy_Accessibility"
        }
        "screen" => {
            allow::ask_screen();
            "Privacy_ScreenCapture"
        }
        "automation" => "Privacy_Automation",
        _ => return bad(400, "설정 항목을 확인해 주세요."),
    };
    os::open(&format!("{PANE}{pane}")).map_err(|_| Bad::new(500, "시스템 설정을 열지 못했어요."))?;
    ok()
}
