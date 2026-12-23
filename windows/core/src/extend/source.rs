//! 받을 것을 임시 자리에 펼치기만 한다: https 주소(git 저장소, 묶음 파일), 이 PC 의 폴더와 묶음, 붙여 넣은 글. 아무것도 실행하지 않는다.
use super::pack;
use crate::os::proc::{self, Output};
use crate::prelude::*;
use crate::threads::text::rx;
use crate::{outside, paths};
use std::fs;
use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;
use url::Url;

/// 묶음 파일의 크기와 풀었을 때의 크기
const ZIP: u64 = 20 * 1024 * 1024;
const OPEN: u64 = 60 * 1024 * 1024;
const FILES: usize = 3000;
const TEXT: usize = 200_000;
const PACKED: [&str; 2] = [".zip", ".plop-addon"];
const CLONE: Duration = Duration::from_secs(180);
const NO_GIT: &str = "git 이 없어 받지 못했어요. git-scm.com 에서 깔고 다시 해 주세요.";

rx!(TREE, r"^/([^/]+/[^/]+?)(?:\.git)?/tree/([^/]+)/(.+?)/*$");
rx!(REF, r"^[A-Za-z0-9_][A-Za-z0-9_./\-]{0,100}$");
rx!(SKILL_NAME, r"(?m)^name:\s*([A-Za-z0-9_.\-]{1,40})");

/// 어디서 온 어느 판인가.
#[derive(Clone, Default)]
pub struct Got {
    pub from: String,
    pub ver: String,
    /// git 에서 받았으면 저장소, 그 안의 자리들, 받은 커밋
    pub git: String,
    pub paths: Vec<String>,
    pub commit: String,
}

impl Got {
    pub fn json(&self) -> Value {
        json!({"from": self.from, "ver": self.ver, "git": self.git, "paths": self.paths, "commit": self.commit})
    }
}

fn no(e: std::io::Error) -> Bad {
    Bad::new(500, format!("받은 것을 적지 못했어요: {e}"))
}

/// {"url"} 이나 {"path"} 나 {"text"} 를 받아 to 에 펼친다.
pub fn fetch(d: &Value, to: &Path) -> Result<Got, Bad> {
    let given = |k: &str| Some(st(&d[k]).trim()).filter(|v| !v.is_empty());
    fs::create_dir_all(to).map_err(no)?;
    if let Some(url) = given("url") {
        from_url(url, to)
    } else if let Some(path) = given("path") {
        from_path(path, to)
    } else if let Some(text) = given("text") {
        from_text(text, to)
    } else {
        bad(400, "url·path·text 가운데 하나를 주세요.")
    }
}

// ---------------------------------------------------------------- 주소
fn from_url(url: &str, to: &Path) -> Result<Got, Bad> {
    let u = Url::parse(url).ok().filter(|u| u.scheme() == "https" && u.host_str().is_some() && u.username().is_empty() && u.password().is_none());
    let Some(u) = u else { return bad(400, "https 주소만 받아요.") };
    if PACKED.iter().any(|e| u.path().to_lowercase().ends_with(e)) {
        let data = download(u.as_str())?;
        unpack(&data, to)?;
        return Ok(Got { from: url.into(), ver: short(&sha256_hex(&data)), ..Got::default() });
    }
    let tree = TREE.captures(u.path()).filter(|_| u.host_str() == Some("github.com"));
    let (git, branch, paths) = match tree {
        Some(c) => (format!("https://github.com/{}.git", &c[1]), c[2].to_string(), vec![crate::util::from_url(&c[3])]),
        None => {
            let bare = format!("https://{}{}", &u[url::Position::BeforeHost..url::Position::AfterPort], u.path().trim_end_matches('/'));
            (if bare.ends_with(".git") { bare } else { bare + ".git" }, String::new(), vec![])
        }
    };
    let commit = clone(&git, &branch, &paths, to)?;
    Ok(Got { from: url.into(), ver: short(&commit), git, paths, commit })
}

fn short(sha: &str) -> String {
    head(sha, 12)
}

fn download(url: &str) -> Result<Vec<u8>, Bad> {
    let mut r = outside::agent(5, Duration::from_secs(60)).get(url).call().map_err(|e| Bad::new(409, format!("받지 못했어요({}).", outside::why(&e))))?;
    if !r.status().is_success() {
        return bad(409, format!("받지 못했어요({}). 주소를 확인해 주세요.", r.status().as_u16()));
    }
    let mut data = vec![];
    r.body_mut().as_reader().take(ZIP + 1).read_to_end(&mut data).map_err(|_| Bad::new(409, "받다가 끊겼어요. 다시 해 주세요."))?;
    if data.len() as u64 > ZIP {
        return bad(400, "20MB 넘는 묶음은 받지 않아요.");
    }
    Ok(data)
}

/// 저장소를 얕게 받아 필요한 자리만 옮기고, 받은 커밋을 준다.
pub fn clone(git: &str, branch: &str, paths: &[String], to: &Path) -> Result<String, Bad> {
    if !(branch.is_empty() || REF.is_match(branch)) || paths.iter().any(|p| !paths::plain(p) || p.split('/').any(|s| s == "..")) {
        return bad(400, "저장소 안에 그 폴더가 없어요.");
    }
    let at = to.with_extension("git");
    let _ = fs::remove_dir_all(&at);
    let _gone = Scratch(at.clone());
    let mut args = vec!["clone", "--depth", "1", "--quiet", "--no-tags"];
    if !paths.is_empty() {
        args.extend(["--filter=blob:none", "--sparse"]);
    }
    if !["", "HEAD"].contains(&branch) {
        args.extend(["--branch", branch]);
    }
    let place = at.to_string_lossy().into_owned();
    args.extend(["--", git, &place]);
    if !run(None, &args)?.ok() {
        return bad(409, "git 으로 받지 못했어요. 주소를 확인해 주세요.");
    }
    if !paths.is_empty() {
        let set: Vec<&str> = ["sparse-checkout", "set", "--"].into_iter().chain(paths.iter().map(String::as_str)).collect();
        if !run(Some(&at), &set)?.ok() {
            return bad(409, "git 으로 받지 못했어요. 주소를 확인해 주세요.");
        }
    }
    let commit = run(Some(&at), &["rev-parse", "HEAD"])?.out.trim().to_string();
    let roots: Vec<PathBuf> = if paths.is_empty() { vec![at.clone()] } else { paths.iter().map(|p| at.join(p)).collect() };
    for from in &roots {
        if !from.is_dir() {
            return bad(400, "저장소 안에 그 폴더가 없어요.");
        }
        // 자리가 여럿이면 저마다 스킬 하나다
        let dir = if roots.len() > 1 { to.join("skills").join(from.file_name().unwrap_or_default()) } else { to.to_path_buf() };
        gather(from, &dir)?;
    }
    Ok(commit)
}

/// 다 쓰면 지우는 폴더.
struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// 저장소가 시키는 것(훅, 바로 가기, 큰 파일 받기, 비밀번호 묻기)을 모두 끄고 git 을 부른다.
fn run(dir: Option<&Path>, args: &[&str]) -> Result<Output, Bad> {
    let git = proc::find("git", &[]).ok_or(Bad::new(409, NO_GIT))?;
    let mut c = Command::new(git);
    c.args(["-c", "core.hooksPath=.no-hooks", "-c", "core.symlinks=false", "-c", "core.fsmonitor=false", "-c", "core.longpaths=true"]);
    c.args(args).current_dir(dir.map_or_else(std::env::temp_dir, Path::to_path_buf));
    let ways = if cfg!(test) { "https:file" } else { "https" };
    for (k, v) in [("GIT_TERMINAL_PROMPT", "0"), ("GCM_INTERACTIVE", "never"), ("GIT_LFS_SKIP_SMUDGE", "1"), ("GIT_ALLOW_PROTOCOL", ways)] {
        c.env(k, v);
    }
    proc::output(&mut c, None, CLONE).map_err(|_| Bad::new(409, NO_GIT))
}

/// 저장소의 지금 커밋. 물을 수 없으면 None.
pub fn newest(git: &str) -> Option<String> {
    let o = run(None, &["ls-remote", "--", git, "HEAD"]).ok().filter(Output::ok)?;
    o.out.split_whitespace().next().map(String::from)
}

// ---------------------------------------------------------------- 이 PC 의 것
fn from_path(path: &str, to: &Path) -> Result<Got, Bad> {
    const ONLY: &str = "폴더·zip·.plop-addon·SKILL.md 만 받아요.";
    if paths::away(path) {
        return bad(400, "다른 컴퓨터의 폴더는 받지 않아요.");
    }
    let at = fs::canonicalize(conf::expand(path)).or(bad(400, "그 자리에 없어요. 자리를 다시 확인해 주세요."))?;
    let from = |ver| Got { from: at.to_string_lossy().trim_start_matches(r"\\?\").into(), ver, ..Got::default() };
    if at.is_dir() {
        let real = |p: PathBuf| fs::canonicalize(&p).unwrap_or(p);
        if at.starts_with(real(conf::data())) || at == real(conf::home()) || at.parent().is_none() {
            return bad(400, "그 폴더는 받을 수 없어요.");
        }
        gather(&at, to)?;
        return Ok(from(today()));
    }
    let name = at.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
    if name == "skill.md" {
        return from_path(&at.parent().unwrap_or(&at).to_string_lossy(), to);
    }
    if !PACKED.iter().any(|e| name.ends_with(e)) {
        return bad(400, ONLY);
    }
    if at.metadata().map_err(no)?.len() > ZIP {
        return bad(400, "20MB 넘는 묶음은 받지 않아요.");
    }
    let data = fs::read(&at).map_err(no)?;
    unpack(&data, to)?;
    Ok(from(short(&sha256_hex(&data))))
}

/// 폴더를 크기를 살피며 옮긴다.
fn gather(from: &Path, to: &Path) -> Result<(), Bad> {
    let all = pack::files(from).map_err(|e| Bad::new(400, e.to_string()))?;
    if all.iter().map(|(_, f)| f.metadata().map_or(0, |m| m.len())).sum::<u64>() > OPEN {
        return bad(400, "파일이 너무 많거나 커요.");
    }
    pack::copy(from, to).map_err(no)
}

fn unpack(data: &[u8], to: &Path) -> Result<(), Bad> {
    const ODD: &str = "이상한 경로가 든 묶음이라 받지 않았어요.";
    let mut zip = zip::ZipArchive::new(Cursor::new(data)).or(bad(400, "묶음 파일을 열지 못했어요."))?;
    if zip.len() > FILES {
        return bad(400, "파일이 너무 많거나 커요.");
    }
    let mut left = OPEN;
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).or(bad(400, "묶음 파일을 열지 못했어요."))?;
        let inside = f.name().or(bad(400, ODD))?.replace('\\', "/");
        if f.is_symlink() || inside.starts_with('/') || !paths::plain(&inside) || inside.split('/').any(|s| s == "..") || inside.contains(':') {
            return bad(400, ODD);
        }
        if inside.ends_with('/') {
            continue;
        }
        let at = to.join(&inside);
        at.parent().map_or(Ok(()), fs::create_dir_all).map_err(no)?;
        // 적힌 크기는 거짓일 수 있어 풀리는 만큼 센다
        let mut out = fs::File::create(&at).map_err(no)?;
        let n = std::io::copy(&mut f.by_ref().take(left + 1), &mut out).or(bad(400, "묶음 파일을 열지 못했어요."))?;
        out.flush().map_err(no)?;
        left = match left.checked_sub(n) {
            Some(left) => left,
            None => return bad(400, "파일이 너무 많거나 커요."),
        };
    }
    Ok(())
}

// ---------------------------------------------------------------- 붙여 넣은 글
fn from_text(text: &str, to: &Path) -> Result<Got, Bad> {
    if text.chars().count() > TEXT {
        return bad(400, "글이 너무 길어요.");
    }
    let put = |name: &str, data: &[u8]| write_file(&to.join(name), data).map_err(no);
    match serde_json::from_str::<Value>(text) {
        Ok(Value::Object(d)) => {
            let server = |v: &Value| v["command"].is_string() || v["url"].is_string();
            let name = if d.contains_key("mcpServers") || !d.is_empty() && d.values().all(server) {
                "mcp.json"
            } else if d.contains_key("name") {
                "addon.json"
            } else {
                return bad(400, "알아볼 수 없는 글이에요. 주소나, 만든 곳에서 알려 준 설정 글을 붙여 넣어 주세요.");
            };
            put(name, text.as_bytes())?;
        }
        _ if text.starts_with("---") && head(text, 400).contains("name:") => {
            let name = SKILL_NAME.captures(text).map_or("skill".into(), |c| pack::safe_name(&c[1], |_| false));
            put(&format!("skills/{name}/SKILL.md"), format!("{text}\n").as_bytes())?;
        }
        _ => return bad(400, "알아볼 수 없는 글이에요. 주소나, 만든 곳에서 알려 준 설정 글을 붙여 넣어 주세요."),
    }
    Ok(Got { from: "붙여 넣은 글".into(), ver: short(&sha256_hex(text.as_bytes())), ..Got::default() })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::temp;

    fn zipped(files: &[(&str, &str)]) -> Vec<u8> {
        let mut z = zip::ZipWriter::new(Cursor::new(vec![]));
        for (name, text) in files {
            z.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(text.as_bytes()).unwrap();
        }
        z.finish().unwrap().into_inner()
    }

    #[test]
    fn a_pack_that_climbs_out_is_refused() {
        let to = temp::folder("source");
        for name in ["../evil.md", "/etc/evil", "a/../../evil", "C:/evil", "a:b", "CON.md"] {
            assert_eq!(unpack(&zipped(&[(name, "x")]), &to).unwrap_err().code, 400, "{name}");
        }
        unpack(&zipped(&[("skills/a/SKILL.md", "ok")]), &to).unwrap();
        assert_eq!(fs::read_to_string(to.join("skills/a/SKILL.md")).unwrap(), "ok");
        assert_eq!(unpack(b"not a zip", &to).unwrap_err().code, 400);
    }

    #[test]
    fn only_plain_https_addresses_are_followed() {
        let to = temp::folder("source");
        for url in
            ["http://example.com/a.zip", "file:///etc/passwd", "ssh://git@example.com/a", "https://user:pw@example.com/a", "--upload-pack=x", "ext::sh -c x"]
        {
            assert_eq!(from_url(url, &to).err().map(|b| b.code), Some(400), "{url}");
        }
    }

    #[test]
    fn a_repository_is_taken_without_its_hooks_and_links() {
        if proc::find("git", &[]).is_none() {
            return;
        }
        temp::data("source");
        let (repo, to) = (temp::folder("source-repo"), temp::folder("source-to"));
        let git = |args: &[&str]| assert!(run(Some(&repo), args).unwrap().ok(), "{args:?}");
        git(&["init", "-q"]);
        write_file(&repo.join("plugin/skills/a/SKILL.md"), b"one").unwrap();
        write_file(&repo.join("other/b.md"), b"two").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink("/etc/passwd", repo.join("plugin/secret.md")).unwrap();
        git(&["add", "-A"]);
        git(&["-c", "user.name=a", "-c", "user.email=a@example.com", "commit", "-q", "-m", "x"]);
        let url = format!("file://{}", repo.display());
        let sha = clone(&url, "HEAD", &["plugin".into()], &to).unwrap();
        assert_eq!(newest(&url), Some(sha));
        assert!(to.join("skills/a/SKILL.md").is_file() && !to.join("b.md").exists() && !to.join(".git").exists());
        // 바로 가기는 가리키는 곳의 글이 아니라 자리만 적힌 글이 된다
        let link = fs::read_to_string(to.join("secret.md")).unwrap_or_default();
        assert!(!link.contains("root:"));
        for (branch, path) in [("HEAD", "../x"), ("--bad", "plugin"), ("HEAD", "none")] {
            assert!(clone(&url, branch, &[path.into()], &to).is_err());
        }
    }

    #[test]
    fn a_folder_of_plop_itself_is_not_taken() {
        let data = temp::data("source");
        let to = temp::folder("source-to");
        assert_eq!(from_path(&data.to_string_lossy(), &to).err().map(|b| b.code), Some(400));
        assert_eq!(from_path(r"\\server\share", &to).err().map(|b| b.code), Some(400));
        let mine = temp::folder("source-mine");
        fs::write(mine.join("SKILL.md"), "글").unwrap();
        from_path(&mine.join("SKILL.md").to_string_lossy(), &to).unwrap();
        assert!(to.join("SKILL.md").is_file());
    }

    #[test]
    fn pasted_text_finds_its_place() {
        let to = temp::folder("source");
        for (text, file) in [
            (r#"{"mcpServers":{"a":{"command":"x"}}}"#, "mcp.json"),
            (r#"{"a":{"url":"https://a.example"}}"#, "mcp.json"),
            (r#"{"name":"아침 정리","prompt":"정리"}"#, "addon.json"),
            ("---\nname: tidy\ndescription: d\n---\n글", "skills/tidy/SKILL.md"),
        ] {
            from_text(text, &to).unwrap();
            assert!(to.join(file).is_file(), "{file}");
        }
        assert_eq!(from_text("그냥 글", &to).err().map(|b| b.code), Some(400));
    }
}
