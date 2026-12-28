//! 하루 안에 바뀐 파일로 보여도 그 속은 오래된 것인지. 권한을 고치거나 다시 받거나 새 작업 자리(git worktree)를 뜨면
//! 프로젝트의 파일이 모두 방금 것이 된다. 같은 글이 그 저장소에 하루 넘게 있었으면 이 일이 적은 것이 아니다.
use super::runs;
use sha1::{Digest, Sha1};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

const ID: usize = 20;
/// 묶음 차례표(.idx 2판)의 머리: 표식과 판, 그리고 첫 글자마다의 끝 차례 256개
const MARK: [u8; 8] = [0xff, b't', b'O', b'c', 0, 0, 0, 2];
const NAMES: u64 = 8 + 256 * 4;

/// 하루 안에 새로 적힌 글인가. 날짜와 커밋은 지어낼 수 있어 보지 않고, 저장소가 그 글을 담은 파일이 언제부터 있었는지로 안다.
pub fn fresh(path: &Path, now: f64) -> bool {
    runs::recent(path, now) && !kept(path, now).unwrap_or(false)
}

fn kept(path: &Path, now: f64) -> Option<bool> {
    let objects = objects(path).filter(|_| runs::there(path))?;
    let body = std::fs::read(path).ok()?;
    // 윈도우용 Git 은 꺼내며 줄 끝을 CRLF 로 바꾼다. 저장소에는 LF 로 적은 글이 있다
    let plain = body.windows(2).any(|w| w == b"\r\n").then(|| unix_ends(&body));
    let packs: Vec<PathBuf> = std::fs::read_dir(objects.join("pack")).into_iter().flatten().flatten().map(|e| e.path()).collect();
    // 이름만 그 글인 이음(symlink)이 옛 파일을 가리킬 수 있어 진짜 파일만 본다
    let old = |p: &Path| p.symlink_metadata().is_ok_and(|m| m.is_file()) && !runs::recent(p, now);
    let has = |body: &[u8]| {
        let id: [u8; ID] = Sha1::new().chain_update(format!("blob {}\0", body.len())).chain_update(body).finalize().into();
        let hex: String = id.iter().map(|b| format!("{b:02x}")).collect();
        old(&objects.join(&hex[..2]).join(&hex[2..]))
            || packs.iter().filter(|p| p.extension().is_some_and(|e| e == "idx") && old(p)).any(|p| lists(p, &id).unwrap_or(false))
    };
    Some(has(&body) || plain.is_some_and(|b| has(&b)))
}

fn unix_ends(body: &[u8]) -> Vec<u8> {
    let last = body.len().saturating_sub(1);
    body.iter().enumerate().filter(|&(i, b)| *b != b'\r' || i == last || body[i + 1] != b'\n').map(|(_, b)| *b).collect()
}

/// 이 파일이 든 저장소가 글을 담아 두는 폴더. 새로 뜬 작업 자리면 본 저장소의 것.
fn objects(path: &Path) -> Option<PathBuf> {
    let top = path.ancestors().skip(1).find(|d| d.join(".git").exists())?;
    let git = top.join(".git");
    if git.is_dir() {
        return Some(git.join("objects"));
    }
    let word = |p: PathBuf| p.is_file().then(|| std::fs::read_to_string(p).ok()).flatten();
    // 네트워크 자리는 건드리지 않는다
    let near = |p: &PathBuf| !p.to_string_lossy().replace('\\', "/").starts_with("//");
    let own = Some(top.join(word(git)?.trim().strip_prefix("gitdir:")?.trim())).filter(near)?;
    Some(own.join(word(own.join("commondir"))?.trim()).join("objects")).filter(near)
}

/// 묶음의 차례표에 이 글이 있나. 이름이 차례대로 적혀 있어 반씩 좁혀 찾는다.
fn lists(idx: &Path, id: &[u8; ID]) -> std::io::Result<bool> {
    let mut f = File::open(idx)?;
    let mut head = [0; NAMES as usize];
    f.read_exact(&mut head)?;
    let upto = |k: usize| u32::from_be_bytes(std::array::from_fn(|i| head[8 + k * 4 + i])) as u64;
    let first = id[0] as usize;
    let (mut from, mut to) = (if first == 0 { 0 } else { upto(first - 1) }, upto(first));
    while from < to && head[..8] == MARK {
        let mid = from + (to - from) / 2;
        let mut name = [0; ID];
        f.seek(SeekFrom::Start(NAMES + mid * ID as u64))?;
        f.read_exact(&mut name)?;
        match name.cmp(id) {
            std::cmp::Ordering::Equal => return Ok(true),
            std::cmp::Ordering::Less => from = mid + 1,
            std::cmp::Ordering::Greater => to = mid,
        }
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::site::git::git;
    use crate::util::now;

    #[test]
    fn text_the_repository_already_had_is_not_new() {
        let dir = crate::temp::folder("settled");
        let (repo, side) = (dir.join("repo"), dir.join("side"));
        std::fs::create_dir_all(&repo).unwrap();
        let run = |args: &[&str]| assert!(git(&repo).ok(args), "{args:?}");
        run(&["init", "-q"]);
        run(&["config", "core.autocrlf", "true"]); // 윈도우용 Git 의 처음 값
        for k in 0..300 {
            std::fs::write(repo.join(format!("a{k}.py")), format!("print({k})\n")).unwrap();
        }
        run(&["add", "."]);
        run(&["-c", "user.name=a", "-c", "user.email=a@b", "commit", "-qm", "a"]);
        run(&["worktree", "add", "-q", &side.to_string_lossy()]);
        let (old, new) = (side.join("a7.py"), side.join("new.py"));
        std::fs::write(&new, "print('new')\n").unwrap();
        // 저장소도 방금 만든 것이면 새것이다
        assert!(fresh(&old, now()) && fresh(&new, now()));
        // 하루 뒤에는 파일이 그대로여도 새것이 아니어서, 저장소에 있던 것인지만 따로 본다
        let later = now() + 1.1 * 86400.0;
        for packed in [false, true] {
            if packed {
                run(&["gc", "-q"]);
                assert!(!objects(&old).unwrap().join("pack").read_dir().unwrap().flatten().all(|e| e.path().extension().is_none_or(|x| x != "idx")));
            }
            for k in [0, 7, 150, 299] {
                assert_eq!(kept(&side.join(format!("a{k}.py")), later), Some(true), "{packed} {k}");
                assert_eq!(kept(&repo.join(format!("a{k}.py")), later), Some(true), "{packed} {k}");
            }
            assert_eq!((kept(&new, later), kept(&old, now())), (Some(false), Some(false)));
        }
        assert!(std::fs::read(&old).unwrap().ends_with(b"\r\n"), "꺼낸 글의 줄 끝이 다른데도 알아본다");
        std::fs::write(&old, "print(7) \r\n").unwrap();
        assert_eq!(kept(&old, later), Some(false), "한 글자라도 고치면 새것이다");
        assert_eq!(kept(&dir.join("none.py"), later), None);
        #[cfg(unix)]
        {
            let id = Sha1::digest("blob 9\0print(7) ").iter().map(|b| format!("{b:02x}")).collect::<String>();
            std::fs::write(&old, "print(7) ").unwrap();
            let at = objects(&old).unwrap().join(&id[..2]);
            std::fs::create_dir_all(&at).unwrap();
            std::os::unix::fs::symlink(repo.join("a1.py"), at.join(&id[2..])).unwrap();
            assert_eq!(kept(&old, later), Some(false), "옛 파일에 그 글의 이름을 붙여 속이지 못한다");
        }
    }
}
