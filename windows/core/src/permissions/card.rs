//! 카드에 보일 글: 제목, 무엇을 하려는지, 왜 묻는지, 허용하면 어떻게 되는지. AI 의 말(say)과 plop 이 읽은 것(does)을 따로 둔다.
use super::classify::{path_of, shell_of, READS, WRITES};
use super::kinds::{Kind, Mode, READ_CMDS};
use super::life::proc_name;
use super::place::Ground;
use super::shell::progs::{self, git_args, has, params, plain};
use super::shell::{scan, Prog, Shell, JOIN};
use super::words;
use crate::util::cut;
use regex::Regex;
use serde_json::{json, Map, Value};
use std::sync::LazyLock;

pub const IF_NO: &str = "거절하면 이 동작만 건너뛰고, 나머지 일은 이어서 해요.";
const DOES_MAX: usize = 4;

/// 카드 한 장의 앞면.
pub struct Face {
    pub kind: String,
    pub title: String,
    pub what: String,
}

/// 카드 아래에 보일 한 줄: 왜 묻는지.
pub fn why(k: Kind, how: Mode, sigs: &[String]) -> String {
    let label = k.label();
    match k {
        Kind::Press => "AI 가 화면을 누르거나 글자를 넣는 것은 늘 물어요. 허용 창을 스스로 누르지 못하게 하려는 거예요.".into(),
        Kind::System | Kind::Hub | Kind::Servers | Kind::Secret | Kind::Delete | Kind::Install if how == Mode::Ask => {
            format!("'{label}' 은(는) 매번 묻게 되어 있어요. 설정의 권한에서 바꿀 수 있어요.")
        }
        Kind::Unclear => "명령이 복잡해서 무엇을 하는지 미리 알 수 없어 물어봐요.".into(),
        Kind::Outbox => "메일 보내기, 초대, 공유처럼 다른 사람에게 가는 일은 늘 물어요. 한 번 가면 되돌릴 수 없어서예요.".into(),
        _ if how == Mode::Ask => format!("'{label}' 종류는 매번 묻기로 해 두셨어요."),
        _ if !sigs.is_empty() => format!("'{label}' 종류예요. 처음 한 번만 물어요."),
        _ => format!("'{label}' 종류인데, 같은 것으로 묶어 기억할 수 없는 모양이라 물어봐요."),
    }
}

/// 카드 끝에 붙일 한마디: 허용하면 무엇을 다음부터 묻지 않는지.
pub fn hint(sigs: &[String]) -> String {
    if sigs.is_empty() {
        return String::new();
    }
    let mut bits: Vec<String> = vec![];
    let after = |head: &str| -> Vec<String> { sigs.iter().filter_map(|s| s.strip_prefix(head)).map(str::to_string).collect() };
    if sigs.iter().any(|s| s == READ_CMDS) {
        bits.push("읽기만 하는 명령".into());
    }
    bits.extend(sigs.iter().filter(|s| *s != READ_CMDS).filter_map(|s| s.strip_prefix("읽기:")).map(|s| format!("{s} 읽기")));
    let mut put = |v: Vec<String>, tail: &str| {
        if !v.is_empty() {
            bits.push(format!("{}{tail}", v.join(", ")));
        }
    };
    put(after("파일:"), " 안의 파일 고치기");
    put(after("명령:웹 읽기 "), " 에서 읽어 오기");
    put(after("명령:").into_iter().filter(|s| !s.starts_with("웹 ")).collect(), " 실행");
    bits.extend(after("PC:"));
    let sends = after("보내기:");
    if !sends.is_empty() {
        bits.push(format!("{} 보내기", sends.join(", ")));
    }
    if bits.is_empty() {
        return " · 허용하면 같은 종류는 다음부터 묻지 않아요.".into();
    }
    format!(" · 허용하면 다음부터 묻지 않는 것: {}", bits.join(", ").chars().take(100).collect::<String>())
}

/// 금지로 둔 종류를 하려 할 때 AI 에게 돌려주는 말.
pub fn blocked(k: Kind, trash: &str) -> String {
    match k {
        Kind::Lifeline => "이 명령은 막혀 있습니다. Claude 앱이나 claude 세션, plop, 바깥 연결(cloudflared, tailscale, 원격 데스크톱, ssh), PC 자체를 끄거나 재우는 명령이거나, 무엇을 끄는지 미리 확인할 수 없는 끄기 명령입니다. 이것이 꺼지면 사용자가 바깥에서 이 PC 에 닿을 길이 끊깁니다. 다른 프로그램을 꼭 꺼야 하면 먼저 tasklist 로 무엇인지 확인하고 `taskkill /PID 12345` 나 `Stop-Process -Id 12345` 처럼 번호를 숫자로 직접 적으세요 (이름으로 끄는 것은 Claude 나 plop 이 함께 걸리지 않는 이름일 때만, 변수나 코드로 돌려서 끄지 않기). Claude, plop, 바깥 연결에 속한 것은 끄지 말고 요약의 '못 한 것'에 한 줄로 적으세요. 사용자에게 꺼 달라고 넘기지도 마세요.".into(),
        Kind::Keybox => "이 동작은 막혀 있습니다. 윈도우 자격 증명 관리자와 plop 키 보관소에서 키 값을 직접 꺼내거나, 저장된 비밀번호를 푸는 일은 하지 않습니다. 키가 필요하면 일 지시문의 '키 보관소' 안내대로 $PLOP_VAULT_URL 과 $PLOP_VAULT_TICKET 으로 부르세요(plop 이 대신 진짜 키를 붙여 줍니다). 안내가 없으면 빌려줄 키가 없는 것이니, 키 없이 할 수 있는 데까지 하고 요약의 '못 한 것'에 한 줄로 적으세요.".into(),
        Kind::Delete => format!("지우기는 설정에서 금지되어 있습니다. 지우지 말고 {trash} 로 옮기세요(PowerShell 은 Move-Item, bash 는 mv. 옮긴 것은 이동기록.txt 에 한 줄). 사용자에게 지워 달라고 넘기지 말고, 옮기는 것으로 끝내고 이어 가세요."),
        k => format!("이 동작({})은 설정에서 금지되어 있습니다. 같은 일을 다른 명령으로 돌려 하지 말고, 이 동작 없이 할 수 있는 데까지 하세요. 못 한 부분은 요약에 한 줄로 적으세요.", k.label()),
    }
}

/// AI 가 적은 설명이 화면 말로 된 글이면 그대로. 우리말 화면에 영어로 적었으면 빈 글(plop 이 읽은 것을 보여 준다).
pub fn plain_say(text: &str) -> String {
    let t = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let ko = t.chars().filter(|c| ('가'..='힣').contains(c)).count();
    let en = t.chars().filter(char::is_ascii_alphabetic).count();
    let korean = crate::conf::get()["lang"].as_str().unwrap_or("ko") == "ko";
    if !korean || ko >= 3 && ko * 3 >= en {
        t
    } else {
        String::new()
    }
}

fn short(g: &Ground, raw: &str) -> String {
    let p = raw.replace('\\', "/");
    if p.contains(['$', '`', '%']) {
        return "여러 파일".into();
    }
    let low = |s: &str| g.make(s.to_string()).key;
    let work = format!("{}/", g.work.show);
    let p = if low(&p).starts_with(&low(&work)) && p.is_char_boundary(work.len()) { p[work.len()..].to_string() } else { g.tilde(&p) };
    let n = p.chars().count();
    if n <= 60 {
        p
    } else {
        format!("…{}", p.chars().skip(n - 58).collect::<String>())
    }
}

fn names(g: &Ground, items: &[&str], n: usize) -> String {
    let v: Vec<String> = items.iter().flat_map(|s| s.split(JOIN)).filter(|s| !s.is_empty()).map(|s| short(g, s)).collect();
    let more = if v.len() > n { format!(" 밖에 {}개", v.len() - n) } else { String::new() };
    format!("{}{more}", v.iter().take(n).cloned().collect::<Vec<_>>().join(", "))
}

fn host(url: &str) -> String {
    static H: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^(?:[a-z][a-z0-9+.-]*://)?(?:[^@/\s]+@)?([^/:\s?#]+)").unwrap());
    H.captures(url).map(|c| c[1].to_string()).unwrap_or_default()
}

const GIT_WORDS: &[(&str, &str)] = &[
    ("push", "깃 저장소에 올리기(push)"),
    ("commit", "바뀐 것 기록하기(commit)"),
    ("pull", "깃 저장소에서 받아 오기(pull)"),
    ("fetch", "깃 저장소에서 받아 오기"),
    ("clone", "저장소 내려받기"),
    ("reset", "고친 것 되돌리기(reset)"),
    ("checkout", "다른 판으로 바꾸기(checkout)"),
    ("switch", "다른 가지로 바꾸기"),
    ("merge", "가지 합치기(merge)"),
    ("rebase", "기록 다시 쌓기(rebase)"),
    ("add", "기록할 파일 고르기(add)"),
    ("stash", "고친 것 잠깐 치워 두기"),
    ("clean", "기록에 없는 파일 지우기(clean)"),
    ("init", "새 저장소 만들기"),
    ("restore", "파일을 옛 내용으로 되돌리기"),
    ("rm", "파일 지우고 기록에서 빼기"),
    ("mv", "파일 옮기기"),
    ("tag", "판 이름 붙이기"),
];
const RUN_WORDS: &[(&str, &str)] = &[
    ("test", "시험 돌리기"),
    ("build", "빌드(앱 만들기)"),
    ("run", "스크립트 실행"),
    ("start", "프로그램 켜기"),
    ("dev", "개발용 서버 켜기"),
    ("exec", "프로그램 실행"),
    ("archive", "앱 묶음 만들기"),
];
const PROG_WORDS: &[(&str, &str)] = &[
    ("chmod", "파일 권한 바꾸기"),
    ("chown", "파일 주인 바꾸기"),
    ("dd", "디스크에 통째로 쓰기"),
    ("pytest", "시험 돌리기"),
    ("make", "빌드(make)"),
    ("swift", "Swift 빌드·실행"),
    ("docker", "도커 다루기"),
    ("tar", "묶음 파일 만들거나 풀기"),
    ("zip", "압축하기"),
    ("unzip", "압축 풀기"),
    ("rsync", "폴더 맞춰 복사하기"),
    ("sed", "파일 글자 바꾸기"),
    ("ssh", "다른 컴퓨터에 접속"),
    ("scp", "다른 컴퓨터로 파일 보내기"),
    ("sftp", "다른 컴퓨터로 파일 보내기"),
    ("mail", "메일 보내기"),
    ("sendmail", "메일 보내기"),
    ("nc", "네트워크로 직접 보내기"),
    ("robocopy", "폴더 맞춰 복사하기"),
    ("reg", "레지스트리 바꾸기"),
    ("schtasks", "정해진 시각에 도는 일 바꾸기"),
    ("register-scheduledtask", "정해진 시각에 도는 일 바꾸기"),
    ("netsh", "네트워크 설정 바꾸기"),
    ("powercfg", "절전 설정 바꾸기"),
    ("icacls", "파일 권한 바꾸기"),
    ("takeown", "파일 주인 바꾸기"),
    ("diskpart", "디스크 다루기"),
    ("format", "디스크 지우고 새로 만들기"),
    ("bcdedit", "윈도우 켜는 법 바꾸기"),
    ("set-executionpolicy", "스크립트 실행 보안 설정 바꾸기"),
    ("set-mppreference", "윈도우 보안(Defender) 설정 바꾸기"),
    ("add-mppreference", "윈도우 보안(Defender) 설정 바꾸기"),
    ("set-itemproperty", "PC 설정 값 바꾸기"),
    ("new-itemproperty", "PC 설정 값 바꾸기"),
    ("dotnet", "프로그램 빌드·실행(dotnet)"),
    ("msbuild", "빌드(MSBuild)"),
    ("send-mailmessage", "메일 보내기"),
];
const INSTALL_FROM: &[(&str, &str)] = &[
    ("npm", "npm"),
    ("pnpm", "npm"),
    ("yarn", "npm"),
    ("pip", "pip"),
    ("pipx", "pip"),
    ("uv", "pip"),
    ("gem", "gem"),
    ("cargo", "cargo"),
    ("go", "go"),
    ("winget", "winget"),
    ("choco", "Chocolatey"),
    ("scoop", "Scoop"),
];

fn say<'a>(list: &[(&str, &'a str)], k: &str) -> Option<&'a str> {
    list.iter().find(|(n, _)| *n == k).map(|(_, v)| *v)
}

/// 끄려는 프로그램이 무엇인지.
fn killing(g: &Ground, p: &Prog) -> String {
    let mut who: Vec<String> = vec![];
    for a in p.args.iter().flat_map(|a| a.split([JOIN, ','])).filter(|a| !a.starts_with('-') && !(a.starts_with('/') && a.len() < 5)) {
        match a.trim().parse::<u32>() {
            Ok(n) => who.push(proc_name(g, n).map_or(format!("번호 {n}"), |name| format!("{name}(번호 {n})"))),
            _ if a.starts_with(['$', '%']) => who.push("방금 이 명령이 띄운 것".into()),
            _ => who.push(a.to_string()),
        }
    }
    who.truncate(3);
    format!("프로그램 끄기: {}", if who.is_empty() { "무엇인지 미리 알 수 없음".into() } else { who.join(", ") })
}

/// 프로그램 하나가 하는 일을 쉬운 말 한 줄로. 읽기만 하거나 말할 것이 없으면 None.
fn line(g: &Ground, p: &Prog) -> Option<String> {
    let (n, args) = (p.name.as_str(), plain(&p.args));
    if has(progs::QUIET, n) || has(progs::WRAPPERS, n) && n != "sudo" {
        return None;
    }
    let first = args.first().copied().unwrap_or("");
    let or = |s: String| if s.is_empty() { "?".to_string() } else { s };
    let arrow = |v: &[&str]| if v.len() >= 2 { v[v.len() - 2..].iter().map(|x| short(g, x)).collect::<Vec<_>>().join(" → ") } else { names(g, v, 2) };
    let paths: Vec<&str> = args.iter().copied().filter(|a| !(a.starts_with('/') && a.len() < 5)).collect();
    if progs::reads(p) {
        return None;
    }
    let put = params(&p.args);
    let named = |k: &[&str]| put.get(k).filter(|v| !v.is_empty());
    let at = || named(&["path", "literalpath", "filepath"]).or_else(|| put.pos.first().cloned()).unwrap_or_default();
    Some(match n {
        "sudo" | "gsudo" | "runas" => "관리자 권한으로 실행".into(),
        "kill" | "pkill" | "killall" | "taskkill" | "tskill" | "stop-process" | "[kill]" => killing(g, p),
        "shutdown" | "reboot" | "halt" | "stop-computer" | "restart-computer" | "logoff" => "PC 끄거나 다시 켜기".into(),
        "remove-item" => format!("지우기: {}", or(names(g, &[&at()], 2))),
        _ if has(progs::DELETE, n) => format!("지우기: {}", or(names(g, &paths, 2))),
        "mv" | "move" => format!("옮기기: {}", arrow(&paths)),
        "move-item" | "copy-item" => {
            let to = named(&["destination"]).or_else(|| put.pos.get(1).cloned()).unwrap_or_default();
            format!("{}: {} → {}", if n == "move-item" { "옮기기" } else { "복사하기" }, names(g, &[&at()], 2), short(g, &to))
        }
        "rename-item" | "ren" | "rename" => format!("이름 바꾸기: {}", names(g, &paths, 2)),
        "cp" | "ditto" | "rsync" | "copy" | "xcopy" | "robocopy" => format!("복사하기: {}", arrow(&paths)),
        "mkdir" | "md" => format!("폴더 만들기: {}", names(g, &paths, 2)),
        "new-item" => format!("새로 만들기: {}", or(names(g, &[&at()], 2))),
        "touch" | "tee" => format!("파일 쓰기: {}", names(g, &paths, 2)),
        "set-content" | "add-content" | "out-file" | "clear-content" | "tee-object" | "export-csv" | "export-clixml" => {
            format!("파일 쓰기: {}", or(names(g, &[&at()], 2)))
        }
        "[file]" => "파일 쓰기: 어디인지 미리 알 수 없음".into(),
        "ln" | "mklink" => format!("바로 가기 만들기: {}", names(g, &paths[paths.len().saturating_sub(1)..], 2)),
        "git" => {
            let a = git_args(&p.args);
            let sub = a.first().map_or("", String::as_str);
            say(GIT_WORDS, sub).map_or_else(|| format!("깃 명령 실행({sub})"), str::to_string)
        }
        _ if has(progs::INSTALLERS, n) && matches!(first, "install" | "add" | "i" | "upgrade" | "update" | "reinstall" | "tap" | "get") => {
            let what: Vec<&str> = args[1..].iter().copied().filter(|a| !a.starts_with(['/', '.'])).collect();
            let what = names(g, &what, 3);
            format!("설치: {} ({})", if what.is_empty() { "적어 둔 목록대로".into() } else { what }, say(INSTALL_FROM, n).unwrap_or(n))
        }
        "npm" | "pnpm" | "yarn" | "npx" | "cargo" | "swift" | "go" | "make" | "uv" | "dotnet" if n == "npx" || say(RUN_WORDS, first).is_some() => {
            let extra = if matches!(first, "run" | "exec") { args.get(1).copied().unwrap_or("") } else { "" };
            let extra = if n == "npx" { first } else { extra };
            format!("{}{} ({n})", say(RUN_WORDS, first).unwrap_or("프로그램 실행"), if extra.is_empty() { String::new() } else { format!(": {extra}") })
        }
        _ if has(progs::WEB, n) => {
            let url = p
                .args
                .iter()
                .find(|a| a.contains("://") || a.contains('.') && !a.starts_with('-') && a.contains('/'))
                .or_else(|| p.args.iter().find(|a| a.contains('.') && !a.starts_with('-')));
            let sends = p.args.iter().any(|a| {
                matches!(
                    a.to_lowercase().as_str(),
                    "-d" | "--data"
                        | "--data-raw"
                        | "-f"
                        | "--form"
                        | "-t"
                        | "--upload-file"
                        | "--json"
                        | "post"
                        | "put"
                        | "patch"
                        | "delete"
                        | "-body"
                        | "-infile"
                )
            });
            format!("{}: {}", if sends { "인터넷 주소로 보내기" } else { "인터넷 주소 읽기" }, or(url.map(|u| host(u)).unwrap_or_default()))
        }
        "ssh" | "scp" | "sftp" => {
            let to = args.iter().find(|a| a.contains(['@', ':'])).map(|a| host(a.split(':').next().unwrap_or(a))).unwrap_or(first.to_string());
            format!("{}: {}", say(PROG_WORDS, n).unwrap_or(n), or(to))
        }
        "open" | "start-process" | "explorer" => format!("열기: {}", or(names(g, &paths.iter().copied().filter(|a| !a.is_empty()).collect::<Vec<_>>(), 2))),
        _ if has(progs::CODERS, n) || has(progs::SHELLS, n) || has(progs::HOSTS, n) => {
            let inline = p.args.iter().any(|a| progs::inline_flag(a));
            let file = args.iter().find(|a| {
                [".py", ".js", ".mjs", ".ts", ".sh", ".ps1", ".bat", ".cmd", ".rb", ".pl", ".php", ".vbs"].iter().any(|e| a.to_lowercase().ends_with(e))
            });
            match file {
                Some(f) => format!("스크립트 실행: {}", short(g, f)),
                None if inline || args.is_empty() => format!("적어 넣은 코드 실행 ({n})"),
                None if has(progs::SHELLS, n) || has(progs::HOSTS, n) => return None, // 속의 명령이 따로 나온다
                None => format!("프로그램 실행: {n} {}", short(g, first)),
            }
        }
        _ => match say(PROG_WORDS, n) {
            Some(w) => format!(
                "{w}{}",
                if matches!(n, "sed" | "tar" | "zip" | "unzip" | "chmod" | "icacls" | "takeown") && !paths.is_empty() {
                    format!(": {}", names(g, &paths[paths.len() - 1..], 1))
                } else {
                    String::new()
                }
            ),
            None if p.head.contains(['/', '\\']) => format!("스크립트 실행: {}", short(g, &p.head)),
            None => format!("프로그램 실행: {}", progs::sub(p)),
        },
    })
}

/// 명령이 하는 일을 읽어 낸 줄들.
fn does_command(g: &Ground, sh: Shell, text: &str) -> Vec<String> {
    let Some(res) = scan(sh, text) else { return vec!["여러 명령이 얽혀 있어 plop 이 속을 다 읽어 내지 못했어요.".into()] };
    let (mut out, mut reads): (Vec<String>, bool) = (vec![], false);
    for p in &res.progs {
        match line(g, p) {
            Some(l) if !out.contains(&l) => out.push(l),
            Some(_) => {}
            None => reads |= !has(progs::QUIET, &p.name) && !has(progs::WRAPPERS, &p.name),
        }
    }
    let writes: Vec<&str> = res.writes.iter().map(|w| w.path.as_str()).filter(|w| !super::place::sink(w)).collect();
    if !writes.is_empty() && !out.iter().any(|x| x.starts_with("파일 쓰기")) {
        out.push(format!("파일 쓰기: {}", names(g, &writes, 2)));
    }
    if res.fed && !out.iter().any(|x| x.contains("코드") || x.contains("스크립트")) {
        out.push("명령 안에 적어 넣은 글을 프로그램에 넘김".into());
    }
    if out.is_empty() {
        return if reads { vec!["파일이나 목록 읽기만 해요.".into()] } else { vec![] };
    }
    if out.len() > DOES_MAX {
        let rest = out.len() - DOES_MAX + 1;
        out.truncate(DOES_MAX - 1);
        out.push(format!("그 밖에 {rest}가지"));
    }
    out.iter().map(|x| x.chars().take(110).collect()).collect()
}

fn if_yes(k: Kind, does: &[String], tool: &str) -> String {
    let text = does.join(" ");
    if matches!(k, Kind::System | Kind::Tweak) {
        let hit = [
            ("끄기", "허용하면 위 프로그램이 꺼져요. 그 프로그램에서 저장하지 않은 것은 잃을 수 있어요."),
            ("자동 실행", "허용하면 PC 가 켜질 때 저절로 도는 프로그램이 바뀌어요."),
            ("정해진 시각", "허용하면 PC 가 켜질 때 저절로 도는 프로그램이 바뀌어요."),
            ("관리자", "허용하면 관리자 권한으로 실행돼요. PC 전체에 영향을 줄 수 있어요."),
            ("권한", "허용하면 파일을 누가 읽고 쓸 수 있는지가 바뀌어요."),
        ];
        if let Some((_, say)) = hit.into_iter().find(|(w, _)| text.contains(w)) {
            return say.into();
        }
    }
    if k == Kind::Tools && tool.to_lowercase().contains("gemini") {
        return "허용하면 내용 일부가 Google(Gemini)로 전달돼요.".into();
    }
    if WRITES.contains(&tool) && tool != "Write" && matches!(k, Kind::WriteShop | Kind::WriteWork | Kind::WriteOut) {
        return format!("{} 고치기 전 내용은 AI 가 알고 있어 되돌릴 수 있어요.", k.if_yes());
    }
    k.if_yes().into()
}

/// 카드에 덧붙일 풀이: say(AI 가 적은 까닭), does(plop 이 읽은 것), if_yes, if_no, detail(원래 명령).
pub fn explain(g: &Ground, k: Kind, tool: &str, input: &Value) -> Map<String, Value> {
    let mut out = Map::new();
    let s = |k: &str| input[k].as_str().unwrap_or("");
    let said = plain_say(s("description"));
    if !said.is_empty() {
        out.insert("say".into(), json!(said.chars().take(140).collect::<String>()));
    }
    let cmd = s("command");
    let mut does = if let Some(sh) = shell_of(tool, input) {
        does_command(g, sh, cmd)
    } else if WRITES.contains(&tool) && tool != "Write" {
        let n = input["edits"].as_array().map_or(1, Vec::len);
        vec![format!("파일 고치기: {}{}", short(g, path_of(input)), if n > 1 { format!(" ({n}군데)") } else { String::new() })]
    } else if tool == "Write" {
        let p = path_of(input);
        let there = g.spot(Some(&g.work), p).is_some_and(|s| !s.show.starts_with("//") && std::path::Path::new(&s.show).exists());
        vec![format!("{}: {}", if there { "있는 파일 덮어쓰기" } else { "새 파일 만들기" }, short(g, p))]
    } else if READS.contains(&tool) {
        vec![format!("읽기: {}", short(g, if path_of(input).is_empty() { s("pattern") } else { path_of(input) }))]
    } else if tool == "WebFetch" {
        vec![format!("웹 페이지 읽기: {}", host(s("url")))]
    } else if tool == "WebSearch" {
        vec![format!("인터넷 검색: {}", s("query").chars().take(80).collect::<String>())]
    } else if tool.starts_with("mcp__") {
        linked(g, tool, input)
    } else {
        vec![tool.to_string()]
    };
    if !cmd.trim().is_empty() {
        out.insert("detail".into(), json!(cmd.trim().chars().take(1500).collect::<String>()));
    }
    let text = if cmd.is_empty() { path_of(input) } else { cmd };
    let (data, code) = g.plop_text(text);
    let plop = matches!(k, Kind::System | Kind::Hub | Kind::Unclear) && (data || code || g.self_hit(cmd));
    let yes = if plop {
        does.push("plop 자신의 코드·설정·주소를 건드림".into());
        "허용하면 plop 자신이 바뀔 수 있어요. plop 을 고치라고 시킨 일이 아니면 거절하세요.".to_string()
    } else {
        if_yes(k, &does, tool)
    };
    out.insert("does".into(), json!(does));
    out.insert("if_no".into(), json!(IF_NO));
    out.insert("if_yes".into(), json!(yes));
    out
}

fn linked(g: &Ground, tool: &str, input: &Value) -> Vec<String> {
    let bits: Vec<&str> = tool.split("__").collect();
    let (name, act) = (bits.get(1).copied().unwrap_or(tool), bits.get(2).copied().unwrap_or(""));
    let cmd = input["command"].as_str().unwrap_or("");
    if !cmd.trim().is_empty() {
        let v = does_command(g, Shell::Bash, cmd);
        return if v.is_empty() { vec![format!("연결된 도구 '{name}' 로 명령 실행")] } else { v };
    }
    let target = ["path", "file_path", "url", "pid"].into_iter().map(|k| crate::util::st(&input[k])).find(|s| !s.is_empty()).unwrap_or_default();
    let act = if act.is_empty() { String::new() } else { format!(" ({act})") };
    let target = if target.is_empty() { String::new() } else { format!(": {}", short(g, target)) };
    vec![format!("연결된 도구 '{name}' 쓰기{act}{target}")]
}

/// 화면을 다루는 도구의 동작 이름 → 쉬운 말.
const ACTS: &[(&str, &str)] = &[
    (r"(?i)screenshot|capture|snapshot|zoom", "화면을 찍어 보려고 해요"),
    (r"(?i)evaluate|script|javascript", "화면 안의 값을 읽거나 바꾸려고 해요"),
    (r"(?i)upload", "파일을 올리려고 해요"),
    (r"(?i)navigate|new_page|open|goto|tabs_create", "페이지를 열려고 해요"),
    (r"(?i)click|press|tap|hover|drag|scroll", "화면을 누르거나 움직이려고 해요"),
    (r"(?i)type|fill|input|key|form", "글자를 넣으려고 해요"),
    (r"(?i)close", "창을 닫으려고 해요"),
    (r"(?i)list|get|read|find|search|console|network|wait|context", "화면의 내용을 읽으려고 해요"),
];

/// 요청을 일상어 카드의 앞면으로 바꾼다.
pub fn face(g: &Ground, k: Kind, tool: &str, input: &Value) -> Face {
    let s = |k: &str| input[k].as_str().unwrap_or("");
    let make = |kind: &str, title: &str, what: String| Face { kind: kind.into(), title: title.into(), what };
    let path = short(g, path_of(input));
    let mut f = match tool {
        "Edit" | "MultiEdit" | "NotebookEdit" => make("파일", "파일을 고쳐도 될까요", format!("{path} · 고치기 전 내용은 AI 가 알고 있어 되돌릴 수 있어요.")),
        "Read" => make("파일", "작업 폴더 밖의 파일을 읽어도 될까요", path),
        "Write" => make("파일", "파일을 새로 쓰거나 덮어써도 될까요", format!("{path} · 이미 있는 파일이면 내용이 바뀝니다.")),
        "WebFetch" | "WebSearch" => make("명령", "인터넷에서 찾아봐도 될까요", cut(if s("url").is_empty() { s("query") } else { s("url") }, 160)),
        _ if shell_of(tool, input).is_some() => command_face(g, k, tool, input),
        _ if tool.starts_with("mcp__") => linked_face(tool, input),
        _ => make("명령", "이 동작을 해도 될까요", tool.to_string()),
    };
    if let Some(d) = super::services::describe(tool, input) {
        f.what = d;
    }
    if k == Kind::Outbox {
        f.kind = "보내기".into();
        f.title = k.title().into();
    }
    f
}

/// 명령 카드: 종류를 알면 제목을 그 종류에 맞춘다. 명령 글자는 detail 로 따로 간다.
fn command_face(g: &Ground, k: Kind, tool: &str, input: &Value) -> Face {
    let said = plain_say(input["description"].as_str().unwrap_or(""));
    let what = if said.is_empty() {
        let e = explain(g, Kind::Command, tool, input);
        e["does"].as_array().into_iter().flatten().filter_map(Value::as_str).take(2).collect::<Vec<_>>().join(" · ")
    } else {
        said
    };
    let what = if what.is_empty() { "PC 에서 명령을 하나 실행해요.".into() } else { what };
    let kind = match k {
        Kind::Install => "설치",
        Kind::Send => "보내기",
        _ => "명령",
    };
    let what = if k == Kind::Send { format!("{what} · 보낸 것은 되돌리기 어려워요.") } else { what };
    let title = if k.title().is_empty() { "이 명령을 실행해도 될까요" } else { k.title() };
    Face { kind: kind.into(), title: title.into(), what }
}

fn linked_face(tool: &str, input: &Value) -> Face {
    let bits: Vec<&str> = tool.split("__").collect();
    let (name, act) = (bits.get(1).copied().unwrap_or(tool), bits.get(2).copied().unwrap_or(""));
    let low = name.to_lowercase();
    let make = |kind: &str, title: &str, what: String| Face { kind: kind.into(), title: title.into(), what };
    if low.contains("gemini") {
        return make("보내기", "Gemini 에게 물어봐도 될까요", "내용 일부가 Google 로 전달됩니다.".into());
    }
    if ["computer", "chrome", "browser", "playwright", "devtools"].iter().any(|k| low.contains(k)) {
        let place = if low.contains("chrome") || low.contains("devtools") {
            "크롬 창에서"
        } else if low.contains("computer") {
            "PC 화면에서"
        } else {
            "브라우저에서"
        };
        let did = ACTS.iter().find(|(re, _)| Regex::new(re).is_ok_and(|r| r.is_match(act))).map_or("화면을 다루려고 해요", |(_, w)| w);
        let url: String = input["url"].as_str().unwrap_or("").chars().take(80).collect();
        let url = if url.is_empty() { url } else { format!(" · {url}") };
        return make("명령", "PC 화면이나 브라우저를 다뤄도 될까요", format!("{place} {did}{url}"));
    }
    let act = if act.is_empty() { String::new() } else { format!(" ({act})") };
    make("명령", "연결된 도구를 써도 될까요", format!("연결해 둔 도구 '{name}' 를 쓰려고 해요{act}"))
}

/// 카드에 실린 명령이 메일 프로그램으로 남에게 보내는 것인가.
pub fn mails(input: &Value) -> bool {
    words::MAIL_CODE.is_match(input["command"].as_str().unwrap_or(""))
}
