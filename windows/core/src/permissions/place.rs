//! 글로 적힌 길이 어디를 가리키는지 가린다. 윈도우 길은 적는 법이 여럿이라(대소문자, /c/, \\?\, ~1, 변수, 링크)
//! 한 모양으로 편 뒤에 견준다. 펼 수 없으면 None 을 주고, 부르는 쪽은 "모르는 자리" 로 보고 묻는다.
use regex::Regex;
use std::collections::HashMap;
use std::sync::LazyLock;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Style {
    Windows,
    #[cfg(target_os = "macos")]
    Mac,
    #[cfg(any(test, not(target_os = "macos")))]
    Unix,
}

impl Style {
    #[cfg(target_os = "macos")]
    pub const HERE: Style = Style::Mac;
    #[cfg(not(target_os = "macos"))]
    pub const HERE: Style = if cfg!(windows) { Style::Windows } else { Style::Unix };
}

/// 한 모양으로 편 길. show 는 보일 때, key 는 견줄 때 쓴다(윈도우와 Mac 은 소문자).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Spot {
    pub show: String,
    pub key: String,
}

/// 허용을 가를 때 알아야 하는 이 PC 의 자리들.
#[derive(Clone)]
pub struct Ground {
    pub style: Style,
    pub home: Spot,
    pub work: Spot,
    pub shop: Spot,
    /// plop 의 설정과 기록, 프로그램 파일. 고치면 허용 설정이 바뀔 수 있다
    pub data: Vec<Spot>,
    /// plop 의 코드 폴더(고칠 때 따로 묻는다)
    pub code: Vec<Spot>,
    /// 자료 안에서 일에 빌려주는 자리(받은 꾸러미). 거기 든 것을 돌리는 것은 plop 을 고치는 것이 아니다
    pub lent: Vec<Spot>,
    /// 두면 곧바로 누구나 보게 되는 자리(새 앱 만들기의 웹 앱 폴더)
    pub open: Vec<Spot>,
    pub blocked: Vec<String>,
    /// plop 자신의 주소("127.0.0.1:8787")
    pub hosts: Vec<String>,
    /// 아는 환경 변수(이름은 대문자)
    pub env: HashMap<String, String>,
    /// Claude·plop 끄기를 늘 막을까(설정 lifeline_guard)
    pub guard: bool,
    /// 디스크를 보고 링크와 짧은 이름을 풀까
    pub disk: bool,
    /// 지금 도는 프로그램들(끄려는 것이 무엇인지 볼 때)
    pub procs: fn() -> Vec<crate::os::Process>,
}

static PS_ENV: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\$\{env:([\w()]+)\}|\$env:(\w+)").unwrap());
static SH_ENV: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\$\{(\w+)\}|\$(\w+)").unwrap());
static CMD_ENV: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"%([\w()]+)%").unwrap());
static SHORT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"~\d").unwrap());
static DRIVE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^([A-Za-z]):(/|$)").unwrap());
/// HKLM: Env: Cert: 처럼 파일이 아닌 PowerShell 의 자리
static PROVIDER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[A-Za-z][\w.]+:").unwrap());

/// 버리는 자리(파일이 아니다).
pub fn sink(raw: &str) -> bool {
    let s = raw.trim_matches(|c| c == '"' || c == '\'').to_ascii_lowercase().replace('\\', "/");
    matches!(s.as_str(), "/dev/null" | "nul" | "nul:" | "$null" | "/dev/stdout" | "/dev/stderr" | "con" | "//./nul")
}

/// 앞쪽의 . 과 .. 을 풀어 이은 길. 뿌리 위로는 올라가지 않는다.
fn tidy(root: &str, rest: &str, windows: bool) -> String {
    let mut parts: Vec<&str> = vec![];
    for p in rest.split('/') {
        // 윈도우는 이름 끝의 점과 빈칸을 버린다: "secret.txt. " 는 secret.txt
        let q = if windows && !p.chars().all(|c| c == '.') { p.trim_end_matches(['.', ' ']) } else { p };
        match q {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            _ => parts.push(q),
        }
    }
    let tail = parts.join("/");
    match (root.ends_with('/'), tail.is_empty()) {
        (_, true) => root.to_string(),
        (true, _) => format!("{root}{tail}"),
        (false, _) => format!("{root}/{tail}"),
    }
}

/// 있는 데까지 디스크에서 링크를 풀고 나머지를 잇는다.
pub fn real(path: &str) -> String {
    let p = std::path::Path::new(path);
    let mut rest = vec![];
    let mut at = p;
    loop {
        if let Ok(r) = std::fs::canonicalize(at) {
            let mut out = r;
            for x in rest.iter().rev() {
                out.push(x);
            }
            let s = out.to_string_lossy().replace('\\', "/");
            return match s.strip_prefix("//?/UNC/") {
                Some(t) => format!("//{t}"),
                None => s.strip_prefix("//?/").unwrap_or(&s).to_string(),
            };
        }
        match (at.parent(), at.file_name()) {
            (Some(up), Some(name)) => {
                rest.push(name.to_os_string());
                at = up;
            }
            _ => return path.to_string(),
        }
    }
}

impl Ground {
    fn windows(&self) -> bool {
        self.style == Style::Windows
    }

    /// macOS 의 디스크는 대소문자를 가리지 않고, 풀어 적은 한글도 같은 이름으로 본다.
    #[cfg(target_os = "macos")]
    fn fold(&self, s: String) -> (String, bool) {
        if self.style == Style::Mac {
            (super::mac::compose(&s), true)
        } else {
            (s, self.windows())
        }
    }
    #[cfg(not(target_os = "macos"))]
    fn fold(&self, s: String) -> (String, bool) {
        (s, self.windows())
    }

    /// 견줄 때의 모양.
    fn key(&self, s: &str) -> String {
        match self.fold(s.to_string()) {
            (s, true) => s.to_lowercase(),
            (s, false) => s,
        }
    }

    pub fn make(&self, show: String) -> Spot {
        let show = self.fold(show).0;
        Spot { key: self.key(&show), show }
    }

    /// 아는 환경 변수를 값으로 바꾼다. 모르는 변수가 남으면 None. PWD 는 plop 이 아니라 명령이 도는 폴더다.
    fn expand(&self, cwd: Option<&Spot>, raw: &str) -> Option<String> {
        let put = |re: &Regex, s: String| -> Option<String> {
            let mut out = String::new();
            let mut at = 0;
            for c in re.captures_iter(&s) {
                let m = c.get(0)?;
                let name = c.iter().skip(1).flatten().next()?.as_str().to_ascii_uppercase();
                out.push_str(&s[at..m.start()]);
                out.push_str(match name.as_str() {
                    "PWD" => &cwd?.show,
                    "OLDPWD" => return None,
                    _ => self.env.get(&name)?,
                });
                at = m.end();
            }
            out.push_str(&s[at..]);
            Some(out)
        };
        let mut s = raw.to_string();
        if self.windows() {
            s = put(&PS_ENV, s)?;
            s = put(&CMD_ENV, s)?;
        }
        s = put(&SH_ENV, s)?;
        // 나눔 이름의 $(\\\\pc\\C$\\…)는 변수가 아니다
        let var = s.match_indices('$').any(|(i, _)| !matches!(s[i + 1..].chars().next(), None | Some('/' | '\\')));
        (!var && !s.contains('`') && !(self.windows() && s.contains('!') && s.matches('!').count() > 1)).then_some(s)
    }

    /// 글로 적힌 길 하나를 편다. cwd 는 지금 폴더(모르면 None).
    pub fn spot(&self, cwd: Option<&Spot>, raw: &str) -> Option<Spot> {
        let raw = raw.trim().trim_matches(|c| c == '"' || c == '\'');
        if raw.is_empty() || raw.contains('\0') || raw.len() > 4000 {
            return None;
        }
        let s = self.expand(cwd, raw)?;
        let s = match s.strip_prefix('~') {
            Some("") => self.home.show.clone(),
            Some(t) if t.starts_with(['/', '\\']) => format!("{}{t}", self.home.show),
            Some(_) if !self.windows() => return None, // ~다른사람
            _ => s,
        };
        let flat = if self.windows() { self.flat_windows(cwd, &s)? } else { self.flat_unix(cwd, &s)? };
        // 네트워크 자리는 건드리지 않는다: 들여다보는 것만으로 그 컴퓨터에 로그인 값이 간다
        let shown = if self.disk && !flat.starts_with("//") { real(&flat) } else { flat };
        if self.windows() && SHORT.is_match(&shown) && !self.disk {
            return None;
        }
        Some(self.make(shown))
    }

    fn flat_unix(&self, cwd: Option<&Spot>, s: &str) -> Option<String> {
        if s.starts_with('/') {
            return Some(tidy("/", s, false));
        }
        Some(tidy("/", &format!("{}/{s}", cwd?.show), false))
    }

    fn flat_windows(&self, cwd: Option<&Spot>, s: &str) -> Option<String> {
        let mut s = s.replace('\\', "/");
        if let Some(at) = s.to_ascii_lowercase().find("filesystem::") {
            s = s[at + "filesystem::".len()..].to_string();
        }
        for p in ["//?/", "//./"] {
            if let Some(t) = s.strip_prefix(p) {
                if let Some(unc) = t.strip_prefix("UNC/").or_else(|| t.strip_prefix("unc/")) {
                    s = format!("//{unc}");
                } else if DRIVE.is_match(t) {
                    s = t.to_string();
                } else {
                    return Some(format!("//./{t}")); // 장치
                }
                break;
            }
        }
        if let Some(t) = s.strip_prefix("//") {
            return self.network(t);
        }
        if let Some(t) = s.strip_prefix('/') {
            return self.rooted(cwd, t);
        }
        if let Some(c) = DRIVE.captures(&s) {
            let root = format!("{}:/", c[1].to_uppercase());
            return Some(tidy(&root, &self.no_stream(&s[2..]), true));
        }
        if s.as_bytes().get(1) == Some(&b':') {
            // "C:글" 은 그 드라이브의 지금 폴더에서 센다
            let cwd = cwd?;
            if !cwd.key.starts_with(&s[..2].to_lowercase()) {
                return None;
            }
            return Some(self.join(&cwd.show, &s[2..]));
        }
        if PROVIDER.is_match(&s) {
            return Some(tidy("", &s, true).trim_start_matches('/').to_string());
        }
        Some(self.join(&cwd?.show, &s))
    }

    fn join(&self, base: &str, rest: &str) -> String {
        let rest = self.no_stream(rest);
        match DRIVE.captures(base) {
            Some(_) => tidy(&base[..3], &format!("{}/{rest}", &base[3..]), true),
            None => tidy(base, &rest, true),
        }
    }

    /// 이름 뒤의 숨은 줄기(file.txt:다른글, config.json::$DATA)는 같은 파일이다.
    fn no_stream(&self, rest: &str) -> String {
        let (dir, name) = rest.rsplit_once('/').unwrap_or(("", rest));
        let name = name.split(':').next().unwrap_or(name);
        if rest.contains('/') {
            format!("{dir}/{name}")
        } else {
            name.to_string()
        }
    }

    /// //서버/나눔/… 이 PC 의 관리 나눔(C$)이면 드라이브로 되돌린다.
    fn network(&self, t: &str) -> Option<String> {
        let (host, rest) = t.split_once('/').unwrap_or((t, ""));
        let low = host.to_ascii_lowercase();
        let me = self.env.get("COMPUTERNAME").is_some_and(|n| n.to_ascii_lowercase() == low);
        if me || matches!(low.as_str(), "localhost" | "127.0.0.1" | "::1" | "." | "?") {
            let (share, path) = rest.split_once('/').unwrap_or((rest, ""));
            let b = share.as_bytes();
            if b.len() == 2 && b[0].is_ascii_alphabetic() && b[1] == b'$' {
                return Some(tidy(&format!("{}:/", share[..1].to_uppercase()), &self.no_stream(path), true));
            }
        }
        Some(tidy(&format!("//{host}"), rest, true))
    }

    /// "/…" 로 시작하는 길: Git Bash 의 /c/Users, /tmp 와 지금 드라이브의 뿌리.
    fn rooted(&self, cwd: Option<&Spot>, t: &str) -> Option<String> {
        let t = t.strip_prefix("cygdrive/").or_else(|| t.strip_prefix("mnt/")).unwrap_or(t);
        let (first, rest) = t.split_once('/').unwrap_or((t, ""));
        if first.len() == 1 && first.as_bytes()[0].is_ascii_alphabetic() {
            return Some(tidy(&format!("{}:/", first.to_uppercase()), &self.no_stream(rest), true));
        }
        if first == "tmp" {
            let temp = self.env.get("TEMP").cloned().unwrap_or(format!("{}/AppData/Local/Temp", self.home.show));
            return Some(self.join(&temp.replace('\\', "/"), rest));
        }
        let drive = cwd.map(|c| &c.show).filter(|s| DRIVE.is_match(s)).unwrap_or(&self.home.show);
        Some(tidy(drive.get(..3)?, &self.no_stream(t), true))
    }

    pub fn inside(&self, p: &Spot, root: &Spot) -> bool {
        p.key == root.key || p.key.strip_prefix(&root.key).is_some_and(|t| root.key.ends_with('/') || t.starts_with('/'))
    }

    pub fn in_shop(&self, p: &Spot) -> bool {
        self.inside(p, &self.shop)
    }
    pub fn in_work(&self, p: &Spot) -> bool {
        self.inside(p, &self.work)
    }

    /// plop 자신의 자리인가. 앞은 설정·기록·프로그램 파일(늘 묻는 자리), 뒤는 코드 폴더.
    pub fn plop(&self, p: &Spot) -> (bool, bool) {
        (self.data.iter().any(|d| self.inside(p, d)), self.code.iter().any(|d| self.inside(p, d)))
    }

    pub fn lends(&self, p: &Spot) -> bool {
        self.lent.iter().any(|d| self.inside(p, d))
    }

    pub fn opens(&self, p: &Spot) -> bool {
        self.open.iter().any(|d| self.inside(p, d))
    }

    /// 고치면 PC 나 AI 의 동작 규칙이 바뀌는 자리: 윈도우 폴더, 자동 실행, 셸이 켜질 때 읽는 파일, AI 설정, 레지스트리.
    /// strict 가 아니면 프로그램의 인자를 볼 때 쓴다(시스템 폴더의 것을 읽기만 하는 일이 흔해서 뺀다).
    pub fn system(&self, p: &Spot, strict: bool) -> bool {
        let k = p.key.as_str();
        if let Some(name) = k.strip_prefix(&self.home.key).and_then(|t| t.strip_prefix('/')) {
            if !name.contains('/') && name.starts_with('.') {
                return true;
            }
        }
        if RULES.is_match(&format!("{k}/")) {
            return true;
        }
        if self.windows() {
            return k.starts_with("//./")
                || PROVIDER.is_match(k) && k.find(':').is_some_and(|n| n > 1) && !k.starts_with("env:")
                || SYS_WIN.is_match(&format!("{k}/")) && (strict || !SYS_SOFT.is_match(k));
        }
        #[cfg(target_os = "macos")]
        if self.style == Style::Mac {
            return super::mac::system(k, &self.home.key, strict);
        }
        SYS_UNIX.is_match(&format!("{k}/")) || strict && SYS_UNIX_STRICT.is_match(&format!("{k}/"))
    }

    /// 기억할 때 쓰는 자리 이름: 작업 폴더 안은 첫 폴더, 밖은 그 폴더.
    pub fn sig(&self, p: &Spot) -> String {
        if p.key == self.work.key {
            return "파일:Work 바로 아래".into();
        }
        if self.in_work(p) {
            let rest = p.show.get(self.work.show.len()..).unwrap_or("").trim_start_matches('/');
            return format!("파일:Work/{}", rest.split('/').next().unwrap_or(""));
        }
        let dir = p.show.rsplit_once('/').map_or("", |(d, _)| d);
        format!("파일:{}", self.tilde(if dir.is_empty() { "/" } else { dir }))
    }

    /// 집 폴더를 ~ 로 줄인다.
    pub fn tilde(&self, s: &str) -> String {
        let low = self.key(s);
        if low.starts_with(&self.home.key) && s.len() >= self.home.show.len() && s.is_char_boundary(self.home.show.len()) {
            return format!("~{}", &s[self.home.show.len()..]);
        }
        s.to_string()
    }

    /// 운영 서버 폴더가 글에 보이는가.
    pub fn blocked_in(&self, text: &str) -> bool {
        let flat = |s: &str| if self.windows() { s.replace('\\', "/").to_lowercase() } else { self.key(s) };
        let t = flat(text);
        self.blocked.iter().any(|b| !b.trim().is_empty() && t.contains(&flat(b)))
    }

    /// 글에 plop 자신의 주소가 보이는가. 달리 적거나(127.1, 변수) 포트만 적어도 잡는다.
    pub fn self_hit(&self, text: &str) -> bool {
        self.hosts
            .iter()
            .filter(|h| !h.is_empty())
            .any(|h| text.contains(h.as_str()) || h.rsplit_once(':').is_some_and(|(_, port)| crate::permissions::words::has_word(text, port)))
    }

    /// 글에 plop 자신의 폴더가 보이는가: 전체 길, ~, 변수, 작업 폴더에서 센 길. (자료, 코드)
    pub fn plop_text(&self, text: &str) -> (bool, bool) {
        let t = if self.windows() { text.replace("\\\\", "/").replace('\\', "/").to_lowercase() } else { self.key(text) };
        let seen = |d: &Spot| self.forms(d).iter().any(|f| f.len() > 2 && crate::permissions::words::has_path(&t, f));
        (self.data.iter().any(seen), self.code.iter().any(seen))
    }

    /// 빌려주는 자리의 이름을 뺀 글.
    pub fn without_lent(&self, text: &str) -> String {
        self.lent.iter().flat_map(|d| self.forms(d)).fold(self.key(text), |t, f| t.replace(&f, "/"))
    }

    fn forms(&self, d: &Spot) -> Vec<String> {
        let mut out = vec![d.key.clone()];
        if let Some(t) = d.key.strip_prefix(&self.work.key).and_then(|t| t.strip_prefix('/')) {
            out.push(t.to_string());
        }
        let mut roots = vec![(self.home.key.clone(), vec!["~".to_string(), "$home".into(), "$HOME".into()])];
        if self.windows() {
            if let Some(b) = d.key.strip_prefix(|c: char| c.is_ascii_alphabetic()).and_then(|t| t.strip_prefix(":/")) {
                out.push(format!("/{}/{b}", &d.key[..1]));
            }
            for (k, v) in &self.env {
                let v = v.replace('\\', "/").to_lowercase();
                if v.len() > 3 && d.key.starts_with(&v) {
                    let n = k.to_lowercase();
                    roots.push((v, vec![format!("%{n}%"), format!("$env:{n}"), format!("${{env:{n}}}"), format!("${n}")]));
                }
            }
        }
        for (root, names) in roots {
            if let Some(t) = d.key.strip_prefix(&root).filter(|t| t.starts_with('/')) {
                out.extend(names.iter().map(|n| format!("{n}{t}")));
            }
        }
        out
    }
}

static RULES: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)/\.(claude|codex|gemini|config|git/hooks)/|/start menu/programs/startup/|/(windows)?powershell/[^/]*profile\.ps1/|/microsoft\.powershell_profile\.ps1/|/library/(launchagents|launchdaemons|preferences)/|/microsoft/windows/start menu/|/\.vscode/(settings|tasks)\.json/|/system volume information/|/\$recycle\.bin/",
    )
    .unwrap()
});
static SYS_WIN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^[a-z]:/(windows|program files|program files \(x86\)|programdata|boot|recovery|efi|msys64|etc|usr|bin|mingw64|bootmgr|pagefile\.sys|hiberfil\.sys|users/(default|all users))?/|^[a-z]:/$").unwrap()
});
/// 읽기만 하는 일이 흔한 시스템 자리
static SYS_SOFT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[a-z]:/(program files|program files \(x86\)|programdata|usr|bin|mingw64|msys64)(/|$)|^[a-z]:/$").unwrap());
static SYS_UNIX: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^/(etc|private/etc|System|Library|boot|dev|proc|sys)/").unwrap());
static SYS_UNIX_STRICT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^/(usr|bin|sbin|opt|lib)/").unwrap());
