//! 프로그램 묶음: 무엇이 지우고, 끄고, 보내고, 읽기만 하는가. 이름은 소문자이고 확장자는 뗀 것이다.
use super::{Prog, JOIN};
use regex::Regex;
use std::sync::LazyLock;

pub const DELETE: &[&str] = &[
    "rm",
    "rmdir",
    "unlink",
    "shred",
    "srm",
    "trash",
    "truncate",
    "del",
    "erase",
    "rd",
    "remove-item",
    "clear-item",
    "clear-recyclebin",
    "sdelete",
    "sdelete64",
    "deltree",
    "rimraf",
];
/// 관리자, 권한, 자동 실행, 전원, 네트워크, 디스크, 보안 설정
pub const SYSTEM: &[&str] = &[
    "sudo",
    "su",
    "gsudo",
    "runas",
    "chmod",
    "chown",
    "chgrp",
    "chflags",
    "kill",
    "pkill",
    "killall",
    "diskutil",
    "dd",
    "mkfs",
    "newfs",
    "shutdown",
    "reboot",
    "halt",
    "crontab",
    "csrutil",
    "spctl",
    "tccutil",
    "security",
    "pmset",
    "networksetup",
    "scutil",
    "systemsetup",
    "dscl",
    "nvram",
    "visudo",
    "launchctl",
    "defaults",
    "systemctl",
    "service",
    // 윈도우
    "reg",
    "regedit",
    "regini",
    "schtasks",
    "at",
    "sc",
    "net",
    "net1",
    "netsh",
    "taskkill",
    "tskill",
    "bcdedit",
    "bcdboot",
    "bootrec",
    "vssadmin",
    "wbadmin",
    "diskpart",
    "diskshadow",
    "format",
    "convert",
    "icacls",
    "cacls",
    "xcacls",
    "takeown",
    "setx",
    "powercfg",
    "fsutil",
    "mountvol",
    "subst",
    "label",
    "chkdsk",
    "sfc",
    "dism",
    "wevtutil",
    "wmic",
    "secedit",
    "gpupdate",
    "auditpol",
    "cipher",
    "compact",
    "manage-bde",
    "slmgr",
    "logoff",
    "tsdiscon",
    "tscon",
    "change",
    "rundll32",
    "regsvr32",
    "mshta",
    "installutil",
    "msconfig",
    "pnputil",
    "devcon",
    "netcfg",
    "route",
    "assoc",
    "ftype",
    "ntdsutil",
    "cmdkey",
    "vaultcmd",
    "bitsadmin",
    "w32tm",
    "tzutil",
    "set-date",
    "[kill]",
    "[env]",
    // PowerShell
    "stop-process",
    "stop-service",
    "start-service",
    "restart-service",
    "set-service",
    "new-service",
    "remove-service",
    "suspend-service",
    "resume-service",
    "stop-computer",
    "restart-computer",
    "rename-computer",
    "add-computer",
    "remove-computer",
    "set-executionpolicy",
    "set-acl",
    "set-itemproperty",
    "new-itemproperty",
    "remove-itemproperty",
    "rename-itemproperty",
    "copy-itemproperty",
    "move-itemproperty",
    "clear-itemproperty",
    "register-scheduledtask",
    "unregister-scheduledtask",
    "set-scheduledtask",
    "enable-scheduledtask",
    "disable-scheduledtask",
    "start-scheduledtask",
    "stop-scheduledtask",
    "register-scheduledjob",
    "unregister-scheduledjob",
    "set-mppreference",
    "add-mppreference",
    "remove-mppreference",
    "set-netfirewallprofile",
    "set-netfirewallrule",
    "new-netfirewallrule",
    "remove-netfirewallrule",
    "enable-netfirewallrule",
    "disable-netfirewallrule",
    "disable-netadapter",
    "enable-netadapter",
    "restart-netadapter",
    "set-netadapter",
    "set-netipaddress",
    "new-netipaddress",
    "remove-netipaddress",
    "set-dnsclientserveraddress",
    "new-netroute",
    "remove-netroute",
    "new-localuser",
    "remove-localuser",
    "set-localuser",
    "enable-localuser",
    "disable-localuser",
    "add-localgroupmember",
    "remove-localgroupmember",
    "clear-eventlog",
    "clear-disk",
    "initialize-disk",
    "format-volume",
    "remove-partition",
    "set-partition",
    "resize-partition",
    "new-partition",
    "set-disk",
    "set-volume",
    "disable-computerrestore",
    "enable-computerrestore",
    "checkpoint-computer",
    "restore-computer",
    "enable-windowsoptionalfeature",
    "disable-windowsoptionalfeature",
    "enable-psremoting",
    "disable-psremoting",
    "set-timezone",
    "set-psrepository",
    "register-psrepository",
    "enable-bitlocker",
    "disable-bitlocker",
    "suspend-bitlocker",
    "new-psdrive",
    "remove-psdrive",
    "remove-ciminstance",
    "set-ciminstance",
    "new-ciminstance",
    "remove-wmiobject",
    "set-wmiinstance",
    "debug-process",
    "clear-history",
    "set-winuserlanguagelist",
    "set-culture",
];
/// 화면과 앱
pub const APPS: &[&str] = &[
    "osascript",
    "open",
    "screencapture",
    "shortcuts",
    "cliclick",
    "automator",
    "start-process",
    "explorer",
    "invoke-item",
    "snippingtool",
    "control",
    "taskmgr",
    "notepad",
    "code",
    "nircmd",
    "out-gridview",
    "out-printer",
    "chrome",
    "msedge",
    "firefox",
    "get-clipboard",
    "set-clipboard",
];
pub const INSTALLERS: &[&str] = &[
    "brew", "npm", "pnpm", "yarn", "pip", "pipx", "uv", "gem", "cargo", "go", "mas", "port", "conda", "mamba", "apt", "apt-get", "winget", "choco", "scoop",
    "dotnet", "bun", "deno", "vcpkg", "nuget", "code",
];
/// 부르기만 해도 설치인 것
pub const SETUP: &[&str] = &[
    "msiexec",
    "install-module",
    "install-package",
    "install-script",
    "add-appxpackage",
    "add-appxprovisionedpackage",
    "update-module",
    "npx",
    "bunx",
    "uvx",
    "add-windowscapability",
    "wusa",
    "cinst",
    "cup",
    "install-psresource",
];
pub const WEB: &[&str] = &["curl", "wget", "http", "https", "lynx", "invoke-webrequest", "invoke-restmethod", "start-bitstransfer"];
pub const SEND: &[&str] = &[
    "scp",
    "sftp",
    "ftp",
    "mail",
    "sendmail",
    "mailx",
    "nc",
    "ncat",
    "ssh",
    "telnet",
    "send-mailmessage",
    "pscp",
    "psftp",
    "plink",
    "putty",
    "tftp",
    "rclone",
    "invoke-command",
    "enter-pssession",
    "new-pssession",
    "winrs",
    "psexec",
    "psexec64",
    "msg",
    "blat",
    "aws",
    "gcloud",
    "az",
    "azcopy",
    "gsutil",
    "vercel",
    "netlify",
    "firebase",
    "heroku",
    "wrangler",
    "ngrok",
    "twine",
    "[send]",
];
pub const CODERS: &[&str] = &["python", "node", "perl", "ruby", "php", "osascript", "deno", "bun", "lua", "tsx", "ts-node"];
pub const SHELLS: &[&str] = &["sh", "bash", "zsh", "dash", "ksh", "git-bash"];
/// 글이나 파일로 받은 명령을 돌리는 껍질
pub const HOSTS: &[&str] = &["powershell", "pwsh", "cmd", "wscript", "cscript", "source", "."];
pub const WRAPPERS: &[&str] = &[
    "xargs",
    "env",
    "nohup",
    "time",
    "command",
    "exec",
    "nice",
    "caffeinate",
    "timeout",
    "gtimeout",
    "sudo",
    "gsudo",
    "arch",
    "stdbuf",
    "builtin",
    "parallel",
    "winpty",
    "busybox",
    "setsid",
    "measure-command",
];
pub const QUIET: &[&str] = &[
    "cd",
    "echo",
    "printf",
    "true",
    "false",
    ":",
    "test",
    "[",
    "[[",
    "sleep",
    "wait",
    "export",
    "set",
    "unset",
    "local",
    "pushd",
    "popd",
    "read",
    "shift",
    "return",
    "exit",
    "break",
    "continue",
    "pwd",
    "date",
    "chdir",
    "declare",
    "readonly",
    "let",
    "shopt",
    "ulimit",
    "umask",
    "time",
    "cls",
    "ver",
    "vol",
    "set-location",
    "push-location",
    "pop-location",
    "get-location",
    "write-output",
    "write-host",
    "write-error",
    "write-warning",
    "write-verbose",
    "write-debug",
    "write-information",
    "write-progress",
    "start-sleep",
    "set-strictmode",
    "set-variable",
    "new-variable",
    "clear-variable",
    "remove-variable",
    "clear-host",
    "out-null",
    "out-host",
    "out-default",
    "read-host",
    "wait-process",
    "wait-job",
    "foreach-object",
    "where-object",
    "set-psreadlineoption",
    "chcp",
];
/// 아무것도 바꾸지 않는 프로그램(인자는 reads 가 따로 본다)
const READERS: &[&str] = &[
    "ls",
    "stat",
    "file",
    "du",
    "df",
    "basename",
    "dirname",
    "realpath",
    "readlink",
    "which",
    "whereis",
    "type",
    "tree",
    "wc",
    "find",
    "whoami",
    "uname",
    "cat",
    "head",
    "tail",
    "grep",
    "egrep",
    "fgrep",
    "rg",
    "ag",
    "sort",
    "uniq",
    "cut",
    "tr",
    "diff",
    "cmp",
    "comm",
    "md5",
    "md5sum",
    "shasum",
    "sha1sum",
    "sha256sum",
    "nl",
    "sw_vers",
    "id",
    "hostname",
    "ps",
    "pgrep",
    "lsof",
    "mdls",
    "mdfind",
    "xxd",
    "hexdump",
    "od",
    "strings",
    "jq",
    "sed",
    "awk",
    "gawk",
    "column",
    "fold",
    "rev",
    "tac",
    "less",
    "more",
    "env",
    "printenv",
    "uptime",
    "vm_stat",
    "top",
    "system_profiler",
    "ioreg",
    "otool",
    "nm",
    "plutil",
    "sips",
    "seq",
    "expr",
    "bc",
    "locale",
    "groups",
    "netstat",
    "lsappinfo",
    "cygpath",
    "nproc",
    "free",
    "paste",
    "join",
    "base64",
    "arch",
    "tty",
    "fd",
    "bat",
    "eza",
    "ldd",
    // 윈도우
    "dir",
    "where",
    "findstr",
    "fc",
    "comp",
    "tasklist",
    "systeminfo",
    "ipconfig",
    "ping",
    "tracert",
    "pathping",
    "nslookup",
    "arp",
    "getmac",
    "driverquery",
    "query",
    "quser",
    "qwinsta",
    "qprocess",
    "openfiles",
    "attrib",
    "certutil",
    "clip",
    // PowerShell
    "get-childitem",
    "get-item",
    "get-content",
    "get-process",
    "get-service",
    "get-command",
    "get-help",
    "get-member",
    "get-date",
    "get-host",
    "get-variable",
    "get-alias",
    "get-module",
    "get-psdrive",
    "get-itemproperty",
    "get-itempropertyvalue",
    "get-filehash",
    "get-acl",
    "get-history",
    "get-random",
    "get-culture",
    "get-uiculture",
    "get-timezone",
    "get-computerinfo",
    "get-hotfix",
    "get-package",
    "get-ciminstance",
    "get-wmiobject",
    "get-cimclass",
    "get-eventlog",
    "get-winevent",
    "get-nettcpconnection",
    "get-netudpendpoint",
    "get-netipaddress",
    "get-netipconfiguration",
    "get-netadapter",
    "get-netroute",
    "get-dnsclientcache",
    "get-dnsclientserveraddress",
    "get-disk",
    "get-volume",
    "get-partition",
    "get-physicaldisk",
    "get-scheduledtask",
    "get-scheduledtaskinfo",
    "get-executionpolicy",
    "get-job",
    "get-unique",
    "get-uptime",
    "get-verb",
    "get-appxpackage",
    "get-installedmodule",
    "get-printer",
    "get-pnpdevice",
    "get-mpcomputerstatus",
    "get-netfirewallrule",
    "get-netfirewallprofile",
    "get-localuser",
    "get-localgroup",
    "get-localgroupmember",
    "get-windowsoptionalfeature",
    "get-counter",
    "get-error",
    "get-startapps",
    "get-psreadlineoption",
    "find-module",
    "find-package",
    "select-string",
    "select-object",
    "select-xml",
    "sort-object",
    "group-object",
    "measure-object",
    "compare-object",
    "format-table",
    "format-list",
    "format-wide",
    "format-custom",
    "format-hex",
    "out-string",
    "convertto-json",
    "convertfrom-json",
    "convertto-csv",
    "convertfrom-csv",
    "convertto-html",
    "convertto-xml",
    "import-csv",
    "import-powershelldatafile",
    "test-path",
    "test-json",
    "resolve-path",
    "split-path",
    "join-path",
    "convert-path",
    "receive-job",
    "new-timespan",
    "new-guid",
    "[read]",
    "test-connection",
    "test-netconnection",
    "resolve-dnsname",
    "tee-object",
    "new-object",
    "add-member",
    "start-job",
    "start-threadjob",
    "stop-job",
    "remove-job",
];
const GIT_READ: &[&str] = &[
    "status",
    "log",
    "diff",
    "show",
    "branch",
    "remote",
    "rev-parse",
    "ls-files",
    "describe",
    "blame",
    "shortlog",
    "tag",
    "ls-tree",
    "cat-file",
    "reflog",
    "grep",
    "for-each-ref",
    "merge-base",
    "name-rev",
    "rev-list",
    "count-objects",
    "check-ignore",
    "version",
    "help",
    "whatchanged",
    "ls-remote",
];
/// 하위 명령마다 읽기만 하는 것
const SUB_READ: &[(&str, &[&str])] = &[
    ("launchctl", &["list", "print", "print-disabled", "print-cache", "blame"]),
    ("defaults", &["read", "domains", "find", "read-type"]),
    ("brew", &["list", "info", "--version", "--prefix", "outdated", "config", "doctor", "leaves", "deps", "search"]),
    ("pip", &["list", "show", "freeze", "--version", "check"]),
    ("npm", &["ls", "list", "view", "--version", "outdated", "root", "prefix"]),
    ("pnpm", &["ls", "list", "outdated", "root"]),
    ("diskutil", &["list", "info"]),
    ("lms", &["ps", "ls", "status", "version"]),
    ("docker", &["ps", "images", "version", "info", "logs", "inspect"]),
    (
        "gh",
        &[
            "auth status",
            "pr list",
            "pr view",
            "pr status",
            "pr diff",
            "pr checks",
            "issue list",
            "issue view",
            "repo view",
            "run list",
            "run view",
            "release list",
            "release view",
        ],
    ),
    ("xcrun", &["--find", "--show-sdk-path", "simctl list"]),
    ("tailscale", &["status", "ip"]),
    ("pmset", &["-g"]),
    ("networksetup", &["-listallhardwareports", "-getinfo"]),
    ("scutil", &["--get", "--dns"]),
    ("security", &[]),
    ("sqlite3", &["-readonly"]),
    ("systemctl", &["status", "list-units", "is-active", "show"]),
    // 윈도우
    ("reg", &["query", "compare"]),
    ("sc", &["query", "queryex", "qc", "qdescription", "qfailure", "sdshow", "enumdepend"]),
    ("schtasks", &["/query"]),
    ("netsh", &["show", "interface show", "wlan show", "advfirewall show", "interface ipv4 show", "winhttp show", "int show"]),
    ("net", &["view", "statistics", "config"]),
    (
        "powercfg",
        &[
            "/list",
            "/l",
            "/query",
            "/q",
            "/a",
            "/availablesleepstates",
            "/getactivescheme",
            "/lastwake",
            "/requests",
            "/devicequery",
            "-list",
            "-l",
            "-query",
            "-q",
            "-a",
        ],
    ),
    ("winget", &["list", "search", "show", "--version", "--info", "source list", "features"]),
    ("choco", &["list", "search", "info", "outdated", "--version"]),
    ("scoop", &["list", "search", "info", "status", "which", "help"]),
    ("dotnet", &["--info", "--version", "--list-sdks", "--list-runtimes"]),
    ("fsutil", &["fsinfo", "volume diskfree", "volume list", "file layout", "dirty query"]),
    ("bcdedit", &["/enum"]),
    ("vssadmin", &["list"]),
    ("wevtutil", &["el", "gl", "qe", "gli", "enum-logs", "query-events"]),
    ("dism", &["/?"]),
    ("wsl", &["--list", "-l", "--status", "--version", "--help"]),
    ("wmic", &[]),
    ("route", &["print"]),
    ("w32tm", &["/query", "/tz"]),
    ("tzutil", &["/g", "/l"]),
    ("assoc", &[]),
    ("ftype", &[]),
    ("cmdkey", &[]),
    ("mountvol", &["/l"]),
    ("manage-bde", &["-status"]),
    ("pnputil", &["/enum-drivers", "/enum-devices"]),
    ("change", &[]),
    ("code", &["--version", "--list-extensions"]),
];
pub const SUBCMD: &[&str] = &[
    "git",
    "npm",
    "npx",
    "pnpm",
    "yarn",
    "brew",
    "pip",
    "uv",
    "gh",
    "docker",
    "cargo",
    "launchctl",
    "defaults",
    "xcrun",
    "xcodebuild",
    "swift",
    "lms",
    "tailscale",
    "winget",
    "choco",
    "scoop",
    "dotnet",
    "reg",
    "sc",
    "schtasks",
    "netsh",
    "net",
    "wsl",
    "bun",
    "deno",
    "go",
];
const VERSION_ONLY: &[&str] = &["--version", "-v", "-V", "version", "--help", "-h", "/?", "-version"];
const FIND_BAD: &[&str] = &["-delete", "-fls", "-fprint", "-fprint0", "-fprintf"];
/// 파일을 만들고 옮기는 일만 하는 것
pub const FILERS: &[&str] = &[
    "mkdir",
    "touch",
    "cp",
    "mv",
    "tee",
    "ln",
    "install",
    "chmod",
    "copy",
    "xcopy",
    "robocopy",
    "move",
    "ren",
    "rename",
    "md",
    "mklink",
    "new-item",
    "copy-item",
    "move-item",
    "rename-item",
    "set-content",
    "add-content",
    "clear-content",
    "out-file",
    "tee-object",
    "export-csv",
    "export-clixml",
    "start-transcript",
    "stop-transcript",
    "expand-archive",
    "compress-archive",
    "set-item",
    "attrib",
    "[file]",
];

pub fn has(list: &[&str], name: &str) -> bool {
    list.contains(&name)
}

/// 우리가 이름을 아는 프로그램인가.
pub fn known(name: &str) -> bool {
    [DELETE, SYSTEM, APPS, INSTALLERS, SETUP, WEB, SEND, CODERS, SHELLS, HOSTS, WRAPPERS, QUIET, READERS, SUBCMD, FILERS].iter().any(|l| l.contains(&name))
}

/// 글로 준 코드를 돌리는 표시인가(-c, -e, --eval, -).
pub fn inline_flag(a: &str) -> bool {
    matches!(a, "-c" | "-e" | "--eval" | "-" | "-p" | "--print" | "-pe" | "-E" | "-r" | "-ne" | "-n" | "-pi" | "eval" | "-lc")
}

/// 빼기로 시작하지 않는 인자.
pub fn plain(args: &[String]) -> Vec<&str> {
    args.iter().map(String::as_str).filter(|a| !a.starts_with('-')).collect()
}

/// git -C 폴더, -c 값 처럼 하위 명령 앞에 붙는 것을 뗀다.
pub fn git_args(args: &[String]) -> Vec<String> {
    let mut k = 0;
    while let Some(a) = args.get(k) {
        match a.as_str() {
            "-C" | "-c" | "--git-dir" | "--work-tree" | "--namespace" => k += 2,
            a if a.starts_with("--git-dir=")
                || a.starts_with("--work-tree=")
                || matches!(a, "--no-pager" | "-P" | "--paginate" | "-p" | "--bare" | "--no-optional-locks") =>
            {
                k += 1
            }
            _ => break,
        }
    }
    args.get(k..).unwrap_or(&[]).to_vec()
}

/// 하위 명령을 붙인 이름(git push 처럼).
pub fn sub(p: &Prog) -> String {
    let args = if p.name == "git" { git_args(&p.args) } else { p.args.clone() };
    if let Some(first) = plain(&args).first().filter(|_| has(SUBCMD, &p.name)) {
        return format!("{} {first}", p.name);
    }
    if p.name == "python" {
        if let Some(m) = p.args.iter().position(|a| a == "-m").and_then(|k| p.args.get(k + 1)) {
            return format!("python -m {m}");
        }
    }
    p.name.clone()
}

/// git 의 설정 가운데 다른 프로그램을 부르지 않는 것. 나머지(core.pager, alias.*, core.hooksPath …)는 git 을 부를 때 아무 명령이나 돌릴 수 있다.
fn calm_setting(pair: &str) -> bool {
    static CALM: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)^(color\.|user\.(name|email)|advice\.|core\.(quotepath|autocrlf|longpaths|eol|safecrlf|precomposeunicode|filemode|ignorecase|abbrev|bare|symlinks)|init\.defaultbranch|safe\.directory|http\.(postbuffer|version|lowspeed\w*)|log\.|diff\.(renames|renamelimit|algorithm|context)|status\.|commit\.gpgsign=false|pull\.|push\.(default|autosetupremote)|fetch\.|i18n\.|merge\.(conflictstyle|ff)|rebase\.(autostash|autosquash)|branch\.[^=]*\.(remote|merge)|column\.|gc\.auto|protocol\.version|remote\.[^=.]*\.(fetch|url))").unwrap()
    });
    CALM.is_match(pair)
}

/// git 이 다른 프로그램을 부르게 만드는 설정을 끼워 넣는가: git -c core.pager=…, git config alias.x '!…'
pub fn git_twisted(p: &Prog) -> bool {
    if p.name != "git" {
        return false;
    }
    let lead = p.args.len() - git_args(&p.args).len();
    let given = p.args[..lead].iter().zip(p.args.iter().skip(1)).any(|(a, v)| a == "-c" && !calm_setting(v));
    let args = git_args(&p.args);
    let rest = plain(&args);
    let sets = rest.first() == Some(&"config") && !git_reads(&p.args);
    given
        || p.args
            .iter()
            .any(|a| a.starts_with("--config-env") || a.starts_with("--exec-path=") || a.starts_with("--upload-pack") || a.starts_with("--receive-pack"))
        || sets && rest.iter().skip(1).any(|k| k.contains('.') && !calm_setting(k)) && rest.len() > 2
}

static SED: LazyLock<Regex> = LazyLock::new(|| {
    let addr = r"(?:\d+|\$|/(?:\\.|[^/\\\n])*/I?)";
    Regex::new(&format!(r"^\s*(?:{addr}(?:\s*,\s*{addr})?\s*!?)?\s*(?:[pdq=]|s/(?:\\.|[^/\\\n])*/(?:\\.|[^/\\\n])*/[gpI0-9]*)\s*$")).unwrap()
});

/// awk 대본이 다른 명령을 돌리거나 파일로 쓰는가.
static AWK_ACTS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?s)system\s*\(|getline|\bprintf?\b[^;}\n]*[>|]|\|\s*&|@load|@include|(^|\s)(-i|-f|-l|--file|--include|--load|-E|--exec)\b").unwrap()
});
/// sed 대본이 명령을 돌리거나(e) 다른 파일에 쓰는가(w).
static SED_ACTS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[/|,#@!~%:_][gpiImM0-9]*[ew][gpiImM0-9]*(\s*($|[;}\n])|\s+\S)|(^|[;{\n]|[0-9$]\s*)\s*[ewW](\s|$)").unwrap());

/// 읽기만 하던 프로그램이 다른 것을 돌리거나 쓰게 하는 표시가 붙었는가. 이름만 보고 기억하면 새므로 늘 묻는다.
pub fn odd_reader(p: &Prog) -> bool {
    match p.name.as_str() {
        "sed" => {
            plain(&p.args)
                .iter()
                .chain(p.args.iter().filter(|a| a.starts_with("--expression=")).map(|a| &a[13..]).collect::<Vec<_>>().iter())
                .any(|a| SED_ACTS.is_match(a))
                || p.args.iter().any(|a| a == "-f" || a.starts_with("--file"))
        }
        "attrib" | "tee-object" | "clip" | "ipconfig" | "arp" | "hostname" | "locale" | "plutil" | "sips" | "certutil" => false,
        n => has(READERS, n) && !reads(p) && !SUB_READ.iter().any(|(s, _)| *s == n),
    }
}

/// 표준 입력으로 받은 글을 코드로 돌리는가: … | bash, python < a.txt. 돌릴 파일도 코드도 적지 않은 껍질이다.
pub fn runs_input(p: &Prog, fed: bool) -> bool {
    let shell = has(SHELLS, &p.name) || matches!(p.name.as_str(), "powershell" | "pwsh" | "cmd");
    let coder = has(CODERS, &p.name) && p.name != "osascript";
    if !(shell || coder && !fed) || reads(p) {
        return false; // 이어 적은 글(<<)을 받는 코드는 글이 보이므로 따로 가린다
    }
    let bare = p.args.iter().all(|a| a.starts_with('-') || a.starts_with('/') && shell);
    bare && !p.args.iter().any(|a| inline_flag(a) && a != "-" || a == "-m" || a.starts_with("--eval"))
}

/// sed 가 읽기만 하는가: 아는 옵션과 아는 대본만. 하나라도 모르면 아니다.
fn sed_reads(args: &[String]) -> bool {
    let (mut scripts, mut files, mut i) = (vec![], vec![], 0);
    while i < args.len() {
        let a = args[i].as_str();
        match a {
            "--quiet" | "--silent" | "--regexp-extended" | "--separate" | "--unbuffered" | "--null-data" | "--posix" => {}
            "-e" | "--expression" => {
                let Some(s) = args.get(i + 1) else { return false };
                scripts.push(s.clone());
                i += 1;
            }
            _ if a.starts_with("--expression=") => scripts.push(a["--expression=".len()..].to_string()),
            _ if a.starts_with("-e") => scripts.push(a[2..].to_string()),
            _ if a.starts_with('-') && a.len() > 1 => {
                if a.starts_with("--") || a[1..].chars().any(|c| !"nErsuz".contains(c)) {
                    return false;
                }
            }
            _ => files.push(a.to_string()),
        }
        i += 1;
    }
    if scripts.is_empty() {
        if files.is_empty() {
            return false;
        }
        scripts.push(files.remove(0));
    }
    scripts.iter().all(|s| !s.trim().is_empty() && s.split(';').filter(|c| !c.trim().is_empty()).all(|c| SED.is_match(c)))
}

fn git_reads(args: &[String]) -> bool {
    let lead = args.len() - git_args(args).len();
    if args[..lead].iter().zip(args.iter().skip(1)).any(|(a, v)| a == "-c" && !calm_setting(v)) {
        return false;
    }
    let args = git_args(args);
    let rest = plain(&args);
    let Some(first) = rest.first() else { return true };
    let two = |t: &str| rest.get(1) == Some(&t);
    // 읽기 명령이라도 결과를 파일로 쓰거나 다른 프로그램을 부르는 표시가 있으면 아니다
    if args.iter().any(|a| a.starts_with("--output") || a == "--ext-diff" || a.starts_with("--open-files-in-pager") || a.starts_with("-O")) {
        return false;
    }
    match *first {
        "stash" => two("list") || two("show"),
        "config" => args.iter().any(|a| matches!(a.as_str(), "--get" | "--list" | "-l" | "--get-all" | "--get-regexp")) || two("get") || two("list"),
        "worktree" => two("list"),
        "remote" => rest.len() == 1 || two("show") || two("get-url"),
        "branch" | "tag" => {
            rest.len() == 1
                && !args.iter().any(|a| matches!(a.as_str(), "-d" | "-D" | "--delete" | "-m" | "-M" | "-f" | "--unset-upstream" | "--edit-description"))
                || args.iter().any(|a| a == "--list" || a == "-l" || a == "--contains")
        }
        "reflog" => !two("expire") && !two("delete"),
        f => has(GIT_READ, f),
    }
}

/// 이 프로그램이 아무것도 바꾸지 않는가.
pub fn reads(p: &Prog) -> bool {
    let (name, args) = (p.name.as_str(), &p.args);
    let any = |list: &[&str]| args.iter().any(|a| list.contains(&a.to_lowercase().as_str()));
    let starts = |t: &str| args.iter().any(|a| a.to_lowercase().starts_with(t));
    if has(QUIET, name) {
        return true;
    }
    if has(WRAPPERS, name) && name != "sudo" && name != "gsudo" {
        return true; // 감싼 안쪽은 따로 목록에 있다
    }
    if !args.is_empty()
        && args.iter().all(|a| VERSION_ONLY.contains(&a.as_str()))
        && !has(DELETE, name)
        && !(has(SYSTEM, name) && args.iter().any(|a| a != "/?" && a != "--help"))
    {
        return true;
    }
    if name == "git" {
        return git_reads(args);
    }
    if let Some((_, subs)) = SUB_READ.iter().find(|(n, _)| *n == name) {
        return sub_reads(name, args, subs);
    }
    if !has(READERS, name) {
        return false;
    }
    match name {
        "find" => !args.iter().any(|a| FIND_BAD.contains(&a.as_str())),
        "fd" => !any(&["-x", "--exec", "-X", "--exec-batch"]) && !args.iter().any(|a| a == "-X"),
        "rg" => !starts("--pre") && !starts("--hostname-bin"),
        "sed" => sed_reads(args),
        "sort" => {
            !args.iter().any(|a| a.starts_with("-o") || a.starts_with("--output") || a.to_lowercase().starts_with("/o") || a.starts_with("--compress-program"))
        }
        "awk" | "gawk" => !AWK_ACTS.is_match(&args.join(" ")),
        "tree" => !any(&["-o"]),
        "top" => args.iter().any(|a| a == "-l" || a == "-b" || a == "-bn1"),
        "plutil" => any(&["-p", "-lint"]),
        "sips" => args.iter().any(|a| a == "-g") && !args.iter().any(|a| matches!(a.as_str(), "-s" | "-o" | "--out")),
        "uniq" => plain(args).len() < 2,
        "xxd" => !starts("-r") && plain(args).len() < 2,
        "ipconfig" => !["/release", "/renew", "/flushdns", "/registerdns", "/setclassid"].iter().any(|t| starts(t)),
        "certutil" => starts("-hashfile") || starts("/hashfile") || starts("-dump") || starts("/dump"),
        "attrib" => !args.iter().any(|a| a.starts_with(['+', '-'])),
        "arp" => !any(&["-s", "-d", "/s", "/d"]),
        "openfiles" => !starts("/disconnect") && !starts("/local"),
        "hostname" | "locale" => args.is_empty() || args.iter().all(|a| a.starts_with('-')),
        "tee-object" => starts("-variable"),
        "new-object" => calm_object(args),
        "clip" => false,
        _ => true,
    }
}

fn sub_reads(name: &str, args: &[String], subs: &[&str]) -> bool {
    if name == "sqlite3" {
        return args.iter().any(|a| a == "-readonly");
    }
    let low: Vec<String> = args.iter().map(|a| a.to_lowercase()).collect();
    if matches!(name, "assoc" | "ftype") {
        return low.iter().all(|a| !a.contains('='));
    }
    if name == "cmdkey" {
        return low.iter().all(|a| a.trim_start_matches(['/', '-']).starts_with("list"));
    }
    if name == "wmic" {
        return low.iter().any(|a| a == "get" || a == "list")
            && !low.iter().any(|a| {
                matches!(a.as_str(), "call" | "delete" | "set" | "create") || a.starts_with("/node") || a.starts_with("/output") || a.starts_with("/append")
            });
    }
    if name == "net" {
        let first = low.first().map_or("", String::as_str);
        return subs.contains(&first) || matches!(first, "user" | "localgroup" | "share" | "use" | "start" | "accounts") && low.len() == 1;
    }
    if name == "netsh" {
        return low.iter().any(|a| a == "show")
            && !low.iter().any(|a| matches!(a.as_str(), "set" | "add" | "delete" | "reset" | "-f" | "exec") || a == "key=clear");
    }
    let words: Vec<&str> = low.iter().map(String::as_str).filter(|a| !a.starts_with('-')).collect();
    let words = if words.is_empty() { low.iter().map(String::as_str).collect() } else { words };
    let two = words.iter().take(2).copied().collect::<Vec<_>>().join(" ");
    let hit = |w: &str| subs.contains(&w);
    words.first().is_some_and(|w| hit(w)) || hit(&two) || low.first().is_some_and(|w| hit(w))
}

/// New-Object 가 해 없는 값을 만드는가. COM 과 네트워크 물건은 무엇이든 할 수 있다.
fn calm_object(args: &[String]) -> bool {
    let p = params(args);
    if p.get(&["comobject"]).is_some() {
        return false;
    }
    let ty = p.get(&["typename"]).or_else(|| p.pos.first().cloned()).unwrap_or_default().to_lowercase();
    let ty = ty.trim_start_matches("system.").trim_start_matches('[');
    [
        "collections.",
        "text.",
        "psobject",
        "object",
        "management.automation.psobject",
        "datetime",
        "timespan",
        "uri",
        "random",
        "version",
        "string",
        "io.stringreader",
        "io.memorystream",
        "globalization.",
        "drawing.size",
        "drawing.point",
    ]
    .iter()
    .any(|t| ty.starts_with(t))
}

/// PowerShell 의 매개변수: -이름 값 과 이름 없는 값으로 나눈 것.
#[derive(Default, Debug)]
pub struct Params {
    pub named: Vec<(String, String)>,
    pub pos: Vec<String>,
}

/// 값을 받지 않는 매개변수
const SWITCHES: &[&str] = &[
    "force",
    "recurse",
    "append",
    "nonewline",
    "passthru",
    "whatif",
    "verbose",
    "debug",
    "noclobber",
    "asplaintext",
    "usebasicparsing",
    "wait",
    "nonewwindow",
    "raw",
    "file",
    "directory",
    "hidden",
    "readonly",
    "system",
    "asbytestream",
    "container",
    "notypeinformation",
    "nti",
    "includetypeinformation",
    "update",
    "skipcertificatecheck",
    "disablekeepalive",
    "usedefaultcredentials",
    "allmatches",
    "casesensitive",
    "simplematch",
    "list",
    "quiet",
    "notmatch",
    "leaf",
    "parent",
    "resolve",
    "literal",
    "fulltype",
    "unique",
    "descending",
    "ascending",
    "compress",
    "asarray",
    "ashashtable",
    "s",
    "r",
    "fo",
    "recursive",
    "followsymlink",
    "name",
    "nologo",
    "allusers",
    "followrellink",
    "exact",
    "autosize",
    "wrap",
    "hidetableheaders",
    "loaduserprofile",
    "usenewenvironment",
    "noenumerate",
];

impl Params {
    /// 매개변수 이름은 앞 글자만 적어도 통한다: -Dest, -Lit
    pub fn get(&self, names: &[&str]) -> Option<String> {
        self.named.iter().find(|(n, _)| names.iter().any(|f| f == n || n.len() >= 2 && f.starts_with(n.as_str()))).map(|(_, v)| v.clone())
    }
}

pub fn params(args: &[String]) -> Params {
    let mut out = Params::default();
    let mut k = 0;
    while k < args.len() {
        let a = &args[k];
        let dash = a.starts_with(['-', '–', '—']) && a.chars().nth(1).is_some_and(|c| c.is_ascii_alphabetic());
        if !dash {
            out.pos.push(a.clone());
            k += 1;
            continue;
        }
        let body: String = a.chars().skip(1).collect();
        if let Some((n, v)) = body.split_once(':') {
            out.named.push((n.to_lowercase(), v.to_string()));
            if v.is_empty() && k + 1 < args.len() {
                out.named.last_mut().into_iter().for_each(|x| x.1 = args[k + 1].clone());
                k += 1;
            }
            k += 1;
            continue;
        }
        let n = body.to_lowercase();
        let value = args.get(k + 1).filter(|v| !v.starts_with('-') || v.contains(JOIN) || v.parse::<f64>().is_ok());
        match value {
            Some(v) if !SWITCHES.contains(&n.as_str()) => {
                out.named.push((n, v.clone()));
                k += 2;
            }
            _ => {
                out.named.push((n, String::new()));
                k += 1;
            }
        }
    }
    out
}
