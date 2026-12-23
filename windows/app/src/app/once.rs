//! plop 은 자료 폴더마다 하나만 켜진다(몸통의 자물쇠 파일이 지킨다).
//! 두 번째로 켠 것은 먼저 켠 것의 보이지 않는 창(shell)에 할 말을 넘기고 끝난다.
use plop_core::util::sha256_hex;
use std::path::PathBuf;
use windows::core::{w, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, LPARAM, WPARAM};
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const CLASS: PCWSTR = w!("plop.shell");
/// 우리가 보낸 말이라는 표시("plop")
const MARK: usize = 0x706C_6F70;

/// 듣는 창의 이름. 자료 폴더마다 달라서 시험으로 따로 켠 것과 섞이지 않는다.
pub fn name() -> String {
    let dir = plop_core::conf::data().to_string_lossy().to_lowercase();
    format!("plop {}", &sha256_hex(dir.as_bytes())[..16])
}

fn find() -> Option<HWND> {
    // SAFETY: 이름만 준다
    unsafe { FindWindowW(CLASS, &HSTRING::from(name())) }.ok()
}

/// 먼저 켜진 것에게 한마디 넘긴다. 켜진 것이 없으면 false.
pub fn tell(word: &str) -> bool {
    let Some(hwnd) = find() else { return false };
    let data = COPYDATASTRUCT { dwData: MARK, cbData: word.len() as u32, lpData: word.as_ptr() as *mut _ };
    // SAFETY: 글은 답이 올 때까지 살아 있다
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        let _ = AllowSetForegroundWindow(pid); // 앞으로 나올 권리는 방금 눌린 이쪽에 있다
        SendMessageTimeoutW(hwnd, WM_COPYDATA, WPARAM(0), LPARAM(std::ptr::from_ref(&data) as isize), SMTO_ABORTIFHUNG, 3000, None).0 != 0
    }
}

/// WM_COPYDATA 로 온 말. 우리 것이 아니면 None.
pub fn heard(l: LPARAM) -> Option<String> {
    // SAFETY: WM_COPYDATA 를 듣는 동안 윈도우가 구조체와 글을 살려 둔다
    unsafe {
        let d = (l.0 as *const COPYDATASTRUCT).as_ref()?;
        if d.dwData != MARK || d.lpData.is_null() || d.cbData > 500 {
            return None;
        }
        String::from_utf8(std::slice::from_raw_parts(d.lpData as *const u8, d.cbData as usize).to_vec()).ok()
    }
}

/// 켜져 있는 plop 을 끝내고 다 끝날 때까지 기다린다(설치 파일이 파일을 바꾸기 앞에 부른다).
pub fn end() {
    if let Some(hwnd) = find() {
        // SAFETY: 받은 손잡이는 이 프로그램이 끝나며 닫힌다
        unsafe {
            let mut pid = 0;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            let running = OpenProcess(PROCESS_SYNCHRONIZE, false, pid);
            tell("quit");
            if let Ok(p) = running {
                WaitForSingleObject(p, 10_000);
            }
        }
    }
    end_rest();
}

/// 같은 실행 파일로 아직 돌고 있는 것(AI 곁에서 허용을 묻는 gate, 끝내지 못하고 멈춘 plop)을 끊는다.
/// 하나라도 남으면 윈도우가 그 파일을 잡고 있어 새 판으로 바꾸지 못한다.
fn end_rest() {
    let Ok(me) = std::env::current_exe() else { return };
    let name = me.file_name().unwrap_or_default().to_string_lossy();
    for p in plop_core::os::processes() {
        if p.pid == std::process::id() || !p.name.eq_ignore_ascii_case(&name) {
            continue;
        }
        // SAFETY: 받은 손잡이를 끝에서 닫는다. 남의 계정 것은 열리지 않아 건너뛴다
        unsafe {
            let Ok(h) = OpenProcess(PROCESS_TERMINATE | PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION, false, p.pid) else { continue };
            if file_of(h).is_some_and(|f| f == me) && TerminateProcess(h, 0).is_ok() {
                WaitForSingleObject(h, 2000);
            }
            let _ = CloseHandle(h);
        }
    }
}

/// 그 프로그램의 실행 파일.
unsafe fn file_of(process: HANDLE) -> Option<PathBuf> {
    let mut buf = vec![0u16; 1024];
    let mut n = buf.len() as u32;
    QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut n).ok()?;
    Some(PathBuf::from(String::from_utf16_lossy(&buf[..n as usize])))
}
