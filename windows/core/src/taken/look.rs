//! 모르는 파일 하나를 살핀다. 깨진 파일이 와도 무엇인지까지는 알리고 원본의 자리를 준다.
use super::ole::{Ole, MAGIC};
use super::{base, clean, decode, docs, front, is_utf8, mail, old, pack, picture, program, side, size, PICS};
use crate::listen;
use crate::os::media;
use crate::util::ext;
use std::fs;
use std::path::{Path, PathBuf};

const SOUNDS: [&str; 11] = ["flac", "aif", "aiff", "aifc", "amr", "caf", "opus", "3gp", "au", "snd", "ac3"];
const FILMS: [&str; 10] = ["mkv", "avi", "wmv", "webm", "flv", "mpg", "mpeg", "mts", "m2ts", "ogv"];
/// 훑어보기가 첫 모습을 그릴 줄 아는 것. 모르는 것을 물으면 20초를 멈춰 있다
const DRAWN: [&str; 19] =
    ["key", "pages", "numbers", "stl", "obj", "usdz", "usda", "usdc", "dae", "ply", "ttf", "otf", "ttc", "ai", "eps", "ps", "webarchive", "rtfd", "graffle"];
const RUNS: [&str; 18] = ["exe", "msi", "dll", "app", "dmg", "pkg", "command", "sh", "bat", "cmd", "ps1", "jar", "apk", "scr", "vbs", "deb", "rpm", "run"];
const NO_TEXT: &str = "없음 (이 형식에서는 글을 뽑지 못했다. 이 자리에서 더 볼 수 없으면 무엇인지까지만 말하고, 파고들어야 하면 일로 넘긴다)";
/// AI 를 고르는 쪽(route::need)이 이 말의 앞머리를 보고 영상을 볼 줄 아는 AI 를 고른다
const UNSEEN: &str = pc!("\n  (영상 파일인데 이 PC 가 장면을 뽑지 못했다. 영상을 볼 수 있으면 직접 본다.)");
const HEAD: usize = 256 * 1024;
const BODY: usize = 64 << 20;

/// 살핀 것: 무엇으로 볼지, AI 가 볼 자리, 그 줄 아래에 붙일 말
pub struct Seen {
    pub kind: &'static str,
    pub path: PathBuf,
    pub more: String,
}

struct Asked<'a> {
    path: &'a Path,
    /// 보낸 이름
    name: &'a str,
    ext: String,
    mime: String,
    desc: String,
    bytes: u64,
    head: Vec<u8>,
}

/// 뽑은 글의 자리와 덧붙일 말.
type Told = (Option<PathBuf>, String);

pub fn settle(path: &Path, name: &str) -> Seen {
    let (mime, desc) = media::kind(path);
    let bytes = path.metadata().map_or(0, |m| m.len());
    let q = Asked { path, name, ext: ext(path), mime, desc, bytes, head: front(path, HEAD).unwrap_or_default() };
    q.shown().or_else(|| q.heard()).unwrap_or_else(|| q.paper())
}

impl Asked<'_> {
    fn is(&self, list: &[&str], mime: &str) -> bool {
        list.contains(&self.ext.as_str()) || self.mime.starts_with(mime)
    }

    fn shown(&self) -> Option<Seen> {
        if !self.is(&PICS, "image/") || self.mime.contains("svg") {
            return None;
        }
        let same = self.path.with_extension("jpg");
        let to = if same.exists() { PathBuf::from(format!("{}.jpg", self.path.display())) } else { same };
        let kind = if self.ext.is_empty() { &self.mime } else { &self.ext };
        let (at, big) = (self.path.display(), size(self.bytes));
        let more = format!("\n  원본: {at} ({kind}, {big}. 볼 수 있게 바꾼 사본이 위의 사진이다. 원본을 다뤄야 하면 원본을 쓴다)");
        picture(self.path, &to).then_some(Seen { kind: "사진", path: to, more })
    }

    fn heard(&self) -> Option<Seen> {
        let to = PathBuf::from(format!("{}.m4a", self.path.display()));
        if !self.is(&SOUNDS, "audio/") || !media::m4a(self.path, &to) {
            return None;
        }
        let at = self.path.display();
        let more = match listen::text(&to) {
            Some(said) => format!("\n  받아쓴 글: {said} (원본: {at})"),
            None => format!("\n  받아쓴 글: 없음 (들을 수 있으면 직접 듣는다. 원본: {at})"),
        };
        Some(Seen { kind: "음성", path: to, more })
    }

    fn paper(&self) -> Seen {
        let (at, mut more) = self.told();
        if self.is(&FILMS, "video/") {
            more += UNSEEN;
        }
        let bytes = |p: &PathBuf| size(p.metadata().map_or(0, |m| m.len()));
        let text = at.map_or(NO_TEXT.to_string(), |p| format!("{} ({})", p.display(), bytes(&p)));
        let what = match (self.desc.as_str(), self.ext.as_str()) {
            ("", "") => "알 수 없음".to_string(),
            ("", ext) => format!("이름이 .{ext} 인 파일"),
            (desc, _) => desc.to_string(),
        };
        let mut more = format!("\n  뽑은 글: {text}\n  종류: {what}, {}{more}", size(self.bytes));
        if RUNS.contains(&self.ext.as_str()) || self.desc.contains("executable") {
            media::from_outside(self.path);
            more += "\n  (실행할 수 있는 파일이다. 사용자가 실행해 달라고 하지 않았으면 실행하지 않는다.)";
        }
        Seen { kind: "문서", path: self.path.to_path_buf(), more }
    }

    fn told(&self) -> Told {
        let h = &self.head[..];
        if h.starts_with(b"MZ") || h.starts_with(b"\x7fELF") || self.desc.contains("Mach-O") {
            return self.program();
        }
        let known = if h.starts_with(b"SQLite format 3\0") {
            self.write(base::text(self.path))
        } else if h.starts_with(MAGIC) {
            self.old()
        } else if h.starts_with(b"%PDF") {
            self.pdf()
        } else if docs::known(&self.ext) {
            self.write(Some(docs::extract(self.path)))
        } else if ["eml", "mht", "mhtml"].contains(&self.ext.as_str()) || self.mime == "message/rfc822" {
            front(self.path, 200 << 20).map(|raw| self.mail(mail::read(&raw)))
        } else if h.starts_with(b"bplist") {
            self.write(media::plist(self.path))
        } else {
            None
        };
        known.or_else(|| self.plain()).unwrap_or_else(|| self.inside())
    }

    fn write(&self, text: Option<String>) -> Option<Told> {
        let text = text.filter(|t| !t.trim().is_empty())?;
        Some((Some(side(self.path, &text)?), String::new()))
    }

    /// AI 는 이름이 pdf 라야 pdf 로 연다.
    fn pdf(&self) -> Option<Told> {
        let to = PathBuf::from(format!("{}.pdf", self.path.display()));
        super::up::place(self.path, &to).ok()?;
        Some((Some(to), "\n  (PDF 라 위의 파일을 직접 열어 읽는다.)".into()))
    }

    fn old(&self) -> Option<Told> {
        let o = Ole::open(self.path)?;
        let text = old::text(&o);
        if !text.trim().is_empty() {
            return Some(self.mail((text, old::attachments(&o))));
        }
        let locked = "\n  (비밀번호가 걸린 문서라 열지 못했다. 사용자에게 비밀번호를 물어보거나 풀어서 다시 보내 달라고 한다.)";
        old::locked(&o).then(|| (None, locked.into()))
    }

    /// 글과, 거기 붙어 온 파일을 옆에 둔다.
    fn mail(&self, (text, files): (String, mail::Attached)) -> Told {
        let mut more = String::new();
        let root = pack::folder(self.path);
        if !files.is_empty() && fs::create_dir_all(&root).is_ok() {
            for (i, (name, raw)) in files.iter().take(100).enumerate() {
                let to = pack::inside(&root, name).filter(|p| !p.exists()).or_else(|| pack::inside(&root, &format!("{}-{name}", i + 1)));
                let _ = fs::write(to.unwrap_or_else(|| root.join(format!("{}", i + 1))), raw);
            }
            pack::settle(&root);
            let names: Vec<&str> = files.iter().take(pack::SHOW).map(|f| f.0.as_str()).collect();
            more = format!("\n  메일에 붙은 파일: {} ({})", root.display(), names.join(", "));
        }
        (side(self.path, &text), more)
    }

    fn program(&self) -> Told {
        let b = front(self.path, BODY).unwrap_or_default();
        let windows = b.starts_with(b"MZ");
        let broken = || ("윈도우 프로그램(머리글이 깨져 있음)".to_string(), vec![]);
        let (what, told) = if windows { program::windows(&b).unwrap_or_else(broken) } else { (self.desc.clone(), vec![]) };
        let words = program::strings(&b[..b.len().min(6 << 20)]);
        let mut text = [what.clone(), self.desc.clone(), String::new(), told.join("\n"), "\n[프로그램 안에 들어 있는 글]".into(), words.join("\n")].join("\n");
        let mut more = if what.is_empty() { what } else { format!("\n  무엇: {what}") };
        // 저절로 풀리는 묶음이면 실행하지 않고 풀어 본다
        let low = self.desc.to_lowercase();
        if windows && ["self-extracting", ".rar", "7z"].iter().any(|k| low.contains(k)) {
            if let Some((list, said)) = self.open() {
                text += &format!("\n\n[묶음 속 파일]\n{}", fs::read_to_string(list).unwrap_or_default());
                more += &said;
            }
        }
        (side(self.path, &text), more)
    }

    /// 글로 된 것. AI 는 UTF-8 만 바로 읽으니 다른 글자표면 바꾼 사본을 준다.
    fn plain(&self) -> Option<Told> {
        let first = decode(&self.head, self.bytes > self.head.len() as u64)?;
        if self.head.starts_with(b"\xff\xfe") || self.head.starts_with(b"\xfe\xff") || !is_utf8(&self.head) {
            let all = front(self.path, BODY).and_then(|raw| decode(&raw, true)).unwrap_or(first);
            return Some((side(self.path, &all), String::new()));
        }
        Some((Some(self.path.to_path_buf()), "\n  (글로 된 파일이라 그대로 Read 로 연다. 길면 나눠서 연다.)".into()))
    }

    fn open(&self) -> Option<(PathBuf, String)> {
        pack::open(self.path, &clean(self.name, 120), &self.desc, pack::BYTES)
    }

    /// 묶음이면 풀고, 그림으로 그릴 수 있으면 그리고, 그도 아니면 들어 있는 글이라도 뽑는다.
    fn inside(&self) -> Told {
        let got = self.open();
        let shot = PathBuf::from(format!("{}.미리보기.png", self.path.display()));
        let drawn = DRAWN.contains(&self.ext.as_str()) && media::drawn(self.path, &shot, 1600);
        let pic = if drawn { format!("\n  미리보기 그림: {} (Read 로 본다)", shot.display()) } else { String::new() };
        if let Some((list, more)) = got {
            return (Some(list), more + &pic);
        }
        let words = program::strings(&front(self.path, 6 << 20).unwrap_or_default());
        let text = || side(self.path, &format!("{}\n\n[파일 안에 들어 있는 글]\n{}", self.desc, words.join("\n")));
        (if words.len() > 5 { text() } else { None }, pic)
    }
}
