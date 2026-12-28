//! 화면·지시문·사전·분배표를 실행 파일에 담는다. 원본은 server/ 한 벌뿐이고 여기서는 고치지 않고 옮겨 담기만 한다.
//!
//! - web/page.html 의 `/* piece 이름 */` 자리에 조각을 넣어 화면 한 장을 만든다(server/page.py 와 같은 일).
//! - 보이는 글의 Mac 을 PC 로 바꾼다(build/words.rs). 본체에만 있는 글의 영어는 build/en.json 에 적는다.
//! - Mac 에 담을 때는 글을 그대로 두고, 거꾸로 en.json 을 Mac 의 말로 바꾼다(build/mac.rs).
//! - 그 컴퓨터나 본체에 없는 것은 화면에서 뺀다(build/fit.rs).
//! - 글은 gzip 으로 줄여 담는다. 브라우저에는 줄인 그대로 보내므로 서버가 다시 줄이지 않는다.
//! - 첫 화면의 큰 스크립트는 떼어 app.js 로 담는다(split).
//! - Mac 의 실행 파일에는 이름표를 붙인다(build/about.rs).
#[path = "build/about.rs"]
mod about;
#[path = "build/fit.rs"]
mod fit;
#[path = "build/mac.rs"]
mod mac;
#[path = "build/words.rs"]
mod words;

use flate2::{write::GzEncoder, Compression};
use std::fmt::Write as _;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::{env, fs};

/// desktop.js 와 desktop.css 는 web/desktop/ 의 조각을 이은 것이다(server/page.py 의 JOINED 와 같게).
const JOINED: [(&str, &[&str]); 3] = [
    (
        "desktop.js",
        &[
            "core",
            "navigation",
            "live",
            "water",
            "home",
            "conversation",
            "inspector",
            "beside",
            "changes",
            "screen",
            "terminal",
            "slide",
            "tools",
            "auto",
            "memo",
            "memoview",
            "spot",
            "settings",
            "connect",
            "commands",
            "pro",
            "actions",
            "start",
        ],
    ),
    ("desktop.css", &["drop", "layout", "conversation", "inspector", "beside", "terminal", "tools", "studio", "memo"]),
    ("desktop-outside.css", &["outside"]),
];

/// 일하는 AI 에게 빌려주는 Mac 의 도구(kit.rs). 리눅스에는 시험하려고 담는다. 윈도우에는 부르는 것(Xcode, 가상 아이폰, 창 찍기)이 없다
const KIT: [&str; 9] = [
    "appshot.mjs",
    "simshot.sh",
    "capture/clip.swift",
    "newapp/README.md",
    "newapp/gen_project.py",
    "newapp/gen_web.py",
    "newapp/newapp.sh",
    "newapp/pics.swift",
    "newapp/webcopy.py",
];
/// 새 앱 만들기를 AI 에게 알리는 글
const NEWAPP: &str = "addons_builtin/newapp/addon.json";
/// 화면을 만드는 일에 주는 바탕(extend/look.rs)
const LOOK: &str = "skills/look";
/// plop 쓰는 법. 대화 AI 가 물을 때만 읽는다(prompts.rs 의 guide)
const GUIDE: &str = "docs/쓰는-법.md";

struct Out {
    dir: PathBuf,
    table: String,
    n: usize,
}

impl Out {
    /// 파일 하나를 담는다. pack 이면 gzip 으로.
    fn put(&mut self, name: &str, data: &[u8], pack: bool) {
        let file = self.dir.join(format!("a{}", self.n));
        self.n += 1;
        let body = if pack {
            let mut e = GzEncoder::new(Vec::new(), Compression::best());
            e.write_all(data).unwrap();
            e.finish().unwrap()
        } else {
            data.to_vec()
        };
        fs::write(&file, body).unwrap();
        writeln!(self.table, "    Asset {{ name: {name:?}, gz: {pack}, data: include_bytes!({:?}) }},", file.display().to_string()).unwrap();
    }
}

/// 윈도우에서 git 이 줄 끝을 바꿔 받아 두어도(\r\n) 담는 것은 같게.
fn read(p: &Path) -> String {
    fs::read_to_string(p).unwrap_or_else(|e| panic!("{}: {e}", p.display())).replace("\r\n", "\n")
}

fn parse(p: &Path) -> serde_json::Value {
    serde_json::from_str(&read(p)).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
}

/// Mac 에 담나. 화면·지시문·사전은 처음부터 Mac 의 말로 적혀 있다.
fn for_mac() -> bool {
    env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "macos")
}

/// 본체의 글(pc!)과 같은 표로 Mac 의 말로.
fn to_mac(s: &str) -> String {
    let mut b = vec![0; mac::fill(s, &mut [])];
    mac::fill(s, &mut b);
    String::from_utf8(b).expect("바꾼 글이 깨졌어요")
}

/// 원본 사전에 본체에만 있는 글(more)을 더한다.
fn dictionary(shared: &Path, more: &Path) -> serde_json::Value {
    let mut all = words::json(parse(shared), words::text);
    if more.is_file() {
        let more = if for_mac() { words::json(parse(more), to_mac) } else { parse(more) };
        let into = all["strings"].as_object_mut().expect("사전에 strings 가 없어요");
        into.extend(more.as_object().cloned().unwrap_or_default());
    }
    all
}

/// 조각 하나의 글. 이은 조각이면 차례로 붙인다.
fn piece(web: &Path, name: &str) -> String {
    match JOINED.iter().find(|(n, _)| *n == name) {
        Some((_, parts)) => {
            let ext = name.rsplit('.').next().unwrap();
            parts.iter().map(|p| read(&web.join("desktop").join(format!("{p}.{ext}")))).collect()
        }
        None => read(&web.join(name)),
    }
}

/// `/* piece 이름 */` 또는 `// piece 이름` 줄에서 (앞머리, 이름, 꼬리)
fn piece_line(line: &str) -> Option<(&str, &str, &str)> {
    let (head, rest) = if let Some(r) = line.strip_prefix("/* piece ") { ("/*", r) } else { ("//", line.strip_prefix("// piece ")?) };
    let (name, tail) = match rest.strip_suffix(" */") {
        Some(n) => (n, " */"),
        None => (rest, ""),
    };
    (!name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || "._-".contains(c))).then_some((head, name, tail))
}

fn page(web: &Path) -> String {
    let mut out = String::new();
    for line in read(&web.join("page.html")).split_inclusive('\n') {
        match piece_line(line.trim_end_matches('\n')) {
            Some((head, name, tail)) => {
                write!(out, "{head} start {name}{tail}\n{}{head} end {name}{tail}\n", piece(web, name)).unwrap();
            }
            None => out.push_str(line),
        }
    }
    out
}

/// 첫 화면에서 가장 큰 스크립트를 떼어 내고 그 자리에는 부르는 줄만 남긴다: (화면, 스크립트).
/// 파일로 나가야 브라우저가 받으면서 옆 스레드에서 번역하고, 다음에 켤 때는 번역해 둔 것을 다시 쓴다.
fn split(html: &str) -> (String, &str) {
    const OPEN: &str = "<script>";
    const CLOSE: &str = "</script>";
    let (from, to) = html
        .match_indices(OPEN)
        .map(|(at, _)| at + OPEN.len())
        .filter_map(|from| Some((from, from + html[from..].find(CLOSE)?)))
        .max_by_key(|(from, to)| to - from)
        .expect("첫 화면에 스크립트가 없어요");
    let mut mark = DefaultHasher::new();
    html[from..to].hash(&mut mark);
    let call = format!("<script src=\"/app.js?v={:016x}\">", mark.finish());
    (format!("{}{call}{}", &html[..from - OPEN.len()], &html[to..]), &html[from..to])
}

/// 폴더 안의 파일을 이름 차례로.
fn files(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = fs::read_dir(dir).map(|d| d.flatten().map(|e| e.path()).filter(|p| p.is_file()).collect()).unwrap_or_default();
    v.sort();
    v
}

fn name_of(p: &Path) -> String {
    p.file_name().unwrap().to_string_lossy().into_owned()
}

fn main() {
    let here = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let server = here.join("../../server");
    let web = server.join("web");
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=build");
    println!("cargo:rerun-if-env-changed=PLOP_VERSION");
    for d in ["web", "prompts", "locales", "cards.json", "seek.json", "tools", LOOK, NEWAPP, GUIDE] {
        println!("cargo:rerun-if-changed={}", server.join(d).display());
    }
    let mut out = Out { dir: PathBuf::from(env::var_os("OUT_DIR").unwrap()), table: String::new(), n: 0 };
    if for_mac() {
        let info = out.dir.join("Info.plist");
        fs::write(&info, about::info(&env::var("PLOP_VERSION").or(env::var("CARGO_PKG_VERSION")).unwrap())).unwrap();
        println!("cargo:rustc-link-arg-bin=plop-core=-Wl,-sectcreate,__TEXT,__info_plist,{}", info.display());
    }

    let whole = words::screen(&fit::page(page(&web)));
    let (index, app) = split(&whole);
    out.put("index.html", index.as_bytes(), true);
    out.put("app.js", app.as_bytes(), true);
    for name in ["direct.html", "direct_panel.js", "keys.html", "link.html", "pair.html", "i18n.js"] {
        out.put(name, words::screen(&fit::other(name, read(&web.join(name)))).as_bytes(), true);
    }
    for p in files(&web.join("welcome")) {
        out.put(&format!("welcome/{}", name_of(&p)), words::screen(&fit::welcome(&name_of(&p), read(&p))).as_bytes(), true);
    }
    for p in files(&web.join("macview")) {
        out.put(&format!("macview/{}", name_of(&p)), words::screen(&fit::viewer(&name_of(&p), read(&p))).as_bytes(), true);
    }
    out.put("welcome/live.js", read(&web.join("desktop/live.js")).as_bytes(), true); // 물방울은 첫 화면과 한 벌
                                                                                     // 이미 줄어 있는 것은 그대로 담는다
    for d in ["fonts", "sounds"] {
        for p in files(&web.join(d)) {
            out.put(&format!("{d}/{}", name_of(&p)), &fs::read(&p).unwrap(), d == "sounds");
        }
    }
    // 메모의 기본 그림: 입체는 이미 줄인 webp, 선은 색을 입히기 앞의 모양
    for p in files(&web.join("dig")) {
        out.put(&format!("dig/{}", name_of(&p)), &fs::read(&p).unwrap(), p.extension().is_some_and(|e| e == "svg"));
    }
    for p in files(&server.join("prompts")) {
        out.put(&format!("prompts/{}", name_of(&p)), words::prompt(&read(&p)).as_bytes(), true);
    }
    out.put("guide.md", words::prompt(&read(&server.join(GUIDE))).as_bytes(), true);
    for p in files(&server.join(LOOK)) {
        out.put(&format!("look/{}", name_of(&p)), read(&p).as_bytes(), true);
    }
    out.put("cards.json", words::json(parse(&server.join("cards.json")), words::text).to_string().as_bytes(), true);
    out.put("seek.json", read(&server.join("seek.json")).as_bytes(), true);
    for p in files(&server.join("locales")) {
        let name = name_of(&p);
        if !name.starts_with('_') {
            out.put(&format!("locales/{name}"), dictionary(&p, &here.join("build").join(&name)).to_string().as_bytes(), true);
        }
    }
    if env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os != "windows") {
        for name in KIT {
            out.put(&format!("tools/{name}"), read(&server.join("tools").join(name)).as_bytes(), true);
        }
        out.put("newapp.json", read(&server.join(NEWAPP)).as_bytes(), true);
    }
    fs::write(out.dir.join("assets.rs"), format!("pub static ASSETS: &[Asset] = &[\n{}];\n", out.table)).unwrap();
}
