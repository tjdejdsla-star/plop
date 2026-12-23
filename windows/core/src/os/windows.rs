//! 윈도우 함수. 여기 말고는 unsafe 를 쓰지 않는다.
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use windows_sys::core::PCWSTR;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::NetworkManagement::IpHelper::*;
use windows_sys::Win32::Security::Credentials::*;
use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
use windows_sys::Win32::System::Diagnostics::ToolHelp::*;
use windows_sys::Win32::System::Power::*;
use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::System::SystemInformation::*;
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
    // SAFETY: 받은 손잡이를 끝에서 닫는다
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE {
            return None;
        }
        let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..std::mem::zeroed() };
        let mut more = Process32FirstW(snap, &mut e) != 0;
        let mut got = None;
        while more {
            if e.th32ProcessID == pid {
                got = Some(e.th32ParentProcessID);
                break;
            }
            more = Process32NextW(snap, &mut e) != 0;
        }
        CloseHandle(snap);
        got
    }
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

pub fn language() -> Option<String> {
    let mut buf = [0u16; 85];
    // SAFETY: 마련한 자리와 크기를 준다
    let n = unsafe { windows_sys::Win32::Globalization::GetUserDefaultLocaleName(buf.as_mut_ptr(), buf.len() as i32) };
    (n > 2).then(|| String::from_utf16_lossy(&buf[..2]))
}

/// 판 번호는 레지스트리에서 읽는다: GetVersionEx 는 설명서(manifest)가 없는 프로그램에 옛 번호를 준다.
pub fn version() -> String {
    let (key, name) = (wide(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion"), wide("CurrentBuildNumber"));
    let mut buf = [0u16; 16];
    let mut len = size_of_val(&buf) as u32;
    // SAFETY: 이름은 0 으로 끝나고, 마련한 자리와 그 크기를 준다
    let got = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, key.as_ptr(), name.as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), buf.as_mut_ptr().cast(), &mut len) };
    let build = String::from_utf16_lossy(&buf[..(len as usize / 2).saturating_sub(1).min(buf.len())]);
    match (got, build.parse::<u32>()) {
        (0, Ok(n)) => format!("Windows {} ({n})", if n >= 22000 { 11 } else { 10 }),
        _ => "Windows".into(),
    }
}

pub fn disk(path: &Path) -> Option<(u64, u64)> {
    let path = wide(path);
    let (mut free, mut all) = (0u64, 0u64);
    // SAFETY: 이름은 0 으로 끝나고, 두 수에만 적는다
    (unsafe { GetDiskFreeSpaceExW(path.as_ptr(), &mut free, &mut all, std::ptr::null_mut()) } != 0).then_some((free, all))
}
