//! 윈도우 함수. 여기 말고는 unsafe 를 쓰지 않는다.
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use windows_sys::core::PCWSTR;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::NetworkManagement::IpHelper::*;
use windows_sys::Win32::Security::Credentials::*;
use windows_sys::Win32::System::Diagnostics::ToolHelp::*;
use windows_sys::Win32::System::Power::*;
use windows_sys::Win32::System::SystemInformation::*;
use windows_sys::Win32::System::Threading::{GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

/// 윈도우 함수에 줄 글(끝에 0).
pub fn wide(s: impl AsRef<OsStr>) -> Vec<u16> {
    s.as_ref().encode_wide().chain(Some(0)).collect()
}

pub fn memory() -> Option<(u64, u64)> {
    let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    // SAFETY: 크기를 적은 구조체 하나를 채워 준다
    (unsafe { GlobalMemoryStatusEx(&mut m) } != 0).then_some((m.ullAvailPhys, m.ullTotalPhys))
}

pub fn peer(port: u16, server: u16) -> Option<u32> {
    const AF_INET: u32 = 2;
    let mut size = 0u32;
    // SAFETY: 먼저 크기를 묻고, 그만큼 마련한 자리에 표를 받는다
    unsafe {
        GetExtendedTcpTable(std::ptr::null_mut(), &mut size, 0, AF_INET, TCP_TABLE_OWNER_PID_CONNECTIONS, 0);
        let mut buf = vec![0u32; size as usize / 4 + 64];
        size = (buf.len() * 4) as u32;
        if GetExtendedTcpTable(buf.as_mut_ptr().cast(), &mut size, 0, AF_INET, TCP_TABLE_OWNER_PID_CONNECTIONS, 0) != 0 {
            return None;
        }
        let table = buf.as_ptr().cast::<MIB_TCPTABLE_OWNER_PID>();
        let rows = std::slice::from_raw_parts((*table).table.as_ptr(), (*table).dwNumEntries as usize);
        let p = |v: u32| u16::from_be(v as u16);
        rows.iter().find(|r| p(r.dwLocalPort) == port && p(r.dwRemotePort) == server).map(|r| r.dwOwningPid)
    }
}

pub fn parent(pid: u32) -> Option<u32> {
    processes().into_iter().find(|p| p.pid == pid).map(|p| p.parent)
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
    (ok != 0).then(|| (made.dwHighDateTime as u64) << 32 | made.dwLowDateTime as u64)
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

pub fn keep_awake(on: bool) {
    let flags = if on { ES_CONTINUOUS | ES_SYSTEM_REQUIRED } else { ES_CONTINUOUS };
    // SAFETY: 부른 스레드의 표시만 바꾼다(늘 같은 스레드에서 부를 것)
    unsafe {
        SetThreadExecutionState(flags);
    }
}

fn target(name: &str) -> Vec<u16> {
    wide(format!("plop/{name}"))
}

pub fn secret_set(name: &str, value: &[u8]) -> Result<(), String> {
    let mut to = target(name);
    let mut user = wide("plop");
    let mut blob = value.to_vec();
    let c = CREDENTIALW {
        Type: CRED_TYPE_GENERIC,
        TargetName: to.as_mut_ptr(),
        CredentialBlobSize: blob.len() as u32,
        CredentialBlob: blob.as_mut_ptr(),
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        UserName: user.as_mut_ptr(),
        // SAFETY: 나머지 칸은 0(없음)이 맞는 값이다
        ..unsafe { std::mem::zeroed() }
    };
    // SAFETY: 가리키는 것들이 부르는 동안 살아 있다
    if unsafe { CredWriteW(&c, 0) } == 0 {
        return Err(format!("자격 증명 관리자에 넣지 못했어요: {}", std::io::Error::last_os_error()));
    }
    Ok(())
}

pub fn secret_get(name: &str) -> Option<Vec<u8>> {
    let mut p: *mut CREDENTIALW = std::ptr::null_mut();
    // SAFETY: 받은 자리를 옮겨 적은 뒤 돌려준다
    unsafe {
        if CredReadW(target(name).as_ptr(), CRED_TYPE_GENERIC, 0, &mut p) == 0 {
            return None;
        }
        let v = std::slice::from_raw_parts((*p).CredentialBlob, (*p).CredentialBlobSize as usize).to_vec();
        CredFree(p.cast());
        Some(v)
    }
}

pub fn secret_del(name: &str) -> bool {
    // SAFETY: 이름만 준다
    unsafe { CredDeleteW(target(name).as_ptr(), CRED_TYPE_GENERIC, 0) != 0 }
}

fn shell(verb: PCWSTR, file: &OsStr, args: Option<&str>) -> Result<(), String> {
    let (file, args) = (wide(file), args.map(wide));
    let a = args.as_ref().map(|a| a.as_ptr()).unwrap_or(std::ptr::null());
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

pub fn reveal(path: &Path) -> Result<(), String> {
    shell(std::ptr::null(), OsStr::new("explorer.exe"), Some(&format!("/select,\"{}\"", path.display())))
}

pub fn trash(path: &Path) -> Result<(), String> {
    let mut from = wide(path);
    from.push(0); // 목록의 끝은 0 두 개
    let mut op = SHFILEOPSTRUCTW {
        wFunc: FO_DELETE,
        pFrom: from.as_ptr(),
        fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_NOERRORUI | FOF_SILENT) as u16,
        // SAFETY: 나머지 칸은 0(없음)이 맞는 값이다
        ..unsafe { std::mem::zeroed() }
    };
    // SAFETY: from 이 부르는 동안 살아 있다
    match unsafe { SHFileOperationW(&mut op) } {
        0 => Ok(()),
        n => Err(format!("휴지통으로 보내지 못했어요({n})")),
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

pub fn language() -> Option<String> {
    let mut buf = [0u16; 85];
    // SAFETY: 마련한 자리와 크기를 준다
    let n = unsafe { windows_sys::Win32::Globalization::GetUserDefaultLocaleName(buf.as_mut_ptr(), buf.len() as i32) };
    (n > 2).then(|| String::from_utf16_lossy(&buf[..2]))
}
