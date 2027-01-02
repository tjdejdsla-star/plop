//! 두 동작이 같은 것인가. 도구, 입력, 도는 폴더, 그 명령이 여는 파일들의 내용이 모두 같을 때만 같다.
//! git 으로 내보내는 것은 나갈 커밋과 가는 곳까지 견준다.
use super::split;
use crate::permissions::{glob, keeps_diary, real, shell_of, Shell};
use crate::prelude::*;
use crate::site::git::git;
use crate::threads::text::rx;
use crate::{conf, toolkit};
use std::collections::{BTreeMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::{Duration, Instant};

const MOST: usize = 1500;
/// 견주는 데 쓰는 시간. 넘으면 다 보지 못한 것으로 친다
const LONG: Duration = Duration::from_secs(8);
/// 이보다 큰 파일은 크기와 고친 때로 견준다
const HUGE: u64 = 64 << 20;
/// 이보다 큰 글은 부르는 파일을 찾으러 읽지 않는다
const READ: u64 = 512 << 10;
const DEEP: u8 = 4;
const NAME: usize = 400;
/// 확장자를 빼고 부르는 파일
const SHORT: [&str; 4] = ["js", "mjs", "ts", "py"];
const CODE: [&str; 19] =
    ["py", "sh", "bash", "zsh", "js", "mjs", "cjs", "ts", "rb", "pl", "applescript", "scpt", "swift", "command", "ps1", "psm1", "bat", "cmd", "vbs"];
const SHELLS: [&str; 7] = ["sh", "bash", "zsh", "command", "ps1", "bat", "cmd"];

rx!(TOKEN, r#"[^\s'"`|;&<>()\[\]{},=@]+"#);
rx!(MODULE, r"\s-m\s+([\w.]+)");
rx!(BUILD, r"(?:^|[\s;&|/])(?:npm|npx|pnpm|yarn|bun|make|fastlane)(?:\s|$)");
rx!(GLUED, r"^-[A-Za-z].");
rx!(HOME, r"(?i)^(?:\$(?:HOME\b|\{HOME\}|env:USERPROFILE\b)|%USERPROFILE%)");
rx!(HERE, r"^\$(?:PWD\b|\{PWD\})([/\\])");
rx!(BESIDE, r"\$(?:\w+|\{\w+\})[/\\]([\w./\\-]+)");
rx!(IMPORT, r"(?m)^\s*(?:from|import)\s+([\w.]+)");
rx!(DOTTED, r"\w\.\w+$");
rx!(SHELL, r"^#!.*\b(?:ba|z|da|k)?sh\b");
rx!(GIT, r"(?:^|[\s;&|/\\])(?:git|gh)(?:\.exe)?\s");
rx!(CD, r#"^\s*cd [^\s'"$`*?;&|<>()]+\s*$"#);
rx!(
    PUSH,
    r"^\s*git(?: -C [\w./~-]+)? push(?: (?:-u|--set-upstream|-f|--force|--force-with-lease|-q|--quiet))* [\w./][\w./-]*((?: \+?[\w./][\w./-]*(?::[\w./-]+)?)+)(?: 2>&1)?\s*$"
);
/// 올라가는 곳을 바꾸는 git 설정
const AIMS: &str = r"^(push\.|remote\.pushdefault$|remote\..*\.(push|mirror)$|branch\..*\.(remote|pushremote|merge)$)";

/// 하려는 동작 하나와 그때 있던 폴더.
pub struct Act<'a> {
    pub tool: &'a str,
    pub input: &'a Value,
    cwd: PathBuf,
    shell: Option<Shell>,
}

fn at(p: &Path) -> PathBuf {
    real(&p.to_string_lossy()).into()
}

fn known(w: &str) -> String {
    HERE.replace(&HOME.replace(w, "~"), ".$1").into_owned()
}

fn digest(p: &Path) -> String {
    let Ok(m) = p.metadata() else { return "?".into() };
    if m.len() > HUGE {
        let when = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).unwrap_or_default();
        return format!("{}/{}", m.len(), when.as_nanos());
    }
    std::fs::read(p).map_or("?".into(), |b| sha256_hex(&b))
}

/// plop 이 켜져 있는 동안 스스로 늘 고쳐 적는 제 기록. 내용을 견주면 허락한 바로 그 명령도 다시 막히므로,
/// 보기만 하는 명령에서는 이름만 견준다. 거기에는 AI 가 쓴 글도 있어서, 그 글을 돌리는 명령은 내용이 바뀌면 다른 명령이다.
fn diary(p: &Path) -> bool {
    p.file_name().is_some_and(|n| ["plop.db", "plop.db-wal", "plop.db-shm"].iter().any(|k| n == *k)) && p.parent() == Some(&*at(&conf::data()))
}

fn code(p: &Path, body: &str) -> bool {
    CODE.contains(&ext(p).as_str()) || body.starts_with("#!") || p.file_name().is_some_and(|n| ["Makefile", "package.json", "Fastfile"].iter().any(|k| n == *k))
}

/// 그 이름들이 가리키는, 있는 파일들. stars 면 별표도 푼다.
fn found(words: &HashSet<String>, dirs: &[PathBuf], short: bool, stars: bool) -> Vec<PathBuf> {
    let (mut out, mut wide) = (vec![], vec![]);
    for w in words.iter().map(|w| known(w)).filter(|w| w.len() <= NAME && !w.contains('$')) {
        for dir in dirs {
            let p = dir.join(conf::expand(&w));
            let names = std::iter::once(p.clone()).chain(SHORT.iter().filter(|_| short).map(|e| PathBuf::from(format!("{}.{e}", p.display()))));
            out.extend(names.into_iter().find(|p| p.is_file()).map(|p| at(&p)));
            if stars && w.contains(['*', '?', '[']) {
                wide.extend(glob::glob(&p, MOST + 1).into_iter().filter(|p| p.is_file()).map(|p| at(&p)));
            }
        }
    }
    // 다 적힌 이름을 먼저 본다
    out.extend(wide);
    out
}

/// 그 코드가 부르거나 읽는 것으로 보이는 이름들.
fn named(p: &Path, body: &str) -> HashSet<String> {
    let beside = BESIDE.captures_iter(body).map(|c| c[1].to_string());
    let modules = IMPORT.captures_iter(body).filter(|_| ext(p) == "py").map(|c| c[1].replace('.', "/") + ".py");
    let all = TOKEN.find_iter(body).map(|m| m.as_str().to_string()).chain(beside).chain(modules);
    all.filter(|w| w.contains(['/', '\\']) || DOTTED.is_match(w)).collect()
}

impl<'a> Act<'a> {
    pub fn new(tool: &'a str, input: &'a Value, cwd: &str) -> Act<'a> {
        let cwd = Path::new(cwd).join(conf::expand(st(&input["cwd"])));
        Act { tool, input, cwd: at(&cwd), shell: shell_of(tool, input) }
    }

    /// 껍질에 줄 명령. 명령이 아니면 None.
    pub fn line(&self) -> Option<(Shell, &str)> {
        Some((self.shell?, st(&self.input["command"])))
    }

    /// 명령이 도는 폴더들: 시작한 곳, cd 로 옮긴 곳, git -C 로 가리킨 곳.
    pub fn dirs(&self) -> Vec<PathBuf> {
        let mut out = vec![self.cwd.clone()];
        let Some((sh, cmd)) = self.line() else { return out };
        let words = split::words(cmd, sh, ";|&()").unwrap_or_else(|| cmd.split_whitespace().map(String::from).collect());
        let words: Vec<String> = words.into_iter().filter(|w| !w.eq_ignore_ascii_case("/d")).collect();
        let mut here = self.cwd.clone();
        for (w, to) in words.iter().zip(words.iter().skip(1)) {
            let moves = matches!(w.to_ascii_lowercase().as_str(), "cd" | "pushd" | "chdir" | "sl" | "set-location");
            if !moves && !["-C", "--prefix", "--cwd"].contains(&w.as_str()) {
                continue;
            }
            let p = at(&here.join(conf::expand(&known(to))));
            if moves {
                here = p.clone();
            }
            if !out.contains(&p) {
                out.push(p);
            }
        }
        out
    }

    /// 어느 폴더에서 돌려도 같은가. 지우거나 옮기는 명령 하나이고 가리키는 자리가 모두 전체 경로일 때만 그렇다고 본다.
    pub fn anywhere(&self) -> bool {
        const VERBS: [&str; 5] = ["rm", "rmdir", "unlink", "mv", "cp"];
        let one = self.line().filter(|(sh, cmd)| *sh == Shell::Bash && !cmd.trim().contains('\n'));
        let Some(words) = one.and_then(|(sh, cmd)| split::words(cmd, sh, ";|&()<>`$")) else { return false };
        let full = |w: &String| w.starts_with("~/") || Path::new(w).is_absolute();
        let mut names = words.iter().skip(1).filter(|w| !w.starts_with('-')).peekable();
        words.first().is_some_and(|w| VERBS.contains(&w.as_str())) && names.peek().is_some() && names.all(full)
    }

    /// 따옴표 안에 빈칸이나 기호가 든 이름. -T파일, --data=@파일, file=@파일;type=… 처럼 붙여 쓴 것도.
    fn quoted(&self) -> Vec<String> {
        let Some(words) = self.line().and_then(|(sh, cmd)| split::words(cmd, sh, "")) else { return vec![] };
        let parts = |w: String| {
            let w = w.split(";type=").next().unwrap_or("").to_string();
            let tails: Vec<String> = w.char_indices().filter(|(_, c)| "=@<".contains(*c)).map(|(i, _)| w[i + 1..].into()).collect();
            let glued = GLUED.is_match(&w).then(|| w[2..].to_string());
            std::iter::once(w).chain(tails).chain(glued)
        };
        words.into_iter().flat_map(parts).collect()
    }

    /// 명령에 그대로 적힌 파일 자리 가운데 무엇인지 알 수 없는 것이 있는가. 작은따옴표 안과 주소는 뺀다.
    pub fn hidden(&self) -> bool {
        static LAID: LazyLock<fancy_regex::Regex> = LazyLock::new(|| fancy_regex::Regex::new(r#"(?ms)<<-?\s*(['"])(\w+)\1.*?^\s*\2$"#).unwrap());
        rx!(SAID, r"'[^']*'");
        rx!(CMD, r"%[^%\s]+%");
        let Some((sh, cmd)) = self.line() else { return false };
        let bare = if sh == Shell::Cmd { cmd.to_string() } else { SAID.replace_all(&LAID.replace_all(cmd, ""), "''").into_owned() };
        let own = json!({"command": bare});
        let words = Act { tool: self.tool, input: &own, cwd: PathBuf::new(), shell: self.shell }.quoted();
        let veiled = |w: &str| if sh == Shell::Cmd { CMD.is_match(w) } else { w.contains(['$', '`']) };
        words.iter().map(|w| known(w)).any(|w| veiled(&w) && w.contains(['/', '.', '\\']) && !w.contains("://") && !w.contains(' '))
    }

    fn words(&self) -> HashSet<String> {
        let Some((_, cmd)) = self.line() else {
            let mut all = vec![];
            strings(self.input, &mut all);
            let parts = all.iter().flat_map(|s| TOKEN.find_iter(s).map(|m| m.as_str().to_string()).chain([s.clone()]));
            return parts.filter(|w| w.starts_with("~/") || Path::new(w).is_absolute()).collect();
        };
        let mut out: HashSet<String> = TOKEN.find_iter(cmd).map(|m| m.as_str().to_string()).chain(self.quoted()).collect();
        // 빈칸이 있는 설치 파일 뒤에 </dev/null 을 붙여도 파일 내용까지 비교한다.
        if let Some(local) = crate::permissions::local_mac_install(self.tool, self.input) {
            out.insert(local.script);
        }
        for m in MODULE.captures_iter(cmd).map(|c| c[1].replace('.', "/")) {
            out.extend([".py", "/__init__.py", "/__main__.py"].map(|x| format!("{m}{x}")));
        }
        if BUILD.is_match(cmd) {
            out.extend(["package.json", "Makefile", "fastlane/Fastfile"].map(String::from));
        }
        out
    }

    /// 이 동작이 여는 파일들과 그 내용. 스크립트가 부르는 스크립트까지 따라간다. 폴더째 가리킨 것은 속까지 보지 않는다.
    fn files(&self) -> BTreeMap<String, String> {
        let (dirs, end) = (self.dirs(), Instant::now() + LONG);
        let looks = self.line().is_some_and(|(sh, cmd)| keeps_diary(sh, cmd));
        let mut got = BTreeMap::new();
        let mut todo: VecDeque<(PathBuf, u8)> = found(&self.words(), &dirs, false, true).into_iter().map(|p| (p, 0)).collect();
        while let Some((p, deep)) = todo.pop_front() {
            let name = p.to_string_lossy().into_owned();
            if got.contains_key(&name) {
                continue;
            }
            if got.len() >= MOST || Instant::now() > end {
                got.insert("다 보지 못함".into(), token(16)); // 비교하지 못한 파일이 있으면 어느 허락과도 같지 않다
                break;
            }
            if looks && diary(&p) {
                got.insert(name, "plop 기록".into());
                continue;
            }
            got.insert(name, digest(&p));
            // plop 이 준 도구는 그 파일만 견준다
            if deep >= DEEP || p.metadata().is_ok_and(|m| m.len() > READ) || toolkit::ours(&p) {
                continue;
            }
            let body = std::fs::read(&p).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
            if !code(&p, &body) {
                continue;
            }
            let near: Vec<PathBuf> = p.parent().map(Path::to_path_buf).into_iter().chain(dirs.iter().cloned()).collect();
            // 셸이 아닌 코드의 별표는 이름이 아니라 글이다
            let stars = SHELLS.contains(&ext(&p).as_str()) || SHELL.is_match(&body);
            todo.extend(found(&named(&p, &body), &near, true, stars).into_iter().map(|p| (p, deep + 1)));
        }
        got
    }

    /// 설명, 대기 시간과 백그라운드 실행 여부는 명령과 권한을 바꾸지 않는다.
    pub fn mark(&self) -> String {
        // 보고서에는 시작 폴더가 없고 이어 하는 동안 작업 자리가 다시 생길 수 있다.
        match crate::permissions::local_mac_install(self.tool, self.input) {
            Some(local) => Act { cwd: at(&local.dirs[0]), ..*self }.fingerprint(true),
            None => self.fingerprint(false),
        }
    }

    pub(super) fn fingerprint(&self, placed: bool) -> String {
        let mut input = if self.shell.is_some() { crate::permissions::again::shell_input(self.input, placed) } else { self.input.clone() };
        input.sort_all_objects();
        sha256_hex(json!([self.tool, input, self.dirs(), self.files()]).to_string().as_bytes())
    }

    /// 설치 키가 없던 판은 승인할 때 저장한 두 저장소의 기록을 그대로 대조한다.
    /// 원본 하나만 기록한 더 오래된 승인은 가져올 커밋 전체가 명시돼야 한다.
    pub(super) fn matches_old_install(&self, grant: &super::Leave, old: bool) -> bool {
        let Some(local) = crate::permissions::local_mac_install(self.tool, self.input) else { return false };
        let Some(saved_heads) = grant.heads.as_object() else { return false };
        if let Some(saved) = &grant.install {
            return super::install::key(self.tool, self.input, "").as_ref() == Some(saved);
        }
        if !old {
            return saved_heads.len() == 2 && grant.heads == self.git_heads(Vec::from(local.dirs.map(|dir| at(&dir))), &[]);
        }
        local.rev.len() == 40
            && local.rev.bytes().all(|b| b.is_ascii_hexdigit())
            && saved_heads.len() == 1
            && grant.heads == self.git_heads(vec![at(&local.dirs[0])], &[])
    }

    /// git 으로 내보내는 동작이면 지금 나갈 것과 가는 곳. 허락한 뒤에 커밋이 더 붙으면 다른 동작이다.
    /// own 은 plop 이 이 일에 연 가지들. 원본에 다 들어갔으면 이어 할 때 plop 이 옮기므로 보지 않는다.
    pub fn heads(&self, own: &[String]) -> Value {
        if !self.line().is_some_and(|(_, c)| GIT.is_match(c)) {
            return json!({});
        }
        if let Some(local) = crate::permissions::local_mac_install(self.tool, self.input) {
            return json!(super::install::revisions(&local.dirs, local.rev));
        }
        self.git_heads(self.dirs(), own)
    }

    pub(super) fn git_heads(&self, dirs: Vec<PathBuf>, own: &[String]) -> Value {
        let mut out = json!({});
        let Some((_, cmd)) = self.line() else { return out };
        let names = pushed(cmd);
        for dir in dirs.into_iter().filter(|d| d.is_dir()) {
            let g = git(&dir).at_home();
            let text = |args: &[&str]| g.text(args).unwrap_or_default();
            let tips: Option<Vec<String>> = names.as_ref().and_then(|l| l.iter().map(|n| g.word(&["rev-parse", "--verify", "--quiet", n])).collect());
            // 무엇이 나가는지 다 알 수 없으면 가지와 꼬리표 모두
            let tips = tips.unwrap_or_else(|| {
                let done = |r: &str| {
                    let (name, tip) = r.split_once(' ').unwrap_or((r, ""));
                    own.iter().any(|b| name.strip_prefix("refs/heads/") == Some(b)) && g.ok(&["merge-base", "--is-ancestor", tip, "HEAD"])
                };
                let all = text(&["for-each-ref", "--format=%(refname) %(objectname)", "refs/heads", "refs/tags"]);
                all.lines().filter(|r| !done(r)).map(String::from).collect()
            });
            let all = json!([text(&["rev-parse", "HEAD"]), text(&["remote", "-v"]), text(&["config", "--get-regexp", AIMS]), tips]);
            // 주소에 열쇠가 든 저장소도 있어 그대로 적지 않는다
            out[dir.to_string_lossy().as_ref()] = json!(sha256_hex(all.to_string().as_bytes()));
        }
        out
    }
}

/// git push 가 내보내는 것들의 이름. cd 와 다 적힌 push 만 있을 때만 안다.
fn pushed(cmd: &str) -> Option<Vec<String>> {
    let mut out = vec![];
    for part in cmd.split("&&").filter(|p| !CD.is_match(p)) {
        let names = PUSH.captures(part)?;
        out.extend(names[1].split_whitespace().map(|w| w.trim_start_matches('+').split(':').next().unwrap_or("").to_string()));
    }
    (!out.is_empty()).then_some(out)
}

fn strings(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::String(s) => out.push(s.clone()),
        Value::Array(l) => l.iter().for_each(|v| strings(v, out)),
        Value::Object(m) => m.values().for_each(|v| strings(v, out)),
        _ => {}
    }
}
