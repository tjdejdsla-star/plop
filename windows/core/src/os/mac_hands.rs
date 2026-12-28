//! plop 밖을 바꾸는 것(macOS): 열기, Finder 에서 보이기, 휴지통, 잠들지 않게 하기. 시험은 mac_fake 를 쓴다.
#![cfg_attr(any(test, feature = "practice"), allow(dead_code))]
use super::mac_cf::{self as cf, Own, Raw};
use super::proc;
use parking_lot::Mutex;
use std::ffi::{c_char, c_int, c_void, CStr, CString, OsStr};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

#[link(name = "IOKit", kind = "framework")]
extern "C" {
    fn IOPMAssertionCreateWithName(kind: Raw, level: u32, name: Raw, id: *mut u32) -> c_int;
    fn IOPMAssertionRelease(id: u32) -> c_int;
}

#[link(name = "Foundation", kind = "framework")]
extern "C" {}

#[link(name = "objc")]
extern "C" {
    fn objc_getClass(name: *const c_char) -> Raw;
    fn sel_registerName(name: *const c_char) -> Raw;
    fn objc_msgSend();
    fn objc_autoreleasePoolPush() -> *mut c_void;
    fn objc_autoreleasePoolPop(pool: *mut c_void);
}

/// 화면은 꺼지게 두고 잠만 막는다. plop 이 꺼지면 macOS 가 저절로 푼다.
pub fn keep_awake(on: bool) {
    static HELD: Mutex<Option<u32>> = Mutex::new(None);
    let mut held = HELD.lock();
    match (on, *held) {
        (true, None) => *held = hold(),
        (false, Some(id)) => {
            // SAFETY: 우리가 받은 번호를 한 번만 돌려준다
            unsafe { IOPMAssertionRelease(id) };
            *held = None;
        }
        _ => {}
    }
}

fn hold() -> Option<u32> {
    const ON: u32 = 255;
    let (kind, why) = (Own::text("PreventUserIdleSystemSleep")?, Own::text("plop 이 맡은 일을 하고 있어요")?);
    let mut id = 0;
    // SAFETY: 살아 있는 두 글과 번호를 받을 자리를 준다
    let code = unsafe { IOPMAssertionCreateWithName(kind.raw(), ON, why.raw(), &mut id) };
    (code == 0).then_some(id)
}

fn finder(args: &[&OsStr]) -> Result<(), String> {
    let o = proc::output(Command::new("/usr/bin/open").args(args), None, Duration::from_secs(20)).map_err(|e| e.to_string())?;
    o.ok().then_some(()).ok_or_else(|| o.err.lines().next().unwrap_or("macOS 가 열지 못했어요").trim().to_string())
}

pub fn open(target: &str) -> Result<(), String> {
    if target.starts_with('-') {
        return Err("열 수 있는 주소나 파일이 아니에요".into()); // open 의 표시로 읽히지 않게
    }
    finder(&[target.as_ref()])
}

#[cfg_attr(any(test, feature = "practice"), allow(dead_code))]
pub fn open_with(app: &str, target: &str) -> Result<(), String> {
    finder(&["-a".as_ref(), app.as_ref(), target.as_ref()])
}

/// 구글이 서명한 Chrome 이 그대로 도는가. 남이 조종하도록 켠 것(디버깅 문, 다른 자료 폴더)은 사용자가 쓰는 Chrome 이 아니다.
#[cfg_attr(any(test, feature = "practice"), allow(dead_code))]
pub fn real_chrome(pid: u32) -> bool {
    const SIGNED: &str = r#"-R=anchor apple generic and certificate leaf[subject.OU] = "EQHXZ8M8AV" and identifier "com.google.Chrome""#;
    // Chrome 은 빼기 표를 하나만 붙여도 알아듣는다
    const STEERED: [&str; 6] =
        ["-remote-debugging", "-user-data-dir", "-load-extension", "-enable-automation", "-enable-unsafe-extension-debugging", "-cmd-prefix"];
    let (pid, wait) = (pid.to_string(), Duration::from_secs(20));
    let args = proc::output(Command::new("/bin/ps").args(["-ww", "-o", "command=", "-p", &pid]), None, wait);
    let free = args.is_ok_and(|o| o.ok() && !o.out.is_empty() && !STEERED.iter().any(|w| o.out.contains(w)));
    free && proc::output(Command::new("/usr/bin/codesign").args(["--verify", SIGNED, &pid]), None, wait).is_ok_and(|o| o.ok())
}

pub fn reveal(path: &Path) -> Result<(), String> {
    finder(&["-R".as_ref(), path.as_os_str()])
}

/// 관리자의 것으로 파일들을 둔다. 글은 명령 속에 담아 보낸다: 파일로 건네면 암호를 치는 사이 다른 프로그램이 바꿀 수 있다.
#[cfg_attr(any(test, feature = "practice"), allow(dead_code))]
pub fn seal(dir: &Path, files: &[(&str, &[u8])], why: &str) -> Result<(), String> {
    use base64::{engine::general_purpose::STANDARD, Engine};
    const ASK: &str = "on run a\ndo shell script (item 1 of a) with prompt (item 2 of a) with administrator privileges\nend run";
    let quoted = |s: &str| format!("'{}'", s.replace('\'', r"'\''"));
    let (at, top) = (quoted(&dir.to_string_lossy()), quoted(&dir.parent().ok_or("둘 곳이 없어요")?.to_string_lossy()));
    let mut run = format!("umask 022; /bin/rm -rf {at} && /bin/mkdir -p {at}");
    for (name, text) in files {
        run += &format!(" && echo {} | /usr/bin/base64 -D > {at}/{}", STANDARD.encode(text), quoted(name));
    }
    run += &format!(" && /usr/sbin/chown -R root:wheel {top} && /bin/chmod -R -N {top} && /bin/chmod -R u=rwX,go=rX {top}");
    let mut ask = Command::new("/usr/bin/osascript");
    ask.args(["-e", ASK, &run, why]);
    let o = proc::output(&mut ask, None, Duration::from_secs(300)).map_err(|e| e.to_string())?;
    match o.err.trim() {
        _ if o.ok() => Ok(()),
        e if e.contains("-128") => Err("Mac 암호 창을 닫아서 두지 않았어요.".into()),
        e => Err(e.lines().last().unwrap_or("파일을 두지 못했어요").into()),
    }
}

/// Foundation 의 물건에게 시킬 일의 이름.
fn told(name: &CStr) -> Raw {
    // SAFETY: 끝이 0 인 이름을 준다
    unsafe { sel_registerName(name.as_ptr()) }
}

/// Finder 에서 "휴지통으로 이동" 한 것과 같다. 휴지통이 없는 디스크면 macOS 가 거절하고, 지우지 않는다.
pub fn trash(path: &Path) -> Result<(), String> {
    let raw = CString::new(path.as_os_str().as_bytes()).map_err(|_| "이름에 쓸 수 없는 글자가 있어요")?;
    let dir = path.symlink_metadata().is_ok_and(|m| m.is_dir());
    type New = unsafe extern "C" fn(Raw, Raw) -> Raw;
    type At = unsafe extern "C" fn(Raw, Raw, *const c_char, bool, Raw) -> Raw;
    type Go = unsafe extern "C" fn(Raw, Raw, Raw, *mut Raw, *mut Raw) -> bool;
    type Any = unsafe extern "C" fn();
    // SAFETY: 이름이 정해진 클래스와 방법을 그 모양대로 부른다. 받은 것은 모두 pool 이 거두고, 까닭의 글은 그 전에 베낀다
    unsafe {
        let (get, at, go) =
            (std::mem::transmute::<Any, New>(objc_msgSend), std::mem::transmute::<Any, At>(objc_msgSend), std::mem::transmute::<Any, Go>(objc_msgSend));
        let pool = objc_autoreleasePoolPush();
        let desk = get(objc_getClass(c"NSFileManager".as_ptr()), told(c"defaultManager"));
        let place = told(c"fileURLWithFileSystemRepresentation:isDirectory:relativeToURL:");
        let url = at(objc_getClass(c"NSURL".as_ptr()), place, raw.as_ptr(), dir, std::ptr::null());
        let mut why: Raw = std::ptr::null();
        let ok = !url.is_null() && go(desk, told(c"trashItemAtURL:resultingItemURL:error:"), url, std::ptr::null_mut(), &mut why);
        let said = (!ok && !why.is_null()).then(|| cf::text_of(get(why, told(c"localizedDescription")))).flatten();
        objc_autoreleasePoolPop(pool);
        ok.then_some(()).ok_or_else(|| said.unwrap_or_else(|| "휴지통으로 옮기지 못했어요".into()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_looks_like_a_flag_is_not_opened() {
        assert!(open("-R/").is_err());
    }

    #[test]
    fn what_is_not_there_cannot_be_trashed() {
        let e = trash(Path::new("/no/such/file")).unwrap_err();
        assert!(!e.is_empty() && e != "휴지통으로 옮기지 못했어요", "{e}");
    }

    /// 사람의 휴지통을 쓰지 않게, 따로 만들어 붙인 디스크의 자리를 PLOP_TRY_TRASH 로 주고 골라 돌린다.
    #[test]
    #[ignore = "진짜 휴지통을 쓴다"]
    fn a_throwaway_file_goes_to_the_trash_of_its_disk() {
        let disk = std::path::PathBuf::from(std::env::var_os("PLOP_TRY_TRASH").expect("PLOP_TRY_TRASH"));
        assert!(disk.starts_with("/Volumes") || disk.starts_with("/private/tmp"));
        let file = disk.join("plop-core-test-버릴 것.txt");
        std::fs::write(&file, "버릴 것").unwrap();
        assert_eq!(trash(&file), Ok(()));
        assert!(!file.exists());
    }

    /// 잠을 막았다 바로 푼다. 설정은 바꾸지 않는다.
    #[test]
    #[ignore = "진짜 전원 관리에 말한다"]
    fn the_mac_is_kept_awake_only_while_asked() {
        let said = || {
            let o = proc::output(Command::new("/usr/bin/pmset").args(["-g", "assertions"]), None, Duration::from_secs(10)).unwrap().out;
            o.lines().any(|l| l.contains(&format!("pid {}(", std::process::id())) && l.contains("PreventUserIdleSystemSleep"))
        };
        assert!(!said());
        keep_awake(true);
        keep_awake(true);
        assert!(said());
        keep_awake(false);
        assert!(!said());
    }
}
