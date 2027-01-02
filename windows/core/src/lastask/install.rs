//! 같은 설치를 다시 묻지 않기 위한 비교다. 실행 허락은 여기서 판단하지 않는다.
use super::{leaves, split, Item, Leave, Sent};
use crate::permissions::{self, Shell};
use crate::prelude::*;
use crate::site::git::git;
use std::path::{Path, PathBuf};

impl Item {
    pub(super) fn install(&self) -> Option<String> {
        key(&self.tool, &self.input, &self.cwd)
    }
}

impl Sent {
    pub(super) fn seen(&self, fp: &str, install: Option<&String>) -> bool {
        // 같은 명령으로 새 판을 가져올 수도 있어 설치를 구분할 수 있을 때는 그 판까지 비교한다.
        install.map_or_else(|| self.fp.iter().any(|f| f == fp), |k| self.installs.contains(k))
    }

    pub(super) fn used(s: &Store, root: i64) -> Self {
        serde_json::from_value(s.get(&used_key(root))).unwrap_or_default()
    }

    /// 이번 차례의 허락과, 앞 차례에서 실제로 허락을 쓴 설치를 함께 대조한다.
    pub(super) fn with_used(mut self, s: &Store, root: i64) -> Self {
        let used = Self::used(s, root);
        self.fp.extend(used.fp);
        self.installs.extend(used.installs);
        self.to.extend(used.to);
        self
    }
}

pub(super) fn used_key(root: i64) -> String {
    format!("lastask_installs:{root}")
}

/// 남아 있는 허용은 원래 입력에만 쓴다. 달라진 입력의 값이나 명령을 답에 옮기지 않는다.
pub(crate) fn mismatch(s: &Store, j: &Row, tool: &str, input: &Value, cwd: &str) -> Option<String> {
    let pending = leaves(s, crate::site::rec::owner(j));
    if pending.is_empty() {
        return None;
    }
    explain(pending.values(), tool, input, key(tool, input, cwd).as_ref())
}

pub(super) fn explain<'a>(mut pending: impl Iterator<Item = &'a Leave>, tool: &str, input: &Value, install: Option<&String>) -> Option<String> {
    let grant = pending.find(|g| {
        let x = &g.x;
        g.until > now()
            && x.tool == tool
            && match &g.install {
                Some(k) => install == Some(k),
                None => install.is_none() && x.input["command"] == input["command"],
            }
    })?;
    let placed = permissions::local_mac_install(tool, input).is_some();
    let saved = permissions::again::shell_input(&grant.x.input, placed);
    let input = permissions::again::shell_input(input, placed);
    let why = if saved.get("dangerouslyDisableSandbox") != input.get("dangerouslyDisableSandbox") {
        "실행 환경의 격리 설정(dangerouslyDisableSandbox)이 달라요."
    } else if saved["command"] != input["command"] {
        "설치 명령의 표기가 달라요."
    } else if saved.get("cwd") != input.get("cwd") {
        "시작 폴더가 달라요."
    } else if saved != input {
        "실행 옵션이 달라요."
    } else {
        "시작 폴더나 설치 파일을 확인해 주세요."
    };
    Some(format!("{why} 아직 설치를 실행하지 않았어요. 이번 차례에 마지막 카드에서 허용한 명령과 설정 그대로 한 번 실행하세요."))
}

/// 버전 조회는 허용 기록을 잠그기 전에 마친다.
pub(super) fn usage(x: &Item) -> Option<(&'static str, Vec<String>)> {
    let to = permissions::installation_in(&x.tool, &x.input)?;
    if super::defer::destination(x).is_some() {
        return None;
    }
    let keys = local_keys(&x.tool, &x.input).unwrap_or_else(|| x.install().into_iter().collect());
    Some((to, keys))
}

/// 보고가 끝나도 설치 중복을 막을 값만 남긴다. 이 기록으로 허락을 다시 줄 수는 없다.
pub(super) fn remember(s: &Store, root: i64, fp: String, to: &str, keys: Vec<String>) -> bool {
    let mut used = Sent::used(s, root);
    if used.seen(&fp, keys.first()) {
        return false;
    }
    if keys.is_empty() {
        used.fp.push(fp);
    } else {
        used.installs.extend(keys);
    }
    if !used.to.iter().any(|v| v == to) {
        used.to.push(to.into());
    }
    s.set(&used_key(root), json!(used));
    true
}

fn commit(dir: &Path, name: &str) -> Option<String> {
    if !dir.is_dir() {
        return None;
    }
    git(dir).at_home().word(&["rev-parse", "--verify", "--quiet", &format!("{name}^{{commit}}")])
}

/// 승인 대조와 중복 확인에서 같은 두 버전을 쓴다. 가져올 가지를 생략했을 때만 사본의 HEAD를 본다.
pub(super) fn revisions(dirs: &[PathBuf; 2], rev: &str) -> [Option<String>; 2] {
    [commit(&dirs[0], "HEAD"), commit(&dirs[1], if rev.is_empty() { "HEAD" } else { rev })]
}

/// 설치할 가지 하나만 본다. 설치 자체가 원본을 가져온 판으로 옮겨도 같은 요청이다.
fn local_keys(tool: &str, input: &Value) -> Option<Vec<String>> {
    let local = permissions::local_mac_install(tool, input)?;
    let words = split::words(input["command"].as_str()?.trim(), Shell::Bash, "&<")?;
    let [original, source] = revisions(&local.dirs, local.rev);
    let fingerprint = |at: &Option<String>| sha256_hex(json!([words, at, source]).to_string().as_bytes());
    let mut keys = vec![fingerprint(&original)];
    if source.is_some() && original != source {
        keys.push(fingerprint(&source));
    }
    Some(keys)
}

fn path(dir: &Path, name: &str) -> Option<PathBuf> {
    if name.is_empty() || name.starts_with('-') || !crate::paths::plain(name) || name.starts_with('~') && !name.starts_with("~/") {
        return None;
    }
    let path = dir.join(conf::expand(name));
    path.has_root().then(|| path.components().collect())
}

/// 시스템 도구만 짧은 이름과 전체 경로를 같은 것으로 본다.
fn program(word: &str) -> &str {
    word.strip_prefix("/usr/bin/").or_else(|| word.strip_prefix("/bin/")).unwrap_or(word)
}

/// 줄 수만 바꾼 출력은 빼되 다른 파일을 읽거나 명령을 더 실행하면 묶지 않는다.
fn display(args: &[&str]) -> bool {
    let [cmd, rest @ ..] = args else { return false };
    if !matches!(program(cmd), "tail" | "head") {
        return false;
    }
    let count = match rest {
        [] => return true,
        ["-n", n] => Some(*n),
        [n] => n.strip_prefix("-n").or_else(|| n.strip_prefix('-')),
        _ => None,
    };
    count.is_some_and(|n| n.parse::<usize>().is_ok())
}

fn phone<'a>(name: &str, args: &[&'a str]) -> Option<(&'a str, &'a str)> {
    match (name, args) {
        ("xcrun", ["devicectl", "device", "install", "app", rest @ ..]) => match rest {
            ["--device" | "-d", id, app] | [app, "--device" | "-d", id] => Some((id, app)),
            [flag, app] => Some((flag.strip_prefix("--device=")?, app)),
            _ => None,
        },
        ("cfgutil", ["-e" | "--ecid", id, "install-app", app]) => Some((id, app)),
        ("ios-deploy", ["-i" | "--id", id, "-b" | "--bundle", app] | ["-b" | "--bundle", app, "-i" | "--id", id]) => Some((id, app)),
        ("cfgutil", ["install-app", app]) | ("ios-deploy", ["-b" | "--bundle", app]) => Some(("", app)),
        _ => None,
    }
}

fn target(dir: &Path, step: &[&str]) -> Option<Value> {
    let [cmd, args @ ..] = step else { return None };
    let name = program(cmd);
    let at = |raw: &str| path(dir, raw);
    // 완성한 앱을 직접 설치할 때도 같은 위치에 새 판이 생길 수 있다.
    let bundle = |raw: &str| {
        let app = at(raw)?;
        let revision = app.ancestors().find(|d| d.join(".git").exists()).and_then(|dir| commit(dir, "HEAD"));
        Some(match revision {
            Some(rev) => json!([app, rev]),
            None => json!(app),
        })
    };
    let args = if name == "xcrun" { args.strip_suffix(&["--quiet"]).unwrap_or(args) } else { args };
    if let Some((device, app)) = phone(name, args) {
        return Some(json!([name, device, bundle(app)?]));
    }
    match (name, args) {
        ("ditto" | "cp" | "mv" | "rsync" | "install", [flags @ .., src, dst]) if flags.iter().all(|w| w.starts_with('-')) => {
            // rsync 에서는 원본 끝의 빗금 하나로 복사하는 대상이 달라진다.
            Some(json!([name, flags, bundle(src)?, src.ends_with('/'), at(dst)?]))
        }
        ("bash" | "sh" | "zsh", [script, "install", app]) => Some(json!([name, at(script)?, bundle(app)?])),
        (_, ["install", app]) if cmd.rsplit('/').next() == Some("newapp.sh") => Some(json!([at(cmd)?, bundle(app)?])),
        _ => None,
    }
}

pub(super) fn key(tool: &str, input: &Value, cwd: &str) -> Option<String> {
    let sh = permissions::shell_of(tool, input)?;
    let cmd = input["command"].as_str()?.trim();
    if let Some(keys) = local_keys(tool, input) {
        return keys.into_iter().next();
    }
    if sh != Shell::Bash || cmd.contains(['\n', '\r', '$', '`', '*', '?', '[', '{', '!', '#', ';', '(', ')', '<']) {
        return None;
    }
    permissions::installation_in(tool, input)?;
    let words = split::words(cmd, sh, "|&>")?;
    let words: Vec<_> = words.iter().map(String::as_str).collect();
    let mut dir = Path::new(cwd).join(conf::expand(st(&input["cwd"])));
    let mut step = words.as_slice();
    if let ["cd", to, "&&", rest @ ..] = step {
        dir = path(&dir, to)?;
        step = rest;
    }
    let mut pipe = step.split(|w| matches!(*w, "|" | "|&"));
    let step = pipe.next()?;
    let step = step.strip_suffix(&["2", ">&", "1"]).unwrap_or(step);
    let step = step.strip_suffix(&[">", "/dev/null"]).unwrap_or(step);
    if !pipe.all(display) || step.iter().any(|s| s.contains(['|', '&', '>'])) {
        return None;
    }
    Some(sha256_hex(target(&dir, step)?.to_string().as_bytes()))
}

#[test]
fn an_older_card_with_two_spellings_only_grants_the_first_once() {
    use super::{defer, print::Act};
    let s = crate::store::memory_store();
    let id = s.add_job(crate::store::NewJob { title: "설치".into(), ..Default::default() });
    let job = s.job(id).unwrap();
    let cwd = "/Users/me";
    let item = |file: &str| {
        let input = json!({"command":format!("cd '/Users/me/My App' && xcrun devicectl device install app --device phone {file}")});
        let fp = Act::new("Bash", &input, cwd).mark();
        Item { fp, tool: "Bash".into(), input, cwd: cwd.into(), ..Default::default() }
    };
    let items = [item("'My App.app'"), item("'/Users/me/My App/My App.app' | tail -20")];
    defer::grant(&s, id, &items);
    let take = |i: usize| defer::take(&s, &job, "Bash", &items[i].input, cwd);
    assert!(!take(1));
    assert!(take(0));
    assert!(!take(0));
    assert!(super::leaves(&s, id).is_empty());
}
