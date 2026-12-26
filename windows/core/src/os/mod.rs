//! 운영체제와 맞닿는 곳. 다른 파일은 운영체제를 모른다: 윈도우와 macOS 의 함수는 이 폴더 안에서만 부른다.
//! 윈도우(windows*)와 macOS(mac*)는 진짜이고, 리눅스(unix)는 켜서 시험할 만큼만 흉내 낸다.
#[cfg(windows)]
#[path = "windows_clipboard.rs"]
pub mod clipboard;
pub mod command;
pub mod media;
#[cfg_attr(target_os = "macos", path = "mac_nearby.rs")]
pub mod nearby;
pub mod proc;
pub mod pty;
#[cfg(not(target_os = "macos"))]
pub mod screen;

#[cfg(all(target_os = "macos", any(test, feature = "practice")))]
#[path = "mac_fake.rs"]
mod fake;
#[cfg(windows)]
#[path = "windows.rs"]
mod imp;
#[cfg(target_os = "macos")]
#[path = "mac.rs"]
mod imp;
#[cfg(not(any(windows, target_os = "macos")))]
#[path = "unix.rs"]
mod imp;
#[cfg(target_os = "macos")]
#[path = "mac_secret.rs"]
mod keychain;
#[cfg(target_os = "macos")]
pub mod mac_allow;
#[cfg(all(target_os = "macos", not(any(test, feature = "practice"))))]
mod mac_asking;
#[cfg(all(target_os = "macos", any(test, not(feature = "practice"))))]
pub mod mac_browser;
#[cfg(target_os = "macos")]
pub mod mac_cage;
#[cfg(target_os = "macos")]
mod mac_cf;
#[cfg(target_os = "macos")]
pub mod mac_displays;
#[cfg(target_os = "macos")]
mod mac_film;
#[cfg(target_os = "macos")]
mod mac_hands;
#[cfg(target_os = "macos")]
pub mod mac_shell;
#[cfg(target_os = "macos")]
pub mod mac_windows;
#[cfg(windows)]
#[path = "windows_ports.rs"]
mod ports;
#[cfg(target_os = "macos")]
#[path = "mac_ports.rs"]
mod ports;
#[cfg(windows)]
#[path = "windows_secret.rs"]
mod secret;
#[cfg(not(any(windows, target_os = "macos")))]
use imp::{ports, secret};

#[cfg(all(target_os = "macos", any(test, feature = "practice")))]
pub use fake::allow;
#[cfg(all(target_os = "macos", any(test, feature = "practice")))]
use fake::{self as hands, secret};
/// 이 프로그램 밖을 바꾸는 것(열쇠고리, 휴지통, 화면, 전원). Mac 의 시험과 보기 plop 에서만 흉내로 바뀐다.
#[cfg(not(target_os = "macos"))]
use imp as hands;
#[cfg(all(target_os = "macos", not(any(test, feature = "practice"))))]
pub mod allow {
    pub use super::{
        mac_allow::*,
        mac_asking::{asked, asking},
    };
}
#[cfg(all(target_os = "macos", not(any(test, feature = "practice"))))]
use {keychain as secret, mac_hands as hands};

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

/// 자료 폴더를 같은 컴퓨터의 다른 계정이 열지 못하게 닫는다. 윈도우는 사용자 폴더 안이라 이미 닫혀 있다.
pub fn only_mine(dir: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Err(e) = std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700)) {
            crate::note!("자료 폴더를 닫지 못했어요: {e}");
        }
    }
    #[cfg(not(unix))]
    let _ = dir;
}

/// 이 사용자의 crontab.
#[cfg(unix)]
fn cron() -> Option<Timetable> {
    said("crontab", &["-l".as_ref()]).filter(|_| !cfg!(test)).map(Timetable::Cron)
}

/// 명령이 잘 끝났을 때 말한 것.
#[cfg(unix)]
fn said(program: &str, args: &[&std::ffi::OsStr]) -> Option<String> {
    let mut cmd = std::process::Command::new(program);
    proc::output(cmd.args(args), None, std::time::Duration::from_secs(10)).ok().filter(|o| o.ok()).map(|o| o.out)
}

/// 켤 때 한 번, 자료 폴더의 자물쇠를 쥔 뒤에. 윈도우에는 할 것이 없다(Job Object 가 치우고, PATH 도 온전하다).
pub fn settle(data: &Path) {
    #[cfg(target_os = "macos")]
    {
        imp::more_files();
        proc::sweep();
        mac_shell::learn(data.join("path"));
    }
    #[cfg(not(target_os = "macos"))]
    let _ = data;
}

/// 남은 램과 전체 램(바이트).
pub fn memory() -> Option<(u64, u64)> {
    imp::memory()
}

/// 프로그램을 더 켜 둘 여유와 모두(바이트).
pub fn room() -> Option<(u64, u64)> {
    #[cfg(target_os = "macos")]
    return imp::room();
    #[cfg(not(target_os = "macos"))]
    imp::memory()
}

/// 배터리가 몇 % 남았고, 전원에 꽂혀 있나. 배터리가 없거나 볼 수 없으면 None.
pub fn battery() -> Option<(i64, bool)> {
    #[cfg(target_os = "macos")]
    return imp::battery();
    #[cfg(not(target_os = "macos"))]
    None
}

/// 이 컴퓨터 안의 연결 하나를 쥐고 있는 것.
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

/// 그 프로그램의 실행 파일. 윈도우에서는 모른다.
pub fn program(pid: u32) -> Option<PathBuf> {
    #[cfg(unix)]
    return imp::program(pid);
    #[cfg(not(unix))]
    {
        let _ = pid;
        None
    }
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
    /// 실행 파일 이름("claude.exe", macOS 에서는 "claude")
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

/// 여기서 띄우는 것이 Ctrl+C 를 듣게 한다. 윈도우에서는 plop 을 켠 프로그램에 따라 흘려듣기도 한다.
fn hear_ctrl_c() {
    imp::hear_ctrl_c();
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

/// 이 스레드가 하는 일은 급하지 않다고 알린다. 오래 세는 일이 사람이 쓰는 앱에 자리를 내주게.
pub fn behind() {
    imp::behind()
}

/// 일하는 동안 컴퓨터가 잠들지 않게(true), 다시 잠들어도 되게(false). 어느 스레드에서 불러도 된다.
pub fn keep_awake(on: bool) {
    hands::keep_awake(on)
}

/// 손대지 않으면 몇 분 뒤에 잠드나. 0 이면 잠들지 않고, 모르면 None.
pub fn sleeps_after() -> Option<i64> {
    #[cfg(target_os = "macos")]
    return said("pmset", &["-g".as_ref()])?.lines().find_map(|l| l.trim().strip_prefix("sleep ")?.split_whitespace().next()?.parse().ok());
    #[cfg(not(target_os = "macos"))]
    None
}

/// 열쇠 보관(윈도우 자격 증명 관리자, macOS 열쇠고리). 이름은 "plop/…" 로 적힌다. 길이는 가리지 않는다.
pub fn secret_set(name: &str, value: &[u8]) -> Result<(), String> {
    secret::set(name, value)
}
/// 있던 것을 고쳐 쓰지 않고 새로 만든다.
pub fn secret_fresh(name: &str, value: &[u8]) -> Result<(), String> {
    #[cfg(all(target_os = "macos", not(any(test, feature = "practice"))))]
    return secret::fresh(name, value);
    #[cfg(not(all(target_os = "macos", not(any(test, feature = "practice")))))]
    {
        secret::del(name);
        secret::set(name, value)
    }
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

/// 주소나 파일을 그 컴퓨터의 기본 프로그램으로 연다.
pub fn open(target: &str) -> Result<(), String> {
    hands::open(target)
}

/// 주소를 그 이름의 프로그램으로 연다. Mac 에서만.
pub fn open_with(app: &str, target: &str) -> Result<(), String> {
    #[cfg(all(target_os = "macos", not(any(test, feature = "practice"))))]
    return mac_hands::open_with(app, target);
    #[cfg(not(all(target_os = "macos", not(any(test, feature = "practice")))))]
    {
        let _ = (app, target);
        Ok(())
    }
}

/// 사용자가 쓰는 진짜 Chrome 인가: 구글이 서명했고, 남이 조종하도록 켠 것이 아니다.
pub fn real_chrome(pid: u32) -> bool {
    #[cfg(all(target_os = "macos", not(any(test, feature = "practice"))))]
    return mac_hands::real_chrome(pid);
    #[cfg(not(all(target_os = "macos", not(any(test, feature = "practice")))))]
    {
        let named = |p: PathBuf| p.file_name().is_some_and(|n| n.to_string_lossy().contains("chrom"));
        cfg!(any(test, feature = "practice")) && program(pid).is_some_and(named)
    }
}

/// 이 사용자의 진짜 집에서 도는가. HOME 을 바꿔 띄우면 열쇠고리까지 다른 것을 볼 수 있다. Mac 에서만 본다.
pub fn at_home() -> bool {
    #[cfg(all(target_os = "macos", not(any(test, feature = "practice"))))]
    return mac_shell::house().is_some_and(|h| h == crate::conf::home());
    #[cfg(not(all(target_os = "macos", not(any(test, feature = "practice")))))]
    true
}

/// 파일 탐색기(Finder)에서 그 파일을 고른 채 연다.
pub fn reveal(path: &Path) -> Result<(), String> {
    hands::reveal(path)
}

/// 관리자만 고칠 수 있는 폴더에 파일들을 새로 둔다. 관리자 암호를 묻는 창이 뜨고, why 를 거기 적는다.
pub fn seal(dir: &Path, files: &[(&str, &[u8])], why: &str) -> Result<(), String> {
    #[cfg(all(target_os = "macos", not(any(test, feature = "practice"))))]
    return mac_hands::seal(dir, files, why);
    #[cfg(any(test, feature = "practice"))]
    {
        let _ = why;
        let _ = std::fs::remove_dir_all(dir);
        files.iter().try_for_each(|(n, text)| crate::util::write_file(&dir.join(n), text)).map_err(|e| e.to_string())
    }
    #[cfg(not(any(target_os = "macos", test, feature = "practice")))]
    {
        let _ = (dir, files, why);
        Err("이 컴퓨터에서는 아직 쓸 수 없어요.".into())
    }
}

/// seal 이 둔 그대로 관리자만 고칠 수 있나. 시험에서는 자리만 본다.
pub fn sealed(dir: &Path) -> bool {
    #[cfg(all(unix, not(any(test, feature = "practice"))))]
    return only_root_writes(dir);
    #[cfg(not(all(unix, not(any(test, feature = "practice")))))]
    dir.is_dir()
}

/// 그 폴더와 그 속의 것, 위의 모든 폴더가 관리자의 것이고 남은 고칠 수 없나. 위의 것을 고칠 수 있으면 통째로 바꿔칠 수 있다.
#[cfg(unix)]
#[cfg_attr(any(test, feature = "practice"), allow(dead_code))]
fn only_root_writes(dir: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    let shut = |p: &Path| p.symlink_metadata().is_ok_and(|m| m.uid() == 0 && m.mode() & 0o022 == 0 && !m.is_symlink());
    let inside = std::fs::read_dir(dir).is_ok_and(|all| all.flatten().all(|f| shut(&f.path())));
    inside && dir.is_absolute() && dir.ancestors().all(shut)
}

/// 파일이 지금 자리에서 마지막으로 바뀐 때(초). 고친 때는 옛날로 적어 넣을 수 있어, 그럴 수 없는 쪽(유닉스)이나 만든 때(윈도우)까지 본다.
pub fn changed(path: &Path) -> Option<f64> {
    let m = std::fs::metadata(path).ok()?;
    #[cfg(unix)]
    return Some(std::os::unix::fs::MetadataExt::ctime(&m) as f64);
    #[cfg(not(unix))]
    [m.modified().ok()?, m.created().ok()?].iter().map(|t| t.duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64())).reduce(f64::max)
}

/// 화면을 찍은 그림이라고 적혀 있나(이름이 바뀌어도 안다). macOS 만 적어 둔다.
pub fn is_screenshot(path: &Path) -> bool {
    imp::is_screenshot(path)
}

/// 휴지통으로 보낸다(되살릴 수 있게). 휴지통이 없는 드라이브면 지우지 않고 까닭을 준다.
pub fn trash(path: &Path) -> Result<(), String> {
    hands::trash(path)
}

/// to 자리에서 from 을 그대로 쓰게 잇는다. to 만 지우면 from 은 남는다.
pub fn link(from: &Path, to: &Path) -> std::io::Result<()> {
    imp::link(from, to)
}

/// 사람이 키보드나 마우스를 마지막으로 만진 뒤 지난 초. 알 수 없으면 None.
pub fn idle() -> Option<f64> {
    imp::idle()
}

/// 이 PC 의 화면이 잠겨 있나. 알 수 없으면 아니라고 본다.
pub fn locked() -> bool {
    imp::locked()
}

/// 메모장이 예전에 쓰던 한국어 글자표(CP949)로 적힌 글을 푼다. 그 글자표가 없는 곳에서는 None.
pub fn cp949(raw: &[u8]) -> Option<String> {
    imp::cp949(raw)
}

/// 문서, 바탕 화면, 다운로드 폴더의 진짜 자리(OneDrive 로 옮겨 둔 것까지).
pub fn known_folders() -> [Option<PathBuf>; 3] {
    if cfg!(test) {
        return ["Documents", "Desktop", "Downloads"].map(|n| Some(crate::conf::home().join(n)));
    }
    imp::known_folders()
}

/// 열면 macOS 가 사람에게 허용을 묻고, 답할 때까지 돌아오지 않는 폴더인가(처음 여는 문서, 데스크탑, 다운로드).
/// 사람이 시킨 것이 아니라 둘러보는 것이면 이런 곳은 없는 셈 친다. 말을 보내다가 갑자기 묻는 창에 막히지 않게.
pub fn asks_first(dir: &Path) -> bool {
    #[cfg(test)]
    return dir.ancestors().any(|d| d.join(ASKS).exists());
    #[cfg(all(target_os = "macos", not(any(test, feature = "practice"))))]
    return allow::asks_first(dir);
    #[cfg(all(not(test), any(not(target_os = "macos"), feature = "practice")))]
    return dir.as_os_str().is_empty();
}

/// 시험에서는 이 파일이 든 폴더를 아직 허용하지 않은 곳으로 친다.
#[cfg(test)]
pub const ASKS: &str = ".아직-허용-안-함";

/// 폴더의 지문. 같은 자리에 다른 폴더가 들어와도 알아본다.
pub fn stamp(path: &Path) -> Option<String> {
    imp::stamp(path)
}

/// 이 컴퓨터에 늘 붙어 있는 드라이브들. macOS 에서는 홈이 있는 디스크 말고 따로 꽂은 것.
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

/// 이 사용자가 쓰는 껍데기(셸). 윈도우에는 정해진 것이 없다.
pub fn shell() -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    return Some(mac_shell::shell());
    #[cfg(not(target_os = "macos"))]
    std::env::var_os("SHELL").map(PathBuf::from)
}

/// 사람이 이 컴퓨터에 붙인 이름. 윈도우와 리눅스에서는 환경 변수와 /etc/hostname 으로 안다.
#[cfg(target_os = "macos")]
pub use imp::{computer, release};

/// 같은 Wi-Fi 의 다른 기기가 이 컴퓨터를 부르는 이름(뒤의 .local 은 뺀 것).
pub fn host_name() -> Option<String> {
    #[cfg(target_os = "macos")]
    let name = imp::host_name();
    #[cfg(windows)]
    let name = std::env::var("COMPUTERNAME").ok();
    #[cfg(not(any(windows, target_os = "macos")))]
    let name = std::fs::read_to_string("/etc/hostname").ok();
    name.and_then(|n| n.trim().split('.').next().map(str::to_lowercase)).filter(|n| !n.is_empty())
}

/// 화면 말의 나라("ko", "en"). 모르면 None.
pub fn language() -> Option<String> {
    imp::language()
}

/// 사용자나 관리자가 Windows PowerShell 의 스크립트 실행 정책을 정해 두었나.
pub fn script_policy() -> bool {
    imp::script_policy()
}

/// 운영체제의 판: "Windows 11 (26100)", "macOS 26.3 (25D125)"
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

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn a_folder_others_may_change_is_not_sealed() {
        assert!(only_root_writes(Path::new("/etc/skel")) || cfg!(target_os = "macos"));
        let mine = crate::temp::data("sealed");
        assert!(!only_root_writes(&mine) && !only_root_writes(Path::new("없는/폴더")));
    }
}
