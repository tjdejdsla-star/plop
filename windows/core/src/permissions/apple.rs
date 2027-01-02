//! 앱 전송은 '설치'와 다르다. 실제로 실행할 프로그램과 동작만 본다.
use super::{
    classify::shell_of,
    command::apple_help,
    shell::{self, Prog},
};
use crate::ship::review::Destination;
use serde_json::Value;
use std::path::{Path, PathBuf};

pub(crate) struct LocalMacInstall<'a> {
    pub dirs: [PathBuf; 2],
    pub rev: &'a str,
    pub script: String,
}

/// 작업 시작 위치와 관계없이 원본과 가져올 사본이 모두 명시된 설치만 가려낸다.
/// 다른 명령이 섞이면 시작 폴더까지 비교하는 일반 확인 절차를 따른다.
pub(crate) fn local_mac_install<'a>(tool: &str, input: &'a Value) -> Option<LocalMacInstall<'a>> {
    let cmd = input["command"].as_str()?;
    if !cmd.contains("맥앱-설치.command") || shell_of(tool, input)? != shell::Shell::Bash {
        return None;
    }
    // 빈칸은 따옴표 안이나 역슬래시 뒤에서만 경로의 일부다. 변수와 명령 치환은 받지 않는다.
    const WORD: &str = r#"((?:[-\w./]|\\ |'[-\w./ ]*'|"[-\w./ ]*")+)"#;
    crate::threads::text::rx!(
        LOCAL,
        &format!(
            concat!(
                r"^ *cd +{WORD} *&& *git +pull +--ff-only +{WORD}(?: +(\w[\w./-]*))? *&& *",
                r"(?:env +)?(?:PLOP_OWNER=1 +)?(?:(?:/bin/)?(?:ba|z)?sh +)?{WORD}(?: +--now)?(?: *< */dev/null)? *$"
            ),
            WORD = WORD
        )
    );
    let found = LOCAL.captures(cmd)?;
    let literal = |i: usize| found[i].replace(['\'', '"', '\\'], "");
    let dir = |i| {
        let path = literal(i);
        (path.starts_with('/') && path.len() > 1 && crate::paths::plain(&path)).then(|| PathBuf::from(path))
    };
    let script = literal(4);
    if script.rsplit('/').next()? != "맥앱-설치.command" || script.starts_with('-') || !crate::paths::plain(&script) {
        return None;
    }
    Some(LocalMacInstall { dirs: [dir(1)?, dir(2)?], rev: found.get(3).map_or("", |m| m.as_str()), script })
}

/// 설치만 하는 명령인지 본다. 화면에 적힌 앱 이름이나 목적지로 허락을 판단하지 않는다.
pub(crate) fn installation(tool: &str, input: &Value) -> Option<&'static str> {
    let scan = shell::scan(shell_of(tool, input)?, input["command"].as_str()?)?;
    if scan.forked || scan.shifty || !scan.writes.is_empty() {
        return None;
    }
    let p = match scan.progs.as_slice() {
        [p] => p,
        [cd, p] if cd.name == "cd" => p,
        _ => return None,
    };
    if p.deep || p.handed {
        return None;
    }
    install_step(p)
}

/// 중복을 막을 때는 뒤에 결과 확인이나 앱 열기가 붙은 설치도 찾는다.
/// 이 값으로 묶음 전체를 단순 설치로 허락하거나 카드의 다른 동작을 가리지 않는다.
pub(crate) fn installation_in(tool: &str, input: &Value) -> Option<&'static str> {
    if local_mac_install(tool, input).is_some() {
        return Some("Mac 에 설치하기");
    }
    let scan = shell::scan(shell_of(tool, input)?, input["command"].as_str()?)?;
    scan.progs.iter().find_map(install_step)
}

fn install_step(p: &Prog) -> Option<&'static str> {
    if apple_help(p) {
        return None;
    }
    let has = |word: &str| p.args.iter().any(|a| a == word);
    match p.name.as_str() {
        "xcrun" if has("devicectl") && has("install") && has("app") => Some("아이폰에 설치하기"),
        "cfgutil" if has("install-app") => Some("아이폰에 설치하기"),
        "ios-deploy" if has("--bundle") || has("-b") => Some("아이폰에 설치하기"),
        "cp" | "ditto" | "mv" | "rsync" | "install" => {
            let dest = crate::conf::expand(p.args.last()?);
            let apps = dest.starts_with("/Applications") || dest.starts_with(crate::conf::home().join("Applications"));
            (apps && p.args.iter().any(|s| s.trim_end_matches('/').ends_with(".app"))).then_some("Mac 에 설치하기")
        }
        "bash" | "sh" | "zsh" => {
            let mut args = p.args.iter().skip_while(|s| s.starts_with('-'));
            (args.next()?.rsplit('/').next() == Some("newapp.sh") && args.next()? == "install").then_some("앱 설치하기")
        }
        "newapp.sh" if p.args.first()? == "install" => Some("앱 설치하기"),
        _ => None,
    }
}

pub(super) fn target(p: &Prog) -> Option<Destination> {
    use Destination::*;
    if apple_help(p) {
        return None;
    }
    let mut args = p.args.iter().map(String::as_str).collect::<Vec<_>>();
    let mut name = p.name.as_str();
    if matches!(name, "bash" | "sh" | "zsh") {
        let i = args.iter().position(|w| !w.starts_with('-'))?;
        if args[..i].iter().any(|w| w.contains('c')) {
            return None;
        }
        name = args[i].rsplit('/').next()?;
        args.drain(..=i);
    } else if name == "bundle" && args.starts_with(&["exec", "fastlane"]) {
        args.drain(..2);
        name = "fastlane";
    }
    let has = |s: &str| args.contains(&s);
    match name {
        "newapp.sh" if args.first() == Some(&"testflight") => Some(Flight),
        "xcodebuild" if has("-uploadToAppStore") => Some(Connect),
        "altool" | "xcrun" if (name == "altool" || has("altool")) && (has("--upload-app") || has("--upload-package")) => Some(Connect),
        "itmstransporter" | "xcrun"
            if (name == "itmstransporter" || has("iTMSTransporter")) && args.windows(2).any(|w| w[0] == "-m" && w[1].eq_ignore_ascii_case("upload")) =>
        {
            Some(Connect)
        }
        "fastlane" if has("deliver") || has("upload_to_app_store") => Some(Store),
        "fastlane" if has("upload_to_testflight") || (has("pilot") && has("upload")) => Some(Flight),
        "fastlane" if has("beta") || has("release") => Some(Connect),
        "asc" if args.starts_with(&["publish", "testflight"]) => Some(Flight),
        "asc" if args.starts_with(&["publish", "appstore"]) => Some(Store),
        "asc" if args.starts_with(&["builds", "upload"]) => Some(Connect),
        _ => None,
    }
}

/// 등록 여부를 확인하는 명령과 앱 전송을 같은 말로 묻지 않는다. 허용 여부는 원래 정책대로 판단한다.
pub(super) fn lists_apps(p: &Prog) -> bool {
    let mut words = p.args.iter().map(String::as_str);
    if !(p.name == "altool" || (p.name == "xcrun" && words.next() == Some("altool"))) || words.next() != Some("--list-apps") {
        return false;
    }
    !words.any(|w| w.starts_with("--upload") || w.starts_with("--submit") || w.starts_with("--create") || w.starts_with("--delete") || w == "--validate-app")
}

fn export_path(dir: &Path, p: &Prog) -> Option<PathBuf> {
    let mut paths = p.args.windows(2).filter(|a| a[0] == "-exportOptionsPlist");
    let value = &paths.next()?[1];
    if paths.next().is_some() || !shell::literal(value) || !crate::paths::plain(value) || !value.ends_with(".plist") {
        return None;
    }
    let file = crate::result::files::workspace_path(dir.join(value).to_str()?)?;
    (file.extension()? == "plist").then_some(file)
}

/// Xcode의 내보내기 한 명령으로 로컬 파일을 만들기도, 애플에 전송하기도 한다.
/// 도구가 지정한 작업 폴더 안의 작은 설정만 읽는다. 해석할 수 없으면 전송을 허락하지 않는다.
fn export(dir: &Path, p: &Prog) -> Option<bool> {
    use std::io::Read;
    const LIMIT: u64 = 64 * 1024;
    let path = export_path(dir, p)?;
    let meta = path.metadata().ok()?;
    if !meta.is_file() || meta.len() > LIMIT {
        return None;
    }
    let mut data = Vec::new();
    std::fs::File::open(path).ok()?.take(LIMIT + 1).read_to_end(&mut data).ok()?;
    if data.len() as u64 > LIMIT {
        return None;
    }
    match crate::os::media::export_destination(&data)?.as_str() {
        "upload" => Some(true),
        "export" => Some(false),
        _ => None,
    }
}

fn follows(p: &Prog, dir: &mut PathBuf) -> bool {
    let [next] = &p.args[..] else { return false };
    if p.deep || p.handed || next == "-" || !shell::literal(next) || !crate::paths::plain(next) {
        return false;
    }
    dir.push(next);
    true
}

fn logging(w: &shell::Write) -> bool {
    !w.deep
        && shell::literal(&w.path)
        && crate::paths::plain(&w.path)
        && w.path.ends_with(".log")
        && w.path.starts_with("build/")
        && !w.path.split('/').any(|part| part.starts_with('.'))
}

/// 여러 명령이 서로 다른 대상을 가리키면 하나로 잘못 단정하지 않는다.
pub(crate) fn apple_upload(tool: &str, input: &Value, cwd: &str) -> Option<Destination> {
    let cmd = input["command"].as_str()?;
    let sh = shell_of(tool, input)?;
    let scan = shell::scan(sh, cmd)?;
    let mut dir = PathBuf::from(cwd);
    let mut clear = !scan.forked && !scan.shifty && crate::paths::plain(cwd);
    let mut found = None;
    let mut other = false;
    let mut log_only = scan.writes.is_empty();
    for (i, p) in scan.progs.iter().enumerate() {
        if p.name == "cd" {
            clear &= follows(p, &mut dir);
            continue;
        }
        let xcode = p.name == "xcodebuild" || p.name == "xcrun" && p.args.first().is_some_and(|a| a == "xcodebuild");
        let direct = target(p);
        let dest = if direct.is_none() && xcode && p.args.iter().any(|a| a == "-exportArchive") {
            if let [w] = &scan.writes[..] {
                log_only = w.at == i && logging(w);
            }
            match (clear && !p.deep && !p.handed).then(|| export(&dir, p)).flatten() {
                Some(true) => Some(Destination::Connect),
                Some(false) => None,
                None => return Some(Destination::Unverified),
            }
        } else {
            direct
        };
        if let Some(d) = dest {
            other |= found.replace(d).is_some();
        } else {
            other = true;
        }
    }
    found.map(|d| if other || !log_only { Destination::Multiple } else { d })
}
