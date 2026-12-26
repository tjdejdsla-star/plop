//! 윈도우 함수. 이 폴더(os) 말고는 unsafe 를 쓰지 않는다.
use parking_lot::Mutex;
use std::ffi::{OsStr, OsString};
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::path::{Path, PathBuf};
use windows_sys::core::PCWSTR;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Storage::FileSystem::{
    GetDiskFreeSpaceExW, GetDriveTypeW, GetFileInformationByHandle, GetLogicalDrives, GetVolumePathNameW, BY_HANDLE_FILE_INFORMATION,
    FILE_FLAG_BACKUP_SEMANTICS,
};
use windows_sys::Win32::System::Com::{CoInitializeEx, CoTaskMemFree, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE};
use windows_sys::Win32::System::Console::SetConsoleCtrlHandler;
use windows_sys::Win32::System::Diagnostics::ToolHelp::*;
use windows_sys::Win32::System::Power::*;
use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::System::SystemInformation::*;
use windows_sys::Win32::System::Threading::*;
use windows_sys::Win32::System::Threading::{GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

/// 늘 붙어 있는 드라이브(DRIVE_FIXED). windows-sys 에는 다른 기능 묶음에 들어 있다.
const FIXED: u32 = 3;

/// 윈도우 함수에 줄 글(끝에 0).
pub fn wide(s: impl AsRef<OsStr>) -> Vec<u16> {
    s.as_ref().encode_wide().chain(Some(0)).collect()
}

/// 작업 스케줄러에 걸린 것 모두.
pub fn timetables() -> Vec<super::Timetable> {
    let mut ask = std::process::Command::new("schtasks.exe");
    ask.args(["/query", "/xml", "ONE"]);
    let said = super::proc::output(&mut ask, None, std::time::Duration::from_secs(20)).ok().filter(|o| o.ok());
    said.map(|o| super::Timetable::Tasks(o.out.replace('\0', ""))).into_iter().collect()
}

pub fn memory() -> Option<(u64, u64)> {
    let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    // SAFETY: 크기를 적은 구조체 하나를 채워 준다
    (unsafe { GlobalMemoryStatusEx(&mut m) } != 0).then_some((m.ullAvailPhys, m.ullTotalPhys))
}

pub fn windowed() -> std::collections::HashSet<u32> {
    use windows_sys::core::BOOL;
    use windows_sys::Win32::UI::WindowsAndMessaging::{EnumWindows, GetWindowThreadProcessId, IsWindowVisible};
    unsafe extern "system" fn see(h: HWND, to: LPARAM) -> BOOL {
        // SAFETY: to 는 아래에서 넘긴 집합이고, EnumWindows 가 돌아오기 전에만 불린다
        unsafe {
            let mut pid = 0;
            if IsWindowVisible(h) != 0 && GetWindowThreadProcessId(h, &mut pid) != 0 {
                (*(to as *mut std::collections::HashSet<u32>)).insert(pid);
            }
        }
        1
    }
    let mut out = std::collections::HashSet::new();
    // SAFETY: 이 함수가 끝나기 전에 모두 불리고, 그동안 out 은 여기 있다
    unsafe { EnumWindows(Some(see), std::ptr::from_mut(&mut out) as LPARAM) };
    out
}

/// 다른 프로그램이 plop 을 따로 떼어 켰으면 "Ctrl+C 를 흘려듣는다"가 물려 있고, 터미널에서 도는 것에게까지 내려간다. 그것을 푼다.
pub fn hear_ctrl_c() {
    // SAFETY: 이 프로그램의 표시 하나만 바꾼다
    unsafe { SetConsoleCtrlHandler(None, 0) };
}

pub fn end(pid: u32) -> Result<(), String> {
    // SAFETY: 끝내기만 하는 손잡이를 열어 쓰고 닫는다
    let done = unsafe {
        let h = OpenProcess(PROCESS_TERMINATE, 0, pid);
        if h.is_null() {
            return Err(std::io::Error::last_os_error().to_string());
        }
        let done = TerminateProcess(h, 1);
        CloseHandle(h);
        done
    };
    (done != 0).then_some(()).ok_or_else(|| std::io::Error::last_os_error().to_string())
}

/// 부모가 먼저 끝나면 그 번호를 상관없는 프로그램이 다시 쓴다. 자식보다 늦게 태어난 것은 부모가 아니다.
pub fn parent(pid: u32) -> Option<u32> {
    let up = processes().into_iter().find(|p| p.pid == pid)?.parent;
    match (started(up), started(pid)) {
        (Some(up), Some(me)) if up > me => None,
        _ => Some(up),
    }
}

pub fn started(pid: u32) -> Option<u64> {
    let zero = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
    let (mut made, mut gone, mut kernel, mut user) = (zero, zero, zero, zero);
    // SAFETY: 보기만 하는 손잡이를 열어 시각을 받고 바로 닫는다
    let ok = unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return None;
        }
        let ok = GetProcessTimes(h, &mut made, &mut gone, &mut kernel, &mut user);
        CloseHandle(h);
        ok
    };
    (ok != 0).then_some((made.dwHighDateTime as u64) << 32 | made.dwLowDateTime as u64)
}

pub fn processes() -> Vec<super::Process> {
    let mut out = vec![];
    // SAFETY: 받은 손잡이를 끝에서 닫는다. 이름은 0 앞까지만 읽는다
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE {
            return out;
        }
        let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..std::mem::zeroed() };
        let mut more = Process32FirstW(snap, &mut e) != 0;
        while more {
            let len = e.szExeFile.iter().position(|c| *c == 0).unwrap_or(e.szExeFile.len());
            out.push(super::Process { pid: e.th32ProcessID, parent: e.th32ParentProcessID, name: String::from_utf16_lossy(&e.szExeFile[..len]) });
            more = Process32NextW(snap, &mut e) != 0;
        }
        CloseHandle(snap);
    }
    out
}

/// 스레드마다 따로 세는 SetThreadExecutionState 대신 프로그램 하나의 부탁으로 한다. 그래야 켠 스레드와 끄는 스레드가 달라도 되고,
/// 까닭이 `powercfg /requests` 에 보인다.
pub fn keep_awake(on: bool) {
    /// (부탁의 손잡이, 지금 켜 두었나)
    static ASK: Mutex<(usize, bool)> = Mutex::new((0, false));
    let mut ask = ASK.lock();
    if ask.1 == on {
        return;
    }
    // SAFETY: 까닭 글은 부르는 동안 살아 있고, 손잡이는 프로그램이 끝날 때까지 둔다
    unsafe {
        if ask.0 == 0 {
            let mut why = wide("plop 이 맡은 일을 하고 있어요");
            let mut c = REASON_CONTEXT { Version: 0, Flags: POWER_REQUEST_CONTEXT_SIMPLE_STRING, ..Default::default() };
            c.Reason.SimpleReasonString = why.as_mut_ptr();
            let h = PowerCreateRequest(&c);
            if h == INVALID_HANDLE_VALUE || h.is_null() {
                crate::note!("잠들지 않게 하지 못했어요: {}", std::io::Error::last_os_error());
                return;
            }
            ask.0 = h as usize;
        }
        let h = ask.0 as HANDLE;
        let done = if on { PowerSetRequest(h, PowerRequestSystemRequired) } else { PowerClearRequest(h, PowerRequestSystemRequired) };
        if done != 0 {
            ask.1 = on;
        }
    }
}

/// 셸 함수는 다른 프로그램의 확장(COM)을 부르기도 해서, 부르는 스레드가 COM 을 켜 두어야 한다.
struct Com(bool);

impl Com {
    fn here() -> Com {
        // SAFETY: 이 스레드에서 켜고, 켰으면 놓을 때 끈다. 이미 다른 모양으로 켜 둔 스레드면 거절되고 그대로 쓴다
        Com(unsafe { CoInitializeEx(std::ptr::null(), (COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) as u32) } >= 0)
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        if self.0 {
            // SAFETY: 위에서 켠 스레드와 같다(다른 스레드로 넘기지 않는다)
            unsafe { CoUninitialize() }
        }
    }
}

fn shell(verb: PCWSTR, file: &OsStr, args: Option<&str>) -> Result<(), String> {
    let (file, args) = (wide(file), args.map(wide));
    let a = args.as_ref().map(|a| a.as_ptr()).unwrap_or(std::ptr::null());
    let _com = Com::here();
    // SAFETY: 글들이 부르는 동안 살아 있다
    let r = unsafe { ShellExecuteW(std::ptr::null_mut(), verb, file.as_ptr(), a, std::ptr::null(), SW_SHOWNORMAL) };
    if r as isize > 32 {
        Ok(())
    } else {
        Err(format!("열지 못했어요({})", r as isize))
    }
}

pub fn open(target: &str) -> Result<(), String> {
    shell(std::ptr::null(), OsStr::new(target), None)
}

/// 이 운영체제는 적어 두지 않는다.
pub fn is_screenshot(_: &Path) -> bool {
    false
}

pub fn reveal(path: &Path) -> Result<(), String> {
    // 탐색기는 / 를 알아듣지 못하고, 없는 파일이면 엉뚱한 폴더를 연다
    let path = full(path)?;
    shell(std::ptr::null(), OsStr::new("explorer.exe"), Some(&format!("/select,\"{}\"", path.display())))
}

/// 있는 파일의 온전한 경로(\\ 로).
fn full(path: &Path) -> Result<std::path::PathBuf, String> {
    let p = std::path::absolute(path).map_err(|e| format!("경로가 이상해요: {e}"))?;
    if p.symlink_metadata().is_err() {
        return Err("그 파일을 찾지 못했어요.".into());
    }
    Ok(p)
}

/// 휴지통이 있는 드라이브인가. USB 막대나 네트워크 드라이브에서는 휴지통으로 보내기가 바로 지우기가 된다.
fn has_bin(path: &Path) -> bool {
    let mut root = [0u16; 260];
    // SAFETY: 끝에 0 이 붙은 글과, 마련한 자리와 그 크기를 준다
    unsafe { GetVolumePathNameW(wide(path).as_ptr(), root.as_mut_ptr(), root.len() as u32) != 0 && GetDriveTypeW(root.as_ptr()) == FIXED }
}

/// 폴더는 관리자 권한이 없어도 되는 정션으로, 파일은 심볼릭 링크가 안 되면 하드 링크로 잇는다.
pub fn link(from: &Path, to: &Path) -> std::io::Result<()> {
    use std::os::windows::fs::{symlink_dir, symlink_file};
    use std::os::windows::process::CommandExt;
    if !from.is_dir() {
        return symlink_file(from, to).or_else(|_| std::fs::hard_link(from, to));
    }
    symlink_dir(from, to).or_else(|e| {
        let (a, b) = (from.to_string_lossy(), to.to_string_lossy());
        // 따옴표 안에서도 cmd 가 풀어 읽는 글자
        if [&a, &b].iter().any(|p| p.contains(['%', '"', '!', '^'])) {
            return Err(e);
        }
        let mut c = std::process::Command::new("cmd");
        c.raw_arg(format!("/d /c mklink /J \"{b}\" \"{a}\""));
        match super::proc::output(&mut c, None, std::time::Duration::from_secs(20)) {
            Ok(o) if o.ok() => Ok(()),
            _ => Err(e),
        }
    })
}

pub fn trash(path: &Path) -> Result<(), String> {
    let path = full(path)?;
    if !has_bin(&path) {
        return Err("이 드라이브에는 휴지통이 없어 지우지 않았어요.".into());
    }
    let mut from = wide(&path);
    from.push(0); // 목록의 끝은 0 두 개
    let mut op = SHFILEOPSTRUCTW {
        wFunc: FO_DELETE,
        pFrom: from.as_ptr(),
        // WANTNUKEWARNING: 휴지통을 꺼 두었거나 너무 큰 파일이면 그냥 지우지 말고 사람에게 묻는다
        fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_WANTNUKEWARNING | FOF_NOERRORUI | FOF_SILENT) as u16,
        // SAFETY: 나머지 칸은 0(없음)이 맞는 값이다
        ..unsafe { std::mem::zeroed() }
    };
    let _com = Com::here();
    // SAFETY: from 이 부르는 동안 살아 있다
    let code = unsafe { SHFileOperationW(&mut op) };
    if code != 0 || op.fAnyOperationsAborted != 0 || path.symlink_metadata().is_ok() {
        return Err(format!("휴지통으로 보내지 못했어요({code})"));
    }
    Ok(())
}

/// 윈도우 화면의 말. 날짜와 돈의 나라(GetUserDefaultLocaleName)는 화면의 말과 다를 수 있어 쓰지 않는다.
pub fn language() -> Option<String> {
    use windows_sys::Win32::Globalization::{GetUserPreferredUILanguages, MUI_LANGUAGE_NAME};
    let mut buf = [0u16; 256];
    let (mut many, mut size) = (0u32, buf.len() as u32);
    // SAFETY: 마련한 자리와 크기를 준다. "ko-KR\0en-US\0\0" 모양으로 온다
    let ok = unsafe { GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut many, buf.as_mut_ptr(), &mut size) } != 0;
    (ok && many > 0).then(|| String::from_utf16_lossy(&buf[..2]).to_lowercase())
}

/// 마지막으로 글자판이나 마우스를 만진 뒤 지난 초.
pub fn idle() -> Option<f64> {
    let mut last = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    // SAFETY: 크기를 적어 둔 구조체 하나를 채우게 한다
    let known = unsafe { GetLastInputInfo(&mut last) } != 0;
    // SAFETY: 넘기는 것이 없다. 두 값 모두 켜진 뒤 49일마다 0 으로 돌아가서 감아 뺀다
    let ticks = unsafe { GetTickCount() };
    known.then(|| f64::from(ticks.wrapping_sub(last.dwTime)) / 1000.0)
}

/// 사람이 제 바탕 화면을 보고 있지 않은가. 잠근 뒤에도 로그인 정보가 "풀림"으로 남는 윈도우가 있어 두 가지로 묻는다.
pub fn locked() -> bool {
    said_locked() || on_another_desktop()
}

/// 잠금 화면과 관리자 허용 창은 보통 프로그램이 열 수 없는 다른 바탕에 뜬다.
fn on_another_desktop() -> bool {
    use windows_sys::Win32::System::StationsAndDesktops::{CloseDesktop, OpenInputDesktop, DESKTOP_READOBJECTS};
    // SAFETY: 넘기는 자리가 없고, 연 것은 바로 닫는다
    unsafe {
        let now = OpenInputDesktop(0, 0, DESKTOP_READOBJECTS);
        now.is_null() || CloseDesktop(now) == 0
    }
}

fn said_locked() -> bool {
    use windows_sys::Win32::System::RemoteDesktop::*;
    let (mut at, mut size) = (std::ptr::null_mut(), 0);
    // SAFETY: 이 로그인의 상태를 받아 읽고 바로 돌려준다. 받은 자리는 크기를 보고서야 읽는다
    unsafe {
        if WTSQuerySessionInformationW(WTS_CURRENT_SERVER_HANDLE, WTS_CURRENT_SESSION, WTSSessionInfoEx, &mut at, &mut size) == 0 {
            return false;
        }
        let whole = size as usize >= size_of::<WTSINFOEXW>();
        let shut = whole && {
            let info = at.cast::<WTSINFOEXW>().read_unaligned();
            info.Level == 1 && info.Data.WTSInfoExLevel1.SessionFlags as u32 == WTS_SESSIONSTATE_LOCK
        };
        WTSFreeMemory(at.cast());
        shut
    }
}

pub fn cp949(raw: &[u8]) -> Option<String> {
    use windows_sys::Win32::Globalization::{MultiByteToWideChar, MB_ERR_INVALID_CHARS};
    let len = i32::try_from(raw.len()).ok().filter(|n| *n > 0)?;
    let turn = |to: &mut [u16]| {
        let room = if to.is_empty() { std::ptr::null_mut() } else { to.as_mut_ptr() };
        // SAFETY: 읽을 글과 마련한 자리의 길이를 그대로 준다. 자리가 비면 필요한 길이만 알려 준다
        unsafe { MultiByteToWideChar(949, MB_ERR_INVALID_CHARS, raw.as_ptr(), len, room, to.len() as i32) }
    };
    let mut buf = vec![0u16; turn(&mut []).max(0) as usize];
    (!buf.is_empty() && turn(&mut buf) > 0).then(|| String::from_utf16_lossy(&buf))
}

pub fn known_folders() -> [Option<PathBuf>; 3] {
    [&FOLDERID_Documents, &FOLDERID_Desktop, &FOLDERID_Downloads].map(|id| {
        let mut at: *mut u16 = std::ptr::null_mut();
        // SAFETY: 정해진 폴더의 번호를 준다. 윈도우가 마련해 준 글은 0 앞까지 베낀 뒤 돌려준다
        unsafe {
            let got = SHGetKnownFolderPath(id, 0, std::ptr::null_mut(), &mut at) == 0 && !at.is_null();
            let path = got.then(|| {
                let len = (0..).take_while(|i| *at.add(*i) != 0).count();
                PathBuf::from(OsString::from_wide(std::slice::from_raw_parts(at, len)))
            });
            CoTaskMemFree(at.cast());
            path
        }
    })
}

pub fn stamp(path: &Path) -> Option<String> {
    // 폴더는 BACKUP_SEMANTICS 를 주어야 열린다. 읽지 않으니 권한은 0
    let door = std::fs::OpenOptions::new().access_mode(0).custom_flags(FILE_FLAG_BACKUP_SEMANTICS).open(path).ok()?;
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    // SAFETY: 열어 둔 손잡이와, 채울 구조체 하나를 준다
    let ok = unsafe { GetFileInformationByHandle(door.as_raw_handle(), &mut info) } != 0;
    ok.then(|| format!("{:x}-{:x}{:08x}", info.dwVolumeSerialNumber, info.nFileIndexHigh, info.nFileIndexLow))
}

pub fn drives() -> Vec<PathBuf> {
    // SAFETY: 넘기는 것이 없다
    let letters = unsafe { GetLogicalDrives() };
    let roots = (0..26u8).filter(|i| letters >> i & 1 == 1).map(|i| format!("{}:\\", char::from(b'A' + i)));
    // SAFETY: 이름은 0 으로 끝난다
    roots.filter(|d| unsafe { GetDriveTypeW(wide(d).as_ptr()) } == FIXED).map(PathBuf::from).collect()
}

/// 레지스트리의 글 하나.
fn registry(root: HKEY, key: &str, name: &str) -> Option<String> {
    let (key, name) = (wide(key), wide(name));
    let mut buf = [0u16; 4096];
    let mut len = size_of_val(&buf) as u32;
    // SAFETY: 이름은 0 으로 끝나고, 마련한 자리와 그 크기를 준다
    let got = unsafe { RegGetValueW(root, key.as_ptr(), name.as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), buf.as_mut_ptr().cast(), &mut len) };
    let end = (len as usize / 2).saturating_sub(1).min(buf.len()); // 길이는 바이트이고 끝의 0 까지 센다
    (got == 0).then(|| String::from_utf16_lossy(&buf[..end]))
}

/// 설정 > 네트워크 > 프록시에 켜 둔 것.
pub fn proxy() -> Option<super::Proxy> {
    const AT: &str = r"Software\Microsoft\Windows\CurrentVersion\Internet Settings";
    let (key, name) = (wide(AT), wide("ProxyEnable"));
    let mut on = 0u32;
    let mut len = size_of_val(&on) as u32;
    // SAFETY: 이름은 0 으로 끝나고, 수 하나의 자리와 그 크기를 준다
    let got = unsafe { RegGetValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), RRF_RT_REG_DWORD, std::ptr::null_mut(), (&raw mut on).cast(), &mut len) };
    if got != 0 || on == 0 {
        return None;
    }
    let text = |name: &str| registry(HKEY_CURRENT_USER, AT, name);
    Some(super::Proxy { at: text("ProxyServer")?, except: text("ProxyOverride").unwrap_or_default() })
}

/// 회사가 정한 것(그룹 정책)은 무엇보다 앞서므로 따로 보지 않는다.
pub fn script_policy() -> bool {
    let key = r"SOFTWARE\Microsoft\PowerShell\1\ShellIds\Microsoft.PowerShell";
    [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE].iter().any(|root| registry(*root, key, "ExecutionPolicy").is_some())
}

/// 판 번호는 레지스트리에서 읽는다: GetVersionEx 는 설명서(manifest)가 없는 프로그램에 옛 번호를 준다.
pub fn version() -> String {
    let build = registry(HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Windows NT\CurrentVersion", "CurrentBuildNumber");
    match build.and_then(|b| b.parse::<u32>().ok()) {
        Some(n) => format!("Windows {} ({n})", if n >= 22000 { 11 } else { 10 }),
        None => "Windows".into(),
    }
}

pub fn behind() {
    // SAFETY: 이 스레드의 차례만 바꾼다
    unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_LOWEST) };
}

/// 설치 파일(installer/plop.nsi)이 적어 둔 자리.
pub fn note_version(version: &str) {
    let (key, name, value) = (wide(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\plop"), wide("DisplayVersion"), wide(version));
    // SAFETY: 이름과 값은 0 으로 끝나고, 값의 크기(바이트)를 함께 준다
    unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), REG_SZ, value.as_ptr().cast(), size_of_val(value.as_slice()) as u32) };
}

pub fn disk(path: &Path) -> Option<(u64, u64)> {
    let path = wide(path);
    let (mut free, mut all) = (0u64, 0u64);
    // SAFETY: 이름은 0 으로 끝나고, 두 수에만 적는다
    (unsafe { GetDiskFreeSpaceExW(path.as_ptr(), &mut free, &mut all, std::ptr::null_mut()) } != 0).then_some((free, all))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn this_pc_answers() {
        let (left, all) = memory().unwrap();
        assert!(left > 0 && left < all);
        assert!(language().is_some_and(|l| l.len() == 2 && l.chars().all(|c| c.is_ascii_lowercase())));
    }

    #[test]
    fn a_child_knows_its_parent() {
        let mut c = std::process::Command::new("ping").args(["-n", "5", "127.0.0.1"]).stdout(std::process::Stdio::null()).spawn().unwrap();
        assert_eq!(parent(c.id()), Some(std::process::id()));
        let _ = c.kill();
        let _ = c.wait();
    }

    /// 켠 스레드와 끄는 스레드가 다르다. 정말 걸렸는지는 powercfg 가 알려 준다(관리자일 때만).
    #[test]
    fn another_thread_can_let_it_sleep() {
        let requests = || {
            let o = std::process::Command::new("powercfg").arg("/requests").output().unwrap();
            (
                o.status.success(),
                String::from_utf8_lossy(&o.stdout).contains(&format!("{}", std::env::current_exe().unwrap().file_name().unwrap().to_string_lossy())),
            )
        };
        std::thread::spawn(|| keep_awake(true)).join().unwrap();
        let (admin, seen) = requests();
        assert!(!admin || seen);
        std::thread::spawn(|| keep_awake(false)).join().unwrap();
        // 목록에서 빠지기까지는 조금 걸린다
        let gone = (0..30).any(|_| {
            std::thread::sleep(std::time::Duration::from_millis(100));
            !requests().1
        });
        assert!(gone);
    }

    #[test]
    fn a_file_goes_to_the_bin() {
        let items = || {
            let mut q = SHQUERYRBINFO { cbSize: size_of::<SHQUERYRBINFO>() as u32, ..Default::default() };
            // SAFETY: 크기를 적은 구조체 하나를 채워 준다
            assert_eq!(unsafe { SHQueryRecycleBinW(std::ptr::null(), &mut q) }, 0);
            q.i64NumItems
        };
        let f = std::env::temp_dir().join(format!("plop 휴지통 {}.txt", std::process::id()));
        std::fs::write(&f, "x").unwrap();
        let was = items();
        trash(&f).unwrap();
        assert!(!f.exists());
        assert_eq!(items(), was + 1);
        assert!(trash(&f).is_err());
    }
}
