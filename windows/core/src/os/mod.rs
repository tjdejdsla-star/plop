//! 윈도우와 맞닿는 곳. 다른 파일은 운영체제를 모른다: 윈도우 함수는 이 폴더 안에서만 부른다.
//! 리눅스에서도 켜서 시험할 수 있게 같은 이름의 것을 둘 다 둔다.
pub mod proc;

#[cfg(windows)]
#[path = "windows.rs"]
mod imp;
#[cfg(not(windows))]
#[path = "unix.rs"]
mod imp;

use std::path::Path;

/// 남은 램과 전체 램(바이트).
pub fn memory() -> Option<(u64, u64)> {
    imp::memory()
}

/// 127.0.0.1:port → 127.0.0.1:server 연결을 연 프로그램 번호.
pub fn peer(port: u16, server: u16) -> Option<u32> {
    imp::peer(port, server)
}

/// 그 프로그램을 띄운 프로그램 번호.
pub fn parent(pid: u32) -> Option<u32> {
    imp::parent(pid)
}

/// 지금 도는 프로그램 하나.
#[derive(Clone, Debug)]
pub struct Process {
    pub pid: u32,
    pub parent: u32,
    /// 실행 파일 이름("claude.exe")
    pub name: String,
}

/// 그 프로그램이 켜진 때. 견주기에만 쓴다(클수록 나중). 모르면 None.
pub fn started(pid: u32) -> Option<u64> {
    imp::started(pid)
}

/// 지금 도는 프로그램 모두.
pub fn processes() -> Vec<Process> {
    imp::processes()
}

/// 일하는 동안 PC 가 잠들지 않게(true), 다시 잠들어도 되게(false).
pub fn keep_awake(on: bool) {
    imp::keep_awake(on)
}

/// 열쇠 보관(윈도우 자격 증명 관리자). 이름은 "plop/…" 로 적힌다.
pub fn secret_set(name: &str, value: &[u8]) -> Result<(), String> {
    imp::secret_set(name, value)
}
pub fn secret_get(name: &str) -> Option<Vec<u8>> {
    imp::secret_get(name)
}
pub fn secret_del(name: &str) -> bool {
    imp::secret_del(name)
}

/// 주소나 파일을 그 PC 의 기본 프로그램으로 연다.
pub fn open(target: &str) -> Result<(), String> {
    imp::open(target)
}

/// 파일 탐색기에서 그 파일을 고른 채 연다.
pub fn reveal(path: &Path) -> Result<(), String> {
    imp::reveal(path)
}

/// 휴지통으로 보낸다(되살릴 수 있게).
pub fn trash(path: &Path) -> Result<(), String> {
    imp::trash(path)
}

/// 메모장이 예전에 쓰던 한국어 글자표(CP949)로 적힌 글을 푼다. 그 글자표가 없는 곳에서는 None.
pub fn cp949(raw: &[u8]) -> Option<String> {
    imp::cp949(raw)
}

/// 화면 말의 나라("ko", "en"). 모르면 None.
pub fn language() -> Option<String> {
    imp::language()
}
