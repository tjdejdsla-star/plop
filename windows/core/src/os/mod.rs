//! 윈도우와 맞닿는 곳. 다른 파일은 운영체제를 모른다: 윈도우 함수는 이 폴더 안에서만 부른다.
//! 리눅스에서도 켜서 시험할 수 있게 같은 이름의 것을 둘 다 둔다.
pub mod command;
pub mod proc;
pub mod pty;

#[cfg(windows)]
#[path = "windows.rs"]
mod imp;
#[cfg(not(windows))]
#[path = "unix.rs"]
mod imp;
#[cfg(windows)]
#[path = "windows_ports.rs"]
mod ports;
#[cfg(windows)]
#[path = "windows_secret.rs"]
mod secret;
#[cfg(not(windows))]
use imp::{ports, secret};

use std::path::{Path, PathBuf};

/// 이 PC 가 정해진 때에 돌리는 것들을 적은 글. 모양은 운영체제마다 다르다.
#[derive(Clone, Debug)]
pub enum Timetable {
    /// crontab
    Cron(String),
    /// launchd 의 파일 하나: 이름과 그 글(plist)
    Launchd(String, String),
    /// 작업 스케줄러가 내준 XML
    Tasks(String),
}

/// 이 PC 에 걸어 둔, 정해진 때에 도는 것들. 읽기만 한다.
pub fn timetables() -> Vec<Timetable> {
    imp::timetables()
}

/// 남은 램과 전체 램(바이트).
pub fn memory() -> Option<(u64, u64)> {
    imp::memory()
}

/// 이 PC 안의 연결 하나를 쥐고 있는 것.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Holder {
    Program(u32),
    /// 연결이 이미 끊겼거나 쥔 것이 없다
    Gone,
    /// 연결 목록을 볼 수 없다
    Unknown,
}

/// 127.0.0.1:port → 127.0.0.1:server 연결을 연 쪽.
pub fn peer(port: u16, server: u16) -> Holder {
    ports::peer(port, server)
}

/// 그 프로그램이 도는 폴더. 볼 수 없는 프로그램이면 None.
pub fn folder(pid: u32) -> Option<PathBuf> {
    ports::folder(pid)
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

/// 보이는 창을 띄우고 있는 프로그램들.
pub fn windowed() -> std::collections::HashSet<u32> {
    imp::windowed()
}

/// 프로그램 하나를 끝낸다(자식은 두고).
pub fn end(pid: u32) -> Result<(), String> {
    imp::end(pid)
}

/// 누가 들어오기를 기다리는 포트와 그것을 연 프로그램. 작은 포트부터, 한 포트에 하나씩.
pub fn listening() -> Vec<(u16, u32)> {
    let mut all = ports::listening();
    all.sort_unstable();
    all.dedup_by_key(|(port, _)| *port);
    all
}

/// 일하는 동안 PC 가 잠들지 않게(true), 다시 잠들어도 되게(false). 어느 스레드에서 불러도 된다.
pub fn keep_awake(on: bool) {
    imp::keep_awake(on)
}

/// 열쇠 보관(윈도우 자격 증명 관리자). 이름은 "plop/…" 로 적힌다. 길이는 가리지 않는다.
pub fn secret_set(name: &str, value: &[u8]) -> Result<(), String> {
    secret::set(name, value)
}
pub fn secret_get(name: &str) -> Option<Vec<u8>> {
    secret::get(name)
}
pub fn secret_del(name: &str) -> bool {
    secret::del(name)
}
/// plop 이 둔 열쇠를 모두 지운다(plop 을 자료까지 지울 때).
pub fn secret_clear() {
    secret::clear()
}

/// 주소나 파일을 그 PC 의 기본 프로그램으로 연다.
pub fn open(target: &str) -> Result<(), String> {
    imp::open(target)
}

/// 파일 탐색기에서 그 파일을 고른 채 연다.
pub fn reveal(path: &Path) -> Result<(), String> {
    imp::reveal(path)
}

/// 휴지통으로 보낸다(되살릴 수 있게). 휴지통이 없는 드라이브면 지우지 않고 까닭을 준다.
pub fn trash(path: &Path) -> Result<(), String> {
    imp::trash(path)
}

/// to 자리에서 from 을 그대로 쓰게 잇는다. to 만 지우면 from 은 남는다.
pub fn link(from: &Path, to: &Path) -> std::io::Result<()> {
    imp::link(from, to)
}

/// 사람이 키보드나 마우스를 마지막으로 만진 뒤 지난 초. 알 수 없으면 None.
pub fn idle() -> Option<f64> {
    imp::idle()
}

/// 메모장이 예전에 쓰던 한국어 글자표(CP949)로 적힌 글을 푼다. 그 글자표가 없는 곳에서는 None.
pub fn cp949(raw: &[u8]) -> Option<String> {
    imp::cp949(raw)
}

/// 문서, 바탕 화면, 다운로드 폴더의 진짜 자리(OneDrive 로 옮겨 둔 것까지).
pub fn known_folders() -> [Option<PathBuf>; 3] {
    imp::known_folders()
}

/// 폴더의 지문. 같은 자리에 다른 폴더가 들어와도 알아본다.
pub fn stamp(path: &Path) -> Option<String> {
    imp::stamp(path)
}

/// 이 PC 에 늘 붙어 있는 드라이브들.
pub fn drives() -> Vec<PathBuf> {
    imp::drives()
}

/// 이 PC 에 정해 둔 프록시.
#[derive(Clone, Debug, PartialEq)]
pub struct Proxy {
    /// "주소:포트" 나 "http=주소:포트;https=주소:포트"
    pub at: String,
    /// 거치지 않을 곳: "*.example;10.*"
    pub except: String,
}

/// 이 PC 의 네트워크 설정에 켜 둔 프록시. 쓰지 않으면 None.
pub fn proxy() -> Option<Proxy> {
    imp::proxy()
}

/// 화면 말의 나라("ko", "en"). 모르면 None.
pub fn language() -> Option<String> {
    imp::language()
}

/// 윈도우의 판: "Windows 11 (26100)"
pub fn version() -> String {
    imp::version()
}

/// 윈도우의 앱 목록에 보일 plop 의 판. 설치 파일을 거치지 않고 바꿨을 때 적는다.
pub fn note_version(version: &str) {
    imp::note_version(version)
}

/// 그 폴더가 있는 디스크의 남은 곳과 전체(바이트).
pub fn disk(path: &Path) -> Option<(u64, u64)> {
    imp::disk(path)
}
