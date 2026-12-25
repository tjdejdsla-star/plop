//! 끄면 안 되는 것: Claude, plop, 바깥에서 이 PC 에 닿는 길, 윈도우의 뼈대. 무엇을 끄는지 미리 알 수 없는 끄기도 여기에 든다.
//! 카드로 물어도 사람이 가려내기 어렵고, 한 번 끄면 바깥에서 되돌릴 길이 끊겨 설정과 상관없이 막는다.
use super::place::Ground;
use super::shell::progs::{self, params, plain};
use super::shell::{Prog, Scan, JOIN};
use super::words::{KILL_CODE, KILL_WORD, LIFE, QUIT_SCRIPT, SHELL_FED};
use crate::os::Process;
use crate::util::st;
use regex::Regex;
use std::path::Path;
use std::sync::LazyLock;

/// 이 이름이 끄면 안 되는 것인가. 옛 plop 에서 옮겨 온 설정의 launchd_label 은 그 이름으로 시작하는 바깥 통로까지 지킨다.
pub fn vital_name(name: &str) -> bool {
    let (name, conf) = (name.trim_matches(['"', '\'']), crate::conf::get());
    LIFE.is_match(name) || Some(st(&conf["launchd_label"])).filter(|l| !l.is_empty()).is_some_and(|l| name.contains(l))
}

fn image(name: &str) -> String {
    super::shell::base(name)
}

/// plop 에서 몇 칸 아래의 프로그램인가. plop 이 아니면 None.
fn depth_under(all: &[Process], me: u32, pid: u32) -> Option<u32> {
    let mut at = pid;
    for n in 0..40 {
        if at == me {
            return Some(n);
        }
        at = all.iter().find(|p| p.pid == at)?.parent;
    }
    None
}

/// 이 번호의 프로그램을 끄면 안 되는가: plop 과 그 윗줄, plop 이 바로 띄운 AI, 이름으로 아는 것.
pub fn vital_pid(g: &Ground, pid: u32) -> bool {
    let me = std::process::id();
    if pid <= 4 || pid == me {
        return true;
    }
    let all = (g.procs)();
    let Some(p) = all.iter().find(|p| p.pid == pid) else { return false };
    let above = depth_under(&all, pid, me).is_some();
    let engine = depth_under(&all, me, pid).is_some_and(|d| d <= 1)
        || depth_under(&all, me, pid) == Some(2) && matches!(image(&p.name).as_str(), "node" | "bun" | "claude" | "codex");
    above || engine || vital_name(&image(&p.name)) && !crate::os::program(pid).is_some_and(|at| tried_out(&at))
}

/// plop 을 고치는 일이 켜 보려고 지은 것인가. 깔린 plop 은 cargo 가 시험판을 짓는 폴더에서 돌지 않는다.
fn tried_out(at: &Path) -> bool {
    at.file_stem().is_some_and(|n| n == "plop-core") && at.parent().and_then(Path::file_name).is_some_and(|d| d == "debug")
}

pub fn proc_name(g: &Ground, pid: u32) -> Option<String> {
    (g.procs)().into_iter().find(|p| p.pid == pid).map(|p| p.name)
}

/// 이 이름으로 끄면 끄면 안 되는 것이 함께 걸리는가.
fn name_hits(g: &Ground, name: &str) -> bool {
    let want = image(name);
    if want.is_empty() || want.contains(['*', '?', '$', '%', '!', '[', '`']) || vital_name(&want) || vital_name(name) {
        return true;
    }
    (g.procs)().iter().filter(|p| image(&p.name) == want).any(|p| vital_pid(g, p.pid))
}

fn number_or_life(g: &Ground, s: &str) -> bool {
    s.parse::<u32>().map_or(true, |n| vital_pid(g, n))
}

/// kill 12345 · kill -9 $! 의 번호들을 본다.
fn kill(g: &Ground, p: &Prog, res: &Scan) -> bool {
    let first = p.args.first().map_or("", String::as_str);
    if p.args.iter().any(|a| a == "-l" || a == "-L") || first == "-0" || matches!(first, "-s" | "-n") && p.args.get(1).is_some_and(|a| a == "0") {
        return false; // 이름을 묻거나 살았는지만 본다
    }
    let (mut ids, mut skip, mut dashes) = (vec![], false, false);
    for a in &p.args {
        if skip {
            skip = false;
        } else if a == "--" {
            dashes = true;
        } else if !dashes && ids.is_empty() && (a == "-s" || a == "-n") {
            skip = true;
        } else if !dashes && ids.is_empty() && a.starts_with('-') {
        } else {
            ids.push(a.as_str());
        }
    }
    ids.is_empty()
        || ids.iter().any(|x| {
            let var = x.trim_start_matches('$').trim_matches(['{', '}']);
            let mine = *x == "$!" || x.starts_with('%') || x.starts_with('$') && res.kids.contains(var);
            !mine && number_or_life(g, x)
        })
}

fn pkill(g: &Ground, p: &Prog) -> bool {
    if p.name == "killall" && p.args.iter().any(|a| a == "-l" || a == "-d") {
        return false;
    }
    const WIDE: &[&str] = &["-u", "-U", "-g", "-G", "-P", "-t", "-s", "-F", "-c", "-signal"];
    let names = plain(&p.args);
    names.is_empty() || p.args.iter().any(|a| WIDE.contains(&a.as_str()) || a.contains('$')) || names.iter().any(|n| name_hits(g, n))
}

/// taskkill /PID n · /IM 이름 · /FI 조건(조건은 무엇이 걸릴지 모른다)
fn taskkill(g: &Ground, p: &Prog) -> bool {
    let (mut hit, mut any, mut k) = (false, false, 0);
    while k < p.args.len() {
        let a = p.args[k].to_lowercase();
        let key = a.trim_start_matches(['/', '-']);
        let val = p.args.get(k + 1).map_or("", String::as_str);
        match key {
            "pid" => hit |= number_or_life(g, val),
            "im" => hit |= name_hits(g, val),
            "fi" | "s" | "u" | "p" => hit = true,
            _ => {
                k += 1;
                continue;
            }
        }
        any = true;
        k += 2;
    }
    if p.name == "tskill" {
        return plain(&p.args).first().is_none_or(|a| if a.parse::<u32>().is_ok() { number_or_life(g, a) } else { name_hits(g, a) });
    }
    hit || !any
}

/// Stop-Process -Id n · -Name 이름 · Get-Process 이름 | Stop-Process
fn stop_process(g: &Ground, p: &Prog, before: Option<&Prog>) -> bool {
    let a = params(&p.args);
    let split = |v: String| v.split([JOIN, ',']).map(|s| s.trim().to_string()).collect::<Vec<_>>();
    if let Some(ids) = a.get(&["id"]).or_else(|| a.pos.first().filter(|x| x.parse::<u32>().is_ok() || x.contains(JOIN) || x.contains('$')).cloned()) {
        return split(ids).iter().any(|x| number_or_life(g, x));
    }
    // -Name 은 다른 명령에서는 표시라 값이 자리 값으로 남는다
    let names = a.get(&["processname"]).filter(|v| !v.is_empty()).or_else(|| a.pos.first().cloned());
    match names {
        Some(n) => split(n).iter().any(|x| name_hits(g, x)),
        None => match before.filter(|b| b.name == "get-process") {
            Some(b) => stop_process(g, b, None),
            None => true,
        },
    }
}

/// 서비스나 예약 작업을 멈추고 지우는 것. 이름이 끄면 안 되는 것이면 막는다.
fn service(p: &Prog) -> bool {
    let all = p.args.join(" ").replace(JOIN, " ");
    let low = all.to_lowercase();
    let act = |list: &[&str]| p.args.iter().any(|a| list.contains(&a.to_lowercase().as_str()));
    let stops = match p.name.as_str() {
        "sc" => act(&["stop", "delete", "config", "pause", "sdset"]),
        "net" | "net1" => act(&["stop", "pause"]),
        "launchctl" => act(&["bootout", "unload", "remove", "stop", "kill", "disable", "kickstart"]),
        "systemctl" | "service" => act(&["stop", "disable", "mask", "kill", "restart"]),
        "schtasks" => low.contains("/end") || low.contains("/delete") || low.contains("/change"),
        "stop-service" | "suspend-service" | "remove-service" | "restart-service" | "set-service" => true,
        "unregister-scheduledtask" | "stop-scheduledtask" | "disable-scheduledtask" => true,
        _ => return false,
    };
    stops && (plain(&p.args).iter().any(|a| vital_name(a.trim_matches('"')) || a.rsplit('/').next().is_some_and(|n| n.contains(['$', '*']))))
}

/// 전원, 로그아웃, 네트워크 끊기.
fn power(p: &Prog) -> bool {
    let low: Vec<String> = p.args.iter().map(|a| a.to_lowercase()).collect();
    let has = |t: &str| low.iter().any(|a| a == t);
    let text = low.join(" ");
    match p.name.as_str() {
        "shutdown" => !(has("/a") || has("-a") || has("/?")),
        "reboot" | "halt" | "logoff" | "tsdiscon" | "stop-computer" | "restart-computer" | "psshutdown" => true,
        "pmset" => has("sleepnow") || has("displaysleepnow"),
        "rundll32" => text.contains("powrprof") || text.contains("lockworkstation") || text.contains("exitwindows"),
        "networksetup" => has("off") || has("-setv4off"),
        "ifconfig" => has("down"),
        "disable-netadapter" | "restart-netadapter" | "remove-netipaddress" => true,
        "netsh" => text.contains("disable") || text.contains("disconnect") || text.contains("reset") || text.contains("blockinbound,blockoutbound"),
        "ipconfig" => low.iter().any(|a| a.trim_start_matches(['/', '-']).starts_with("release")),
        "tailscale" => has("down") || has("logout"),
        "cloudflared" => has("uninstall") || has("delete") || has("cleanup"),
        "wsl" => false,
        _ => false,
    }
}

/// 이 명령이 생명줄을 끊거나, 무엇을 끄는지 미리 확인할 수 없는가.
/// near 이면 코드와 흘려 넣은 글은 정말 그런 것을 끄는 줄만 친다.
pub fn cuts(g: &Ground, res: &Scan, text: &str, near: bool) -> bool {
    if !g.guard {
        return false;
    }
    for (k, p) in res.progs.iter().enumerate() {
        let before = k.checked_sub(1).and_then(|k| res.progs.get(k));
        let hit = match p.name.as_str() {
            "kill" => kill(g, p, res),
            "pkill" | "killall" => pkill(g, p),
            "taskkill" | "tskill" => taskkill(g, p),
            "stop-process" => stop_process(g, p, before),
            "[kill]" => match res.progs.iter().find(|b| b.name == "get-process") {
                Some(b) => stop_process(g, b, None),
                None => true,
            },
            "wmic" => {
                let t = p.args.join(" ").to_lowercase();
                t.contains("process") && (t.contains("delete") || t.contains("terminate")) && (LIFE.is_match(&t) || !t.contains("name") || t.contains("like"))
                    || t.contains("win32shutdown")
                    || t.contains(" os ") && t.contains("call")
            }
            "osascript" => QUIT_SCRIPT.is_match(text) || super::mac::cuts(p),
            _ => service(p) || power(p) || super::mac::cuts(p),
        };
        if hit {
            return true;
        }
    }
    let named = |list: progs::Names| res.progs.iter().any(|p| progs::has(list, &p.name));
    // 코드나 셸에 흘려 넣은 글 안에서 끄는 것은 무엇을 끄는지 확인할 수 없다
    let coded = named(progs::CODERS) && (res.fed || !res.code.is_empty());
    let fed = (named(progs::SHELLS) || named(progs::HOSTS)) && (res.fed || SHELL_FED.is_match(text));
    if near {
        // 무엇을 끄는지 그 줄에 적혀 있으면 그 이름을, 아니면 글 전체를 본다. os.kill(p.pid, …) 는 이 코드가 띄운 것이고 0 은 살았는지만 본다
        static NAMED: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r#"(?i)\b(?:pkill|killall|taskkill)(?:\.exe)?(?:(?:\s+-\w+)*\s+[a-z][\w./-]*|['"]\s*,.*['"][a-z][\w./-]*['"])"#).unwrap()
        });
        let blind = |l: &str| l.contains("psutil") || l.contains("os.kill") && !l.contains(".pid") && !l.replace(' ', "").contains(",0)");
        let cut = |l: &str| LIFE.is_match(l) || blind(l) || !NAMED.is_match(l) && !l.contains(".pid") && LIFE.is_match(text);
        return text.split(['\n', ';']).any(|l| (coded && KILL_CODE.is_match(l) || fed && KILL_WORD.is_match(l)) && cut(l));
    }
    coded && KILL_CODE.is_match(text) || fed && KILL_WORD.is_match(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_plop_built_to_be_tried_out_may_be_ended() {
        assert!(tried_out(Path::new("/x/target/debug/plop-core")));
        assert!(!tried_out(Path::new("/x/Applications/plop-core/plop-core")));
        assert!(!tried_out(Path::new("/x/target/release/plop-core")));
        assert!(!tried_out(Path::new("/x/debug/claude")));
    }
}
