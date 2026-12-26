//! 프로그램을 macOS 의 샌드박스(sandbox-exec) 안에서 돌린다. 연 자리 밖에는 운영체제가 쓰지 못하게 막고, 읽기와 인터넷은 그대로 둔다.
use std::path::{Path, PathBuf};
use std::process::Command;

const BOX: &str = "/usr/bin/sandbox-exec";

/// 쓰기를 여닫을 자리. 폴더면 그 안까지다.
#[derive(Default)]
pub struct Places {
    pub open: Vec<PathBuf>,
    /// 이 글로 시작하는 파일(~/.claude.json 과 그 곁의 임시 파일)
    pub heads: Vec<PathBuf>,
    /// 연 자리 안에서도 막을 것
    pub shut: Vec<PathBuf>,
    /// 막은 자리 안에서 다시 열 것
    pub over: Vec<PathBuf>,
}

/// 규칙은 링크를 푼 길만 알아본다: /tmp 는 /private/tmp
fn real(p: &Path) -> String {
    p.ancestors()
        .find_map(|a| Some(a.canonicalize().ok()?.join(p.strip_prefix(a).ok()?)))
        .unwrap_or_else(|| p.into())
        .to_string_lossy()
        .trim_end_matches('/')
        .to_string()
}

fn quoted(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

/// 뒤에 적은 줄이 이긴다.
fn rules(p: &Places) -> String {
    let inside = |list: &[PathBuf]| list.iter().map(|p| format!(" (subpath {})", quoted(&real(p)))).collect::<String>();
    let heads: String = p.heads.iter().map(|h| format!(" (regex {})", quoted(&format!("^{}", regex::escape(&real(h)))))).collect();
    let mut out = format!("(version 1)(allow default)(deny file-write*)(allow file-write* (subpath \"/dev\"){}{heads})", inside(&p.open));
    for (does, list) in [("deny", &p.shut), ("allow", &p.over)] {
        if !list.is_empty() {
            out.push_str(&format!("({does} file-write*{})", inside(list)));
        }
    }
    out
}

/// 꾸며 둔 명령을 상자 안에서 도는 명령으로. 폴더와 인자, 환경 변수는 그대로다.
pub fn around(cmd: &Command, places: &Places) -> Command {
    let mut c = Command::new(BOX);
    c.arg("-p").arg(rules(places)).arg(cmd.get_program()).args(cmd.get_args());
    if let Some(d) = cmd.get_current_dir() {
        c.current_dir(d);
    }
    for (k, v) in cmd.get_envs() {
        match v {
            Some(v) => c.env(k, v),
            None => c.env_remove(k),
        };
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::os::proc;
    use std::time::Duration;

    #[test]
    fn a_program_in_the_box_writes_only_where_it_may() {
        let (here, there) = (crate::temp::folder("cage \"안\""), crate::temp::folder("cage-밖"));
        std::fs::create_dir_all(here.join("닫힌/열린")).unwrap();
        let places =
            Places { open: vec![here.clone()], heads: vec![there.join("state.json")], shut: vec![here.join("닫힌")], over: vec![here.join("닫힌/열린")] };
        let mut sh = Command::new("/bin/sh");
        sh.args(["-c", "echo $WHO > a; echo x > 닫힌/b; echo x > 닫힌/열린/b; echo x > \"$1/c\"; echo x > \"$1/state.json.tmp\"; cat /etc/hosts | head -1 > d; echo x > /dev/null && pwd", "sh"]);
        sh.arg(&there).env("WHO", "me").current_dir(&here);
        let said = proc::output(&mut around(&sh, &places), None, Duration::from_secs(20)).unwrap();
        assert_eq!(std::fs::read_to_string(here.join("a")).unwrap(), "me\n", "{}", said.err);
        assert!(here.join("d").is_file() && here.join("닫힌/열린/b").is_file() && there.join("state.json.tmp").is_file(), "{}", said.err);
        assert!(!here.join("닫힌/b").exists() && !there.join("c").exists() && said.err.contains("not permitted"), "{}", said.err);
        assert_eq!(said.out.trim(), real(&here));
    }
}
