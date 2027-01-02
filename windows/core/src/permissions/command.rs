//! 터미널 명령 하나의 종류를 정한다. 차례가 곧 조심스러움이다: 위에서 걸리면 아래는 보지 않는다.
use super::aim;
use super::kinds::{Found, Kind, Mode, READ_CMDS};
use super::life;
use super::look::{self, Close};
use super::mac;
use super::place::{Ground, Spot};
use super::reach::{blocked_touch, inside_plop, reach, secret_spots, touches_system};
use super::script;
use super::shell::progs::{self, git_args, git_twisted, has, plain, sub};
use super::shell::{scan, scan_with, Prog, Scan, Shell, JOIN};
use super::touch::{self, touches, Touch, Walk};
use super::trial;
use super::web::{app_sig, carries, hosts, local, opens_page, own_urls, shares, stays, web_only, web_sends, REMOTE};
use super::words::*;
use regex::Regex;
use std::sync::LazyLock;

/// 종류를 정할 때 보는 것들.
pub struct Desk<'a> {
    pub g: &'a Ground,
    /// 일이 도는 폴더
    pub cwd: &'a Spot,
    /// 종류마다의 지금 방식. 두 종류가 섞이면 더 조심스러운 쪽을 고른다
    pub mode: &'a dyn Fn(Kind) -> Mode,
    /// Super: 낱말만 보고 묻지 않고, 정말 그 일을 하는지까지 본다(look.rs)
    pub close: Option<Close<'a>>,
}

/// 명령 하나를 이루는 것들(여러 번 보는 물음을 한 번만 셈한다).
pub struct Line<'a> {
    pub text: &'a str,
    pub res: &'a Scan,
    pub touch: Touch,
    /// 아무것도 바꾸지 않는가
    pub ro: bool,
}

pub fn classify(d: &Desk, shell: Shell, text: &str) -> Found {
    let near = d.close.is_some();
    let res = d.close.map_or_else(|| scan(shell, text), |c| scan_with(shell, text, c.args));
    if KEYBOX.is_match(text) && !(near && res.as_ref().is_some_and(|r| look::sees_box(r, text))) {
        return Found::bare(Kind::Keybox);
    }
    // 속을 다 읽지 못한 글에 지우거나 끄는 말이 숨어 있는가
    let veiled = |res: Option<&Scan>, f: Found| match f.kind {
        Kind::Unclear if near && look::veiled(res, text) => Found::bare(Kind::Delete),
        Kind::Unclear if near && d.g.guard && text.lines().any(|l| KILL_WORD.is_match(l) && LIFE.is_match(l)) => Found::bare(Kind::Lifeline),
        _ => f,
    };
    let Some(res) = res else { return veiled(None, blind(d, text)) };
    // 끄는 것이 번호 파일이나 찾은 번호로 적혀 있으면, 그 번호를 넣은 글로 본다
    let known = d.close.and_then(|c| aim::known(d.g, d.cwd, text).and_then(|t| Some((scan_with(shell, &t, c.args)?, t))));
    if known.map_or_else(|| life::cuts(d.g, &res, text, near), |(r, t)| life::cuts(d.g, &r, &t, near)) {
        return Found::bare(Kind::Lifeline);
    }
    let ro = !res.fed && !res.progs.is_empty() && !res.shifty && res.writes.iter().all(|w| super::place::sink(&w.path)) && res.progs.iter().all(progs::reads);
    let line = Line { text, touch: touches(d.g, &res, d.cwd), ro, res: &res };
    let inner = script::inside(d, &res, text);
    // 가까이 볼 때는 까는 것과 속을 모르는 것을 묻지 않는다. 그 명령이 함께 내보내는 것이 그 뒤에 숨지 않게 한다
    let sends = || outward(d, &line).filter(|f| near && f.kind == Kind::Send);
    let inner = grave(d, &line, &inner).or_else(|| inward(&line, near).map(|f| sends().unwrap_or(f)));
    let found = inner.or_else(|| outward(d, &line)).unwrap_or_else(|| filing(d, &line));
    veiled(Some(&res), found)
}

/// 읽어 낼 수 없는 명령: 글자만 보고 조심스러운 쪽으로.
fn blind(d: &Desk, text: &str) -> Found {
    let near = d.close.is_some();
    let (data, code) = d.g.plop_text(text);
    let plop = if near { data && WRITE_CODE.is_match(text) } else { d.g.self_hit(text) || data || code };
    let kind = if d.g.guard && text.lines().any(|l| KILL_WORD.is_match(l) && !(near && !LIFE.is_match(l))) {
        Kind::Lifeline
    } else if RM_WORD.is_match(text) || DEL_CODE.is_match(text) {
        Kind::Delete
    } else if if near { look::names_secret(d, text) } else { secret(text) || text.split_whitespace().any(secret) } {
        Kind::Secret
    } else if d.g.blocked_in(text) {
        Kind::Servers
    } else if ADMIN_WORD.is_match(text) || plop || REGISTRY.is_match(text) {
        Kind::System
    } else if MAIL_CODE.is_match(text) {
        Kind::Outbox
    } else if PRESS_CODE.is_match(text) {
        Kind::Press
    } else if PIPE_RUN.is_match(text) {
        Kind::Install
    } else {
        Kind::Unclear
    };
    Found::bare(kind)
}

/// gh api 가 읽기를 넘어 바꾸는 것
static GH_PUTS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?:-X.*|--method.*|-f.*|-F.*|--field.*|--raw-field.*|--input.*|graphql)$").unwrap());
pub static REGISTRY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\bHK(LM|CU|CR|U|CC):|\bHKEY_|registry::").unwrap());

fn any(res: &Scan, f: impl Fn(&Prog) -> bool) -> bool {
    res.progs.iter().any(f)
}
fn named(res: &Scan, list: progs::Names) -> bool {
    any(res, |p| has(list, &p.name))
}
fn git(p: &Prog) -> Vec<String> {
    if p.name == "git" {
        git_args(&p.args)
    } else {
        vec![]
    }
}
/// git 의 하위 명령이 이것인가.
fn is_git(p: &Prog, first: &str) -> bool {
    plain(&git(p)).first() == Some(&first)
}
fn coded(res: &Scan) -> bool {
    named(res, progs::CODERS) && (res.fed || !res.code.is_empty())
}

/// 되돌릴 수 없는 것: 지우기, 비밀, 운영 서버, 끄기, plop 자신, 시스템.
fn grave(d: &Desk, l: &Line, inner: &[Kind]) -> Option<Found> {
    let (res, g) = (l.res, d.g);
    let near = d.close.as_ref();
    let found = |kinds: &[Kind]| kinds.iter().find(|k| inner.contains(k)).map(|k| Found::bare(*k));
    if let Some(f) = found(&[Kind::Keybox, Kind::Lifeline]) {
        return Some(f);
    }
    let (kills, coded_kills) = (any(res, deletes), coded(res) && DEL_CODE.is_match(l.text));
    if match near {
        Some(c) => {
            (kills || any(res, drops)) && !c.clears(d, res)
                || coded_kills && !c.code_clears(d, &[res.code.join("\n").as_str(), if res.fed { l.text } else { "" }].join("\n"))
        }
        None => kills,
    } {
        return Some(Found::bare(Kind::Delete));
    }
    if match near {
        Some(_) => !super::records::only_read(d, res, l.text) && look::opens_secret(d, res, l.text),
        None => {
            path_words(res).iter().any(|w| secret(w))
                || secret_spots(d, l)
                || l.touch.paths.iter().any(|p| secret(&p.show))
                || look::opens_secret(d, res, l.text)
        }
    } {
        return Some(Found::bare(Kind::Secret));
    }
    if (g.blocked_in(l.text) || l.touch.paths.iter().any(|p| g.blocked_in(&p.show))) && blocked_touch(g, l) {
        return Some(Found::bare(Kind::Servers));
    }
    if let Some(f) = found(&[Kind::Delete, Kind::Secret, Kind::Servers, Kind::System, Kind::Outbox, Kind::Send]) {
        return Some(f);
    }
    if g.self_hit(l.text) && if near.is_some() { look::by_others(res) } else { !(l.ro || web_only(res) && !web_sends(res)) } {
        return Some(Found::bare(Kind::System));
    }
    if near.is_none() && (coded_kills || any(res, drops)) {
        return Some(Found::bare(Kind::Delete));
    }
    let written = coded(res) && WRITE_CODE.is_match(l.text);
    let (data, code) = if written { g.plop_text(l.text) } else { g.plop_text(&g.without_lent(l.text)) };
    let writes = near.is_none() || written;
    let (mut data, mut code) = (data && !l.ro && writes, code && !l.ro);
    for p in &l.touch.paths {
        let (a, b) = g.plop(p);
        data |= a;
        code |= b;
    }
    if !l.ro && !data {
        let (a, b) = inside_plop(d, res);
        data |= a;
        code |= b;
    }
    if data {
        return Some(Found::bare(Kind::System));
    }
    if let Some(f) = admin(d, l) {
        return Some(f);
    }
    if l.touch.paths.iter().any(|p| g.system(p, true) && !(near.is_some() && look::calm(p, false))) || !l.ro && touches_system(d, res) {
        return Some(Found::bare(Kind::System));
    }
    // plop 의 코드 폴더에서 하는 일. 바깥으로 보내거나 까는 것은 아래에서 따로 가린다
    (code && !named(res, progs::SEND) && !named(res, progs::INSTALLERS)).then(|| Found::bare(Kind::Hub))
}

/// 파일이 아니라 레지스트리를 가리키는가. 되돌리기 쉬운 것이 아니므로 지우기가 아니라 "PC 설정" 으로 늘 묻는다.
fn on_registry(p: &Prog) -> bool {
    let mut at = p.args.iter().flat_map(|a| a.split(JOIN)).filter(|a| !a.starts_with('-')).peekable();
    at.peek().is_some() && at.all(|a| REGISTRY.is_match(a))
}

pub fn deletes(p: &Prog) -> bool {
    let low = || p.args.iter().map(|a| a.to_lowercase());
    has(progs::DELETE, &p.name) && !on_registry(p)
        || p.name == "find" && low().any(|a| a == "-delete")
        || is_git(p, "clean")
        || p.name == "robocopy" && low().any(|a| matches!(a.trim_start_matches('/'), "mir" | "purge" | "move" | "mov"))
        || p.name == "cipher" && low().any(|a| a.starts_with("/w"))
        || matches!(p.name.as_str(), "clear-disk" | "format-volume" | "remove-partition" | "format")
        || p.name == "vssadmin" && low().any(|a| a == "delete" || a == "resize")
        || p.name == "wbadmin" && low().any(|a| a == "delete")
        || p.name == "wsl" && low().any(|a| a == "--unregister")
        || p.name == "docker" && low().any(|a| matches!(a.as_str(), "prune" | "rm" | "rmi"))
        || p.name == "wmic" && low().any(|a| a == "delete")
        || p.name == "fsutil" && low().any(|a| a == "setzerodata")
        || mac::deletes(p)
}

/// 고친 것을 되돌릴 수 없게 버리는 것.
pub fn drops(p: &Prog) -> bool {
    let a = git(p);
    let r = plain(&a);
    let flag = |t: &[&str]| a.iter().any(|x| t.contains(&x.as_str()));
    match r.first() {
        Some(&"reset") => flag(&["--hard", "--merge", "--keep"]),
        Some(&"checkout") | Some(&"restore") => flag(&[".", "--", "-f", "--force"]) || r.len() > 1 && r[0] == "restore",
        Some(&"stash") => matches!(r.get(1), Some(&"drop") | Some(&"clear")),
        Some(&"branch") => flag(&["-D", "-d", "--delete"]),
        Some(&"rm") => !flag(&["--cached"]),
        Some(&"worktree") => r.get(1) == Some(&"remove"),
        Some(&"reflog") => matches!(r.get(1), Some(&"expire") | Some(&"delete")),
        Some(&"filter-branch") | Some(&"filter-repo") => true,
        Some(&"switch") => flag(&["-f", "--force", "--discard-changes"]),
        _ => p.name == "rsync" && p.args.iter().any(|x| x.starts_with("--delete") || x == "--remove-source-files"),
    }
}

/// 바깥에 닿는 프로그램이 들어 있는 명령인가.
pub fn goes_out(call: &super::Call) -> bool {
    let read = super::classify::shell_of(call.tool, call.input).and_then(|sh| scan(sh, call.input["command"].as_str().unwrap_or("")));
    read.is_some_and(|r| [progs::WEB, progs::SEND, progs::LOOKUPS].into_iter().any(|l| named(&r, l)))
}

/// 이름을 그대로 적은 파일을 보여 주기만 하는 명령인가. 읽는 것이라도 바깥에 닿거나 다른 것을 부르거나 파일에 적을 수 있으면 아니다.
/// 무엇이 될지 셈해 봐야 아는 글자가 있으면 읽지 않고 거절한다.
pub fn sits_still(call: &super::Call) -> bool {
    const LOOKS: progs::Names = progs::Names(&[
        "cat head tail ls dir type wc pwd cd echo printf grep egrep fgrep rg findstr uniq cut tr nl column stat basename dirname realpath where which",
        "get-content get-childitem get-item get-location set-location test-path resolve-path split-path join-path select-string select-object",
        "sort-object group-object measure-object format-table format-list format-wide out-string out-host out-null write-output write-host",
    ]);
    let Some(sh) = super::classify::shell_of(call.tool, call.input) else { return true };
    let text = call.input["command"].as_str().unwrap_or("");
    let plain = sh != Shell::Cmd && !text.contains(['$', '%', '+', '(', '{', '<', '>', ';', '&', '`']);
    // 두 빗금은 다른 컴퓨터의 나눔 폴더일 수 있다
    let near = !["//", "\\\\", "\\/", "/\\"].iter().any(|t| text.contains(t));
    let bare = |p: &Prog| p.head.eq_ignore_ascii_case(&p.name) && has(LOOKS, &p.name) && progs::reads(p);
    plain && near && scan(sh, text).is_some_and(|r| r.progs.iter().all(bare) && r.writes.is_empty() && r.code.is_empty() && !r.shifty)
}

/// 비밀 이름을 볼 낱말. 찾을 글(grep 의 첫 인자)과 그냥 찍는 글(echo)은 뺀다.
fn path_words(res: &Scan) -> Vec<String> {
    let takes = res.takes.iter().map(|t| t.path.clone());
    res.writes.iter().map(|w| w.path.clone()).chain(takes).chain(res.progs.iter().flat_map(|p| words_of(p, res))).collect()
}

/// 이 프로그램이 열어 볼 수 있는 낱말들.
pub fn words_of(p: &Prog, res: &Scan) -> Vec<String> {
    if matches!(p.name.as_str(), "echo" | "printf" | "write-output" | "write-host") {
        return vec![];
    }
    let (mut rest, mut skip) = (vec![], false);
    for (k, a) in p.args.iter().enumerate() {
        if skip {
            skip = false;
        } else if matches!(a.as_str(), "--exclude" | "--exclude-dir" | "--exclude-from" | "-Exclude" | "-exclude" | "-Pattern" | "-pattern")
            || progs::passes_over(p, k)
        {
            skip = true;
        } else if !a.starts_with("--exclude") {
            rest.push(a.clone());
        }
    }
    if has(progs::FINDERS, &p.name) {
        // rg --files 는 찾을 글 없이 이름만 찍는다. 그 이름을 다른 명령이 받아 열면 첫 값도 여는 길이다
        let hands = p.args.iter().any(|a| a == "--files") && (any(res, |q| q.name == "xargs") || p.handed && look::taken(res));
        if let Some(k) = progs::sought(p, &rest).filter(|_| !hands) {
            rest.remove(k);
        }
        rest.retain(|a| !progs::left_out(p, a));
    }
    let mut out: Vec<String> = rest.iter().flat_map(|a| a.split(JOIN)).map(str::to_string).collect();
    if matches!(p.name.as_str(), "[read]" | "[file]") {
        // 적는 쪽은 적을 글도 낱말로 온다. 길로 적은 것만 본다
        out.extend(res.words.iter().filter(|w| p.name == "[read]" || w.contains(['/', '\\'])).cloned());
    }
    out
}

/// 이 프로그램이 다룰 낱말. .NET 부르기는 인자가 따로 적히지 않아 글에 나온 낱말을 모두 본다.
pub fn args_of<'a>(p: &'a Prog, res: &'a Scan) -> impl Iterator<Item = &'a String> {
    let net = p.name == "[read]";
    let list = if net { &res.words } else { &p.args };
    list.iter().filter(move |a| !net || !a.contains(['(', '{', '[']) && !(a.starts_with('$') && !a.contains(['/', '\\'])))
}

/// 관리자 권한, 서비스, 레지스트리, 전원처럼 PC 를 바꾸는 프로그램. 대상이 분명한 가벼운 것은 tweak 로 기억할 수 있다.
fn admin(d: &Desk, l: &Line) -> Option<Found> {
    let res = l.res;
    let up = any(res, |p| {
        let low: Vec<String> = p.args.iter().map(|a| a.to_lowercase()).collect();
        p.name == "start-process" && low.iter().any(|a| a == "runas")
            || p.name == "wsl"
                && low.iter().any(|a| matches!(a.as_str(), "--shutdown" | "--terminate" | "-t" | "--install" | "--import" | "--set-default" | "--update"))
            || p.name == "ipconfig" && !progs::reads(p)
            || matches!(p.name.as_str(), "winget" | "choco" | "scoop") && low.iter().any(|a| a == "uninstall" || a == "remove")
            || p.name == "msiexec" && low.iter().any(|a| a.starts_with("/x") || a.starts_with("/uninstall"))
            || p.name == "git" && plain(&git(p)).first() == Some(&"config") && low.iter().any(|a| a == "--global" || a == "--system") && !progs::reads(p)
    });
    let simple = |p: &Prog| p.name == "chmod" && touch::chmod_simple(&p.args);
    // 끄는 것은 life::cuts 가 무엇을 끄는지 이미 보았다. 가까이 볼 때는 파일도 함께 다룬다고 해서 다시 묻지 않는다
    let near = d.close.is_some();
    let seen = |p: &Prog| near && matches!(p.name.as_str(), "kill" | "pkill" | "killall" | "taskkill" | "tskill" | "stop-process");
    let hard =
        any(res, |p| !seen(p) && (has(progs::SYSTEM, &p.name) || has(progs::DELETE, &p.name) && !near || mac::changes(p)) && !simple(p) && !progs::reads(p));
    if !(up || hard && !l.ro) {
        return None;
    }
    // 레지스트리 자리는 tweak 가 스스로 가린다. 그 밖의 파일까지 건드리면 이름표를 붙이지 않는다
    let files = l.touch.paths.iter().any(|p| !REGISTRY.is_match(&p.show));
    let sigs = if up || !near && (l.touch.unknown || files) || touches_system(d, res) { None } else { super::tweak::sigs(d.g, res, near) };
    Some(match sigs {
        Some(s) => Found::tagged(Kind::Tweak, s),
        None => Found::bare(Kind::System),
    })
}

/// 속을 알 수 없는 것과 새로 까는 것.
fn inward(l: &Line, near: bool) -> Option<Found> {
    let res = l.res;
    if any(res, |p| p.name == "[send]") {
        return Some(Found::bare(Kind::Send));
    }
    if any(res, |p| {
        git_twisted(p)
            || progs::odd_reader(p)
            || progs::runs_input(p, res.fed)
            || matches!(p.name.as_str(), "certutil" | "msbuild" | "cmstp" | "ieexec" | "msdt" | "vim" | "vi" | "ex" | "ed" | "emacs" | "nvim" | "gdb")
                && !progs::reads(p)
    }) || mac::unclear(res)
    {
        return Some(Found::bare(Kind::Unclear)); // 다른 프로그램을 불러 돌리거나, 받아서 돌리는 데 쓰이는 것
    }
    if (named(res, progs::SHELLS) || named(res, progs::HOSTS)) && (res.fed || SHELL_FED.is_match(l.text))
        || SHELL_FED.is_match(l.text) && !PIPE_RUN.is_match(l.text)
    {
        return Some(Found::bare(Kind::Unclear));
    }
    if coded(res) && MAIL_CODE.is_match(l.text) || any(res, |p| p.name == "send-mailmessage" || mac::mails(p)) {
        return Some(Found::bare(Kind::Outbox));
    }
    if coded(res) && PRESS_CODE.is_match(l.text)
        || any(res, |p| p.name == "cliclick" || p.name == "osascript") && PRESS_SCRIPT.is_match(l.text)
        || any(res, |p| p.name == "nircmd")
    {
        return Some(Found::bare(Kind::Press));
    }
    if coded(res) && RUN_CODE.is_match(l.text) {
        return Some(Found::bare(Kind::Unclear));
    }
    if coded(res) && SEND_CODE.is_match(l.text) && !own_urls(l.text) && !(near && trial::code(res, l.text)) {
        return Some(Found::bare(Kind::Send));
    }
    let installs = any(res, |p| {
        let r = plain(&p.args);
        const VERBS: &[&str] = &["install", "add", "i", "upgrade", "tap", "import", "ci", "sync", "reinstall", "bucket"];
        let first = r.first().map(|s| s.to_lowercase()).unwrap_or_default();
        has(progs::SETUP, &p.name)
            || mac::installs(p)
            || has(progs::INSTALLERS, &p.name)
                && (VERBS.contains(&first.as_str())
                    || matches!(first.as_str(), "tool" | "workload" | "global" | "pip" | "new") && r.get(1).is_some_and(|s| VERBS.contains(s)))
            || p.name == "go" && first == "get"
            || p.name == "code" && p.args.iter().any(|a| a.starts_with("--install-extension"))
            || p.name == "python" && sub(p) == "python -m pip" && r.contains(&"install")
    });
    (installs || PIPE_RUN.is_match(l.text)).then(|| Found::tagged(Kind::Install, super::memory::install_sigs(l.text).unwrap_or_default()))
}

/// 새 앱 만들기 도구로 바깥에 내놓거나 기기에 설치하는가.
pub(super) fn puts_out(p: &Prog, near: bool) -> bool {
    let words: Vec<&str> = [p.head.as_str()].into_iter().chain(plain(&p.args)).collect();
    let verb = words.iter().position(|w| w.ends_with("newapp.sh")).and_then(|i| words.get(i + 1));
    verb.is_some_and(|v| match *v {
        "publish" | "unpublish" | "testflight" | "install" => true,
        "repo" => !near,
        v => v.starts_with(['$', '`']),
    })
}

/// 정확히 일치하는 도움말 호출만 조회로 다룬다. 옵션 일부가 help인 설치·전송은 계속 묻는다.
pub(super) fn apple_help(p: &Prog) -> bool {
    match p.head.as_str() {
        "xcrun" | "/usr/bin/xcrun" => matches!(
            p.args.iter().map(String::as_str).collect::<Vec<_>>().as_slice(),
            ["altool" | "notarytool" | "devicectl", "--help"]
                | ["devicectl", "help"]
                | ["devicectl", "help", "manage"]
                | ["devicectl", "help", "manage", "pair"]
                | ["devicectl", "help", "device", "info", "details"]
                | ["devicectl", "help", "device", "install", "app"]
        ),
        "altool" | "notarytool" => p.args == ["--help"],
        _ => false,
    }
}

/// 앱을 TestFlight·App Store 에 올리거나 실제 기기에 설치하는 프로그램인가.
pub(super) fn app_ship(p: &Prog) -> bool {
    if super::apple::target(p).is_some() {
        return true;
    }
    if apple_help(p) {
        return false;
    }
    let args = plain(&p.args);
    let has = |w: &str| p.args.iter().any(|a| a == w);
    match p.name.as_str() {
        "altool" | "fastlane" | "notarytool" | "ios-deploy" => true,
        "xcrun" => args.contains(&"altool") || args.contains(&"notarytool") || args.contains(&"devicectl") && args.contains(&"install"),
        "xcodebuild" => has("-uploadToAppStore") || has("-exportArchive"),
        "cfgutil" => args.contains(&"install-app"),
        _ => false,
    }
}

/// 응용 프로그램 폴더(/Applications, ~/Applications)에 .app 묶음을 설치·교체하는가.
fn is_app_spot(g: &Ground, p: &super::place::Spot, has_app_arg: bool) -> bool {
    let home_dir = format!("{}/applications", g.home.key.to_lowercase());
    let home_apps = format!("{home_dir}/");
    let k = p.key.trim_end_matches('/').to_lowercase();
    let in_apps = k.starts_with("/applications/") || k.starts_with(&home_apps);
    let is_apps_dir = k == "/applications" || k == home_dir;
    in_apps && (k.ends_with(".app") || k.contains(".app/")) || is_apps_dir && has_app_arg
}

fn has_app_arg(res: &Scan) -> bool {
    res.progs.iter().flat_map(|p| &p.args).any(|a| {
        let low = a.trim_end_matches('/').to_lowercase();
        low.ends_with(".app") || low.contains(".app/")
    })
}

fn has_app_put(res: &Scan) -> bool {
    res.progs.iter().any(|p| matches!(p.name.as_str(), "cp" | "rsync" | "ditto" | "mv" | "install"))
}

fn installs_app(d: &Desk, l: &Line) -> bool {
    if l.ro || !has_app_put(l.res) {
        return false;
    }
    let app_arg = has_app_arg(l.res);
    let mut hit = l.touch.paths.iter().any(|p| is_app_spot(d.g, p, app_arg));
    if !hit {
        reach(d, l.res, |_, s| hit |= is_app_spot(d.g, s, app_arg));
    }
    hit
}

/// 명령이나 그 명령이 실행하는 스크립트가 실제 앱 배포·설치 동작을 하는가.
pub(super) fn is_app_deploy(g: &Ground, cwd: &Spot, res: &Scan, cmd: &str) -> bool {
    if res.progs.iter().any(|p| app_ship(p) || puts_out(p, true)) {
        return true;
    }
    if has_app_put(res) {
        let app_arg = has_app_arg(res);
        let touch = touches(g, res, cwd);
        if touch.paths.iter().any(|p| is_app_spot(g, p, app_arg)) {
            return true;
        }
        let mut walk = Walk::new(g, res, cwd);
        for p in &res.progs {
            walk.go(p);
            if matches!(p.name.as_str(), "cp" | "rsync" | "ditto" | "mv" | "install")
                && plain(&p.args).iter().filter_map(|a| walk.spots(a, p.deep)).flatten().any(|s| is_app_spot(g, &s, app_arg))
            {
                return true;
            }
        }
    }
    super::runs::opened(g, res, cwd, cmd).iter().any(|s| {
        let sub = super::runs::shell_of(&s.path, &s.body).and_then(|sh| scan(sh, &s.body));
        super::script::deploys_app(&s.body, sub.as_ref())
    })
}

/// 두면 곧바로 누구나 보는 폴더를 바꾸는가.
fn opens(d: &Desk, l: &Line) -> bool {
    let mut hit = l.touch.paths.iter().any(|p| d.g.opens(p));
    if !hit && !l.ro && !d.g.open.is_empty() {
        reach(d, l.res, |_, s| hit |= d.g.opens(s));
    }
    hit
}

/// 바깥으로 나가는 것, 화면, 웹.
fn outward(d: &Desk, l: &Line) -> Option<Found> {
    let res = l.res;
    if opens(d, l) || any(res, |p| puts_out(p, d.close.is_some()) || app_ship(p)) || installs_app(d, l) {
        return Some(Found::bare(Kind::Send));
    }
    // 바깥 길(프록시)과 설정 파일의 자리를 환경 변수로 바꾸면 적힌 주소만으로는 알 수 없다
    static DETOUR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\b(?:https?|all)_proxy\b").unwrap());
    static SETUP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b(?:CURL_HOME|WGETRC|SYSTEM_WGETRC|XDG_CONFIG_HOME)\b").unwrap());
    let setup = named(res, progs::WEB) && SETUP.is_match(l.text);
    let hosts = hosts(res);
    let local = local(&hosts);
    let near = d.close.is_some();
    let detour = DETOUR.is_match(l.text);
    // 가까이 볼 때, 다른 사람에게 가지 않는 가벼운 시험은 보내는 것으로 치지 않는다
    let sends = web_sends(res) && !(near && !local && !detour && trial::web(res, l.text));
    if setup || sends && (detour || super::web::indirect(res) || local && !stays(res, true)) {
        return Some(Found::bare(Kind::Send));
    }
    // gh api 는 바꾸는 방법이나 보낼 칸을 적지 않으면 읽기다
    let asks = |p: &Prog| p.args.first().is_some_and(|a| a == "api") && !p.args.iter().any(|a| GH_PUTS.is_match(a));
    const GH: &[&str] =
        &["create", "merge", "comment", "close", "edit", "delete", "review", "upload", "reopen", "run", "fork", "sync", "set", "rename", "archive", "ready"];
    let dry = |p: &Prog| near && trial::dry(p);
    let out = any(res, |p| has(progs::SEND, &p.name) && !dry(p))
        || any(res, |p| is_git(p, "push") && !dry(p) || is_git(p, "send-email") || is_git(p, "remote") && git(p).iter().any(|a| a == "add" || a == "set-url"))
        || any(res, |p| p.name == "rsync" && !dry(p) && p.args.iter().any(|x| REMOTE.is_match(x)))
        || any(res, |p| {
            p.name == "gh" && !progs::reads(p) && !asks(p) && (p.args.iter().any(|a| GH.contains(&a.as_str())) || p.args.first().is_some_and(|a| a == "api"))
        })
        || any(res, |p| {
            matches!(p.name.as_str(), "npm" | "pnpm" | "yarn" | "cargo" | "docker" | "dotnet" | "nuget" | "gem")
                && !dry(p)
                && p.args.iter().any(|a| a == "publish" || a == "push")
        })
        || sends && !local && !stays(res, false);
    if out {
        return Some(match super::memory::send_sigs(res, &hosts) {
            Some(s) => Found::tagged(Kind::Send, s),
            None => Found::bare(Kind::Send),
        });
    }
    // 주소나 찾을 이름에 다른 명령의 결과를 끼워 넣으면 내용이 바깥으로 나갈 수 있다
    let stuffed = |p: &Prog| p.args.iter().any(|a| carries(a, res));
    if any(res, |p| has(progs::WEB, &p.name) && !local && stuffed(p) || has(progs::LOOKUPS, &p.name) && stuffed(p) || opens_page(p).is_some() && stuffed(p)) {
        return Some(Found::bare(Kind::Send));
    }
    let shows = |p: &Prog| has(progs::APPS, &p.name) || mac::on_screen(p);
    if any(res, shows) && !l.ro {
        let sigs: Option<Vec<String>> = res.progs.iter().filter(|p| shows(p) && !progs::reads(p)).map(app_sig).collect();
        return Some(Found::tagged(Kind::Apps, sigs.unwrap_or_default()));
    }
    let shop_only = !l.touch.unknown && l.touch.paths.iter().all(|p| d.g.in_shop(p));
    if web_only(res) && !sends && shop_only {
        if local {
            return Some(Found::tagged(Kind::ReadOut, vec![READ_CMDS.into()]));
        }
        return Some(Found::tagged(Kind::Web, hosts.iter().map(|h| format!("명령:웹 읽기 {h}")).collect()));
    }
    (sends && local && web_only(res)).then(|| Found::tagged(Kind::Command, vec![format!("명령:{} 안의 서버({})에 보내기", pc!("내 PC"), hosts.join(", "))]))
}

/// 여기까지 왔으면 읽기, 파일 고치기, 프로그램 돌리기 가운데 하나다.
fn filing(d: &Desk, l: &Line) -> Found {
    let (g, res) = (d.g, l.res);
    if l.ro {
        let far = shares(res);
        return if !far.is_empty() {
            Found::tagged(Kind::ReadOut, far) // 다른 컴퓨터에 붙으면 윈도우 계정 정보도 건너가므로 곳마다 따로 묻는다
        } else if reads_inside(d, res) {
            Found::bare(Kind::ReadWork)
        } else {
            Found::tagged(Kind::ReadOut, vec![READ_CMDS.into()])
        };
    }
    if l.touch.unknown {
        return Found::bare(Kind::WriteOut); // 어디에 쓰는지 모르면 기억하지 않고 묻는다
    }
    let runs: Vec<String> =
        parts(res).into_iter().filter(|x| !has(progs::FILERS, x.split(' ').next().unwrap_or("")) && !has(progs::WEB, x)).map(|x| format!("명령:{x}")).collect();
    if l.touch.paths.is_empty() {
        // 이름만 바꿔 다른 것을 돌릴 수 있는 환경이면 기억하지 않는다
        return if res.shifty || res.progs.iter().any(|p| p.name == ".") { Found::bare(Kind::Command) } else { Found::tagged(Kind::Command, runs) };
    }
    let place = if l.touch.paths.iter().all(|p| g.in_shop(p)) {
        Kind::WriteShop
    } else if l.touch.paths.iter().all(|p| g.in_work(p)) {
        Kind::WriteWork
    } else {
        Kind::WriteOut
    };
    let mut sigs: Vec<String> = l.touch.paths.iter().map(|p| g.sig(p)).collect();
    if l.touch.pure && runs.is_empty() {
        return Found::tagged(place, sigs);
    }
    // 파일도 쓰고 다른 프로그램도 돌린다: 둘 가운데 더 조심스러운 쪽 설정을 따른다
    let kind = if (d.mode)(place) > (d.mode)(Kind::Command) { place } else { Kind::Command };
    sigs.extend(runs);
    Found::tagged(kind, sigs)
}

/// 실제로 무언가를 하는 프로그램들의 이름(읽기만 하는 것과 cd 같은 것은 뺀다).
pub fn parts(res: &Scan) -> Vec<String> {
    let mut out: Vec<String> = res
        .progs
        .iter()
        .filter(|p| !has(progs::QUIET, &p.name) && !(has(progs::WRAPPERS, &p.name) && !has(progs::ROOT, &p.name)) && !progs::reads(p))
        .map(sub)
        .collect();
    out.sort();
    out.dedup();
    out
}

/// 읽는 자리가 모두 작업 폴더 안인가. 환경 변수나 다른 프로그램의 속을 보는 것은 바깥 읽기로 친다.
fn reads_inside(d: &Desk, res: &Scan) -> bool {
    let mut walk = Walk::new(d.g, res, d.cwd);
    res.progs.iter().all(|p| {
        walk.go(p);
        if walk.here().is_none_or(|c| !d.g.in_work(c))
            || has(progs::PEEK, &p.name) && !(p.name == "env" && !p.args.is_empty())
            || p.name == "set" && p.args.is_empty()
        {
            return false;
        }
        if matches!(p.name.as_str(), "echo" | "printf" | "write-output" | "write-host" | "tr" | "seq" | "date" | "test" | "[") {
            return true;
        }
        args_of(p, res).flat_map(|a| a.split(JOIN)).all(|a| {
            // -C/다른/폴더, --file=/다른/것 처럼 표시에 붙은 길
            let a = if a.starts_with('-') { a.find(['/', '\\', '~']).map_or("", |k| &a[k..]) } else { a };
            let switch = a.starts_with('/') && !a[1..].contains('/') && a.len() < 12 && !std::path::Path::new(a).exists();
            a.is_empty() || switch || walk.spots(a, p.deep).is_some_and(|v| v.iter().all(|s| d.g.in_work(s)))
        })
    })
}
