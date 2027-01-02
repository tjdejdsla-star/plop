//! 프로그램 하나가 묻는 것. 말할 것이 없거나 읽기만 하면 None.
use super::*;
use crate::permissions::card::{passing, victims};
use crate::permissions::labels::{remote, schedule};
use crate::permissions::shell::progs::{self as names, params, plain};
use crate::permissions::shell::{Prog, Scan};
use crate::permissions::web;
use sends::SENT;

const BACK: &str = "되돌리기 어려워요.";
/// 제가 만든 임시 파일을 치우는 것은 물음으로 삼을 일이 아니다
pub const PASSING: u8 = 5;
const LOST: &str = "저장하지 않은 것은 사라질 수 있어요.";

macro_rules! rx {
    ($($name:ident = $re:expr;)*) => { $(static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new($re).unwrap());)* };
}
rx! {
    DEPLOY = r"(?i)^(?:deploy|publish|release)(?:[:-]\w+)?$";
    CHANGE = r"(?i)^(?:apply|destroy|replace|delete|patch|scale|rm|rb|mv|terminate)";
    SCRIPT = r"(?i)\.(?:py|js|mjs|ts|sh|ps1|bat|cmd|rb|pl|php|vbs|applescript|scpt)$";
    TELLS = r#"(?i)application\s+(?:id\s+)?\\?["']([^"'\\]{2,40})"#;
}

/// 배포하는 프로그램이 올리는 곳.
fn site(name: &str) -> Option<&'static str> {
    Some(match name {
        "vercel" | "vc" => "Vercel",
        "netlify" | "netlify-cli" => "Netlify",
        "firebase" => "Firebase",
        "wrangler" => "Cloudflare",
        "fly" | "flyctl" => "Fly.io",
        "sls" | "serverless" => "서버",
        "gcloud" => "Google Cloud",
        "supabase" => "Supabase",
        "heroku" => "Heroku",
        _ => return None,
    })
}

/// on 은 줄 전체와 그 안에서 이 프로그램이 몇 번째인지. 이어 받아 보내는 것을 알아볼 때 쓴다.
pub fn ask(at: &Scene<'_>, on: (&Scan, usize), p: &Prog, here: &str) -> Option<Plain> {
    // npx vercel deploy 는 vercel deploy 와 같다
    if let Some(inner) = inside(p) {
        return ask(at, on, &inner, here);
    }
    if let Some(op) = operations::operation(p) {
        return Some(op.ask());
    }
    match p.name.as_str() {
        "git" => git::ask(at, p, here),
        "gh" => git::gh(at, p, here),
        _ => machine(at, p).or_else(|| away(p)).or_else(|| net(on, p)).or_else(|| settings(p)).or_else(|| files(at, p)).or_else(|| runs(p)),
    }
}

/// 다른 프로그램을 받아 돌리는 것의 안쪽.
fn inside(p: &Prog) -> Option<Prog> {
    if !matches!(p.name.as_str(), "npx" | "pnpm" | "bunx" | "yarn" | "bun") {
        return None;
    }
    let at = p.args.iter().position(|a| !a.starts_with('-') && !matches!(a.as_str(), "dlx" | "exec" | "x"))?;
    let name = p.args[at].split('@').next().filter(|n| site(n).is_some() || *n == "clasp")?;
    Some(Prog { name: name.into(), args: p.args[at + 1..].to_vec(), head: name.into(), deep: p.deep, handed: p.handed })
}

/// 컴퓨터 전체에 닿는 것: 관리자, 전원, 디스크, 프로그램 끄기.
fn machine(at: &Scene<'_>, p: &Prog) -> Option<Plain> {
    let args = plain(&p.args);
    Some(match p.name.as_str() {
        "sudo" | "gsudo" | "doas" | "runas" => Plain::cmd(100, "관리자 권한으로 실행해도 될까요?", pc!("PC 전체에 영향을 줄 수 있어요.")),
        "shutdown" | "reboot" | "halt" | "stop-computer" | "restart-computer" | "logoff" => Plain::cmd(100, pc!("PC를 끄거나 다시 켜도 될까요?"), LOST),
        "diskutil" if args.first().is_some_and(|a| a.to_lowercase().starts_with("erase") || a.to_lowercase().starts_with("partition")) => disk(),
        "format" | "diskpart" | "clear-disk" | "format-volume" | "mkfs" | "newfs" => disk(),
        "kill" | "pkill" | "killall" | "taskkill" | "tskill" | "stop-process" | "[kill]" => {
            Plain::cmd(70, "프로그램을 꺼도 될까요?", rows(&[("끌 프로그램", &list(&victims(at.g, p, false)))], LOST))
        }
        _ => return None,
    })
}

fn disk() -> Plain {
    Plain::cmd(100, "디스크를 지워도 될까요?", "안에 있는 것이 모두 사라져요.")
}

pub(super) fn deploys(p: &Prog) -> bool {
    matches!(p.name.as_str(), "make" | "gmake" | "npm" | "pnpm" | "yarn" | "bun")
        && plain(&p.args).iter().any(|a| DEPLOY.is_match(a) && (*a != "publish" || matches!(p.name.as_str(), "make" | "gmake")))
}

/// 이 컴퓨터 밖으로 나가는 것: 배포, 공개, 다른 컴퓨터.
fn away(p: &Prog) -> Option<Plain> {
    let (n, args) = (p.name.as_str(), plain(&p.args));
    let sub = args.first().copied().unwrap_or("");
    let any = |f: &dyn Fn(&str) -> bool| args.iter().any(|a| f(a));
    let out = |rank, text: &str, line: String| Some(Plain::cmd(rank, text, line).out());
    if let Some((to, run)) = remote(p) {
        let question = if run { "다른 컴퓨터에서 명령을 실행해도 될까요?" } else { "다른 컴퓨터에 접속해도 될까요?" };
        return out(80, question, rows(&[("접속할 컴퓨터", &head(&host(to), 100))], ""));
    }
    if let Some(place) = site(n) {
        return deploy(p, place, sub);
    }
    let store = match n {
        "npm" | "pnpm" | "yarn" | "bun" => "npm",
        "cargo" => "crates.io",
        "twine" => "PyPI",
        "dotnet" | "nuget" => "NuGet",
        _ => "",
    };
    match n {
        "clasp" if matches!(sub, "deploy" | "redeploy" | "undeploy" | "version") || sub.ends_with("-deployment") || sub == "create-version" => {
            out(90, "Apps Script에 올려도 될까요?", rows(&[("받는 곳", "Google Apps Script")], "올리면 사용자에게 바로 반영돼요."))
        }
        "clasp" if sub == "push" => out(90, "Apps Script에 올려도 될까요?", rows(&[("받는 곳", "Google Apps Script")], "Google에 있는 코드가 바뀌어요.")),
        _ if !store.is_empty()
            && (any(&|a| a == "publish") && store != "NuGet" || n == "twine" && sub == "upload" || store == "NuGet" && any(&|a| a == "push")) =>
        {
            out(92, "누구나 받을 수 있게 공개해도 될까요?", rows(&[("받는 곳", store)], "누구나 볼 수 있고, 올린 버전은 지우기 어려워요."))
        }
        _ if deploys(p) => out(90, "인터넷에 새 버전을 올려도 될까요?", rows(&[("받는 곳", UNSEEN)], "이 프로젝트에 정해 둔 배포 명령을 실행해요.")),
        "docker" if args.iter().take(3).any(|a| *a == "push") => {
            out(90, "프로그램 실행 환경을 올려도 될까요?", rows(&[("보내는 내용", &head(args.last().copied().unwrap_or(""), 60))], SENT))
        }
        "terraform" | "tofu" | "kubectl" | "aws" | "az" if any(&|a| CHANGE.is_match(a)) => out(92, "운영 중인 서비스를 바꿔도 될까요?", BACK.into()),
        "scp" | "pscp" | "rsync" | "sftp" | "psftp" => sends::transfer(p).map(|(_, card)| card),
        _ => apple(p, &args),
    }
}

/// 배포하는 프로그램. 보기만 하는 하위 명령은 None.
fn deploy(p: &Prog, place: &str, sub: &str) -> Option<Plain> {
    let vercel = matches!(p.name.as_str(), "vercel" | "vc");
    const LOOKS: &[&str] = &["build", "dev", "pull", "inspect", "logs", "ls", "list", "whoami", "help", "link", "open", "env"];
    if vercel && LOOKS.contains(&sub) || !vercel && !p.args.iter().any(|a| a == "deploy" || a == "publish") {
        return None;
    }
    let live = p.args.iter().any(|a| a == "--prod" || a == "--production") || !(vercel || p.name.starts_with("netlify"));
    let seen = if live { "사용자에게 바로 공개돼요." } else { "주소를 아는 사람만 보는 미리보기예요." };
    Some(Plain::cmd(90, "인터넷에 새 버전을 올려도 될까요?", rows(&[("받는 곳", place), ("보내는 내용", "이 폴더에서 만든 새 버전")], seen)).out())
}

/// 애플로 보내거나 기기에 설치하는 것.
fn apple(p: &Prog, args: &[&str]) -> Option<Plain> {
    if crate::permissions::command::apple_help(p) {
        return None;
    }
    let has = |w: &str| p.args.iter().any(|a| a == w);
    let store = || Plain::cmd(90, "App Store Connect에 앱을 올려도 될까요?", "결과물을 먼저 확인해 주세요. 빌드 전송 후 심사 제출과 공개는 따로 해요.").out();
    let phone = || Plain::cmd(90, "아이폰에 앱을 설치해도 될까요?", "결과물을 먼저 확인한 뒤 설치해 주세요. 연결된 기기에 새 버전이 설치돼요.").out();
    match p.name.as_str() {
        "xcrun" | "altool" if crate::permissions::apple::lists_apps(p) => {
            Some(Plain::cmd(90, "애플에 등록된 앱을 조회할까요?", "App Store Connect에서 등록 정보만 확인해요. 앱을 올리지는 않아요.").out())
        }
        "altool" | "fastlane" => Some(store()),
        "sh" | "bash" | "zsh" if matches!(args, [file, "testflight", ..] if file.rsplit('/').next() == Some("newapp.sh")) => Some(store()),
        "newapp.sh" if args.first() == Some(&"testflight") => Some(store()),
        "ios-deploy" => Some(phone()),
        "xcrun" if args.contains(&"altool") => Some(store()),
        "xcrun" if args.contains(&"devicectl") && args.contains(&"install") => Some(phone()),
        "xcodebuild" if has("-uploadToAppStore") => Some(store()),
        "xcodebuild" if has("-exportArchive") => {
            Some(Plain::cmd(90, "앱 파일을 만들어도 될까요?", "결과물을 먼저 확인해 주세요. 설정에 따라 앱 파일을 만들거나 애플에 보내요.").out())
        }
        "notarytool" => Some(notarize()),
        "xcrun" if args.contains(&"notarytool") => Some(notarize()),
        _ => None,
    }
}

fn notarize() -> Plain {
    Plain::cmd(88, "Apple에 앱 검사를 요청해도 될까요?", rows(&[("받는 곳", "Apple"), ("보내는 내용", "앱 파일")], "Apple이 앱에 문제가 없는지 검사해요."))
        .out()
}

/// 인터넷 주소를 읽거나 그리로 보내는 것.
fn net((res, k): (&Scan, usize), p: &Prog) -> Option<Plain> {
    if !names::has(names::WEB, &p.name) {
        return None;
    }
    let to = web::place(p);
    if web::sends(res, k, p) {
        if web::local(&[to.clone()]) {
            return None; // 이 컴퓨터 안에서 오가는 것
        }
        let line = rows(&[("받는 곳", &or(to, UNSEEN)), ("보내는 내용", &sends::what(res, k, p))], SENT);
        return Some(Plain::cmd(85, "인터넷으로 내용을 보내도 될까요?", line).out());
    }
    if let Some(file) = operations::download(p) {
        return Some(Plain::cmd(32, "파일을 받아도 될까요?", rows(&[("사이트", &to), ("파일", &file)], "")));
    }
    Some(Plain::cmd(10, "웹 페이지를 읽어도 될까요?", rows(&[("사이트", &to)], "보내는 내용은 없어요.")))
}

/// 저절로 켜지는 것, 설정 값, 비밀번호, 권한.
fn settings(p: &Prog) -> Option<Plain> {
    if let Some(job) = schedule(p) {
        let rank = if !job.warning.is_empty() {
            95
        } else if names::reads(p) {
            10
        } else {
            70
        };
        return Some(Plain::cmd(rank, job.question, rows(&[("대상", &head(job.target, 100))], job.warning)));
    }
    if names::reads(p) {
        return None;
    }
    let args = plain(&p.args);
    let sub = args.first().copied().unwrap_or("").to_lowercase();
    let last = args.last().copied().unwrap_or("");
    Some(match p.name.as_str() {
        "launchctl" => {
            let what = if args.len() > 1 { name(last).replace(".plist", "") } else { String::new() };
            let text = match sub.as_str() {
                "unload" | "bootout" | "disable" | "remove" | "stop" => "자동으로 실행되는 프로그램을 꺼도 될까요?",
                "kickstart" | "start" => "자동으로 실행되는 프로그램을 다시 시작해도 될까요?",
                _ => pc!("PC를 켤 때 자동으로 실행되게 해도 될까요?"),
            };
            Plain::cmd(70, text, rows(&[("프로그램", &head(&what, 60))], ""))
        }
        "stop-service" => Plain::cmd(70, "자동으로 실행되는 프로그램을 꺼도 될까요?", rows(&[("프로그램", &head(last, 60))], "")),
        "remove-service" => Plain::cmd(85, "등록된 서비스를 지워도 될까요?", rows(&[("대상", &head(last, 60))], BACK)),
        "new-service" => Plain::cmd(70, "서비스를 등록해도 될까요?", ""),
        "defaults"
        | "networksetup"
        | "pmset"
        | "systemsetup"
        | "reg"
        | "setx"
        | "powercfg"
        | "netsh"
        | "set-itemproperty"
        | "new-itemproperty"
        | "remove-itemproperty" => Plain::cmd(70, pc!("PC 설정을 바꿔도 될까요?"), pc!("PC의 화면이나 동작 방식이 달라질 수 있어요.")),
        "security" | "cmdkey" | "vaultcmd" => {
            let writes = ["add", "delete", "set", "import", "/add", "/delete"].iter().any(|w| sub.starts_with(w));
            if writes {
                Plain::cmd(86, pc!("PC에 저장된 비밀번호를 바꿔도 될까요?"), KEPT_CHANGES)
            } else {
                Plain::cmd(86, pc!("PC에 저장된 비밀번호를 읽어도 될까요?"), KEPT_SEEN)
            }
        }
        "tccutil" => {
            Plain::cmd(70, "앱 권한을 초기화해도 될까요?", rows(&[("앱", if args.len() > 2 { last } else { "" })], "앱을 다음에 쓸 때 권한을 다시 물어요."))
        }
        "chmod" | "chown" | "chflags" | "icacls" | "takeown" | "cacls" | "set-acl" => {
            Plain::cmd(65, "파일 권한을 바꿔도 될까요?", rows(&[("파일", &if last.is_empty() { String::new() } else { name(last) })], ""))
        }
        _ => return None,
    })
}
#[cfg(target_os = "macos")]
const KEPT_CHANGES: &str = "키체인에 저장된 값이 바뀌어요.";
#[cfg(target_os = "macos")]
const KEPT_SEEN: &str = "키체인에 저장된 값이 AI에게 보일 수 있어요.";
#[cfg(not(target_os = "macos"))]
const KEPT_CHANGES: &str = "자격 증명 관리자의 값이 바뀌어요.";
#[cfg(not(target_os = "macos"))]
const KEPT_SEEN: &str = "자격 증명 관리자의 값이 AI에게 보일 수 있어요.";

/// 파일을 지우고 옮기는 것, 프로그램 깔기.
fn files(at: &Scene<'_>, p: &Prog) -> Option<Plain> {
    let (n, put) = (p.name.as_str(), params(&p.args));
    let args: Vec<&str> = plain(&p.args).into_iter().filter(|a| !(a.starts_with('/') && a.len() < 5)).collect();
    if names::has(names::DELETE, n) {
        let own = put.get(&["path", "literalpath"]).filter(|v| !v.is_empty());
        let gone: Vec<&str> = own.iter().map(String::as_str).chain(args.iter().copied()).flat_map(|a| a.split(super::super::shell::JOIN)).collect();
        if !gone.is_empty() && gone.iter().all(|f| passing(f)) {
            return Some(Plain::cmd(PASSING, "임시 파일을 지워도 될까요?", "이 명령이 방금 만든 파일이에요."));
        }
        let gone: Vec<String> = gone.into_iter().map(name).collect();
        let gone: Vec<String> = gone.iter().enumerate().filter(|(i, g)| !gone[..*i].contains(g)).map(|(_, g)| g.clone()).collect();
        return Some(Plain::cmd(95, "파일을 지워도 될까요?", rows(&[("지울 항목", &list(&gone))], "지운 것은 되돌릴 수 없어요.")));
    }
    let sub = args.first().copied().unwrap_or("");
    let installs = names::has(names::INSTALLERS, n) && matches!(sub, "install" | "add" | "i" | "upgrade" | "update" | "reinstall" | "tap" | "get" | "sync");
    if installs || names::has(names::SETUP, n) && !matches!(n, "npx" | "bunx" | "uvx") {
        let what: Vec<String> = args.iter().skip(installs as usize).filter(|a| !a.starts_with(['/', '.'])).map(|a| a.to_string()).collect();
        return Some(if what.is_empty() {
            Plain::cmd(60, "필요한 프로그램을 설치해도 될까요?", "이 프로젝트에 필요한 프로그램들이에요.")
        } else {
            Plain::cmd(60, "프로그램을 설치해도 될까요?", rows(&[("설치할 프로그램", &list(&what))], "나중에 지울 수 있어요."))
        });
    }
    let named = |k: &[&str]| put.get(k).filter(|v| !v.is_empty());
    let mut from: Vec<String> = match named(&["path", "literalpath"]) {
        Some(v) => vec![v],
        None if n.contains('-') => put.pos.clone(),
        None => args.iter().map(|a| a.to_string()).collect(),
    };
    let to = named(&["destination"]).or_else(|| (from.len() > 1).then(|| from.pop()).flatten()).unwrap_or_default();
    let (text, there) = match n {
        "mv" | "move" | "move-item" | "ren" | "rename" | "rename-item" => ("파일을 옮겨도 될까요?", "옮길 곳"),
        "cp" | "ditto" | "rsync" | "copy" | "xcopy" | "robocopy" | "copy-item" => ("파일을 복사해도 될까요?", "복사할 곳"),
        _ => return None,
    };
    let from: Vec<String> = from.iter().map(|f| name(f)).collect();
    (!from.is_empty() && !to.is_empty()).then(|| Plain::cmd(42, text, rows(&[("파일", &list(&from)), (there, &short(at.g, &to))], "")))
}

/// 앱과 스크립트, 시험과 빌드.
fn runs(p: &Prog) -> Option<Plain> {
    let (n, args) = (p.name.as_str(), plain(&p.args));
    let sub = args.first().copied().unwrap_or("");
    match n {
        "osascript" => {
            let all = p.args.join(" ");
            let mut apps: Vec<String> = vec![];
            for m in TELLS.captures_iter(&all).map(|m| m[1].to_string()).filter(|a| a != "System Events") {
                if !apps.contains(&m) {
                    apps.push(m);
                }
            }
            return Some(Plain::cmd(50, pc!("PC 앱을 조작해도 될까요?"), or(rows(&[("앱", &list(&apps))], ""), "앱을 조작하는 코드를 실행해요.")));
        }
        "open" | "start-process" | "explorer" | "invoke-item" | "start" => {
            let app = p.args.iter().position(|a| a == "-a" || a == "-b").and_then(|i| p.args.get(i + 1).cloned());
            let what = app.unwrap_or_else(|| if sub.is_empty() { String::new() } else { name(sub) });
            return Some(Plain::cmd(45, pc!("PC에서 열어도 될까요?"), rows(&[("대상", &head(&what, 60))], "")));
        }
        _ => {}
    }
    if names::reads(p) {
        return None;
    }
    if names::has(names::CODERS, n) || names::has(names::SHELLS, n) || names::has(names::HOSTS, n) || SCRIPT.is_match(&p.head) {
        let file = std::iter::once(p.head.as_str()).chain(args.iter().copied()).find(|a| SCRIPT.is_match(a));
        return Some(match file {
            Some(f) => Plain::cmd(31, "코드를 실행해도 될까요?", rows(&[("파일", &name(f))], "")),
            None => Plain::cmd(25, "이 명령을 실행해도 될까요?", pc!("명령에 적힌 코드를 PC에서 한 번 실행해요.")),
        });
    }
    let builder =
        matches!(n, "npm" | "pnpm" | "yarn" | "bun" | "cargo" | "swift" | "go" | "make" | "uv" | "xcodebuild" | "pytest" | "npx" | "dotnet" | "msbuild");
    if !builder || sub.is_empty() && !matches!(n, "xcodebuild" | "make" | "pytest" | "msbuild") {
        return None;
    }
    let words = &args[..args.len().min(2)];
    Some(if n == "pytest" || words.iter().any(|a| a.starts_with("test")) || args.contains(&"test") {
        Plain::cmd(30, "테스트를 실행해도 될까요?", "이 프로젝트의 테스트예요.")
    } else if matches!(n, "xcodebuild" | "msbuild") || words.iter().any(|a| a.starts_with("build") || *a == "archive") {
        Plain::cmd(30, "코드로 앱을 만들어도 될까요?", pc!("PC가 잠깐 느려질 수 있어요."))
    } else {
        Plain::cmd(28, "프로그램을 실행해도 될까요?", pc!("PC에서 한 번 실행돼요."))
    })
}
