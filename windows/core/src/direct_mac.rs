//! 이 Mac 의 권한을 보고, 묻게 하고, 켜는 자리를 연다(server/direct_mac.py 의 status, settings, ask_all). 허용은 사람이 누른다.
use crate::os::{self, allow};
use crate::prelude::*;
use parking_lot::Mutex;
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::{Duration, Instant};

const PANE: &str = "x-apple.systempreferences:com.apple.preference.security?";

/// 자동화를 물어볼 앱: 이름표, 묶음 이름, 사람이 부르는 이름
const APPS: [(&str, &str, &str); 8] = [
    ("systemevents", "com.apple.systemevents", "화면 조작(System Events)"),
    ("finder", "com.apple.finder", "Finder"),
    ("mail", "com.apple.mail", "Mail"),
    ("calendar", "com.apple.iCal", "캘린더"),
    ("reminders", "com.apple.reminders", "미리 알림"),
    ("notes", "com.apple.Notes", "메모"),
    ("safari", "com.apple.Safari", "Safari"),
    ("chrome", "com.google.Chrome", "Chrome"),
];

/// 화면을 보고 누를 수 있다고 알리는 앱과 그 자리
const PRESSED: [(&str, &str); 8] = [
    ("finder", "/System/Library/CoreServices/Finder.app"),
    ("textedit", "/System/Applications/TextEdit.app"),
    ("notes", "/System/Applications/Notes.app"),
    ("preview", "/System/Applications/Preview.app"),
    ("calendar", "/System/Applications/Calendar.app"),
    ("mail", "/System/Applications/Mail.app"),
    ("safari", "/Applications/Safari.app"),
    ("chrome", "/Applications/Google Chrome.app"),
];

/// 앱마다 마지막으로 안 답과 본 때. 꺼져 있는 앱은 답하지 않아 앞의 것을 보여 준다.
static KNOWN: Mutex<(Option<Instant>, [Option<bool>; APPS.len()])> = Mutex::new((None, [None; APPS.len()]));
/// 지금 차례로 묻는 중인가. 묻는 창은 사람이 답할 때까지 멈춰 있다
static ASKING: AtomicBool = AtomicBool::new(false);

/// 앱을 대신 누르는 권한은 macOS 마다 이름이 다르고, 27.3 부터는 켜기 한 번으로 되지 않는다(quick).
fn control() -> (&'static str, bool) {
    match os::release() {
        v if v >= (27, 3) => ("시스템 및 앱 보호 기능 오버라이드", false),
        v if v >= (27, 0) => ("기기 제어 및 데이터 접근", true),
        _ => ("손쉬운 사용", true),
    }
}

/// 이 macOS 가 앱 제어 권한을 부르는 이름.
pub fn control_name() -> &'static str {
    control().0
}

fn automation() -> Vec<Value> {
    let mut known = KNOWN.lock();
    if known.0.is_none_or(|t| t.elapsed() > Duration::from_secs(3)) && !ASKING.load(Relaxed) {
        known.0 = Some(Instant::now());
        for (at, app) in APPS.iter().enumerate() {
            known.1[at] = allow::automate(app.1, false).or(known.1[at]);
        }
    }
    APPS.iter().zip(known.1).map(|(app, ok)| json!({"id": app.0, "name": app.2, "ok": ok})).collect()
}

fn ask_apps() {
    for (at, app) in APPS.iter().enumerate() {
        let _ = os::proc::output(Command::new("/usr/bin/open").args(["-g", "-j", "-b", app.1]), None, Duration::from_secs(15));
        std::thread::sleep(Duration::from_millis(1500)); // 앱이 켜져 있어야 물어볼 수 있다
        let said = allow::automate(app.1, true);
        let mut known = KNOWN.lock();
        known.1[at] = said.or(known.1[at]);
    }
}

/// 시스템 설정의 목록에 보이는 이름과 자리. macOS 는 권한을 자리로 기억하는데, 설정에서 켠 한글 자리는 자모가 풀려 적혀
/// 돌고 있는 자리와 어긋난다(켜도 안 켜짐). plain 이 아니면 영문 자리에서 켜야 한다.
fn program(at: &Path) -> Value {
    let app = at.ancestors().find(|p| p.extension().is_some_and(|e| e == "app"));
    let name = if app.is_some() { app.and_then(Path::file_stem) } else { at.file_name() };
    let path = app.unwrap_or(at).to_string_lossy();
    let plain = icu_normalizer::DecomposingNormalizerBorrowed::new_nfd().normalize(&path) == nfc(&path);
    json!({"name": name.map(|n| n.to_string_lossy()), "path": path, "plain": plain})
}

pub fn status() -> Value {
    let ((name, quick), (pid, at)) = (control(), allow::who());
    let folders = allow::GUARDED.map(|f| {
        let label = match f {
            "Desktop" => "데스크탑",
            "Documents" => "문서",
            _ => "다운로드",
        };
        json!({"id": f.to_lowercase(), "name": label, "ok": allow::folder(f)})
    });
    let files = (!folders.iter().any(|f| f["ok"].is_null())).then(|| folders.iter().all(|f| f["ok"] == true));
    let apps: Vec<&str> = PRESSED.iter().filter(|a| Path::new(a.1).is_dir()).map(|a| a.0).collect();
    json!({"files": files, "folders": folders, "accessibility": allow::control(), "control": {"name": name, "quick": quick}, "screen": allow::screen(),
        "disk": allow::disk(), "automation": automation(), "asking": ASKING.load(Relaxed), "who": program(&at), "apps": apps, "pid": pid})
}

/// 묻는 일은 한 번에 하나만, 뒤에서.
fn ask(work: fn()) {
    if !ASKING.swap(true, Relaxed) {
        App::thread("Mac 권한 묻기", move || {
            let _ = std::panic::catch_unwind(work);
            ASKING.store(false, Relaxed);
        });
    }
}

/// 묻는 창에 답하고 시스템 설정에서 켤 때까지 기다린다. 켜지 않으면 창이 사라지고 30초 뒤에 넘어간다.
fn answered(on: fn() -> bool) {
    let mut quiet = 0;
    while quiet < 30 && !on() {
        std::thread::sleep(Duration::from_secs(1));
        quiet = if allow::asking() { 0 } else { quiet + 1 };
    }
}

/// Mac 앞에 있는 사람이 누른 뒤에만: 앱 제어와 화면 기록, 그다음 폴더와 앱마다 묻는 창을 하나씩 차례로 띄운다.
pub fn ask_all() -> Res {
    ask(|| {
        for (on, request) in [(allow::control as fn() -> bool, allow::ask_control as fn()), (allow::screen, allow::ask_screen)] {
            if !on() {
                request();
                answered(on);
            }
        }
        allow::ask_folders();
        ask_apps();
    });
    ok()
}

/// 아직 묻지 않은 것은 macOS 가 묻게 하고, 이미 답한 것은 고치는 자리를 연다.
pub fn open(v: &Value) -> Res {
    let pane = match st(&v["pane"]) {
        "accessibility" if !allow::control() && allow::asked(allow::ask_control) => return ok(),
        "screen" if !allow::screen() && allow::asked(allow::ask_screen) => return ok(),
        // 한 번도 묻지 않은 프로그램은 설정 목록에 없다
        "files" if allow::GUARDED.iter().any(|f| allow::folder(f).is_none()) => {
            ask(allow::ask_folders);
            return ok();
        }
        "files" => "Privacy_FilesAndFolders",
        // 27.3 부터 이 주소는 보조 기술의 목록으로 간다. 새 목록으로 바로 가는 주소는 없어 그 위를 연다
        "accessibility" if !control().1 => "Privacy",
        "accessibility" => "Privacy_Accessibility",
        "screen" => "Privacy_ScreenCapture",
        "automation" => "Privacy_Automation",
        "disk" => "Privacy_AllFiles",
        _ => return bad(400, "설정 항목을 확인해 주세요."),
    };
    os::open(&format!("{PANE}{pane}")).map_err(|_| Bad::new(500, "시스템 설정을 열지 못했어요."))?;
    if pane == "Privacy_AllFiles" && allow::disk() != Some(true) {
        let _ = os::reveal(&allow::who().1); // 이 목록에는 저절로 오르지 않을 수 있어, 끌어다 넣을 파일을 보여 준다
    }
    ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_program_to_turn_on_is_called_by_what_the_settings_list_shows() {
        assert_eq!(
            program(Path::new("/Applications/plop.app/Contents/MacOS/plop-core")),
            json!({"name": "plop", "path": "/Applications/plop.app", "plain": true})
        );
        assert_eq!(program(Path::new("/Users/me/작업/plop-core")), json!({"name": "plop-core", "path": "/Users/me/작업/plop-core", "plain": false}));
    }

    #[test]
    fn what_the_app_reads_is_all_there() {
        let s = status();
        assert!(s["who"]["path"].is_string() && s["pid"].is_u64() && s["control"]["name"].is_string(), "{s}");
        assert!(s["folders"].as_array().is_some_and(|f| f.len() == 3) && s["automation"].as_array().is_some_and(|a| a.len() == APPS.len()), "{s}");
        assert!(["accessibility", "screen", "asking"].iter().all(|k| s[k].is_boolean()), "{s}");
    }

    #[test]
    fn what_was_never_asked_is_asked_and_the_rest_opens_the_settings() {
        for pane in ["accessibility", "screen", "files", "automation", "disk"] {
            assert!(open(&json!({"pane": pane})).is_ok(), "{pane}");
        }
        assert!(open(&json!({"pane": "camera"})).is_err());
        assert_eq!((status()["accessibility"].clone(), status()["screen"].clone()), (json!(true), json!(true)));
    }
}
