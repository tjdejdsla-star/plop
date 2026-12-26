//! 프로그램 이름 묶음: 무엇이 지우고, 끄고, 보내고, 읽기만 하는가. 이름은 소문자이고 확장자는 뗀 것이다.

/// 빈칸으로 나눠 적은 이름들.
#[derive(Clone, Copy)]
pub struct Names(pub &'static [&'static str]);

impl Names {
    pub fn has(self, name: &str) -> bool {
        self.0.iter().any(|line| line.split(' ').any(|n| n == name))
    }
}

pub fn has(list: Names, name: &str) -> bool {
    list.has(name)
}

/// 우리가 이름을 아는 프로그램인가.
pub fn known(name: &str) -> bool {
    [DELETE, SYSTEM, APPS, INSTALLERS, SETUP, WEB, SEND, CODERS, SHELLS, HOSTS, WRAPPERS, QUIET, READERS, SUBCMD, FILERS].iter().any(|l| l.has(name))
}

pub const DELETE: Names =
    Names(&["rm rmdir unlink shred srm trash truncate del erase rd remove-item clear-item clear-recyclebin sdelete sdelete64 deltree rimraf"]);
/// 관리자, 권한, 자동 실행, 전원, 네트워크, 디스크, 보안 설정
pub const SYSTEM: Names = Names(&[
    "sudo su gsudo doas runas chmod chown chgrp chflags kill pkill killall diskutil dd mkfs newfs shutdown reboot halt crontab csrutil spctl",
    "tccutil security pmset networksetup scutil systemsetup dscl nvram visudo launchctl defaults systemctl service",
    // 윈도우
    "reg regedit regini schtasks at sc net net1 netsh taskkill tskill bcdedit bcdboot bootrec vssadmin wbadmin diskpart diskshadow",
    "format convert icacls cacls xcacls takeown setx powercfg fsutil mountvol subst label chkdsk sfc dism wevtutil wmic secedit",
    "gpupdate auditpol cipher compact manage-bde slmgr logoff tsdiscon tscon change rundll32 regsvr32 mshta installutil msconfig",
    "pnputil devcon netcfg route assoc ftype ntdsutil cmdkey vaultcmd bitsadmin w32tm tzutil set-date [kill] [env]",
    // PowerShell
    "stop-process stop-service start-service restart-service set-service new-service remove-service suspend-service resume-service",
    "stop-computer restart-computer rename-computer add-computer remove-computer set-executionpolicy set-acl set-itemproperty",
    "new-itemproperty remove-itemproperty rename-itemproperty copy-itemproperty move-itemproperty clear-itemproperty",
    "register-scheduledtask unregister-scheduledtask set-scheduledtask enable-scheduledtask disable-scheduledtask start-scheduledtask",
    "stop-scheduledtask register-scheduledjob unregister-scheduledjob set-mppreference add-mppreference remove-mppreference",
    "set-netfirewallprofile set-netfirewallrule new-netfirewallrule remove-netfirewallrule enable-netfirewallrule",
    "disable-netfirewallrule disable-netadapter enable-netadapter restart-netadapter set-netadapter set-netipaddress new-netipaddress",
    "remove-netipaddress set-dnsclientserveraddress new-netroute remove-netroute new-localuser remove-localuser set-localuser",
    "enable-localuser disable-localuser add-localgroupmember remove-localgroupmember clear-eventlog clear-disk initialize-disk",
    "format-volume remove-partition set-partition resize-partition new-partition set-disk set-volume disable-computerrestore",
    "enable-computerrestore checkpoint-computer restore-computer enable-windowsoptionalfeature disable-windowsoptionalfeature",
    "enable-psremoting disable-psremoting set-timezone set-psrepository register-psrepository enable-bitlocker disable-bitlocker",
    "suspend-bitlocker new-psdrive remove-psdrive remove-ciminstance set-ciminstance new-ciminstance remove-wmiobject set-wmiinstance",
    "debug-process clear-history set-winuserlanguagelist set-culture",
]);
/// 화면과 앱
pub const APPS: Names = Names(&[
    "osascript open screencapture shortcuts cliclick automator start-process explorer invoke-item snippingtool control taskmgr notepad",
    "code nircmd out-gridview out-printer chrome msedge firefox get-clipboard set-clipboard",
]);
pub const INSTALLERS: Names =
    Names(&["brew npm pnpm yarn pip pipx uv gem cargo go mas port conda mamba apt apt-get winget choco scoop dotnet bun deno vcpkg nuget code"]);
/// 부르기만 해도 설치인 것
pub const SETUP: Names = Names(&[
    "msiexec install-module install-package install-script add-appxpackage add-appxprovisionedpackage update-module npx bunx uvx",
    "add-windowscapability wusa cinst cup install-psresource",
]);
pub const WEB: Names = Names(&["curl wget http https lynx invoke-webrequest invoke-restmethod start-bitstransfer"]);
pub const SEND: Names = Names(&[
    "scp sftp ftp mail sendmail mailx nc ncat ssh telnet send-mailmessage pscp psftp plink putty tftp rclone invoke-command",
    "enter-pssession new-pssession winrs psexec psexec64 msg blat aws gcloud az azcopy gsutil vercel netlify firebase heroku wrangler",
    "ngrok twine [send]",
]);
pub const CODERS: Names = Names(&["python node perl ruby php osascript deno bun lua tsx ts-node"]);
pub const SHELLS: Names = Names(&["sh bash zsh dash ksh git-bash"]);
/// 글이나 파일로 받은 명령을 돌리는 껍질
pub const HOSTS: Names = Names(&["powershell pwsh cmd wscript cscript source ."]);
/// 감싼 명령을 관리자 권한으로 돌리는 것
pub const ROOT: Names = Names(&["sudo gsudo doas"]);
pub const WRAPPERS: Names = Names(&[
    "xargs env nohup time command exec nice caffeinate timeout gtimeout sudo gsudo arch stdbuf builtin parallel winpty busybox setsid",
    "doas unbuffer taskpolicy lockf flock sandbox-exec measure-command",
]);
pub const QUIET: Names = Names(&[
    "cd echo printf true false : test [ [[ sleep wait export set unset local pushd popd read shift return exit break continue pwd date",
    "chdir declare readonly let shopt ulimit umask time cls ver vol set-location push-location pop-location get-location write-output",
    "write-host write-error write-warning write-verbose write-debug write-information write-progress start-sleep set-strictmode",
    "set-variable new-variable clear-variable remove-variable clear-host out-null out-host out-default read-host wait-process wait-job",
    "foreach-object where-object set-psreadlineoption chcp",
]);
/// 아무것도 바꾸지 않는 프로그램(인자는 reads 가 따로 본다)
pub const READERS: Names = Names(&[
    "ls stat file du df basename dirname realpath readlink which whereis type tree wc find whoami uname cat head tail grep egrep fgrep",
    "rg ag sort uniq cut tr diff cmp comm md5 md5sum shasum sha1sum sha256sum nl sw_vers id hostname ps pgrep lsof mdls mdfind xxd",
    "hexdump od strings jq sed awk gawk column fold rev tac less more env printenv uptime vm_stat top system_profiler ioreg otool nm",
    "plutil sips seq expr bc locale groups netstat lsappinfo cygpath nproc free paste join base64 arch tty fd bat eza ldd",
    // 윈도우
    "dir where findstr fc comp tasklist systeminfo ipconfig ping tracert pathping nslookup arp getmac driverquery query quser qwinsta",
    "qprocess openfiles attrib certutil clip",
    // PowerShell
    "get-childitem get-item get-content get-process get-service get-command get-help get-member get-date get-host get-variable",
    "get-alias get-module get-psdrive get-itemproperty get-itempropertyvalue get-filehash get-acl get-history get-random get-culture",
    "get-uiculture get-timezone get-computerinfo get-hotfix get-package get-ciminstance get-wmiobject get-cimclass get-eventlog",
    "get-winevent get-nettcpconnection get-netudpendpoint get-netipaddress get-netipconfiguration get-netadapter get-netroute",
    "get-dnsclientcache get-dnsclientserveraddress get-disk get-volume get-partition get-physicaldisk get-scheduledtask",
    "get-scheduledtaskinfo get-executionpolicy get-job get-unique get-uptime get-verb get-appxpackage get-installedmodule get-printer",
    "get-pnpdevice get-mpcomputerstatus get-netfirewallrule get-netfirewallprofile get-localuser get-localgroup get-localgroupmember",
    "get-windowsoptionalfeature get-counter get-error get-startapps get-psreadlineoption find-module find-package select-string",
    "select-object select-xml sort-object group-object measure-object compare-object format-table format-list format-wide format-custom",
    "format-hex out-string convertto-json convertfrom-json convertto-csv convertfrom-csv convertto-html convertto-xml import-csv",
    "import-powershelldatafile test-path test-json resolve-path split-path join-path convert-path receive-job new-timespan new-guid",
    "[read] test-connection test-netconnection resolve-dnsname tee-object new-object add-member start-job start-threadjob stop-job",
    "remove-job",
]);
pub const GIT_READ: Names = Names(&[
    "status log diff show branch remote rev-parse ls-files describe blame shortlog tag ls-tree cat-file reflog grep for-each-ref",
    "merge-base name-rev rev-list count-objects check-ignore version help whatchanged ls-remote",
]);
pub const SUBCMD: Names = Names(&[
    "git npm npx pnpm yarn brew pip uv gh docker cargo launchctl defaults xcrun xcodebuild swift lms tailscale winget choco scoop",
    "dotnet reg sc schtasks netsh net wsl bun deno go",
]);
pub const VERSION_ONLY: Names = Names(&["--version -v -V version --help -h /? -version"]);
pub const FIND_BAD: Names = Names(&["-delete -fls -fprint -fprint0 -fprintf"]);
/// 파일을 만들고 옮기는 일만 하는 것
pub const FILERS: Names = Names(&[
    "mkdir touch cp mv tee ln install chmod copy xcopy robocopy move ren rename md mklink new-item copy-item move-item rename-item",
    "set-content add-content clear-content out-file tee-object export-csv export-clixml start-transcript stop-transcript expand-archive",
    "compress-archive set-item attrib ditto [file]",
]);
/// 하위 명령마다 읽기만 하는 것 (여럿이면 | 로 나눠 적는다)
pub const SUB_READ: &[(&str, &str)] = &[
    ("launchctl", "list|print|print-disabled|print-cache|blame"),
    ("defaults", "read|domains|find|read-type"),
    ("brew", "list|info|--version|--prefix|outdated|config|doctor|leaves|deps|search"),
    ("pip", "list|show|freeze|--version|check"),
    ("npm", "ls|list|view|--version|outdated|root|prefix"),
    ("pnpm", "ls|list|outdated|root"),
    ("diskutil", "list|info"),
    ("lms", "ps|ls|status|version"),
    ("docker", "ps|images|version|info|logs|inspect"),
    ("gh", "auth status|pr list|pr view|pr status|pr diff|pr checks|issue list|issue view|repo view|run list|run view|release list|release view"),
    ("xcrun", "--find|--show-sdk-path|simctl list"),
    ("tailscale", "status|ip"),
    ("pmset", "-g"),
    ("networksetup", "-listallhardwareports|-getinfo"),
    ("scutil", "--get|--dns"),
    ("security", ""),
    ("sqlite3", "-readonly"),
    ("systemctl", "status|list-units|is-active|show"),
    // 윈도우
    ("reg", "query|compare"),
    ("sc", "query|queryex|qc|qdescription|qfailure|sdshow|enumdepend"),
    ("schtasks", "/query"),
    ("netsh", "show|interface show|wlan show|advfirewall show|interface ipv4 show|winhttp show|int show"),
    ("net", "view|statistics|config"),
    ("powercfg", "/list|/l|/query|/q|/a|/availablesleepstates|/getactivescheme|/lastwake|/requests|/devicequery|-list|-l|-query|-q|-a"),
    ("winget", "list|search|show|--version|--info|source list|features"),
    ("choco", "list|search|info|outdated|--version"),
    ("scoop", "list|search|info|status|which|help"),
    ("dotnet", "--info|--version|--list-sdks|--list-runtimes"),
    ("fsutil", "fsinfo|volume diskfree|volume list|file layout|dirty query"),
    ("bcdedit", "/enum"),
    ("vssadmin", "list"),
    ("wevtutil", "el|gl|qe|gli|enum-logs|query-events"),
    ("dism", "/?"),
    ("wsl", "--list|-l|--status|--version|--help"),
    ("wmic", ""),
    ("route", "print"),
    ("w32tm", "/query|/tz"),
    ("tzutil", "/g|/l"),
    ("assoc", ""),
    ("ftype", ""),
    ("cmdkey", ""),
    ("mountvol", "/l"),
    ("manage-bde", "-status"),
    ("pnputil", "/enum-drivers|/enum-devices"),
    ("change", ""),
    ("code", "--version|--list-extensions"),
];
/// 첫 값이 길이 아니라 찾을 글인 것
pub const FINDERS: Names = Names(&["grep egrep fgrep rg ag awk gawk sed jq findstr select-string"]);
/// 길을 적지 않아도 작업 폴더 밖(이 PC 나 계정)의 것을 읽는 것
pub const PEEK: Names = Names(&[
    "env printenv ps get-process tasklist lsof get-variable get-history get-eventlog get-winevent get-ciminstance get-wmiobject wmic",
    "reg netstat openfiles gh docker ls-remote cmdkey vaultcmd",
]);
/// 이름 찾기와 손대기. 읽기지만 적은 글자가 바깥(이름 서버)으로 나간다
pub const LOOKUPS: Names = Names(&["ping tracert pathping nslookup dig host whois resolve-dnsname test-connection test-netconnection"]);
