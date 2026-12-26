//! 일 샌드박스는 macOS 에서만 된다(cage.rs).
use super::Req;
use std::path::Path;
use std::process::Command;

pub fn on() -> bool {
    false
}
/// 가둘 수 없으면 직접 돌려 보는 검토도 하지 않는다. 시험은 지어낸 AI 라 가둘 것이 없다.
pub fn holds(_: &str) -> bool {
    cfg!(test)
}
pub fn wrap(cmd: Command, _: &Req, _: &Path) -> Command {
    cmd
}
pub fn note() -> String {
    String::new()
}
