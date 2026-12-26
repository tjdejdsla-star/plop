//! 같은 Wi-Fi 에 붙이는 이름표(DNS-SD). 놓으면 떼어진다.
//! 직접 알리면 macOS 가 "로컬 네트워크의 기기를 찾도록" 허용할지 묻는 창을 띄우고, 답할 때까지 이름표가 붙지 않는다. Mac 에 있는 dns-sd 는 묻지 않고 알려 준다.
use super::proc::{self, Proc};
use std::process::{Command, Stdio};

/// dns-sd 는 부모가 갑자기 꺼지면 혼자 남아 알린다. 감싼 sh 가 plop 과 이은 줄이 끊기는 것을 보고 함께 끝낸다.
const WATCH: &str = r#"/usr/bin/dns-sd -R "$@" >/dev/null 2>&1 & p=$!; read _; kill $p"#;

pub struct Sign {
    _held: Proc,
}

/// kind 는 `_plop._tcp` 처럼 적는다.
pub fn hang(name: &str, kind: &str, port: u16, marks: &[(&str, &str)]) -> std::io::Result<Sign> {
    let mut c = Command::new("/bin/sh");
    c.args(["-c", WATCH, "plop-sign", name, kind, "local", &port.to_string()]).args(marks.iter().map(|(k, v)| format!("{k}={v}")));
    let held = proc::spawn(c.stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()))?;
    Ok(Sign { _held: held })
}
