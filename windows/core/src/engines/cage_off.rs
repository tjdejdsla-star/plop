//! 일 샌드박스는 macOS 에서만 된다(cage.rs).
use std::path::Path;
use std::process::Command;

pub fn on() -> bool {
    false
}
pub fn wrap(cmd: Command, _: &Path) -> Command {
    cmd
}
pub fn note() -> String {
    String::new()
}
