//! 받은 파일을 들여다보거나 다른 꼴로 바꾸는 것. macOS 에 원래 있는 도구를 쓰고, 그 도구가 없는 곳에서는 못 한다고 답한다.
//! 남이 만든 파일이라 따로 도는 프로그램에게 맡긴다. 그것이 멎거나 꺼져도 plop 은 멀쩡하다.
use super::proc;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

/// 그 도구들이 이 컴퓨터에 있는가.
pub const HERE: bool = cfg!(target_os = "macos");

fn run(program: &str, args: &[&OsStr], secs: u64) -> Option<String> {
    let mut cmd = Command::new(Path::new(program).is_file().then_some(program)?);
    let o = proc::output(cmd.args(args).env("LC_ALL", "en_US.UTF-8"), None, Duration::from_secs(secs)).ok()?;
    o.ok().then_some(o.out)
}

/// 정말 만들어졌나. 못 만들고도 잘 끝났다고 하는 도구가 있다.
fn made(at: &Path) -> bool {
    at.metadata().is_ok_and(|m| m.is_file() && m.len() > 0)
}

/// 사진(HEIC, TIFF, PSD, RAW …)을 긴 변이 side 안인 JPEG 로.
pub fn jpeg(from: &Path, to: &Path, side: u32) -> bool {
    const SIPS: &str = "/usr/bin/sips";
    // 줄이라는 말(-Z)은 작은 사진을 키우기도 해서, 클 때만 한다
    let long = run(SIPS, &["-g".as_ref(), "pixelWidth".as_ref(), "-g".as_ref(), "pixelHeight".as_ref(), from.as_ref()], 20);
    let long = long.unwrap_or_default().lines().filter_map(|l| l.rsplit_once(": ")?.1.trim().parse::<u32>().ok()).max().unwrap_or(0);
    let side = side.min(long.max(1)).to_string();
    let how = ["-s", "format", "jpeg", "-s", "formatOptions", "88", "-Z", &side].map(OsStr::new);
    run(SIPS, &[&how[..], &[from.as_ref(), "--out".as_ref(), to.as_ref()]].concat(), 60);
    made(to)
}

fn sound(how: [&str; 4], from: &Path, to: &Path) -> bool {
    run("/usr/bin/afconvert", &[&how.map(OsStr::new)[..], &[from.as_ref(), to.as_ref()]].concat(), 120);
    made(to)
}

/// 소리(FLAC, AIFF, AMR …)를 어디서나 들을 수 있는 m4a 로.
pub fn m4a(from: &Path, to: &Path) -> bool {
    sound(["-f", "m4af", "-d", "aac"], from, to)
}

/// 짧은 소리를 그대로 담은 WAV 로. 어느 브라우저나 튼다.
pub fn wav(from: &Path, to: &Path) -> bool {
    sound(["-f", "WAVE", "-d", "LEI16"], from, to)
}

/// 영상을 작게 담은 MP4 로. goal 바이트 안에 들 때까지 크기를 한 단계씩 줄인다.
pub fn light(from: &Path, to: &Path, goal: u64) -> bool {
    ["Preset1280x720", "Preset960x540", "PresetMediumQuality"].iter().any(|size| {
        let how = ["--replace", "--preset", size, "--source"].map(OsStr::new);
        run("/usr/bin/avconvert", &[&how[..], &[from.as_ref(), "--output".as_ref(), to.as_ref()]].concat(), 600);
        !made(to) || to.metadata().is_ok_and(|m| m.len() <= goal)
    });
    made(to)
}

/// 훑어보기(Quick Look)가 그린 첫 모습을 PNG 로.
pub fn drawn(from: &Path, to: &Path, side: u32) -> bool {
    let (dir, side) = (to.with_extension("ql"), side.to_string());
    if std::fs::create_dir_all(&dir).is_err() {
        return false;
    }
    run("/usr/bin/qlmanage", &["-t".as_ref(), "-s".as_ref(), side.as_ref(), "-o".as_ref(), dir.as_ref(), from.as_ref()], 20);
    let got = std::fs::read_dir(&dir).into_iter().flatten().flatten().map(|e| e.path()).find(|p| p.extension().is_some_and(|e| e == "png"));
    let ok = got.is_some_and(|p| std::fs::rename(p, to).is_ok());
    let _ = std::fs::remove_dir_all(&dir);
    ok && made(to)
}

/// 옛 워드 문서(doc, rtf)의 글.
pub fn words(from: &Path) -> Option<String> {
    run("/usr/bin/textutil", &["-convert".as_ref(), "txt".as_ref(), "-stdout".as_ref(), from.as_ref()], 40)
}

/// 이진 plist 를 글로.
pub fn plist(from: &Path) -> Option<String> {
    run("/usr/bin/plutil", &["-convert".as_ref(), "xml1".as_ref(), "-o".as_ref(), "-".as_ref(), from.as_ref()], 15)
}

/// Xcode가 쓰는 XML과 이진 설정에서 내보내는 곳만 확인한다. 파일 이름은 프로그램에 넘기지 않는다.
pub(crate) fn export_destination(bytes: &[u8]) -> Option<String> {
    let plist: serde_json::Value = serde_json::from_slice(bytes).ok().or_else(|| {
        if !HERE {
            return None;
        }
        let mut cmd = Command::new("/usr/bin/plutil");
        let out = proc::output(cmd.args(["-convert", "json", "-o", "-", "-"]), Some(bytes), Duration::from_secs(2)).ok()?;
        serde_json::from_str(out.ok().then_some(&out.out)?).ok()
    })?;
    match plist.as_object()?.get("destination") {
        Some(value) => value.as_str().map(str::to_owned),
        None if plist["method"].is_string() => Some("export".into()),
        _ => None,
    }
}

/// 속을 보고 안 종류: (MIME, 설명). 모르면 빈 글.
pub fn kind(of: &Path) -> (String, String) {
    let ask = |how: &[&str]| {
        let args: Vec<&OsStr> = how.iter().map(OsStr::new).chain([of.as_os_str()]).collect();
        run("/usr/bin/file", &args, 10).map(|s| crate::util::one_line(&s)).unwrap_or_default()
    };
    (ask(&["-b", "--mime-type"]), crate::util::head(&ask(&["-b"]), 300))
}

/// 묶음을 다루는 프로그램. macOS 와 윈도우에 원래 있는 bsdtar 는 zip, 7z, rar, iso, cab 도 푼다.
fn tar() -> Option<PathBuf> {
    let at = if cfg!(windows) { PathBuf::from(std::env::var_os("SystemRoot")?).join(r"System32\tar.exe") } else { "/usr/bin/bsdtar".into() };
    at.is_file().then_some(at)
}

/// 묶음을 at 폴더에서 다루는 명령. 윈도우의 tar 는 그 컴퓨터의 글자표에 없는 글자가 든 길을 열지 못해, 한글 폴더의 이름을 넘기지 않는다.
fn tar_at(at: &Path, how: &str, pack: PathBuf) -> Option<Command> {
    let mut cmd = Command::new(tar()?);
    cmd.current_dir(at).arg(how).arg(pack).env("LC_ALL", "en_US.UTF-8");
    Some(cmd)
}

/// 묶음에 든 것의 이름. 폴더는 뺀다.
pub fn listed(pack: &Path) -> Vec<String> {
    let cmd = pack.parent().zip(pack.file_name()).and_then(|(at, name)| tar_at(at, "-tf", name.into()));
    let got = cmd.and_then(|mut c| proc::output(&mut c, None, Duration::from_secs(40)).ok()).filter(proc::Output::ok);
    got.iter().flat_map(|o| o.out.lines()).filter(|l| !l.is_empty() && !l.ends_with('/')).map(String::from).collect()
}

/// 묶음을 바로 옆의 폴더 to 에 푸는 명령.
pub fn unpack(pack: &Path, to: &Path) -> Option<Command> {
    let mut cmd = tar_at(to, "-xf", Path::new("..").join(pack.file_name()?))?;
    cmd.args(["--no-same-owner", "--no-same-permissions"]);
    Some(cmd)
}

/// 파일 하나를 눌러 둔 것(bz2, xz)을 푸는 명령. head 는 그 파일의 앞머리.
pub fn unsqueeze(head: &[u8], from: &Path, to: &Path) -> Option<Command> {
    let (program, squeezed) = match () {
        _ if head.starts_with(b"BZh") => ("/usr/bin/bunzip2", PathBuf::from(format!("{}.bz2", to.display()))),
        _ if head.starts_with(b"\xfd7zXZ\0") => ("/usr/bin/compression_tool", from.to_path_buf()),
        _ => return None,
    };
    let mut cmd = Command::new(Path::new(program).is_file().then_some(program)?);
    if squeezed == from {
        cmd.args(["-decode", "-a", "lzma", "-i"]).arg(from).arg("-o").arg(to);
    } else {
        std::fs::copy(from, &squeezed).ok()?; // 누른 것과 같은 자리에 풀고, 누른 것은 지우는 도구다
        cmd.arg(squeezed);
    }
    Some(cmd)
}

/// 남이 보낸 것이라고 적어 둔다. 사람이 열 때 운영체제가 한 번 더 살핀다.
pub fn from_outside(path: &Path) {
    #[cfg(windows)]
    let _ = std::fs::write(format!("{}:Zone.Identifier", path.display()), "[ZoneTransfer]\r\nZoneId=3\r\n");
    #[cfg(not(windows))]
    {
        let note = format!("0081;{:x};plop;", crate::util::now() as u64);
        run("/usr/bin/xattr", &["-w".as_ref(), "com.apple.quarantine".as_ref(), note.as_ref(), path.as_ref()], 5);
    }
}

/// 푼 파일의 실행 표시를 떼고, 잠긴 채 풀린 것도 지울 수 있게 한다. 윈도우에는 그런 표시가 없다.
pub fn harmless(path: &Path, dir: bool) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(if dir { 0o755 } else { 0o644 }));
    }
    #[cfg(not(unix))]
    let _ = (path, dir);
}

/// 받은 영상에서 알아낸 것과 뽑은 장면.
#[derive(serde::Serialize, serde::Deserialize, Debug, Default)]
pub struct Film {
    pub seconds: f64,
    pub width: u32,
    pub height: u32,
    /// 찍은 때(초). 적혀 있지 않으면 None
    pub made: Option<f64>,
    pub sound: bool,
    pub shots: Vec<PathBuf>,
}

/// 영상의 장면을 `<stem>-1.jpg` 부터 n 장 뽑는다. 뽑을 길이 없거나 열 수 없는 영상이면 None.
pub fn film(from: &Path, stem: &Path, n: usize) -> Option<Film> {
    #[cfg(all(target_os = "macos", not(test)))]
    {
        let mut cmd = Command::new(std::env::current_exe().ok()?);
        let o = proc::output(cmd.arg("film").args([from, stem]).arg(n.to_string()), None, Duration::from_secs(120)).ok()?;
        return serde_json::from_str(o.out.lines().last()?).ok().filter(|f: &Film| !f.shots.is_empty());
    }
    #[cfg(all(target_os = "macos", test))]
    return super::mac_film::film(from, stem, n);
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (from, stem, n);
        None
    }
}

/// `plop-core film <영상> <앞머리> <장수>`: film 이 띄우는 쪽.
pub fn main(args: &[String]) -> i32 {
    #[cfg(target_os = "macos")]
    if let [from, stem, n] = args {
        if let Some(f) = super::mac_film::film(from.as_ref(), stem.as_ref(), n.parse().unwrap_or(4)) {
            println!("{}", serde_json::to_string(&f).unwrap_or_default());
            return 0;
        }
    }
    let _ = args;
    1
}
