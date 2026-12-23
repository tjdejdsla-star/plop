//! 리눅스에서 일이 띄운 프로그램 묶음을 한꺼번에 끝낸다(시험용 대역).
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Child, Command};

pub const ENDS: [&str; 1] = [""];

pub fn runnable(p: &Path) -> bool {
    p.metadata().is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

pub fn quiet(cmd: &mut Command) {
    cmd.process_group(0);
}

#[derive(Clone)]
pub struct Tree(u32);

impl Tree {
    pub fn of(child: &Child, _opener: bool) -> Tree {
        Tree(child.id())
    }

    pub fn of_pid(pid: u32) -> Tree {
        Tree(pid)
    }

    pub fn release(&self) {}

    /// 제 묶음을 따로 만들어 나간 자식(Claude 의 셸이 그렇다)까지 끝낸다. 본체가 끝나면 누구의 자식인지 알 수 없어 먼저 모은다.
    pub fn kill(&self) {
        let all = crate::os::processes();
        let mut family = vec![self.0];
        let mut at = 0;
        while let Some(&parent) = family.get(at) {
            family.extend(all.iter().filter(|p| p.parent == parent).map(|p| p.pid));
            at += 1;
        }
        self.signal("-KILL");
        if family.len() > 1 {
            send("-KILL", &family[1..].iter().map(u32::to_string).collect::<Vec<_>>());
        }
    }

    pub fn same(&self, other: &Tree) -> bool {
        self.0 == other.0
    }

    /// 띄울 때 만든 묶음(process group)이나, 터미널의 껍데기가 이끄는 것(session)에 들었나.
    pub fn holds(&self, pid: u32) -> bool {
        let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).unwrap_or_default();
        let led_by = stat.rsplit(')').next().unwrap_or("").split_whitespace().skip(2).take(2);
        led_by.filter_map(|n| n.parse::<u32>().ok()).any(|n| n == self.0)
    }

    pub fn hang_up(&self) -> bool {
        self.signal("-HUP")
    }

    pub fn pids(&self) -> Vec<u32> {
        vec![]
    }

    pub fn freeze(&self, on: bool) -> bool {
        self.signal(if on { "-STOP" } else { "-CONT" })
    }

    fn signal(&self, name: &str) -> bool {
        send(name, &[format!("-{}", self.0)])
    }
}

fn send(signal: &str, to: &[String]) -> bool {
    Command::new("kill").args([signal, "--"]).args(to).stderr(std::process::Stdio::null()).status().is_ok_and(|s| s.success())
}

pub fn decode(_: &[u8]) -> Option<String> {
    None
}
