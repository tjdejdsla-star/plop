//! 보기 자료가 놓이는 폴더 하나: 자료(data), 작업 폴더(work), 홈(home), 가짜 도구(bin). 이 폴더 밖은 읽지도 쓰지도 않는다.
use plop_core::prelude::*;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

/// 이 보기가 만든 폴더라는 표시이자, 가짜 AI 가 읽는 것(언어, 빠르기).
pub const MARK: &str = "demo.json";
const OURS: [&str; 4] = ["data", "work", "home", "bin"];
const REAL_PORT: u16 = 8787;
const PORT: u16 = 8900;

#[derive(Clone, Copy, PartialEq)]
pub enum Links {
    Mixed,
    Ready,
    New,
}

#[derive(Clone)]
pub struct Options {
    pub root: PathBuf,
    pub port: u16,
    pub ko: bool,
    pub empty: bool,
    pub many: bool,
    /// 전문가용("자세히")으로 켠다
    pub pro: bool,
    pub speed: f64,
    pub clock: Option<String>,
    pub links: Links,
    pub phone: bool,
    pub keep: bool,
}

impl Options {
    pub fn read(args: &[String]) -> Result<Options, String> {
        let mut o = Options {
            root: PathBuf::new(),
            port: PORT,
            ko: true,
            empty: false,
            many: false,
            pro: false,
            speed: 1.0,
            clock: None,
            links: Links::Mixed,
            phone: false,
            keep: false,
        };
        let mut links = None;
        let mut it = args.iter();
        while let Some(a) = it.next() {
            let mut value = || it.next().cloned().ok_or(format!("{a} 뒤에 값이 있어야 해요."));
            match a.as_str() {
                "--lang" => o.ko = value()? != "en",
                "--empty" => o.empty = true,
                "--many" => o.many = true,
                "--pro" => o.pro = true,
                "--speed" => o.speed = value()?.parse().map_err(|_| "--speed 는 숫자예요.")?,
                "--clock" => o.clock = Some(value()?),
                "--phone" => o.phone = true,
                "--keep" => o.keep = true,
                "--ai" => {
                    links = Some(match value()?.as_str() {
                        "mixed" => Links::Mixed,
                        "ready" => Links::Ready,
                        "new" => Links::New,
                        _ => return Err("--ai 는 mixed, ready, new 가운데 하나예요.".into()),
                    })
                }
                x if x.starts_with("--") => return Err(format!("모르는 옵션이에요: {x}")),
                x if o.root.as_os_str().is_empty() => o.root = x.into(),
                x => o.port = x.parse().map_err(|_| format!("포트가 아니에요: {x}"))?,
            }
        }
        if o.root.as_os_str().is_empty() {
            return Err("자료를 둘 빈 폴더를 적어 주세요.".into());
        }
        if o.port == REAL_PORT {
            return Err(format!("{REAL_PORT} 은 진짜 plop 의 자리라 쓰지 않아요. 다른 포트를 적어 주세요."));
        }
        o.links = links.unwrap_or(if o.empty { Links::New } else { Links::Mixed });
        Ok(o)
    }

    /// 시계를 옮길 만큼(초).
    fn shift(&self) -> Result<f64, String> {
        let Some(want) = &self.clock else { return Ok(0.0) };
        let (day, hm) = want.split_once(' ').unwrap_or(("", want));
        let day = if day.is_empty() { today() } else { day.into() };
        let at = chrono::NaiveDateTime::parse_from_str(&format!("{day} {hm}"), "%Y-%m-%d %H:%M")
            .map_err(|_| "--clock 은 14:20 이나 \"2026-10-15 14:20\" 꼴이에요.")?;
        let at = at.and_local_timezone(chrono::Local).earliest().ok_or("그런 시각이 없어요.")?;
        Ok(at.timestamp() as f64 - now())
    }
}

pub struct Place {
    pub root: PathBuf,
    /// 앞서 채운 자료를 그대로 쓴다
    pub kept: bool,
}

impl Place {
    /// 비었거나 이 보기가 만든 폴더만 쓴다. 다시 켜면 처음부터 새로 채운다.
    pub fn ready(opt: &Options) -> Result<Place, String> {
        let fail = |e: std::io::Error| format!("{} 를 쓰지 못했어요: {e}", opt.root.display());
        std::fs::create_dir_all(&opt.root).map_err(fail)?;
        let root = std::fs::canonicalize(&opt.root).map_err(fail)?;
        let root = plain(root);
        let ours = parse(&std::fs::read_to_string(root.join(MARK)).unwrap_or_default())["plop_demo"] == 1;
        let names: Vec<String> = std::fs::read_dir(&root).map_err(fail)?.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        if !ours && names.iter().any(|n| !n.starts_with('.')) {
            return Err(format!("{} 는 비어 있지 않아요. 빈 폴더를 적어 주세요.", root.display()));
        }
        let kept = ours && opt.keep;
        if ours && !kept {
            for name in OURS {
                let _ = std::fs::remove_dir_all(root.join(name));
            }
        }
        for name in OURS {
            std::fs::create_dir_all(root.join(name)).map_err(fail)?;
        }
        let mark = json!({"plop_demo": 1, "lang": if opt.ko { "ko" } else { "en" }, "speed": opt.speed});
        std::fs::write(root.join(MARK), mark.to_string()).map_err(fail)?;
        let place = Place { root, kept };
        place.tools(opt).map_err(fail)?;
        Ok(place)
    }

    pub fn dir(&self, name: &str) -> PathBuf {
        self.root.join(name)
    }

    fn bin(&self, name: &str) -> PathBuf {
        self.dir("bin").join(format!("{name}{}", std::env::consts::EXE_SUFFIX))
    }

    /// 사람이 주문 페이지를 보려고 따로 띄워 둔 작은 서버. 돌려준 것을 놓으면(보기를 끄면) 스스로 끝난다.
    pub fn server(&self) -> Option<Child> {
        let dir = self.dir("home").join("bakery-order");
        let exe = dir.join(format!("{}{}", crate::ai::SERVER, std::env::consts::EXE_SUFFIX));
        std::fs::create_dir_all(&dir).ok()?;
        link(&std::env::current_exe().ok()?, &exe).ok()?;
        Command::new(exe).current_dir(&dir).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().ok()
    }

    /// 이 실행 파일을 가짜 도구의 이름으로도 부를 수 있게 둔다.
    fn tools(&self, opt: &Options) -> std::io::Result<()> {
        let me = std::env::current_exe()?;
        let absent: &[&str] = if opt.links == Links::New && !self.kept { &["codex", "agy"] } else { &[] };
        for name in crate::ai::NAMES.iter().filter(|n| !absent.contains(n)) {
            link(&me, &self.bin(name))?;
        }
        let signed: &[&str] = match opt.links {
            Links::Mixed => &[".claude", ".gemini"],
            Links::Ready => &[".claude", ".codex", ".gemini"],
            Links::New => &[],
        };
        for dir in signed.iter().filter(|_| !self.kept) {
            crate::ai::sign(&self.dir("home").join(dir))?;
        }
        // 올리기는 이 폴더 안의 빈 저장소로 간다. 읽는 주소는 그대로라 GitHub 저장소로 보인다
        let remotes = self.dir("home").join("remotes").to_string_lossy().replace('\\', "/");
        let near = format!("[url \"file:///{}/\"]\n\tpushInsteadOf = https://github.com/\n", remotes.trim_start_matches('/'));
        std::fs::write(
            self.dir("home").join(".gitconfig"),
            format!("[user]\n\tname = Demo\n\temail = demo@example.com\n[init]\n\tdefaultBranch = main\n[commit]\n\tgpgsign = false\n{near}"),
        )
    }

    /// 몸통이 읽을 환경과 설정. 스레드를 띄우기 앞에 부른다.
    pub fn enter(&self, opt: &Options) -> Result<(), String> {
        let (data, home, bin) = (self.dir("data"), self.dir("home"), self.dir("bin"));
        let mut path = vec![bin.clone()];
        path.extend(std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()));
        let (nothing, web) = (bin.join("not-here"), crate::web::open(opt.ko)?);
        let (config, work, gh, talks) = (data.join("config.json"), self.dir("work"), self.bin("gh"), home.join(".claude").join("projects"));
        let set: [(&str, &Path); 12] = [
            ("HOME", &home),
            ("USERPROFILE", &home),
            ("PLOP_DATA", &data),
            ("PLOP_CONFIG", &config),
            ("PLOP_WORK_DIR", &work),
            ("PLOP_GH", &gh),
            ("PLOP_SESSIONS_DIR", &talks),
            // 이 컴퓨터에 깔린 내 PC AI 를 찾지 않게
            ("PLOP_LMS", &nothing),
            ("PLOP_OLLAMA", &nothing),
            ("PLOP_SIGNALS", Path::new("0")),
            ("PLOP_FAKE_WEB", Path::new(&web)),
            // 자료가 임시 폴더에 있어도 처음 켤 때처럼 연결된 AI 에 역할을 나눠 준다
            ("PLOP_DETECT_ROLES", Path::new(if opt.links == Links::New { "1" } else { "0" })),
        ];
        for (k, v) in set {
            std::env::set_var(k, v);
        }
        std::env::set_var("PATH", std::env::join_paths(path).map_err(|e| e.to_string())?);
        for k in ["CODEX_HOME", "CLAUDE_CONFIG_DIR", "PLOP_SITE_ROOT", "PLOP_URL", "PLOP_JOB_ID"] {
            std::env::remove_var(k);
        }
        clock::move_all(opt.shift()?);
        if !self.kept {
            conf::save(self.config(opt, &web))?;
            if !opt.empty {
                crate::seed::links::phones(&data, opt.ko).map_err(|e| format!("보기 폰을 적지 못했어요: {e}"))?;
                crate::seed::outside::fill(&home, opt.ko).map_err(|e| format!("보기 대화를 적지 못했어요: {e}"))?;
            }
        }
        Ok(())
    }

    fn config(&self, opt: &Options, web: &str) -> Value {
        let t = |ko: &'static str, en: &'static str| if opt.ko { ko } else { en };
        let engine = |name: &str, tool: &str| (name.to_string(), json!({"bin": self.bin(tool).to_string_lossy(), "warm": false}));
        let mut engines: Map<String, Value> = [engine("claude", "claude"), engine("codex", "codex"), engine("gemini", "agy")].into_iter().collect();
        // 내 PC AI 의 늘 쓰는 주소에는 진짜가 떠 있을 수 있다
        engines.insert("local".into(), json!({"base_url": "http://127.0.0.1:9/v1"}));
        if opt.links != Links::New {
            engines.insert("claude-2".into(), json!({"type": "claude_code", "bin": self.bin("claude").to_string_lossy(), "warm": false, "profile": "claude-2", "label": t("Claude 가게 계정", "Claude shop account"), "account_pending": true}));
        }
        let mut c = json!({
            "lang": if opt.ko { "ko" } else { "en" },
            "engines": engines,
            // 화면과 사진에 이 컴퓨터의 진짜 이름이 나오지 않게
            "link": {"relay_on": false, "lan": opt.phone, "lan_port": 47822, "name": t("가게 맥북", "Shop MacBook")},
            "detect": {"roles": opt.links == Links::New},
        });
        if opt.pro {
            c["report_level"] = json!("pro");
        }
        if !opt.empty {
            c["controls"] = json!([
                {"id": "order", "label": t("주문 서버", "Order server"), "check": {"http": format!("{web}/shop")}, "actions": {
                    "stop": {"label": t("끄기", "Stop"), "steps": [["git", "--version"]], "expect": "off", "confirm": true},
                }},
                {"id": "print", "label": t("영수증 인쇄기", "Receipt printer"), "check": {"port": 9}, "actions": {
                    "start": {"label": t("켜기", "Start"), "steps": [["git", "--version"]], "expect": "on"},
                }},
            ]);
            c["owner"] = json!({"name": t("하린", "Harin"), "about": t("동네 빵집을 하고, 한 달에 한 번 독서 모임을 열어요", "Runs a neighbourhood bakery and hosts a monthly reading club")});
        }
        if opt.links != Links::New {
            let claude = |m: &str| json!({"engine": "claude", "model": m});
            c["roles"] = json!({
                "plan": [claude("sonnet")],
                "talk": [claude("sonnet"), {"engine": "gemini", "model": ""}],
                "work": [claude("opus"), {"engine": "gemini", "model": ""}, {"engine": "codex", "model": ""}],
            });
        }
        c
    }
}

/// 윈도우의 `\\?\` 앞말을 뗀다. git 과 화면은 그 꼴을 모른다.
fn plain(p: PathBuf) -> PathBuf {
    match p.to_string_lossy().strip_prefix(r"\\?\") {
        Some(rest) => rest.into(),
        None => p,
    }
}

#[cfg(unix)]
fn link(from: &Path, to: &Path) -> std::io::Result<()> {
    let _ = std::fs::remove_file(to);
    std::os::unix::fs::symlink(from, to)
}

#[cfg(not(unix))]
fn link(from: &Path, to: &Path) -> std::io::Result<()> {
    let _ = std::fs::remove_file(to);
    std::fs::hard_link(from, to).or_else(|_| std::fs::copy(from, to).map(|_| ()))
}
