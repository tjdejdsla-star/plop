//! macOS 에만 있는 명령과 자리. 여기서 정하지 않은 것은 다른 컴퓨터와 같은 규칙이 본다.
use super::life::vital_name;
use super::shell::progs::{self, has, plain, Names, CODERS, HOSTS, SHELLS, WEB};
use super::shell::{base, literal, Prog, Scan};
use super::words::has_word;
use crate::os::proc;
use regex::Regex;
use std::process::Command;
use std::sync::LazyLock;
use std::time::Duration;

fn re(s: &str) -> Regex {
    Regex::new(s).unwrap()
}

/// 이 Mac 의 설정이나 보안, 디스크를 바꾸는 것. 읽기만 하는 하위 명령은 READS 와 reads 가 뺀다.
const SYSTEM: Names = Names(&[
    "softwareupdate tmutil fdesetup sysadminctl mdutil pfctl socketfilterfw kextload kextunload kmutil systemextensionsctl profiles bless",
    "sysctl dscacheutil lsregister dseditgroup pwpolicy passwd chsh chfn authchanger xcode-select devtoolssecurity ipconfig pkgutil kickstart",
    "asr gpt dot_clean airport wdutil sharing vifs vipw automount",
]);
/// 껍질의 일만 하는 zsh 의 말
const QUIET: Names = Names(&["print setopt unsetopt whence typeset integer float rehash zstyle"]);
const TERMINALS: Names = Names(&["terminal iterm iterm2 warp ghostty kitty alacritty wezterm hyper automator"]);

/// 읽기만 하는 하위 명령(여럿이면 | 로 나눈다). 표시로 시작하는 것은 다른 표시까지 모두 여기 있어야 읽기다.
const READS: &[(&str, &str)] = &[
    ("softwareupdate", "-l|--list|--history|--list-full-installers"),
    ("tmutil", "listbackups|listlocalsnapshots|listlocalsnapshotdates|latestbackup|machinedirectory|status|destinationinfo|isexcluded|uniquesize|version"),
    ("fdesetup", "status|isactive|version"),
    ("mdutil", "-s"),
    ("log", "show|stream|stats|help"),
    ("csrutil", "status"),
    ("spctl", "--status|--assess|-a|-t|-v|-vv|--type|--verbose"),
    ("hdiutil", "info|imageinfo|verify|checksum|pmap"),
    ("pkgutil", "--pkgs|--files|--lsbom|--pkg-info|--file-info|--check-signature|--payload-files|--regexp"),
    ("profiles", "list|status|show"),
    ("systemextensionsctl", "list"),
    ("crontab", "-l"),
    ("shortcuts", "list"),
    ("textutil", "-info"),
    ("kmutil", "showloaded|inspect"),
    ("lsregister", "-dump"),
    ("xcode-select", "-p|--print-path|-v|--version"),
    ("ipconfig", "getifaddr|getpacket|getoption|getsummary|getv6packet|getra|ifcount|waitall"),
    ("scutil", "--get|--dns|--proxy|--nwi"),
    ("security", "find-identity|find-certificate|verify-cert"),
    ("dscacheutil", "-q|-statistics|-configuration|-a"),
    ("launchctl", "list|print|print-disabled|print-cache|blame|managername|manageruid|managerpid|hostinfo|version|getenv"),
    ("sharing", "-l"),
];

/// 이 프로그램이 읽기만 하는가. 여기서 모르는 것이면 None.
pub fn reads(p: &Prog) -> Option<bool> {
    let first = p.args.first().map(|a| a.to_lowercase()).unwrap_or_default();
    let dashes = || p.args.iter().filter(|a| a.starts_with('-'));
    let any = |list: &[&str]| p.args.iter().any(|a| list.contains(&a.as_str()));
    if let Some((_, list)) = READS.iter().find(|(n, _)| *n == p.name) {
        let hit = |a: &str| list.split('|').any(|x| x.eq_ignore_ascii_case(a));
        return Some(hit(&first) && (!first.starts_with('-') || dashes().all(|a| hit(a))));
    }
    Some(match p.name.as_str() {
        n if QUIET.has(n) => true,
        "sysctl" => !any(&["-w", "-f", "-p"]) && !p.args.iter().any(|a| a.contains('=')),
        "memory_pressure" => p.args.is_empty() || p.args.iter().all(|a| a == "-Q"),
        "ifconfig" => plain(&p.args).len() < 2,
        "xattr" => dashes().all(|a| a[1..].chars().all(|c| "lprsvxh".contains(c))),
        "route" => any(&["get"]) && !any(&["add", "delete", "change", "flush"]),
        "networksetup" | "systemsetup" => ["-get", "-list", "-show", "-is", "-version", "-help"].iter().any(|t| first.starts_with(t)),
        "diskutil" => {
            let second = p.args.get(1).map_or("", String::as_str);
            matches!(first.as_str(), "list" | "info" | "activity" | "listfilesystems" | "verifyvolume" | "verifydisk")
                || matches!(first.as_str(), "apfs" | "cs") && second.to_lowercase().starts_with("list")
        }
        "dscl" => any(&["-read", "-list", "-search", "-readall", "-readpl"]) && dashes().all(|a| a.starts_with("-read") || a == "-list" || a == "-search"),
        "codesign" => {
            let looks = dashes().any(|a| ["-d", "-v", "--display", "--verify"].iter().any(|t| a.starts_with(t)));
            let prints = |v: &String| v == "-" || v == ":-";
            let signs = |a: &String| a.starts_with("-s") || a.starts_with("--sign") || a.starts_with("--remove") || a.starts_with("--extract");
            let out = p.args.iter().zip(p.args.iter().skip(1)).any(|(a, v)| a == "--entitlements" && !prints(v));
            looks && !out && !dashes().any(signs)
        }
        "plistbuddy" => {
            let told: Vec<&String> = p.args.iter().zip(p.args.iter().skip(1)).filter(|(a, _)| *a == "-c").map(|(_, v)| v).collect();
            !told.is_empty() && told.iter().all(|t| t.trim_start().to_lowercase().starts_with("print"))
        }
        "brew" if first == "services" => p.args.len() == 1 || any(&["list", "info"]),
        _ => return None,
    })
}

/// 디스크나 백업을 통째로 지우는 것과, Finder 에게 시켜 지우는 것.
pub fn deletes(p: &Prog) -> bool {
    static BIN: LazyLock<Regex> =
        LazyLock::new(|| re(r"(?is)\b(finder|system events)\b.*(\bdelete\b|\.delete\()|\bmove\b.*\btrash\b|\bempty\b.*\btrash\b|\.empty(trash)?\("));
    let low: Vec<String> = p.args.iter().map(|a| a.to_lowercase()).collect();
    let first = low.first().map_or("", String::as_str);
    match p.name.as_str() {
        "diskutil" => {
            let wipes = |a: &str| ["erase", "delete", "zero", "random", "secureerase", "partitiondisk", "reformat"].iter().any(|t| a.starts_with(t));
            wipes(first) || matches!(first, "apfs" | "cs" | "corestorage" | "appleraid" | "ar") && low.get(1).is_some_and(|a| wipes(a))
        }
        "tmutil" => first.starts_with("delete") || first.starts_with("thin"),
        "osascript" => BIN.is_match(&p.args.join(" ")),
        _ => false,
    }
}

/// 이 Mac 을 바꾸는 것(늘 묻는다). 가벼운 것에는 tweak 가 이름표를 붙인다.
pub fn changes(p: &Prog) -> bool {
    let has_arg = |t: &str| p.args.iter().any(|a| a.eq_ignore_ascii_case(t));
    let first = p.args.first().map(|a| a.to_lowercase()).unwrap_or_default();
    if progs::reads(p) {
        return false;
    }
    match p.name.as_str() {
        n if SYSTEM.has(n) => true,
        // 받아 온 것을 확인하고 여는 문지기를 떼는 것
        "xattr" => p.args.iter().any(|a| a.starts_with('-') && a.contains('c') || a.contains("quarantine")),
        "brew" => matches!(first.as_str(), "services" | "uninstall" | "remove" | "rm" | "autoremove" | "untap" | "unlink"),
        "mas" => matches!(first.as_str(), "uninstall" | "signin" | "signout" | "reset"),
        "log" => matches!(first.as_str(), "erase" | "config"),
        "xcrun" => has_arg("simctl") && (has_arg("delete") || has_arg("erase")),
        "osascript" => p.args.iter().any(|a| a.to_lowercase().contains("administrator privileges")),
        "open" => scheme(p).is_some_and(|s| matches!(s.as_str(), "plop" | "claude" | "codex")),
        _ => false,
    }
}

/// 끄면 안 되는 것을 끄거나, 이 로그인을 통째로 끝내는 것.
pub fn cuts(p: &Prog) -> bool {
    // AppleScript 의 날 신호: 끄기, 다시 켜기, 로그아웃, 잠자기
    static RAW: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)aevt(rsdn|rrst|rlgo|logo|slep)"));
    static QUIT: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)\bquit\b|\.quit\("));
    let low: Vec<String> = p.args.iter().map(|a| a.to_lowercase()).collect();
    let has_arg = |t: &str| low.iter().any(|a| a == t);
    let first = low.first().map_or("", String::as_str);
    match p.name.as_str() {
        "osascript" => {
            let text = p.args.join(" ");
            RAW.is_match(&text) || QUIT.is_match(&text) && apps(&text).iter().any(|a| vital_name(a))
        }
        "brew" => {
            first == "services" && ["stop", "restart", "kill"].iter().any(|t| has_arg(t)) && (has_arg("--all") || low.iter().skip(1).any(|a| vital_name(a)))
        }
        "agent-desktop" => has_arg("close-app") && low.iter().any(|a| vital_name(a)),
        "launchctl" => first == "reboot" || first == "bootout" && low.get(1).is_some_and(|t| whole_login(t)) && low.len() == 2,
        "systemsetup" => has_arg("-setremotelogin") && has_arg("off"),
        "kickstart" => has_arg("-deactivate") || has_arg("-stop"),
        _ => false,
    }
}

/// gui/501 처럼 프로그램 이름이 없으면 그 로그인에서 도는 것 모두다.
fn whole_login(target: &str) -> bool {
    let mut parts = target.split('/').filter(|x| !x.is_empty());
    match parts.next() {
        Some("system") => parts.next().is_none(),
        Some("gui" | "user" | "login") => parts.nth(1).is_none(),
        _ => false,
    }
}

/// 대상이 분명한 가벼운 바꾸기의 이름표: 앱의 설정 값, 늘 켜 둔 프로그램.
pub fn tweak(p: &Prog) -> Option<String> {
    static DEEP: LazyLock<Regex> = LazyLock::new(|| {
        re(
            r"(?i)/|loginwindow|screensaver|screensharing|remotedesktop|remotemanagement|\balf\b|security|sudoers|softwareupdate|launchservices|\btcc\b|applicationaccess|backgroundtask|quarantine|terminal|iterm",
        )
    });
    let plain: Vec<&str> = plain(&p.args);
    let whole = |a: &str| matches!(a, "-g" | "-globalDomain" | "NSGlobalDomain");
    let (name, does) = match (p.name.as_str(), plain.as_slice()) {
        // 값 이름 없이 delete 만 적으면 그 앱의 설정을 모두 지운다
        ("defaults", [verb @ ("write" | "delete"), rest @ ..]) if !p.args.iter().any(|a| a == "-currentHost" || a == "-app") => {
            let global = p.args.iter().any(|a| whole(a));
            let name = if global { "NSGlobalDomain" } else { *rest.first()? };
            let keys = rest.iter().filter(|a| !whole(a) && **a != name).count();
            if *verb == "delete" && keys == 0 {
                return None;
            }
            (name, "설정 바꾸기")
        }
        ("launchctl", ["kickstart" | "start" | "stop", one]) => (one.rsplit('/').next()?, "켜고 멈추기"),
        ("brew", ["services", "start" | "stop" | "restart" | "run" | "kill", one]) => (*one, "켜고 멈추기"),
        _ => return None,
    };
    (!name.is_empty() && literal(name) && !DEEP.is_match(name) && !vital_name(name)).then(|| format!("Mac:{name} {does}"))
}

/// 설치하는 것(brew install 은 다른 컴퓨터와 같은 표가 안다).
pub fn installs(p: &Prog) -> bool {
    p.name == "installer" || p.name == "brew" && p.args.first().is_some_and(|a| a == "bundle")
}

/// 앱을 부려 남에게 보내는 것.
pub fn mails(p: &Prog) -> bool {
    static SEND: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)\bsend\b|\.send\("));
    static WHO: LazyLock<Regex> = LazyLock::new(|| {
        re(
            r"(?i)^(mail|messages|facetime|microsoft (outlook|teams)|outlook|slack|telegram|whatsapp|kakaotalk|카카오톡|line|discord|zoom\.us|com\.apple\.(mail|mobilesms))$",
        )
    });
    let text = || p.args.join(" ");
    p.name == "osascript" && SEND.is_match(&text()) && apps(&text()).iter().any(|a| WHO.is_match(a))
}

/// 여는 것만으로 도는 파일
static RUNS: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"(?i)\.(command|tool|sh|zsh|bash|terminal|pkg|mpkg|workflow|action|scpt|scptd|applescript|prefpane|mobileconfig|jar|shortcut|kext|service|fileloc|inetloc|webloc|py|rb|pl)/?$",
    )
});

/// 속을 알 수 없는 것을 돌리는 것: 터미널이나 두 번 눌러 도는 파일로 열기, 대본 속의 다른 명령, 방금 받거나 적은 파일 돌리기.
pub fn unclear(res: &Scan) -> bool {
    static INNER: LazyLock<Regex> =
        LazyLock::new(|| re(r"(?i)do\s*shell\s*script|\bdo script\b|\.doscript\(|\b(run|load) script\b|\bobjc\.|\buse framework\b|\bwrite text\b"));
    let saved = saved(res);
    let fresh = |a: &str| saved.contains(&name(a));
    res.progs.iter().any(|p| match p.name.as_str() {
        "automator" => true,
        "osascript" => INNER.is_match(&p.args.join(" ")),
        "open" => {
            let (app, files) = opening(p);
            files.iter().any(|f| RUNS.is_match(f))
                || app.is_some_and(|a| TERMINALS.has(&a.to_lowercase()) || a.eq_ignore_ascii_case("script editor")) && !files.is_empty()
        }
        n if has(SHELLS, n) || has(CODERS, n) || has(HOSTS, n) => p.args.iter().any(|a| !a.contains("://") && fresh(a)),
        _ => p.head.contains('/') && fresh(&p.head),
    })
}

fn name(path: &str) -> String {
    path.trim_end_matches('/').rsplit('/').next().unwrap_or("").to_lowercase()
}

/// 이 명령이 새로 적거나 받아 두는 파일의 이름들. 이어 적은 글(<<)은 속이 보여서 따로 가린다.
fn saved(res: &Scan) -> Vec<String> {
    let mut out: Vec<String> = res.writes.iter().filter(|w| !res.fed && !super::place::sink(&w.path)).map(|w| name(&w.path)).collect();
    for p in res.progs.iter().filter(|p| has(WEB, &p.name)) {
        let after = |k: usize| p.args.get(k + 1).map(|v| name(v));
        for (k, a) in p.args.iter().enumerate() {
            match a.as_str() {
                "-o" | "--output" | "--output-document" => out.extend(after(k)),
                _ if a.starts_with("--output=") => out.push(name(&a[9..])),
                _ if a.contains("://") => out.push(name(a.split(['?', '#']).next().unwrap_or(a))),
                _ => {}
            }
        }
    }
    out.retain(|n| !n.is_empty());
    out
}

/// open 이 여는 앱과 파일들.
fn opening(p: &Prog) -> (Option<String>, Vec<String>) {
    let (mut app, mut files, mut k) = (None, vec![], 0);
    while let Some(a) = p.args.get(k) {
        match a.as_str() {
            "--args" => break,
            "-a" | "-b" => {
                app = p.args.get(k + 1).map(|v| v.trim_end_matches('/').rsplit('/').next().unwrap_or(v).trim_end_matches(".app").to_string());
                k += 1;
            }
            "-s" | "-h" | "-i" | "-o" | "--stdin" | "--stdout" | "--stderr" | "--env" | "--arch" => k += 1,
            "-u" => {}
            a if a.starts_with('-') => {}
            a => files.push(a.to_string()),
        }
        k += 1;
    }
    (app, files)
}

/// plop://… 처럼 앱을 부르는 주소의 앞부분. 웹 주소와 파일은 아니다.
fn scheme(p: &Prog) -> Option<String> {
    static HEAD: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)^([a-z][a-z0-9+.-]*):"));
    let of = |a: &String| HEAD.captures(a).map(|c| c[1].to_lowercase());
    opening(p).1.iter().filter_map(of).find(|s| !matches!(s.as_str(), "http" | "https" | "file"))
}

/// 대본이 부리는 앱들: tell application "Finder", Application("Finder")
fn apps(text: &str) -> Vec<String> {
    static APP: LazyLock<Regex> = LazyLock::new(|| re(r#"(?i)\bapp(?:lication)?\s*(?:id\s*)?\(?\s*["']([^"']+)["']"#));
    let mut all: Vec<String> = APP.captures_iter(text).map(|c| c[1].to_string()).collect();
    all.sort();
    all.dedup();
    all
}

pub fn on_screen(p: &Prog) -> bool {
    matches!(p.name.as_str(), "pbcopy" | "pbpaste")
}

/// 화면을 쓰는 것의 이름표. 무엇을 하는지 알 수 없으면 Some(None): 매번 묻는다. 여기서 모르는 것이면 None.
pub fn app_sig(p: &Prog) -> Option<Option<String>> {
    let text = p.args.join(" ");
    Some(match p.name.as_str() {
        "osascript" => {
            let apps = apps(&text);
            let plain = p.args.iter().any(|a| a == "-e") && !text.contains(['$', '`']) && !has_word(&text.to_lowercase(), "delete");
            (plain && !apps.is_empty()).then(|| format!("화면:osascript {}", apps.join(", ")))
        }
        "open" if p.args.iter().any(|a| a == "--args") => None,
        "open" => {
            let (app, files) = opening(p);
            let page = files.iter().find_map(|f| f.contains("://").then(|| super::web::opens_page(p)).flatten());
            let bundle = files.iter().find(|f| f.trim_end_matches('/').to_lowercase().ends_with(".app"));
            Some(match (scheme(p), page, app, bundle) {
                (Some(s), ..) => format!("화면:열기 {s}:"),
                (_, Some(host), ..) => format!("화면:열기 {host}"),
                (_, _, Some(app), _) => format!("화면:열기 {app}"),
                (_, _, _, Some(b)) => format!("화면:열기 {b}"),
                _ => "화면:open".into(),
            })
        }
        "shortcuts" => plain(&p.args).get(1).map(|n| format!("화면:shortcuts {n}")),
        "screencapture" | "pbcopy" | "pbpaste" => Some(format!("화면:{}", base(&p.name))),
        _ => return None,
    })
}

/// 비밀이 든 자리: 메시지·메일·쿠키·브라우저의 로그인·허용 기록. 길은 / 로 바꾼 것이다.
pub fn secret(path: &str) -> bool {
    static PLACES: LazyLock<Regex> = LazyLock::new(|| {
        re(concat!(
            r"(?i)/library/(messages|mail|safari|cookies|accounts|httpstorages|callhistorydb|identityservices|homekit|keychains|autosave information)(/|$)",
            r"|/library/application support/(addressbook|callhistorydb|com\.apple\.tcc|mobilesync|google/chrome|chromium|microsoft edge|bravesoftware|arc|dia|firefox|vivaldi|naver|com\.operasoftware|1password|bitwarden|com\.openai\.\w+)[^/]*(/|$)",
            r"|/library/application support/google/?$", // 그 속의 Chrome 까지 한꺼번에 바꾸는 자리
            r"|/library/application support/claude/(config\.json|claude_desktop_config\.json|cookies|local storage)",
            r"|/library/(group )?containers/[^/]*(\.mail|\.safari|\.notes|mobilesms|kakao|telegram|whatsapp|1password|bitwarden|protonmail)[^/]*(/|$)",
        ))
    });
    PLACES.is_match(path)
}

/// 고치면 이 Mac 의 동작이 바뀌는 자리(소문자로 바꾼 길). strict 는 바로 고칠 때, 아니면 프로그램의 인자를 볼 때.
pub fn system(key: &str, home: &str, strict: bool) -> bool {
    static SYS: LazyLock<Regex> = LazyLock::new(|| re(r"^/(private/)?(etc|var/(db|at|root))/|^/(system|library|dev|cores|network)/"));
    static OURS: LazyLock<Regex> = LazyLock::new(|| re(r"^/(usr|bin|sbin|opt|lib|applications)/"));
    static RUNS: LazyLock<Regex> = LazyLock::new(|| {
        re(
            r"/library/(application scripts|services|input methods|quicklook|spotlight|scriptingadditions|workflows|internet plug-ins|preferencepanes|screen savers|frameworks|scripts|startupitems|extensions|privilegedhelpertools|sandbox)/|/library/application support/com\.apple\.",
        )
    });
    let k = format!("{key}/");
    if SYS.is_match(&k) || strict && OURS.is_match(&k) || RUNS.is_match(&k) {
        return true;
    }
    // 동기화한 문서의 괄호와 대괄호는 흔한 파일명이다. 확정된 보관함 아래만 예외로 둔다.
    if key
        .strip_prefix(home)
        .is_some_and(|p| (p.starts_with("/library/cloudstorage/") || p.starts_with("/library/mobile documents/")) && !p.contains(['*', '?']))
    {
        return false;
    }
    // ~/Library/Launch*/ 처럼 껍질이 펼칠 이름은 어디가 될지 모른다. 집 폴더 바로 아래와 그 Library, 집 밖이면 시스템 자리로 친다
    let Some(at) = key.find(['*', '?', '[', '(']) else { return false };
    let dir = key[..at].rsplit_once('/').map_or("", |(d, _)| d);
    match dir.strip_prefix(home) {
        Some(t) => t.is_empty() || t == "/library" || t.starts_with("/library/"),
        None => !["/volumes/", "/private/tmp", "/tmp", "/private/var/folders", "/var/folders"].iter().any(|t| dir.starts_with(t)),
    }
}

/// 풀어 적은 한글(ㅎ+ㅏ+ㄴ)을 한 글자로 모은다. macOS 는 둘을 같은 이름으로 본다.
pub fn compose(s: &str) -> String {
    let mut out: Vec<char> = vec![];
    for c in s.chars() {
        let n = c as u32;
        let joined = match (out.last().map(|c| *c as u32), n) {
            (Some(a @ 0x1100..=0x1112), 0x1161..=0x1175) => Some(0xAC00 + ((a - 0x1100) * 21 + n - 0x1161) * 28),
            (Some(a @ 0xAC00..=0xD7A3), 0x11A8..=0x11C2) if (a - 0xAC00).is_multiple_of(28) => Some(a + n - 0x11A7),
            _ => None,
        };
        if joined.is_some() {
            out.pop();
        }
        out.push(joined.and_then(char::from_u32).unwrap_or(c));
    }
    out.into_iter().collect()
}

/// 맨 앞에 있는 앱의 이름표(권한이 필요 없는 길). 무엇인지 읽지 못하면 "?".
pub fn front() -> String {
    if cfg!(test) {
        return String::new(); // 시험의 답이 지금 이 Mac 에서 쓰는 앱에 따라 달라지지 않게
    }
    static ID: LazyLock<Regex> = LazyLock::new(|| re(r#"(?:bundleID|CFBundleIdentifier)"?\s*=\s*"([^"]+)""#));
    let ask = |args: &[&str]| proc::output(Command::new("/usr/bin/lsappinfo").args(args), None, Duration::from_secs(3)).map(|o| o.out).unwrap_or_default();
    let said = ask(&["info", "-only", "bundleid", ask(&["front"]).trim()]);
    ID.captures(&said).map_or_else(|| if said.trim().is_empty() { String::new() } else { "?".into() }, |c| c[1].to_string())
}
