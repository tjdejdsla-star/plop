//! 이 PC 의 연결과 듣고 있는 포트, 그 프로그램이 도는 폴더.
use super::Holder;
use std::ffi::{c_void, OsString};
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, NO_ERROR, NTSTATUS};
use windows_sys::Win32::NetworkManagement::IpHelper::*;
use windows_sys::Win32::System::Diagnostics::Debug::ReadProcessMemory;
use windows_sys::Win32::System::Threading::{OpenProcess, PEB, PROCESS_QUERY_INFORMATION, PROCESS_VM_READ, RTL_USER_PROCESS_PARAMETERS};

#[link(name = "ntdll")]
extern "system" {
    fn NtQueryInformationProcess(process: HANDLE, class: u32, info: *mut c_void, len: u32, got: *mut u32) -> NTSTATUS;
}

const AF_INET: u32 = 2;
const AF_INET6: u32 = 23;

/// 연결의 표. 표의 머리(4바이트)에 줄 수가 적혀 있다.
fn table(family: u32, class: TCP_TABLE_CLASS) -> Option<Vec<u32>> {
    let mut size = 0u32;
    let mut buf: Vec<u32> = vec![];
    // 크기를 묻고 받는 사이에 연결이 늘 수 있어 몇 번 다시 한다
    let got = (0..4).any(|_| {
        buf.resize(size as usize / 4 + 64, 0);
        size = (buf.len() * 4) as u32;
        // SAFETY: 마련한 자리와 그 크기를 준다
        unsafe { GetExtendedTcpTable(buf.as_mut_ptr().cast(), &mut size, 0, family, class, 0) == NO_ERROR }
    });
    got.then_some(buf)
}

fn rows(buf: &[u32]) -> &[MIB_TCPROW_OWNER_PID] {
    // SAFETY: 윈도우가 채운 표. 줄 수는 표의 머리에 적혀 있다
    unsafe {
        let table = buf.as_ptr().cast::<MIB_TCPTABLE_OWNER_PID>();
        std::slice::from_raw_parts((*table).table.as_ptr(), (*table).dwNumEntries as usize)
    }
}

/// IPv6 의 줄은 모양이 다르다.
fn rows6(buf: &[u32]) -> &[MIB_TCP6ROW_OWNER_PID] {
    // SAFETY: 위와 같다
    unsafe {
        let table = buf.as_ptr().cast::<MIB_TCP6TABLE_OWNER_PID>();
        std::slice::from_raw_parts((*table).table.as_ptr(), (*table).dwNumEntries as usize)
    }
}

/// 표에 적힌 포트는 바이트 차례가 거꾸로다.
fn port_of(v: u32) -> u16 {
    u16::from_be(v as u16)
}

pub fn peer(port: u16, server: u16) -> Holder {
    let Some(buf) = table(AF_INET, TCP_TABLE_OWNER_PID_CONNECTIONS) else { return Holder::Unknown };
    // 끊고 있는 연결의 주인은 0 으로 적힌다
    let ours = |r: &&MIB_TCPROW_OWNER_PID| port_of(r.dwLocalPort) == port && port_of(r.dwRemotePort) == server && r.dwOwningPid != 0;
    rows(&buf).iter().find(ours).map_or(Holder::Gone, |r| Holder::Program(r.dwOwningPid))
}

/// 개발 서버(vite 등)는 IPv6 로만 기다리기도 해서 둘 다 본다.
pub fn listening() -> Vec<(u16, u32)> {
    let mut out = vec![];
    if let Some(buf) = table(AF_INET, TCP_TABLE_OWNER_PID_LISTENER) {
        out.extend(rows(&buf).iter().map(|r| (port_of(r.dwLocalPort), r.dwOwningPid)));
    }
    if let Some(buf) = table(AF_INET6, TCP_TABLE_OWNER_PID_LISTENER) {
        out.extend(rows6(&buf).iter().map(|r| (port_of(r.dwLocalPort), r.dwOwningPid)));
    }
    out
}

/// 윈도우에는 다른 프로그램이 도는 폴더를 묻는 함수가 없어 그 프로그램이 적어 둔 것을 읽는다. 볼 수 없으면 None.
pub fn folder(pid: u32) -> Option<PathBuf> {
    struct Open(HANDLE);
    impl Drop for Open {
        fn drop(&mut self) {
            // SAFETY: 아래에서 연 손잡이
            unsafe { CloseHandle(self.0) };
        }
    }
    // SAFETY: 보기만 하는 손잡이를 열고, 끝나면 닫는다
    let p = unsafe { OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_VM_READ, 0, pid) };
    if p.is_null() {
        return None;
    }
    let p = Open(p);
    // PROCESS_BASIC_INFORMATION: 포인터 크기의 칸 여섯. 둘째가 그 프로그램의 PEB 자리다
    let mut basic = [0usize; 6];
    // SAFETY: 채울 자리와 그 크기를 준다
    let bad = unsafe { NtQueryInformationProcess(p.0, 0, basic.as_mut_ptr().cast(), size_of_val(&basic) as u32, std::ptr::null_mut()) };
    if bad != 0 || basic[1] == 0 {
        return None;
    }
    // SAFETY: 둘 다 0 이나 아무 값이어도 되는 칸뿐인 구조체다
    let (mut peb, mut params): (PEB, RTL_USER_PROCESS_PARAMETERS) = unsafe { std::mem::zeroed() };
    read(p.0, basic[1], std::slice::from_mut(&mut peb))?;
    read(p.0, peb.ProcessParameters as usize, std::slice::from_mut(&mut params))?;
    // 지금 폴더(UNICODE_STRING)는 이름 없는 칸 여섯째(길이)와 일곱째(글의 자리)에 있다
    let (bytes, at) = (params.Reserved2[5] as usize & 0xFFFF, params.Reserved2[6] as usize);
    let mut text = vec![0u16; bytes / 2];
    read(p.0, at, &mut text)?;
    Some(PathBuf::from(OsString::from_wide(&text)))
}

/// 다른 프로그램의 자리를 읽는다. 다 읽지 못하면 None.
fn read<T: Copy>(p: HANDLE, at: usize, into: &mut [T]) -> Option<()> {
    let (want, mut got) = (size_of_val(into), 0usize);
    // SAFETY: 이쪽 자리는 want 만큼 마련돼 있고, 저쪽 자리가 틀리면 윈도우가 0 을 준다
    let ok = unsafe { ReadProcessMemory(p, at as *const c_void, into.as_mut_ptr().cast(), want, &mut got) };
    (ok != 0 && got == want && want > 0).then_some(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_listening_port_tells_its_program_and_folder() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let (port, me) = (l.local_addr().unwrap().port(), std::process::id());
        assert!(listening().contains(&(port, me)));
        let here = std::env::current_dir().unwrap();
        let same = |p: PathBuf| p.to_string_lossy().trim_end_matches('\\').eq_ignore_ascii_case(here.to_string_lossy().trim_end_matches('\\'));
        assert!(folder(me).is_some_and(same));
    }

    #[test]
    fn a_connection_tells_who_opened_it() {
        let door = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let there = door.local_addr().unwrap().port();
        let line = std::net::TcpStream::connect(("127.0.0.1", there)).unwrap();
        assert_eq!(peer(line.local_addr().unwrap().port(), there), Holder::Program(std::process::id()));
        assert_eq!(peer(1, there), Holder::Gone);
    }
}
