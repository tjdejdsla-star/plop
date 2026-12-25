//! 녹음과 영상의 말을 이 Mac 안에서 글로 옮긴다(server/listen.py). 바깥으로 보내지 않고, 돈이나 AI 한도도 쓰지 않는다.
//! macOS 26 부터 든 받아쓰기는 Swift 로만 부를 수 있어 본체 옆의 작은 프로그램(windows/listen)이 한다. 그것이 없으면 받아쓰지 않는다.
//! 일을 맡은 AI 는 명령으로 부른다: `plop-core listen 파일 [언어]` → 줄마다 `[분:초] 말`
use crate::os::proc;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

/// 받은 녹음을 답하기 전에 옮겨 보는 때. 이보다 오래 걸리면 글 없이 넘긴다
const SOON: Duration = Duration::from_secs(60);
const LONG: Duration = Duration::from_secs(3600);
const MOTHER: &str = "ko-KR";

/// 옮겨 주는 프로그램의 자리. PLOP_LISTEN 은 plop 을 짓는 자리에서 쓴다.
fn ear() -> Option<PathBuf> {
    let given = std::env::var_os("PLOP_LISTEN").map(PathBuf::from);
    let beside = || Some(std::env::current_exe().ok()?.with_file_name("plop-listen"));
    given.or_else(beside).filter(|p| p.is_file())
}

pub fn can() -> bool {
    ear().is_some()
}

/// 받은 녹음·영상에 붙일 글. 말이 없거나 옮기지 못했으면 None.
pub fn text(path: &Path) -> Option<String> {
    let rows = heard(&ear()?, path, MOTHER, SOON).ok()?;
    Some(rows.into_iter().map(|(_, said)| said).collect::<Vec<_>>().join(" ")).filter(|t| !t.is_empty())
}

/// 말한 때(초)와 말.
fn heard(ear: &Path, path: &Path, language: &str, wait: Duration) -> Result<Vec<(u64, String)>, String> {
    let out = proc::output(Command::new(ear).arg(path).arg(language), None, wait).map_err(|e| e.to_string())?;
    if !out.ok() {
        return Err(out.err.trim().lines().last().unwrap_or("받아쓰지 못했어요.").to_string());
    }
    let row = |line: &str| {
        let (at, said) = line.split_once('\t')?;
        said.contains(char::is_alphanumeric).then_some((at.parse().ok()?, said.trim().to_string()))
    };
    Ok(out.out.lines().filter_map(row).collect())
}

fn line((at, said): &(u64, String)) -> String {
    let (hour, min, sec) = (at / 3600, at / 60 % 60, at % 60);
    if hour > 0 {
        format!("[{hour}:{min:02}:{sec:02}] {said}")
    } else {
        format!("[{min:02}:{sec:02}] {said}")
    }
}

pub fn main(args: &[String]) -> i32 {
    let Some(path) = args.first().map(Path::new).filter(|p| p.is_file()) else {
        eprintln!("쓰는 법: plop-core listen 파일 [언어 {MOTHER}]");
        return 2;
    };
    let Some(ear) = ear() else {
        eprintln!("이 컴퓨터에서는 받아쓸 수 없어요.");
        return 1;
    };
    match heard(&ear, path, args.get(1).map_or(MOTHER, String::as_str), LONG) {
        Ok(rows) if rows.is_empty() => eprintln!("말소리가 없어요."),
        Ok(rows) => rows.iter().for_each(|r| println!("{}", line(r))),
        Err(why) => {
            eprintln!("{why}");
            return 1;
        }
    }
    0
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn fake(script: &str) -> PathBuf {
        let at = crate::temp::folder("listen").join("ear");
        std::fs::write(&at, format!("#!/bin/sh\n{script}\n")).unwrap();
        std::fs::set_permissions(&at, std::fs::Permissions::from_mode(0o755)).unwrap();
        at
    }

    #[test]
    fn what_was_said_is_read_with_its_time() {
        let ear = fake(r"printf '3\t안녕하세요\n64\t...\n3725\t%s 끝\n알림 줄\n' $2");
        let rows = heard(&ear, Path::new("/a.m4a"), "en-US", SOON).unwrap();
        assert_eq!(rows, [(3, "안녕하세요".to_string()), (3725, "en-US 끝".to_string())], "말이 아닌 줄은 뺀다");
        assert_eq!(rows.iter().map(line).collect::<Vec<_>>(), ["[00:03] 안녕하세요", "[1:02:05] en-US 끝"]);
        let sick = fake("echo 준비 >&2; echo '이 언어는 받아쓸 수 없어요: xx' >&2; exit 1");
        assert_eq!(heard(&sick, Path::new("/a.m4a"), "xx", SOON).unwrap_err(), "이 언어는 받아쓸 수 없어요: xx");
    }

    #[test]
    fn a_wrong_call_tells_how_it_is_used() {
        assert_eq!(main(&[]), 2);
        assert_eq!(main(&["/없는/파일".to_string()]), 2);
    }
}
