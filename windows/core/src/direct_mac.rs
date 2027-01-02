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

type Folders = [Option<bool>; allow::GUARDED.len()];

#[derive(Default)]
struct Prompts {
    asking: AtomicBool,
    presenting: Mutex<()>,
    screen: AtomicBool,
    folders: Mutex<Option<(Instant, Folders)>>,
}

impl Prompts {
    // macOS 는 이전 창이 남아 있으면 새 질문을 버릴 수 있다. 이때는 첫 요청도 아직 쓰지 않았다.
    fn present(&self, free: impl FnOnce() -> bool, request: impl FnOnce() -> bool) -> Result<bool, Bad> {
        let busy = || Bad::new(409, "잠시 뒤에 다시 해 주세요.");
        let _turn = self.presenting.try_lock().ok_or_else(busy)?;
        if self.asking.load(Relaxed) || !free() {
            return Err(busy());
        }
        Ok(request())
    }

    fn ask_folders(&self) {
        // 사람이 답하는 동안에도 상태를 읽을 수 있게, 답을 받은 뒤에만 잠근다.
        let replies = allow::ask_folders();
        *self.folders.lock() = Some((Instant::now(), replies));
    }

    fn first_folders(&self, current: Folders) -> bool {
        current.contains(&None) && self.folders.lock().is_none()
    }

    // 설정의 답이 늦을 때만 방금 실제로 열어 본 결과로 안내한다. 나중에 바꾼 설정이 우선이다.
    fn folders(&self, mut current: Folders) -> (Folders, bool) {
        let mut last = self.folders.lock();
        let Some((when, replies)) = last.as_mut() else { return (current, false) };
        if when.elapsed() < Duration::from_secs(60) {
            for (now, reply) in current.iter_mut().zip(replies) {
                if now.is_some() {
                    *reply = None;
                } else {
                    *now = *reply;
                }
            }
        }
        (current, true)
    }
}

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

fn automation(asking: bool) -> Vec<Value> {
    let mut known = KNOWN.lock();
    if known.0.is_none_or(|t| t.elapsed() > Duration::from_secs(3)) && !asking {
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

pub fn status(app: &A) -> Value {
    let ((name, quick), (pid, at)) = (control(), allow::who());
    let prompts = app.of::<Prompts>();
    let asking = prompts.asking.load(Relaxed);
    let (replies, asked) = prompts.folders(allow::GUARDED.map(allow::folder));
    let folders = std::array::from_fn::<_, { allow::GUARDED.len() }, _>(|i| {
        let f = allow::GUARDED[i];
        let label = match f {
            "Desktop" => "데스크탑",
            "Documents" => "문서",
            _ => "다운로드",
        };
        json!({"id": f.to_lowercase(), "name": label, "ok": replies[i]})
    });
    let files = (!folders.iter().any(|f| f["ok"].is_null())).then(|| folders.iter().all(|f| f["ok"] == true));
    let apps: Vec<&str> = PRESSED.iter().filter(|a| Path::new(a.1).is_dir()).map(|a| a.0).collect();
    json!({"files": files, "folders": folders, "filesAsked": asked, "accessibility": allow::control(), "control": {"name": name, "quick": quick},
        "screen": allow::screen(), "legacyScreen": os::release() < (14, 0), "disk": allow::disk(), "automation": automation(asking),
        "asking": asking, "who": program(&at), "apps": apps, "pid": pid})
}

/// 묻는 일은 한 번에 하나만, 뒤에서.
fn ask(app: &A, work: fn(&Prompts)) -> Result<bool, Bad> {
    let prompts = app.of::<Prompts>();
    prompts.present(dialog_free, || {
        let prompts = prompts.clone();
        prompts.asking.store(true, Relaxed);
        App::thread("Mac 권한 묻기", move || {
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| work(&prompts)));
            prompts.asking.store(false, Relaxed);
        });
        true
    })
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
pub fn ask_all(app: &A) -> Res {
    ask(app, |prompts| {
        if !allow::control() {
            allow::ask_control();
            answered(allow::control);
        }
        if !allow::screen() && !prompts.screen.swap(true, Relaxed) {
            allow::ask_screen();
            answered(allow::screen);
        }
        prompts.ask_folders();
        ask_apps();
    })?;
    ok()
}

fn settings_pane(name: &str) -> Option<&'static str> {
    Some(match name {
        "files" => "Privacy_FilesAndFolders",
        // 27.3 부터 이 주소는 보조 기술의 목록으로 간다. 새 목록으로 바로 가는 주소는 없어 그 위를 연다
        "accessibility" if !control().1 => "Privacy",
        "accessibility" => "Privacy_Accessibility",
        "screen" => "Privacy_ScreenCapture",
        "automation" => "Privacy_Automation",
        "disk" => "Privacy_AllFiles",
        _ => return None,
    })
}

/// 앞 질문에 답한 직후에는 닫히는 동안만 잠깐 기다린다.
fn dialog_free() -> bool {
    for _ in 0..20 {
        if !allow::asking() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    !allow::asking()
}

/// 아직 묻지 않은 것은 macOS 가 묻게 하고, 이미 답한 것은 고치는 자리를 연다.
pub fn open(app: &A, v: &Value) -> Res {
    let prompts = app.of::<Prompts>();
    let name = st(&v["pane"]);
    let Some(pane) = settings_pane(name) else { return bad(400, "설정 항목을 확인해 주세요.") };
    let prompt = match name {
        "accessibility" if !allow::control() => prompts.present(dialog_free, || allow::asked(allow::ask_control))?,
        "screen" if !allow::screen() => {
            prompts.present(dialog_free, || !prompts.screen.swap(true, Relaxed) && (allow::asked(allow::ask_screen) || allow::screen()))?
        }
        "files" if prompts.first_folders(allow::GUARDED.map(allow::folder)) => ask(app, Prompts::ask_folders)?,
        _ => false,
    };
    if prompt {
        return Ok(json!({"ok": true, "prompt": true}).into());
    }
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
    fn a_busy_dialog_preserves_the_first_request_and_rejects_overlapping_prompts() {
        let prompts = Prompts::default();
        let first = || !prompts.screen.swap(true, Relaxed);
        assert!(prompts.present(|| false, first).is_err());
        prompts.asking.store(true, Relaxed);
        assert!(prompts.present(|| true, first).is_err());
        prompts.asking.store(false, Relaxed);
        let accepted = prompts.present(
            || true,
            || {
                assert!(prompts.present(|| true, first).is_err());
                first()
            },
        );
        assert!(accepted.unwrap());
        assert!(!prompts.present(|| true, first).unwrap());
    }

    #[test]
    fn a_second_folder_request_does_not_claim_to_have_opened_a_prompt() {
        let app = crate::engines::own_app();
        let prompts = app.of::<Prompts>();
        prompts.asking.store(true, Relaxed);
        assert_eq!(ask(&app, Prompts::ask_folders).unwrap_err().code, 409);
        assert!(prompts.first_folders([None; 3]));
    }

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
        let s = status(&crate::engines::test_app());
        assert!(s["who"]["path"].is_string() && s["pid"].is_u64() && s["control"]["name"].is_string(), "{s}");
        assert!(s["folders"].as_array().is_some_and(|f| f.len() == 3) && s["automation"].as_array().is_some_and(|a| a.len() == APPS.len()), "{s}");
        assert!(["accessibility", "screen", "asking", "filesAsked", "legacyScreen"].iter().all(|k| s[k].is_boolean()), "{s}");
    }

    #[test]
    fn folder_answers_bridge_only_a_late_check_and_never_override_a_change() {
        let p = Prompts::default();
        let unknown = [None; 3];
        assert!(p.first_folders(unknown));
        assert!(!p.first_folders([Some(false); 3]));
        *p.folders.lock() = Some((Instant::now(), [Some(true), Some(false), None]));
        assert!(!p.first_folders(unknown));
        assert_eq!(p.folders(unknown), ([Some(true), Some(false), None], true));
        assert_eq!(p.folders([Some(false), Some(true), None]).0, [Some(false), Some(true), None]);
        assert_eq!(p.folders(unknown).0, unknown);
        *p.folders.lock() = Some((Instant::now() - Duration::from_secs(61), [Some(true); 3]));
        assert_eq!(p.folders(unknown), (unknown, true));
    }

    #[test]
    fn later_opens_each_specific_privacy_list() {
        assert_eq!(settings_pane("files"), Some("Privacy_FilesAndFolders"));
        assert_eq!(settings_pane("screen"), Some("Privacy_ScreenCapture"));
        assert_eq!(settings_pane("disk"), Some("Privacy_AllFiles"));
    }

    #[test]
    fn what_was_never_asked_is_asked_and_the_rest_opens_the_settings() {
        let app = crate::engines::own_app();
        let request = |pane: &str| match open(&app, &json!({"pane": pane})).unwrap() {
            Reply::Json(answer) => answer,
            _ => panic!("{pane}"),
        };
        for pane in ["accessibility", "screen", "files"] {
            assert_eq!(request(pane), json!({"ok": true, "prompt": true}), "{pane}");
        }
        let start = Instant::now();
        while app.of::<Prompts>().asking.load(Relaxed) {
            assert!(start.elapsed() < Duration::from_secs(3));
            std::thread::sleep(Duration::from_millis(5));
        }
        let after = status(&app);
        for item in ["accessibility", "screen", "files", "filesAsked"] {
            assert_eq!(after[item], true, "{item}");
        }
        for pane in ["screen", "files", "automation", "disk"] {
            assert_eq!(request(pane), json!({"ok": true}), "{pane}");
        }
        assert!(open(&app, &json!({"pane": "camera"})).is_err());
    }
}
