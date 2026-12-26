//! 묶음을 옆 폴더에 푼다. 남이 만든 것이라 밖으로 나가는 이름, 바깥을 가리키는 이음, 끝없이 불어나는 것을 막고, 푼 것은 실행하지 않는다.
use super::{docs, flat, front, picture, side, size, PICS};
use crate::os::{self, media, proc};
use crate::util::{ext, one_line};
use flate2::read::MultiGzDecoder;
use regex::Regex;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::LazyLock;
use std::time::{Duration, Instant};
use zip::read::HasZipMetadata;

/// 푸는 양의 끝
const FILES: usize = 3000;
pub(super) const BYTES: u64 = 1 << 30;
const SECS: u64 = 90;
/// 속의 문서와 사진 가운데 읽을 수 있게 해 두는 수
const INNER: usize = 40;
/// 줄에 이름을 적는 수
pub(super) const SHOW: usize = 25;
const TOO_BIG: &str = "너무 크거나 많아 일부만 풀었다";

/// 푼 것: 덧붙일 말과 묶음 속 이름.
type Listed = (String, Vec<String>);

pub(super) fn folder(path: &Path) -> PathBuf {
    path.with_file_name(format!("{}-푼것", path.file_stem().unwrap_or_default().to_string_lossy()))
}

/// 묶음 속 이름 → root 안의 자리. 위로 나가는 이름과 파일 이름에 못 쓰는 글자는 뗀다.
pub(super) fn inside(root: &Path, name: &str) -> Option<PathBuf> {
    let safe = |c: char| if c.is_control() || r#":*?"<>|"#.contains(c) { '_' } else { c };
    let mut at = root.to_path_buf();
    for part in name.split(['/', '\\']) {
        let part: String = part.trim_end_matches([' ', '.']).chars().take(120).map(safe).collect();
        if !part.is_empty() {
            at.push(part);
        }
    }
    (at != root).then_some(at)
}

/// 한국어 윈도우에서 묶은 zip 은 이름이 그 글자표로 들어 있다.
fn name_of(raw: &[u8]) -> String {
    match std::str::from_utf8(raw) {
        Ok(s) => s.to_string(),
        Err(_) => os::cp949(raw).unwrap_or_else(|| String::from_utf8_lossy(raw).into_owned()),
    }
}

/// from 에서 left 가 바닥날 때까지 옮긴다.
fn pour(from: &mut impl Read, to: &Path, left: &mut u64) -> io::Result<()> {
    to.parent().map_or(Ok(()), fs::create_dir_all)?;
    let n = io::copy(&mut from.take(*left), &mut File::create(to)?)?;
    *left -= n;
    Ok(())
}

fn too_big(most: u64) -> String {
    format!("너무 커서 앞의 {}만 풀었다", size(most))
}

/// Mac 이 묶음에 함께 넣는 찌꺼기인가.
fn litter(name: &str) -> bool {
    let last = name.rsplit('/').next().unwrap_or("");
    name.contains("__MACOSX/") || last == ".DS_Store" || last.starts_with("._")
}

fn unzip(path: &Path, root: &Path, most: u64) -> Option<Listed> {
    let mut z = zip::ZipArchive::new(File::open(path).ok()?).ok()?;
    let (mut note, mut names, mut left, mut n) = (String::new(), vec![], most, 0);
    for i in 0..z.len() {
        let Ok(raw) = z.by_index_raw(i) else { continue };
        let (name, bytes, locked) = (name_of(raw.name_raw()), raw.size(), raw.get_metadata().is_encrypted());
        drop(raw);
        if name.ends_with('/') || litter(&name) {
            continue;
        }
        names.push(format!("{}\t{}", flat(&name.replace('/', " / "), 400), size(bytes)));
        let Some(to) = inside(root, &name).filter(|_| note.is_empty()) else { continue };
        n += 1;
        if locked {
            note = "비밀번호가 걸려 있어 풀지 못했다. 사용자에게 비밀번호를 물어본다".into();
        } else if n > FILES {
            note = format!("너무 많아 앞의 {FILES}개만 풀었다");
        } else if let Ok(mut f) = z.by_index(i) {
            let _ = pour(&mut f, &to, &mut left); // 하나가 깨졌어도 나머지는 푼다
            if left == 0 {
                note = too_big(most);
            }
        }
    }
    Some((note, names))
}

/// 푸는 프로그램을 띄우고, 풀린 크기를 보다가 넘치면 멈춘다.
fn watched(mut cmd: Command, root: &Path, most: u64) -> String {
    let quiet = cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    let Ok(mut run) = proc::spawn(quiet) else { return String::new() };
    let stop = Instant::now() + Duration::from_secs(SECS);
    loop {
        match run.wait(Duration::from_millis(400)) {
            Some(0) => return String::new(),
            Some(_) => return "일부를 풀지 못했다(비밀번호가 걸렸거나 깨진 묶음일 수 있다)".into(),
            None => {}
        }
        let mut seen = (0, 0);
        walk(root, &mut |_, m| seen = (seen.0 + 1, seen.1 + m.len()));
        if seen.0 > FILES || seen.1 > most || Instant::now() > stop {
            run.killer().kill();
            return TOO_BIG.into();
        }
    }
}

/// tar 와 tar.gz. 윈도우의 tar 는 그 컴퓨터의 글자표에 없는 이름을 풀지 못해 직접 푼다.
fn untar(path: &Path, root: &Path, most: u64) -> Option<Listed> {
    let file = File::open(path).ok()?;
    let from: Box<dyn Read> = if front(path, 2)? == b"\x1f\x8b" { Box::new(MultiGzDecoder::new(file)) } else { Box::new(file) };
    let mut pack = tar::Archive::new(from.take(most.saturating_mul(2))); // 건너뛰는 것이 끝없이 불어날 수도 있다
    let (mut names, mut note, mut left) = (vec![], String::new(), most);
    for one in pack.entries().ok()? {
        let Ok(mut one) = one else {
            note = "끝이 깨져 앞의 것만 풀었다".into();
            break;
        };
        let name = name_of(&one.path_bytes());
        let Some(to) = inside(root, &name).filter(|_| one.header().entry_type().is_file() && !litter(&name)) else { continue };
        if names.len() == FILES {
            note = format!("너무 많아 앞의 {FILES}개만 풀었다");
            break;
        }
        names.push(flat(&name.replace('/', " / "), 400));
        let _ = pour(&mut one, &to, &mut left); // 하나가 깨졌어도 나머지는 푼다
        if left == 0 {
            note = too_big(most);
            break;
        }
    }
    (!names.is_empty()).then_some((note, names))
}

/// 그 밖의 묶음(7z, rar, iso …)은 이 컴퓨터에 원래 있는 도구로.
/// 이름은 풀린 파일에서 읽는다. 도구가 글로 적어 주는 이름은 윈도우에서 한글이 깨진다.
fn others(path: &Path, root: &Path, most: u64) -> Option<Listed> {
    let told = media::listed(path);
    let cmd = media::unpack(path, root).filter(|_| !told.is_empty())?;
    let note = watched(cmd, root, most);
    let mut names = vec![];
    walk(root, &mut |p, m| {
        if let Some(at) = p.strip_prefix(root).ok().filter(|_| m.is_file()) {
            names.push(at.to_string_lossy().replace('\\', "/"));
        }
    });
    names.sort();
    let names = if names.is_empty() { told } else { names };
    Some((note, names.iter().map(|n| flat(&n.replace('/', " / "), 400)).collect()))
}

/// 묶음이 아니라 파일 하나를 눌러 둔 것(gz, bz2, xz).
fn ungz(path: &Path, root: &Path, name: &str, most: u64) -> Option<Listed> {
    static TAIL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\.(gz|bz2|xz)$").unwrap());
    let head = front(path, 6)?;
    let to = inside(root, &TAIL.replace(name, "")).unwrap_or_else(|| root.join("파일"));
    let note = if head.starts_with(b"\x1f\x8b") {
        let mut left = most;
        let _ = pour(&mut MultiGzDecoder::new(File::open(path).ok()?), &to, &mut left); // 끝이 깨졌어도 푼 데까지 쓴다
        if left == 0 {
            too_big(most)
        } else {
            String::new()
        }
    } else {
        watched(media::unsqueeze(&head, path, &to)?, root, most)
    };
    to.metadata().is_ok_and(|m| m.len() > 0).then(|| (note, vec![to.file_name().unwrap_or_default().to_string_lossy().into_owned()]))
}

/// 폴더 속 모든 것. 이음은 따라가지 않는다.
fn walk(dir: &Path, seen: &mut impl FnMut(&Path, &fs::Metadata)) {
    for e in fs::read_dir(dir).into_iter().flatten().flatten() {
        let (p, Ok(m)) = (e.path(), e.metadata()) else { continue };
        if m.is_dir() {
            media::harmless(&p, true);
            walk(&p, seen);
        }
        seen(&p, &m);
    }
}

/// 푼 것에서 이음과 실행 표시를 뗀다. 남은 파일들을 준다.
fn tame(root: &Path) -> Vec<PathBuf> {
    let mut files = vec![];
    walk(root, &mut |p, m| {
        if m.is_file() {
            media::harmless(p, false);
            files.push(p.to_path_buf());
        } else if !m.is_dir() {
            let _ = fs::remove_file(p).or_else(|_| fs::remove_dir(p));
        }
    });
    files.sort();
    files
}

/// 푼 것을 살핀다: 속의 문서도 글을 뽑아 옆에 두고, 못 여는 사진은 바꿔 둔다.
pub(super) fn settle(root: &Path) -> Vec<PathBuf> {
    let files = tame(root);
    let readable = |p: &&PathBuf| {
        let e = ext(p);
        PICS.contains(&e.as_str()) || docs::readable(&e)
    };
    for p in files.iter().filter(readable).take(INNER) {
        if PICS.contains(&ext(p).as_str()) {
            picture(p, &PathBuf::from(format!("{}.jpg", p.display())));
        } else {
            docs::line(p);
        }
    }
    files
}

/// 묶음이면 풀고 (목록을 적어 둔 자리, 덧붙일 말)을 준다.
pub(super) fn open(path: &Path, name: &str, desc: &str, most: u64) -> Option<(PathBuf, String)> {
    let root = folder(path);
    fs::create_dir_all(&root).ok()?;
    let some = |l: &Listed| !l.1.is_empty();
    let got = unzip(path, &root, most)
        .filter(some)
        .or_else(|| untar(path, &root, most))
        .or_else(|| others(path, &root, most))
        .or_else(|| ungz(path, &root, name, most));
    let files = settle(&root);
    if files.is_empty() {
        let _ = fs::remove_dir_all(&root);
    }
    let (note, names) = got?;
    let head = [desc.to_string(), format!("들어 있는 파일 {}개{}", names.len(), if note.is_empty() { note.clone() } else { format!(" ({note})") })];
    let list = side(path, &format!("{}\n\n{}", one_line(&head[0]) + "\n" + &head[1], names.join("\n")))?;
    let mut more = String::new();
    if !files.is_empty() {
        let at = root.display();
        more = format!("\n  푼 자리: {at} (파일 {}개. Read·Glob 으로 바로 볼 수 있고, 안에 든 문서의 글은 같은 이름 뒤에 .txt)", files.len());
    }
    if !note.is_empty() {
        more += &format!("\n  {note}.");
    }
    let shown: Vec<&str> = names.iter().take(SHOW).map(|n| n.split('\t').next().unwrap_or("")).collect();
    let rest = if names.len() > SHOW { format!(" 외 {}개", names.len() - SHOW) } else { String::new() };
    Some((list, more + "\n  들어 있는 것: " + &shown.join(", ") + &rest))
}
