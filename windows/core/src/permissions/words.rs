//! 글에서 찾는 말들: 비밀 자리, 보관소, 끄기, 코드 속의 지우기·보내기·누르기.
use regex::Regex;
use std::sync::LazyLock;

fn re(s: &str) -> Regex {
    Regex::new(s).unwrap()
}

/// 비밀이 든 자리(윈도우). 길에 빈칸이 있어도 잡아야 해서 따로 둔다. 길은 / 로 바꾼 뒤 본다.
const PLACES: &str = r"/(google/chrome|microsoft/edge|bravesoftware/brave-browser|chromium|vivaldi|naver/naver whale)/user data\b|/opera software/|/mozilla/firefox/profiles|/thunderbird/profiles|\blogin data\b|\blogins\.json|\bkey4\.db|\bcookies(?:\.sqlite)?$|/microsoft/(credentials|protect|vault|crypto|systemcertificates)\b|/system32/config/(sam|security|system)\b|\bntuser\.dat|\bntds\.dit|consolehost_history|/github cli\b|/gh/hosts\.ya?ml\b|/\.codex/auth\.json|/\.claude/\.credentials|\.claude\.json\b|/\.docker/config\.json|/\.kube\b|/\.azure\b|/gcloud/|\brclone\.conf|\bwallet\.dat|\.kdbx\b|\.(pfx|p12|p8|ppk|jks|keystore)\b|[/~]_netrc\b|\bid_(ecdsa|dsa)\b|/\.gemini\b|\bunattend\.xml\b|\bsysprep\.xml\b|/\.git-credential|/\.aider|/\.config/gcloud";
const COMMON: &str = r"keys\.json\b|keybox\.db|plop\.db\b|\.git-credentials|\.npmrc\b|\.pypirc\b|/\.config/gh\b|\.git/config\b";

pub static SECRET: LazyLock<Regex> = LazyLock::new(|| {
    re(&format!(
        r"(?i)\.env\b|secret|credential|telegram\.json|\.key\b|\.pem\b|oauth|token|id_rsa|id_ed25519|\.ssh\b|keychain|password|passwd|\.netrc|\.aws\b|\.gnupg|\.cloudflared|\.gemini\b|{COMMON}|{PLACES}"
    ))
});
/// 띄어쓰기가 든 덩어리(코드, SQL)는 비밀 "파일" 을 가리킬 때만 친다.
pub static SECRET_FILE: LazyLock<Regex> = LazyLock::new(|| {
    re(&format!(
        r"(?i)[\w.~/:-]*(?:secret|credential|token|passw(?:or)?d|oauth)[\w.-]*\.(?:json|txt|env|key|pem|plist|ya?ml|ini|cfg|conf|db|sqlite)\b|(?:^|[^\w$])\.env\b|telegram\.json|(?:/|~)[\w./-]*\.(?:key|pem|p8|p12)\b|id_rsa|id_ed25519|/\.ssh\b|\.netrc|/\.aws\b|\.gnupg|\.cloudflared|keychain|find-(?:generic|internet)-password|access-token\.txt|{COMMON}|{PLACES}"
    ))
});

/// 공백·괄호가 든 파일 이름도 인자 하나다. 코드 한가운데의 item.key 는 이름의 끝이 아니다.
static FILE_END: LazyLock<Regex> = LazyLock::new(|| {
    re(concat!(
        r"(?i)\.(?:key|pem|p8|p12|pfx|ppk|jks|keystore|kdbx|env)(?:\.[\w-]+)*$",
        r"|(?:secret|credential|token|passw(?:or)?d|oauth)[\w. ()\[\]{}-]*\.(?:json|txt|plist|ya?ml|ini|cfg|conf|db|sqlite)$",
    ))
});

/// 브라우저가 로그인과 확장의 자료를 두는 폴더(윈도우)
static BROWSERS: LazyLock<Regex> = LazyLock::new(|| {
    re(concat!(
        r"(?i)/(google/chrome|microsoft/edge|bravesoftware/brave-browser|chromium|vivaldi|naver/naver whale)/(user data\b|userda~\d)|/opera software/|/mozilla/firefox/profiles",
        r"|/appdata/local/(google(/chrome)?|microsoft/edge|bravesoftware(/brave-browser)?|chromium|vivaldi|naver(/naver whale)?)/?$", // 통째로 옮기는 자리
    ))
});

/// 브라우저나 메신저의 자료 폴더를 적었는가. 이름에 빈칸이 있어 길을 빈칸에서 나누면 놓친다.
/// 코드가 조각으로 이어 붙인 것('Library', 'Application Support' · a / 'b')도 한 길로 본다.
pub fn vault(text: &str) -> bool {
    static JOINT: LazyLock<Regex> = LazyLock::new(|| re(r#"["'`]\s*[,/+]\s*["'`]"#));
    static SLASHES: LazyLock<Regex> = LazyLock::new(|| re(r"/{2,}"));
    let w = text.replace("\\ ", " ").replace('\\', "/");
    let w = JOINT.replace_all(&w, "/").replace(['"', '\'', '`'], "/");
    let w = SLASHES.replace_all(&w, "/");
    super::mac::secret(&w) || BROWSERS.is_match(&w)
}

/// 같은 줄에서 변수에 담은 값을 풀어 적은 낱말들. 셸마다 적는 법이 달라 글로 본다: D=…, $d = …, set D=…
/// 여러 번 담았으면 어느 것이 쓰일지 모르니 모두 준다.
pub fn filled(text: &str, word: &str) -> Vec<String> {
    static SET: LazyLock<Regex> = LazyLock::new(|| re(r#"(?:^|[;&|({\s"$])(\w+)\s*=\s*("[^"\n]*"|'[^'\n]*'|[^\s;&|]+)"#));
    static USE: LazyLock<Regex> = LazyLock::new(|| re(r"\$(?:\{(\w+)\}|(\w+))|%(\w+)%"));
    let vals: Vec<(String, &str)> =
        SET.captures_iter(text).map(|c| (c[1].to_lowercase(), c.get(2).map_or("", |m| m.as_str()).trim_matches(['"', '\'']))).collect();
    let (mut out, mut k) = (vec![word.to_string()], 0);
    while k < out.len() && out.len() < 60 {
        let now = out[k].clone();
        for c in USE.captures_iter(&now) {
            let name = c.iter().skip(1).flatten().next().map_or(String::new(), |m| m.as_str().to_lowercase());
            for (_, v) in vals.iter().filter(|(n, _)| *n == name) {
                let next = now.replace(&c[0], v);
                if next.len() < 1000 && !out.contains(&next) {
                    out.push(next);
                }
            }
        }
        k += 1;
    }
    out.split_off(1)
}

/// 확장자 전체를 풀면 인증값을 담은 설정이나 패치도 지나간다.
pub(super) static ORDINARY: LazyLock<Regex> = LazyLock::new(|| {
    re(concat!(
        r"(?i)^(?:(?:design[-_]tokens|tokenizer(?:_config)?)\.json|",
        r"(?:password|token|oauth|secret)[-_ ](?:guide|manual|안내|사용법)\.(?:txt|pdf|html?)|",
        r"(?:password|token|oauth|secret)[-_](?:fix|test|docs)\.(?:diff|patch))$",
    ))
});

/// 비밀 파일이 얽힌 낱말인가.
pub fn secret(word: &str) -> bool {
    let w = word.replace('\\', "/");
    // $env:이름 은 .env 파일이 아니다
    let w = w.replace("$env:", "$").replace("${env:", "${");
    if super::mac::secret(&w) {
        return true;
    }
    if w.contains(|c: char| c.is_whitespace() || "()[]{};".contains(c)) {
        FILE_END.is_match(&w) || SECRET_FILE.is_match(&w) || masked(&w)
    } else {
        SECRET.is_match(&w) || masked(&w)
    }
}

/// .en* 처럼 별표로 적은 비밀 이름. 글자가 둘은 맞아야 친다(* 나 .* 까지 치면 목록 보기마다 묻는다).
fn masked(w: &str) -> bool {
    const NAMES: &[&str] = &[
        ".env",
        ".ssh",
        ".aws",
        ".azure",
        ".kube",
        ".netrc",
        "_netrc",
        ".npmrc",
        ".pypirc",
        ".gnupg",
        ".git-credentials",
        "id_rsa",
        "id_ed25519",
        "id_ecdsa",
        "credentials",
    ];
    let wild = |c: char| matches!(c, '*' | '?' | '[' | ']');
    w.split(['/', ' ']).filter(|p| p.contains(wild) && p.chars().filter(|c| !wild(*c)).count() >= 2).any(|p| {
        let body: String = p
            .chars()
            .map(|c| match c {
                '*' => ".*".into(),
                '?' => ".".into(),
                '[' | ']' | '-' => c.to_string(),
                c => regex::escape(&c.to_string()),
            })
            .collect();
        Regex::new(&format!("(?i)^{body}$")).is_ok_and(|r| NAMES.iter().any(|n| r.is_match(n)))
    })
}

/// 키를 보관소에서 꺼내거나 메모리에서 훔치는 길. 어떤 설정에서도 막는다.
pub static KEYBOX: LazyLock<Regex> = LazyLock::new(|| {
    re(concat!(
        r"(?i)plop-keyhelper|plop\.keybox|\bkeybox\.(?:get|_store_get|_helper)\b|DYLD_INSERT_LIBRARIES|DYLD_LIBRARY_PATH|SecItemCopyMatching|SecKeychainFindGenericPassword|/Library/Keychains/",
        r"|\bsecurity\b[^|;&\n]{0,80}\b(?:find-generic-password|find-internet-password|find-key|dump-keychain|export|unlock-keychain|set-generic-password-partition-list|set-internet-password-partition-list|set-key-partition-list|add-generic-password|delete-generic-password|delete-keychain|import)\b",
        r"|\bCred(?:Read|Enumerate|UIPrompt\w*|Write|Delete)[AW]?\b|\bPasswordVault\b|\bCryptUnprotectData\b|ProtectedData\]?\s*::\s*Unprotect|\bProtectedData\.Unprotect|\bwin32cred\b|\bwin32crypt\b|\bGet-StoredCredential\b|\bvaultcmd\b[^|;&\n]*/list",
        // plop 의 열쇠인 척 미리 심는 것. 앱을 만들며 쓰는 SecItemAdd 는 두고, plop 의 이름과 함께일 때만
        r"|plop-core[\s\S]{0,2000}\bSec(?:Item|KeychainAdd|KeychainItem)[A-Z]?\w*|\bSec(?:Item|KeychainAdd|KeychainItem)[A-Z]?\w*[\s\S]{0,2000}plop-core",
        r"|\bmimikatz\b|\bsekurlsa\b|\blsadump\b|comsvcs(?:\.dll)?\W[^\n]*MiniDump|\bprocdump(?:64)?\b[^|;&\n]*\blsass\b|\blsass\.exe\b|\bLaZagne\b|\bSharpDPAPI\b",
        r"|\breg(?:\.exe)?\W+(?:save|export)\W+[^\n]*\b(?:sam|security|system)\b|keyring\.(?:get|set|delete)_password|\bkeytar\b",
    ))
});

/// 끄면 바깥에서 이 PC 에 닿는 길이나 일하는 AI 가 끊기는 것들.
pub static LIFE: LazyLock<Regex> = LazyLock::new(|| {
    re(concat!(
        r"(?i)claude|anthropic|\bplop\b|plop-core|\bcodex\b|cloudflared|tailscale|screensharing|ARDAgent|RemoteManagement|\bsshd\b|\bopenssh\b|loginwindow|WindowServer|\blaunchd\b|\bTermService\b|\bUmRdpService\b|\bSessionEnv\b|\bWinRM\b",
        r"|\b(?:winlogon|csrss|lsass|services|svchost|smss|wininit|explorer|dwm|system|fontdrvhost|msmpeng|sihost|conhost)(?:\.exe)?$",
        r"|\b(?:RpcSs|DcomLaunch|LSM|Dnscache|Dhcp|NlaSvc|WlanSvc|netprofm|BFE|mpssvc|WinDefend|EventLog|Winmgmt|PlugPlay|Power|ProfSvc|UserManager|CryptSvc)\b",
    ))
});

pub static KILL_WORD: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"(?i)(^|[\s;&|(`'\x22{])(kill|pkill|killall|shutdown|reboot|halt|taskkill|tskill|stop-process|spps|stop-computer|restart-computer|logoff|stop-service|spsv|disable-netadapter)(\.exe)?(\s|$|;|\|)",
    )
});
pub static KILL_CODE: LazyLock<Regex> =
    LazyLock::new(|| re(r"(?i)os\.kill|os\.killpg|psutil|process\.kill\(|SIGKILL|SIGTERM|killall|pkill|taskkill|TerminateProcess|Stop-Process"));
pub static QUIT_SCRIPT: LazyLock<Regex> = LazyLock::new(|| {
    re(r"(?is)claude.{0,200}?\bquit\b|\bquit\b.{0,80}?claude|(system events|loginwindow|finder).{0,200}?\b(restart|shut ?down|log ?out|sleep)\b")
});
pub static RM_WORD: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"(?im)(^|[\s;&|(`{@])(rm|rmdir|unlink|shred|del|erase|rd|ri|remove-item|clear-recyclebin|rimraf)(\.exe)?([\s/]|$)|\]::delete\b|\.delete\(|\bformat\s+[a-z]:",
    )
});
pub static ADMIN_WORD: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"(?i)(^|[\s;&|({])(sudo|gsudo|runas|chmod|chown|kill|pkill|killall|taskkill|reg|schtasks|icacls|takeown|netsh|bcdedit|set-executionpolicy|set-mppreference|add-mppreference|register-scheduledtask|new-service)(\.exe)?\s|-verb\s+runas",
    )
});

/// 무엇을 지우라고 적은 글. 따옴표나 쉼표로 나뉘어 있어도 잡는다("rm", "-rf", …)
pub static VEIL: LazyLock<Regex> = LazyLock::new(|| re(r#"(?i)(?:^|[^\w./~-])(?:rm|rmdir|unlink|shred|srm)[\s,'"]+-?[\w/~.${-]"#));
/// 코드 안에서 지우는 흔적
pub static DEL_CODE: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"(?i)rmtree|os\.remove|os\.unlink|\bunlink\b|os\.rmdir|removedirs|rmSync|unlinkSync|rmdirSync|fs\.rm\b|fs\.unlink|fs\.promises\.rm|File\.delete|FileUtils\.rm|send2trash|empty (the )?trash|\bdelete\s+(every|file|folder|item|\()|\bDeleteFile[AW]?\b|SHFileOperation|\bshutil\.move\(|\.rmdir\(|Remove-Item|\brimraf\b",
    )
});
/// 코드 안에서 다른 명령을 돌리는 흔적
pub static RUN_CODE: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"(?i)subprocess|os\.system|os\.popen|os\.exec|os\.spawn|os\.startfile|child_process|execSync|spawnSync|\bspawn\(|\bsystem\(|do shell script|pty\.spawn|Kernel\.exec|shell_exec|\bctypes\b|\bwinreg\b|win32com|win32api|\bexec\(|\beval\(|__import__|importlib|getattr\(|Deno\.Command|Bun\.spawn|\bcompile\(|codecs\.decode|b64decode|fromhex|Buffer\.from|atob\(|\bpickle\b|marshal\.loads|process\.binding",
    )
});
/// 코드 안에서 바깥으로 보내는 흔적
pub static SEND_CODE: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"(?i)requests\.(post|put|patch|delete)|httpx\.(post|put|patch|delete)|urlopen\([^)]*data\s*=|Request\([^)]*data\s*=|method\s*[:=]\s*['\x22](POST|PUT|PATCH|DELETE)|smtplib|ftplib|paramiko|socket\.(socket|create_connection)|net\.(connect|createConnection)|\.sendmail\(|http\.client|websocket",
    )
});
pub static WRITE_CODE: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"(?i)open\([^)]*['\x22][wax]|write_text|write_bytes|\.write\(|shutil\.|os\.(?:rename|replace|remove|unlink|makedirs|mkdir|system|chmod|rmdir)|subprocess|Popen|writeFile|appendFile|fs\.(?:write|rename|cp|copy|mkdir|rm|unlink)|>>?\s*\S|createWriteStream|\.touch\(|\.mkdir\(|\.rename\(|\.replace\(",
    )
});
pub static PRESS_CODE: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"(?i)pyautogui|pynput|pywinauto|uiautomation|CGEventPost|CGEventCreate|cliclick|\bSendKeys\b|\bSendWait\b|\bSendInput\b|\bmouse_event\b|\bkeybd_event\b|\bSetCursorPos\b|AutoHotkey|\bAutoIt|InvokePattern|WScript\.Shell[^\n]*AppActivate",
    )
});
pub static PRESS_SCRIPT: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)\b(click|keystroke|key code|key down|key up|perform action|set value|pick)\b"));
/// 메일 프로그램을 부리는 흔적(다른 사람에게 간다)
pub static MAIL_CODE: LazyLock<Regex> =
    LazyLock::new(|| re(r"(?i)Outlook\.Application|Send-MailMessage|smtplib|\bSmtpClient\b|MAPI\.Session|CDO\.Message|\bmailto:|nodemailer"));
/// 받아서 바로 돌리는 설치
pub static PIPE_RUN: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"(?is)\b(curl|wget|irm|iwr|invoke-webrequest|invoke-restmethod|downloadstring)\b[^\n]*\|\s*(ba|z|da|k)?(sh|iex|invoke-expression|powershell|pwsh|python3?|node)\b|\b(iex|invoke-expression)\b[^\n]*(downloadstring|\birm\b|\biwr\b|invoke-webrequest|invoke-restmethod|curl)|\bclaude\s+(mcp\s+add|plugin)|-m\s+pip\s+install\b",
    )
});
pub static SHELL_FED: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"(?i)\|\s*(ba|z|da|k)?sh(\.exe)?\b\s*(-s\b)?\s*($|[;&|\n])|\|\s*(powershell|pwsh|cmd)(\.exe)?\b[^|;&\n]*(-\s*$|-command\s+-|$)|\|\s*(python3?|node|perl|ruby)(\.exe)?\s*(-\s*)?($|[;&|\n])",
    )
});

/// 글에 이 말이 따로 떨어져 있는가(숫자나 이름이 이어지면 아니다).
pub fn has_word(text: &str, word: &str) -> bool {
    let side = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '.');
    !word.is_empty() && text.match_indices(word).any(|(i, w)| !side(text[..i].chars().next_back()) && !side(text[i + w.len()..].chars().next()))
}

/// 글에 이 폴더가 보이는가. 이름이 더 이어지는 다른 폴더(plop-ios)는 치지 않는다.
pub fn has_path(text: &str, path: &str) -> bool {
    text.match_indices(path).any(|(i, p)| {
        let after = text[i + p.len()..].chars().next();
        let before = text[..i].chars().next_back();
        !after.is_some_and(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '.'))
            && !(path.starts_with(|c: char| c.is_alphanumeric()) && before.is_some_and(|c| c.is_alphanumeric()))
    })
}
