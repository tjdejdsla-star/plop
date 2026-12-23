//! 프로그램 하나가 묻는 것. 말할 것이 없거나 읽기만 하면 None.
use super::*;
use crate::permissions::card::{line, victims};
use crate::permissions::shell::progs::{self as names, params, plain};
use crate::permissions::shell::Prog;
use regex::Regex;
use std::sync::LazyLock;

const BACK: &str = "되돌리기 어려워요.";
const LOST: &str = "저장하지 않은 것은 사라질 수 있어요.";

macro_rules! rx {
    ($($name:ident = $re:expr;)*) => { $(static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new($re).unwrap());)* };
}
rx! {
    DEPLOY = r"(?i)^(?:deploy|publish|release)(?:[:-]\w+)?$";
    CHANGE = r"(?i)^(?:apply|destroy|replace|delete|patch|scale|rm|rb|mv|terminate)";
    SITE = r"^[\w.-]+\.[a-z]{2,}(/|$)";
    AFAR = r"^[^/\\]{2,}:";
    SENDS = r"(?i)^(?:-d|--data.*|-F|--form.*|-T|--upload-file.*|--json.*|-body|-infile|--post-.*|--body-.*)$";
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

pub fn ask(at: &Scene<'_>, p: &Prog, here: &str) -> Option<Plain> {
    // npx vercel deploy 는 vercel deploy 와 같다
    if let Some(inner) = inside(p) {
        return ask(at, &inner, here);
    }
    match p.name.as_str() {
        "git" => git::ask(at, p, here),
        "gh" => git::gh(p),
        _ => machine(at, p).or_else(|| away(p)).or_else(|| web(p)).or_else(|| settings(at, p)).or_else(|| files(at, p)).or_else(|| runs(p)),
    }
}

/// 다른 프로그램을 받아 돌리는 것의 안쪽.
fn inside(p: &Prog) -> Option<Prog> {
    if !matches!(p.name.as_str(), "npx" | "pnpm" | "bunx" | "yarn" | "bun") {
        return None;
    }
    let at = p.args.iter().position(|a| !a.starts_with('-') && !matches!(a.as_str(), "dlx" | "exec" | "x"))?;
    let name = p.args[at].split('@').next().filter(|n| site(n).is_some() || *n == "clasp")?;
    Some(Prog { name: name.into(), args: p.args[at + 1..].to_vec(), head: name.into(), deep: p.deep })
}

/// 컴퓨터 전체에 닿는 것: 관리자, 전원, 디스크, 프로그램 끄기.
fn machine(at: &Scene<'_>, p: &Prog) -> Option<Plain> {
    let args = plain(&p.args);
    Some(match p.name.as_str() {
        "sudo" | "gsudo" | "runas" => {
            let what = args.iter().filter(|a| !a.starts_with('/')).take(3).copied().collect::<Vec<_>>().join(" ");
            Plain::cmd(100, "관리자 권한으로 실행해도 될까요?", join(&[dot(&head(&what, 60)), pc!("PC 전체에 영향을 줄 수 있어요.").into()]))
        }
        "shutdown" | "reboot" | "halt" | "stop-computer" | "restart-computer" | "logoff" => Plain::cmd(100, pc!("PC를 끄거나 다시 켜도 될까요?"), LOST),
        "diskutil" if args.first().is_some_and(|a| a.to_lowercase().starts_with("erase") || a.to_lowercase().starts_with("partition")) => disk(),
        "format" | "diskpart" | "clear-disk" | "format-volume" | "mkfs" | "newfs" => disk(),
        "kill" | "pkill" | "killall" | "taskkill" | "tskill" | "stop-process" | "[kill]" => {
            Plain::cmd(70, "프로그램을 꺼도 될까요?", join(&[dot(&list(&victims(at.g, p, false))), LOST.into()]))
        }
        _ => return None,
    })
}

fn disk() -> Plain {
    Plain::cmd(100, "디스크를 지워도 될까요?", "안에 있는 것이 모두 사라져요.")
}

/// 이 컴퓨터 밖으로 나가는 것: 배포, 공개, 다른 컴퓨터.
fn away(p: &Prog) -> Option<Plain> {
    let (n, args) = (p.name.as_str(), plain(&p.args));
    let sub = args.first().copied().unwrap_or("");
    let any = |f: &dyn Fn(&str) -> bool| args.iter().any(|a| f(a));
    let out = |rank, text: &str, line: String| Some(Plain::cmd(rank, text, line).out());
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
            out(90, "Apps Script에 올려도 될까요?", "올리면 쓰는 사람에게 바로 반영돼요.".into())
        }
        "clasp" if sub == "push" => out(90, "Apps Script에 올려도 될까요?", "Google에 있는 코드가 바뀌어요.".into()),
        _ if !store.is_empty()
            && (any(&|a| a == "publish") && store != "NuGet" || n == "twine" && sub == "upload" || store == "NuGet" && any(&|a| a == "push")) =>
        {
            out(92, "누구나 받을 수 있게 공개해도 될까요?", format!("{store}에 올라가요. 올린 판은 지우기 어려워요."))
        }
        "npm" | "pnpm" | "yarn" | "bun" | "make" if any(&|a| DEPLOY.is_match(a)) => {
            out(90, "인터넷에 새 판을 올려도 될까요?", "이 프로젝트의 올리기 명령을 돌려요.".into())
        }
        "docker" if args.iter().take(3).any(|a| *a == "push") => {
            out(90, "도커 이미지를 올려도 될까요?", join(&[dot(&head(args.last().copied().unwrap_or(""), 60)), BACK.into()]))
        }
        "terraform" | "tofu" | "kubectl" | "aws" | "az" if any(&|a| CHANGE.is_match(a)) => {
            let what = std::iter::once(n).chain(args.iter().take(2).copied()).collect::<Vec<_>>().join(" ");
            out(92, "운영 중인 서비스를 바꿔도 될까요?", join(&[dot(&head(&what, 60)), BACK.into()]))
        }
        "scp" | "pscp" | "rsync" | "sftp" | "psftp" => {
            let to = args.iter().find(|a| AFAR.is_match(a) || a.contains('@'))?;
            out(88, "다른 컴퓨터로 보내도 될까요?", format!("받는 곳: {}.", host(to.split(':').next().unwrap_or(to))))
        }
        "ssh" | "plink" => {
            let to = args.iter().find(|a| a.contains('@')).copied().unwrap_or(sub);
            Some(Plain::cmd(80, "다른 컴퓨터에서 명령을 실행해도 될까요?", format!("접속하는 곳: {}.", head(&host(to), 60))))
        }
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
    let seen = if live { "쓰는 사람에게 바로 보여요." } else { "주소를 아는 사람만 보는 미리보기예요." };
    Some(Plain::cmd(90, "인터넷에 새 판을 올려도 될까요?", format!("{place}에 올라가요. {seen}")).out())
}

/// 애플로 보내는 것.
fn apple(p: &Prog, args: &[&str]) -> Option<Plain> {
    let has = |w: &str| p.args.iter().any(|a| a == w);
    let store = || Plain::cmd(90, "App Store Connect에 앱을 올려도 될까요?", "올리면 TestFlight에서 받을 수 있어요.").out();
    match p.name.as_str() {
        "altool" | "fastlane" => Some(store()),
        "xcrun" if args.contains(&"altool") => Some(store()),
        "xcodebuild" if has("-uploadToAppStore") => Some(store()),
        "xcodebuild" if has("-exportArchive") => {
            Some(Plain::cmd(90, "앱 파일을 만들어도 될까요?", "설정에 따라 App Store Connect로 바로 올라갈 수 있어요.").out())
        }
        "notarytool" => Some(notarize()),
        "xcrun" if args.contains(&"notarytool") => Some(notarize()),
        _ => None,
    }
}

fn notarize() -> Plain {
    Plain::cmd(88, "Apple에 앱 확인을 맡겨도 될까요?", "앱 파일이 Apple로 가요.").out()
}

/// 인터넷 주소를 읽거나 그리로 보내는 것.
fn web(p: &Prog) -> Option<Plain> {
    if !names::has(names::WEB, &p.name) {
        return None;
    }
    let args = plain(&p.args);
    let to = args.iter().find(|a| a.contains("://") || SITE.is_match(a)).map(|u| host(u)).unwrap_or_default();
    let posts = args.iter().any(|a| matches!(a.to_uppercase().as_str(), "POST" | "PUT" | "PATCH" | "DELETE"));
    if posts || p.args.iter().any(|a| SENDS.is_match(a)) {
        if matches!(to.as_str(), "localhost" | "127.0.0.1" | "0.0.0.0" | "::1") {
            return None; // 이 컴퓨터 안에서 오가는 것
        }
        let place = if to.is_empty() { to } else { format!("받는 곳: {to}.") };
        return Some(Plain::cmd(85, "인터넷으로 내용을 보내도 될까요?", join(&[place, BACK.into()])).out());
    }
    Some(Plain::cmd(10, "인터넷에서 읽어 와도 될까요?", join(&[dot(&to), "나가는 것은 없어요.".into()])))
}

/// 저절로 켜지는 것, 설정 값, 비밀번호, 권한.
fn settings(at: &Scene<'_>, p: &Prog) -> Option<Plain> {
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
                "unload" | "bootout" | "disable" | "remove" | "stop" => "늘 켜 두는 프로그램을 꺼도 될까요?",
                "kickstart" | "start" => "늘 켜 두는 프로그램을 다시 켜도 될까요?",
                _ => pc!("PC가 켜질 때 저절로 켜지게 해도 될까요?"),
            };
            Plain::cmd(70, text, dot(&head(&what, 60)))
        }
        "stop-service" | "remove-service" | "unregister-scheduledtask" | "disable-scheduledtask" => {
            Plain::cmd(70, "늘 켜 두는 프로그램을 꺼도 될까요?", dot(&head(last, 60)))
        }
        "schtasks" | "register-scheduledtask" | "new-service" | "crontab" => Plain::cmd(70, pc!("PC가 켜질 때나 정해진 때에 저절로 돌게 해도 될까요?"), ""),
        "defaults" => Plain::cmd(70, pc!("PC 설정 값을 바꿔도 될까요?"), dot(&head(&args.iter().skip(1).take(2).copied().collect::<Vec<_>>().join(" "), 70))),
        "reg" | "setx" | "powercfg" | "netsh" | "set-itemproperty" | "new-itemproperty" | "remove-itemproperty" | "networksetup" | "pmset" | "systemsetup" => {
            Plain::cmd(70, pc!("PC 설정 값을 바꿔도 될까요?"), dot(&line(at.g, p).unwrap_or_default()))
        }
        "security" | "cmdkey" | "vaultcmd" => {
            let writes = ["add", "delete", "set", "import", "/add", "/delete"].iter().any(|w| sub.starts_with(w));
            if writes {
                Plain::cmd(86, pc!("PC에 저장된 비밀번호를 바꿔도 될까요?"), KEPT_CHANGES)
            } else {
                Plain::cmd(86, pc!("PC에 저장된 비밀번호를 꺼내도 될까요?"), KEPT_SEEN)
            }
        }
        "tccutil" => Plain::cmd(70, "앱에 준 허용을 지워도 될까요?", join(&[dot(if args.len() > 2 { last } else { "" }), "다음에 쓸 때 다시 물어요.".into()])),
        "chmod" | "chown" | "chflags" | "icacls" | "takeown" | "cacls" | "set-acl" => {
            Plain::cmd(65, "파일을 볼 수 있는 사람을 바꿔도 될까요?", dot(&if last.is_empty() { String::new() } else { name(last) }))
        }
        _ => return None,
    })
}
#[cfg(target_os = "macos")]
const KEPT_CHANGES: &str = "열쇠고리의 값이 바뀌어요.";
#[cfg(target_os = "macos")]
const KEPT_SEEN: &str = "열쇠고리의 값이 AI에게 보일 수 있어요.";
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
        let gone: Vec<String> = own.iter().map(String::as_str).chain(args.iter().copied()).flat_map(|a| a.split(super::super::shell::JOIN)).map(name).collect();
        let gone: Vec<String> = gone.iter().enumerate().filter(|(i, g)| !gone[..*i].contains(g)).map(|(_, g)| g.clone()).collect();
        return Some(Plain::cmd(95, "파일을 지워도 될까요?", join(&[dot(&list(&gone)), "지운 것은 되돌릴 수 없어요.".into()])));
    }
    let sub = args.first().copied().unwrap_or("");
    let installs = names::has(names::INSTALLERS, n) && matches!(sub, "install" | "add" | "i" | "upgrade" | "update" | "reinstall" | "tap" | "get" | "sync");
    if installs || names::has(names::SETUP, n) && !matches!(n, "npx" | "bunx" | "uvx") {
        let what: Vec<String> = args.iter().skip(installs as usize).filter(|a| !a.starts_with(['/', '.'])).map(|a| a.to_string()).collect();
        return Some(if what.is_empty() {
            Plain::cmd(60, "필요한 프로그램을 설치해도 될까요?", "이 프로젝트가 적어 둔 것들이에요.")
        } else {
            Plain::cmd(60, "프로그램을 설치해도 될까요?", format!("{}. 나중에 지울 수 있어요.", list(&what)))
        });
    }
    let named = |k: &[&str]| put.get(k).filter(|v| !v.is_empty());
    let mut from: Vec<String> = match named(&["path", "literalpath"]) {
        Some(v) => vec![v],
        None if n.contains('-') => put.pos.clone(),
        None => args.iter().map(|a| a.to_string()).collect(),
    };
    let to = named(&["destination"]).or_else(|| (from.len() > 1).then(|| from.pop()).flatten()).unwrap_or_default();
    let text = match n {
        "mv" | "move" | "move-item" | "ren" | "rename" | "rename-item" => "파일을 옮겨도 될까요?",
        "cp" | "ditto" | "rsync" | "copy" | "xcopy" | "robocopy" | "copy-item" => "파일을 복사해도 될까요?",
        _ => return None,
    };
    let from: Vec<String> = from.iter().map(|f| name(f)).collect();
    (!from.is_empty() && !to.is_empty()).then(|| Plain::cmd(42, text, format!("{} → {}", list(&from), short(at.g, &to))))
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
            return Some(Plain::cmd(50, pc!("PC 앱을 대신 다뤄도 될까요?"), or(dot(&list(&apps)), "앱을 조종하는 스크립트를 돌려요.")));
        }
        "open" | "start-process" | "explorer" | "invoke-item" | "start" => {
            let app = p.args.iter().position(|a| a == "-a" || a == "-b").and_then(|i| p.args.get(i + 1).cloned());
            let what = app.unwrap_or_else(|| if sub.is_empty() { String::new() } else { name(sub) });
            return Some(Plain::cmd(45, pc!("PC에서 열어도 될까요?"), dot(&head(&what, 60))));
        }
        _ => {}
    }
    if names::reads(p) {
        return None;
    }
    if names::has(names::CODERS, n) || names::has(names::SHELLS, n) || names::has(names::HOSTS, n) || SCRIPT.is_match(&p.head) {
        let file = std::iter::once(p.head.as_str()).chain(args.iter().copied()).find(|a| SCRIPT.is_match(a));
        return Some(match file {
            Some(f) => Plain::cmd(30, "스크립트를 돌려도 될까요?", dot(&name(f))),
            None => Plain::cmd(25, "이 명령을 실행해도 될까요?", pc!("적어 넣은 코드를 PC에서 한 번 돌려요.")),
        });
    }
    let builder =
        matches!(n, "npm" | "pnpm" | "yarn" | "bun" | "cargo" | "swift" | "go" | "make" | "uv" | "xcodebuild" | "pytest" | "npx" | "dotnet" | "msbuild");
    if !builder || sub.is_empty() && !matches!(n, "xcodebuild" | "make" | "pytest" | "msbuild") {
        return None;
    }
    let words = &args[..args.len().min(2)];
    Some(if n == "pytest" || words.iter().any(|a| a.starts_with("test")) || args.contains(&"test") {
        Plain::cmd(30, "시험을 돌려도 될까요?", "이 프로젝트의 시험이에요.")
    } else if matches!(n, "xcodebuild" | "msbuild") || words.iter().any(|a| a.starts_with("build") || *a == "archive") {
        Plain::cmd(30, "앱을 만들어 봐도 될까요?", pc!("PC가 잠깐 바빠질 수 있어요."))
    } else {
        let what = std::iter::once(n).chain(words.iter().copied()).collect::<Vec<_>>().join(" ");
        Plain::cmd(28, "프로그램을 돌려도 될까요?", dot(&head(&what, 60)))
    })
}
