//! 카드에 보일 글: 제목, 무엇을 하려는지, 왜 묻는지, 허용하면 어떻게 되는지. AI 의 말(say)과 plop 이 읽은 것(does)을 따로 둔다.
use super::classify::{path_of, shell_of, READS, WRITES};
use super::kinds::{Kind, Mode, READ_CMDS};
use super::labels::{say, GIT_WORDS, INSTALL_FROM, PROG_WORDS, RUN_WORDS};
use super::life::proc_name;
use super::place::Ground;
use super::shell::progs::{self, git_args, has, params, plain};
use super::shell::{scan, Prog, Shell, JOIN};
use super::web;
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
        Kind::Press => "AI가 화면을 클릭하거나 글자를 입력하는 동작은 항상 물어봐요. 허용 창을 직접 누르지 못하게 하려는 거예요.".into(),
        Kind::System | Kind::Hub | Kind::Servers | Kind::Secret | Kind::Delete | Kind::Install if how == Mode::Ask => {
            format!("'{label}' 종류는 매번 묻게 되어 있어요. 설정의 권한에서 바꿀 수 있어요.")
        }
        Kind::Unclear => "명령이 복잡해서 무엇을 하는지 미리 알 수 없어 물어봐요.".into(),
        Kind::Outbox => "메일, 초대, 공유처럼 다른 사람에게 보내는 작업은 항상 물어봐요. 한 번 보내면 되돌릴 수 없기 때문이에요.".into(),
        _ if how == Mode::Ask => format!("'{label}' 종류는 매번 묻기로 해 두셨어요."),
        _ if !sigs.is_empty() => format!("'{label}' 종류의 작업이에요. 처음 한 번만 확인해요."),
        _ => format!("'{label}' 종류의 작업이지만 같은 작업인지 구분할 수 없어 매번 확인해요."),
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
    bits.extend(after(pc!("PC:")));
    let sends = after("보내기:");
    if !sends.is_empty() {
        bits.push(format!("{} 보내기", sends.join(", ")));
    }
    if bits.is_empty() {
        return " · 허용하면 같은 종류는 다음부터 묻지 않아요.".into();
    }
    format!(" · 허용하면 다음부터 묻지 않는 것: {}", bits.join(", ").chars().take(100).collect::<String>())
}

/// 프로그램을 확인하고 끄는 법과 옮기는 명령은 컴퓨터마다 다르다.
#[cfg(target_os = "macos")]
const ENDING: &str = "먼저 ps 로 무엇인지 확인하고 `kill 12345` 처럼 번호를 숫자로 직접 적으세요 (pkill·killall 은 Claude 나 plop 이 함께 걸리지 않는 이름일 때만, $( )·xargs·코드로 돌려서 끄지 않기)";
#[cfg(not(target_os = "macos"))]
const ENDING: &str = "먼저 tasklist 로 무엇인지 확인하고 `taskkill /PID 12345` 나 `Stop-Process -Id 12345` 처럼 번호를 숫자로 직접 적으세요 (이름으로 끄는 것은 Claude 나 plop 이 함께 걸리지 않는 이름일 때만, 변수나 코드로 돌려서 끄지 않기)";
const OUTSIDE: &str = if cfg!(target_os = "macos") { "화면 공유" } else { "원격 데스크톱" };
const MOVING: &str = if cfg!(target_os = "macos") { "mv 로 옮기고," } else { "PowerShell 은 Move-Item, bash 는 mv." };

/// 금지로 둔 종류를 하려 할 때 AI 에게 돌려주는 말.
pub fn blocked(k: Kind, trash: &str) -> String {
    match k {
        Kind::Lifeline => format!(
            "이 명령은 막혀 있습니다. Claude 앱이나 claude 세션, plop, 바깥 연결(cloudflared, tailscale, {OUTSIDE}, ssh), {} 자체를 끄거나 재우는 명령이거나, 무엇을 끄는지 미리 확인할 수 없는 끄기 명령입니다. 이것이 꺼지면 사용자가 바깥에서 이 {} 에 닿을 길이 끊깁니다. 다른 프로그램을 꼭 꺼야 하면 {ENDING}. Claude, plop, 바깥 연결에 속한 것은 끄지 말고 요약의 '못 한 것'에 한 줄로 적으세요. 사용자에게 꺼 달라고 넘기지도 마세요.",
            pc!("PC"),
            pc!("PC")
        ),
        Kind::Keybox => pc!("이 동작은 막혀 있습니다. 윈도우 자격 증명 관리자와 plop 키 보관소에서 키 값을 직접 꺼내거나, 저장된 비밀번호를 푸는 일은 하지 않습니다. 키가 필요하면 일 지시문의 '키 보관소' 안내대로 $PLOP_VAULT_URL 과 $PLOP_VAULT_TICKET 으로 부르세요(plop 이 대신 진짜 키를 붙여 줍니다). 안내가 없으면 빌려줄 키가 없는 것이니, 키 없이 할 수 있는 데까지 하고 요약의 '못 한 것'에 한 줄로 적으세요.").into(),
        Kind::Delete => format!("지우기는 설정에서 금지되어 있습니다. 지우지 말고 {trash} 로 옮기세요({MOVING} 옮긴 것은 이동기록.txt 에 한 줄). 사용자에게 지워 달라고 넘기지 말고, 옮기는 것으로 끝내고 이어 가세요."),
        k => format!("이 동작({})은 설정에서 금지되어 있습니다. 같은 일을 다른 명령으로 돌려 하지 말고, 이 동작 없이 할 수 있는 데까지 하세요. 못 한 부분은 요약에 한 줄로 적으세요.", k.label()),
    }
}

/// 묻지 않고 정한 것을 일의 기록에 남길 말.
pub fn noted(note: &str, what: &str) -> String {
    if note == super::judge::BLOCKED {
        return "막아 둔 일은 건너뛰고 이어서 해요".into();
    }
    format!("{note}: {}", cut(what, 120))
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

/// 명령이 mktemp 로 방금 만들어 쓰고 치우는 파일인가. 셸을 읽을 때 이 이름으로 바꿔 둔다.
pub fn passing(raw: &str) -> bool {
    raw.starts_with("/tmp/plop.mktemp") && !raw.contains("..")
}

pub fn short(g: &Ground, raw: &str) -> String {
    if passing(raw) {
        return "임시 파일".into();
    }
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
    let mut v: Vec<String> = items.iter().flat_map(|s| s.split(JOIN)).filter(|s| !s.is_empty()).map(|s| short(g, s)).collect();
    v.dedup();
    let more = if v.len() > n { format!(" 외 {}개", v.len() - n) } else { String::new() };
    format!("{}{more}", v.iter().take(n).cloned().collect::<Vec<_>>().join(", "))
}

pub fn host(url: &str) -> String {
    static H: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^(?:[a-z][a-z0-9+.-]*://)?(?:[^@/\s]+@)?([^/:\s?#]+)").unwrap());
    H.captures(url).map(|c| c[1].to_string()).unwrap_or_default()
}

/// 끄려는 프로그램들. 셋까지만. numbers 가 아니면 번호는 빼고 이름을 아는 것만 준다.
pub fn victims(g: &Ground, p: &Prog, numbers: bool) -> Vec<String> {
    let mut who: Vec<String> = vec![];
    for a in p.args.iter().flat_map(|a| a.split([JOIN, ','])).filter(|a| !a.starts_with('-') && !(a.starts_with('/') && a.len() < 5)) {
        match a.trim().parse::<u32>() {
            Ok(n) if numbers => who.push(proc_name(g, n).map_or(format!("번호 {n}"), |name| format!("{name}(번호 {n})"))),
            Ok(n) => who.extend(proc_name(g, n)),
            _ if a.starts_with(['$', '%']) => who.push("방금 이 명령이 실행한 프로그램".into()),
            _ => who.push(a.to_string()),
        }
    }
    who.truncate(3);
    who
}

/// 끄려는 프로그램이 무엇인지.
fn killing(g: &Ground, p: &Prog) -> String {
    let who = victims(g, p, true);
    format!("프로그램 끄기: {}", if who.is_empty() { "무엇인지 미리 알 수 없음".into() } else { who.join(", ") })
}

/// 프로그램 하나가 하는 일을 쉬운 말 한 줄로. 읽기만 하거나 말할 것이 없으면 None.
pub fn line(g: &Ground, p: &Prog) -> Option<String> {
    let (n, args) = (p.name.as_str(), plain(&p.args));
    if let Some(name) = super::plain::operations::step(p) {
        return Some(name.into());
    }
    if let Some(job) = super::labels::schedule(p) {
        return Some(with(job.step, job.target));
    }
    if has(progs::QUIET, n) || has(progs::WRAPPERS, n) && !has(progs::ROOT, n) || progs::reads(p) {
        return None;
    }
    match n {
        "sudo" | "gsudo" | "doas" | "runas" => Some("관리자 권한으로 실행".into()),
        "kill" | "pkill" | "killall" | "taskkill" | "tskill" | "stop-process" | "[kill]" => Some(killing(g, p)),
        "shutdown" | "reboot" | "halt" | "stop-computer" | "restart-computer" | "logoff" => Some(pc!("PC 끄거나 다시 켜기").into()),
        _ => on_files(g, p, &args).or_else(|| on_tools(g, p, &args)).or_else(|| on_code(g, p, &args)),
    }
}

/// 하는 일과 그 대상. 무엇인지 모르면 하는 일만 적는다
fn with(act: &str, what: &str) -> String {
    if what.is_empty() {
        act.into()
    } else {
        format!("{act}: {what}")
    }
}
/// /q 같은 선택이 아니라 자리로 보이는 것
fn places<'a>(args: &[&'a str]) -> Vec<&'a str> {
    args.iter().copied().filter(|a| !(a.starts_with('/') && a.len() < 5)).collect()
}

/// 파일을 만들고, 옮기고, 지우는 명령. 다른 명령이면 None
fn on_files(g: &Ground, p: &Prog, args: &[&str]) -> Option<String> {
    let (n, paths, put) = (p.name.as_str(), places(args), params(&p.args));
    let named = |k: &[&str]| put.get(k).filter(|v| !v.is_empty());
    let at = || named(&["path", "literalpath", "filepath"]).or_else(|| put.pos.first().cloned()).unwrap_or_default();
    let arrow = |v: &[&str]| if v.len() >= 2 { v[v.len() - 2..].iter().map(|x| short(g, x)).collect::<Vec<_>>().join(" → ") } else { names(g, v, 2) };
    Some(match n {
        "remove-item" => with("지우기", &names(g, &[&at()], 2)),
        _ if has(progs::DELETE, n) => with("지우기", &names(g, &paths, 2)),
        "mv" | "move" => format!("옮기기: {}", arrow(&paths)),
        "move-item" | "copy-item" => {
            let to = named(&["destination"]).or_else(|| put.pos.get(1).cloned()).unwrap_or_default();
            format!("{}: {} → {}", if n == "move-item" { "옮기기" } else { "복사하기" }, names(g, &[&at()], 2), short(g, &to))
        }
        "rename-item" | "ren" | "rename" => format!("이름 바꾸기: {}", names(g, &paths, 2)),
        "cp" | "ditto" | "rsync" | "copy" | "xcopy" | "robocopy" => format!("복사하기: {}", arrow(&paths)),
        "mkdir" | "md" => format!("폴더 만들기: {}", names(g, &paths, 2)),
        "new-item" => with("새로 만들기", &names(g, &[&at()], 2)),
        "touch" | "tee" => format!("파일 쓰기: {}", names(g, &paths, 2)),
        "set-content" | "add-content" | "out-file" | "clear-content" | "tee-object" | "export-csv" | "export-clixml" => {
            with("파일 쓰기", &names(g, &[&at()], 2))
        }
        "[file]" => "파일 쓰기".into(),
        "ln" | "mklink" => format!("바로 가기 만들기: {}", names(g, &paths[paths.len().saturating_sub(1)..], 2)),
        _ => return None,
    })
}

/// 깃, 설치, 인터넷처럼 하는 일이 정해진 도구. 다른 명령이면 None
fn on_tools(g: &Ground, p: &Prog, args: &[&str]) -> Option<String> {
    let (n, first) = (p.name.as_str(), args.first().copied().unwrap_or(""));
    if let Some((to, run)) = super::labels::remote(p) {
        return Some(with(if run { "다른 컴퓨터에서 명령 실행하기" } else { "다른 컴퓨터에 접속하기" }, &host(to)));
    }
    Some(match n {
        "git" => {
            let a = git_args(&p.args);
            let sub = a.first().map_or("", String::as_str);
            say(GIT_WORDS, sub).map_or_else(|| "코드 기록 다루기".into(), str::to_string)
        }
        _ if has(progs::INSTALLERS, n) && matches!(first, "install" | "add" | "i" | "upgrade" | "update" | "reinstall" | "tap" | "get") => {
            let what: Vec<&str> = args[1..].iter().copied().filter(|a| !a.starts_with(['/', '.'])).collect();
            let what = names(g, &what, 3);
            format!("설치: {} ({})", if what.is_empty() { "목록 파일에 적힌 항목".into() } else { what }, say(INSTALL_FROM, n).unwrap_or(n))
        }
        "npm" | "pnpm" | "yarn" | "npx" | "cargo" | "swift" | "go" | "make" | "uv" | "dotnet" if n == "npx" || say(RUN_WORDS, first).is_some() => {
            let extra = if matches!(first, "run" | "exec") { args.get(1).copied().unwrap_or("") } else { "" };
            let extra = if n == "npx" { first } else { extra };
            with(say(RUN_WORDS, first).unwrap_or("프로그램 실행하기"), extra)
        }
        _ if has(progs::WEB, n) => on_web(p),
        "docker" if args.iter().take(3).any(|a| *a == "push") => "프로그램 실행 환경 올리기".into(),
        "scp" | "sftp" => {
            let to = args.iter().find(|a| a.contains(['@', ':'])).map(|a| host(a.split(':').next().unwrap_or(a))).unwrap_or(first.to_string());
            with(say(PROG_WORDS, n).unwrap_or(n), &to)
        }
        "open" | "start-process" | "explorer" => {
            let what: Vec<&str> = places(args).into_iter().filter(|a| !a.is_empty()).collect();
            with("열기", &names(g, &what, 2))
        }
        _ => return None,
    })
}

/// 인터넷 주소를 읽거나 그리로 보내는 명령
fn on_web(p: &Prog) -> String {
    let (to, sends) = (web::place(p), web::posts(p));
    if web::local(&[to.clone()]) {
        return if sends { pc!("이 PC 안의 주소로 보내기") } else { pc!("이 PC 안의 주소 확인하기") }.into();
    }
    with(if sends { "인터넷으로 보내기" } else { "인터넷에서 읽기" }, &to)
}

/// 코드나 그 밖의 프로그램을 돌리는 명령. 속의 명령이 따로 나오는 것은 None
fn on_code(g: &Ground, p: &Prog, args: &[&str]) -> Option<String> {
    const SCRIPTS: &[&str] = &[".py", ".js", ".mjs", ".ts", ".sh", ".ps1", ".bat", ".cmd", ".rb", ".pl", ".php", ".vbs"];
    let (n, shell) = (p.name.as_str(), has(progs::SHELLS, &p.name) || has(progs::HOSTS, &p.name));
    if has(progs::CODERS, n) || shell {
        let inline = p.args.iter().any(|a| progs::inline_flag(a));
        return match args.iter().find(|a| SCRIPTS.iter().any(|e| a.to_lowercase().ends_with(e))) {
            Some(f) => Some(format!("코드 실행하기: {}", short(g, f))),
            None if inline || args.is_empty() => Some("직접 작성한 코드 실행하기".into()),
            None if shell => None,
            None => Some(format!("프로그램 실행하기: {n} {}", short(g, args[0]))),
        };
    }
    Some(match (say(PROG_WORDS, n), places(args).last()) {
        (Some(w), Some(last)) if matches!(n, "sed" | "tar" | "zip" | "unzip" | "chmod" | "icacls" | "takeown") => format!("{w}: {}", names(g, &[last], 1)),
        (Some(w), _) => w.to_string(),
        (None, _) if p.head.contains(['/', '\\']) => format!("코드 실행하기: {}", short(g, &p.head)),
        (None, _) => format!("프로그램 실행하기: {}", progs::sub(p)),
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
    if res.fed && !out.iter().any(|x| x.contains("코드")) {
        out.push("입력한 글을 프로그램에 전달하기".into());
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
            ("자동 실행", pc!("허용하면 PC 를 켤 때 자동으로 실행되는 프로그램이 바뀌어요.")),
            ("정해진 시각", pc!("허용하면 PC 를 켤 때 자동으로 실행되는 프로그램이 바뀌어요.")),
            ("관리자", pc!("허용하면 관리자 권한으로 실행돼요. PC 전체에 영향을 줄 수 있어요.")),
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
    let whole = match cmd.trim() {
        "" if tool.starts_with("mcp__") => super::plain::whole(tool, input),
        cmd => cmd.into(),
    };
    if !whole.is_empty() {
        out.insert("detail".into(), json!(cut(&whole, 1500)));
    }
    let text = if cmd.is_empty() { path_of(input) } else { cmd };
    let (data, code) = g.plop_text(text);
    let plop = matches!(k, Kind::System | Kind::Hub | Kind::Unclear) && (data || code || g.self_hit(cmd));
    let yes = if plop {
        does.push("plop의 코드나 설정 바꾸기".into());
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
    let cmd = input["command"].as_str().unwrap_or("");
    if !cmd.trim().is_empty() {
        let v = does_command(g, Shell::Bash, cmd);
        return if v.is_empty() { vec!["명령 실행하기".into()] } else { v };
    }
    let target = ["path", "file_path", "url", "pid"].into_iter().map(|k| crate::util::st(&input[k])).find(|s| !s.is_empty()).unwrap_or_default();
    let step = super::doing::step_for(tool, input).unwrap_or("연결된 도구 사용하기");
    vec![with(step, &short(g, target))]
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
        "Read" if k == Kind::Secret => make("파일", k.title(), path),
        "Read" => make("파일", "작업 폴더 밖의 파일을 읽어도 될까요", path),
        "Write" => make("파일", "파일을 새로 쓰거나 덮어써도 될까요", format!("{path} · 이미 있는 파일이면 내용이 바뀝니다.")),
        "WebFetch" | "WebSearch" => make("명령", "인터넷에서 찾아봐도 될까요", cut(if s("url").is_empty() { s("query") } else { s("url") }, 160)),
        _ if shell_of(tool, input).is_some() => command_face(g, k, tool, input),
        _ if tool.starts_with("mcp__") => linked_face(tool, input),
        _ => make("명령", "이 동작을 해도 될까요", tool.to_string()),
    };
    if let Some((step, question)) = super::plain::actions::words(tool, input).filter(|_| tool.starts_with("mcp__")) {
        f.what = step.into();
        f.title = question.trim_end_matches('?').into();
        if k == Kind::Outbox {
            f.kind = "보내기".into();
        }
        return f;
    }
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
    let what = if what.is_empty() { pc!("PC 에서 명령을 하나 실행해요.").into() } else { what };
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
            pc!("PC 화면에서")
        } else {
            "브라우저에서"
        };
        let did = ACTS.iter().find(|(re, _)| Regex::new(re).is_ok_and(|r| r.is_match(act))).map_or("화면을 다루려고 해요", |(_, w)| w);
        let url: String = input["url"].as_str().unwrap_or("").chars().take(80).collect();
        let url = if url.is_empty() { url } else { format!(" · {url}") };
        return make("명령", pc!("PC 화면이나 브라우저를 다뤄도 될까요"), format!("{place} {did}{url}"));
    }
    let step = super::doing::step_for(tool, input).unwrap_or("연결된 도구 사용하기");
    make("명령", "연결된 도구를 써도 될까요", step.into())
}
