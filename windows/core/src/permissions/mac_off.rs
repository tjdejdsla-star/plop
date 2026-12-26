//! macOS 가 아닌 곳에서는 macOS 의 명령과 자리를 가릴 일이 없다(mac.rs 와 같은 이름들).
use super::shell::{Prog, Scan};

pub fn reads(_: &Prog) -> Option<bool> {
    None
}
pub fn deletes(_: &Prog) -> bool {
    false
}
pub fn changes(_: &Prog) -> bool {
    false
}
pub fn cuts(_: &Prog) -> bool {
    false
}
pub fn tweak(_: &Prog) -> Option<String> {
    None
}
pub fn installs(_: &Prog) -> bool {
    false
}
pub fn mails(_: &Prog) -> bool {
    false
}
pub fn unclear(_: &Scan) -> bool {
    false
}
pub fn on_screen(_: &Prog) -> bool {
    false
}
pub fn app_sig(_: &Prog) -> Option<Option<String>> {
    None
}
pub fn secret(_: &str) -> bool {
    false
}
/// 맨 앞에 있는 앱의 이름표
pub fn front() -> String {
    String::new()
}
