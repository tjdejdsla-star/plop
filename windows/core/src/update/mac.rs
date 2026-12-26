//! Mac 의 plop 을 새 판이나 앞 판으로 바꾸고 지운다. 바꾸는 일은 새 판에 든 설치 스크립트(mac/install.command)가 한다:
//! 켜져 있는 plop 을 끄고 바꿔 끼운 뒤 켜 보고, 켜지지 않으면 쓰던 판을 제자리에 되돌려 놓는다.
use super::{dir, swap};
use crate::os::proc;
use crate::prelude::*;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::time::Duration;

/// Apple 에 물어 확인하는 데 걸리는 시간
const ASK: Duration = Duration::from_secs(120);

/// 설치 스크립트가 깐 plop 의 실행 파일. 자료 폴더 안의 plop.app 에서 돈다.
pub fn installed() -> Option<PathBuf> {
    let real = |p: PathBuf| std::fs::canonicalize(p).ok();
    let (exe, app) = (real(std::env::current_exe().ok()?)?, real(conf::data().join("plop.app"))?);
    (exe.starts_with(app) && script("install").is_file()).then_some(exe)
}

/// 설치할 때 함께 놓은 스크립트.
fn script(name: &str) -> PathBuf {
    conf::data().join("app").join(format!("{name}.command"))
}

/// 되돌아갈 앞 판의 번호. 바꿀 때 설치 스크립트가 앞 판을 통째로 남겨 둔다.
pub fn before(updates: &Path) -> Option<String> {
    let kept = updates.join("before");
    let version = std::fs::read_to_string(kept.join("version")).ok()?.trim().to_string();
    (!version.is_empty() && kept.join("server.plist").is_file()).then_some(version)
}

/// 서명한 팀. 임시 서명이면 없다.
fn team(what: &Path) -> Option<String> {
    let said = proc::output(Command::new("/usr/bin/codesign").arg("-dv").arg(what), None, ASK).ok()?;
    signer(&said.err)
}

fn signer(said: &str) -> Option<String> {
    let team = said.lines().find_map(|l| l.strip_prefix("TeamIdentifier="))?.trim();
    (!team.is_empty() && team != "not set").then(|| team.to_string())
}

/// 받은 디스크 이미지를 열어도 되나: 지금 이 plop 과 같은 팀이 서명하고 Apple 이 공증한 것만.
pub fn trusted(dmg: &Path, me: &Path) -> Result<(), String> {
    let ours = team(me).ok_or("확인할 서명 팀이 정해져 있지 않아요")?;
    let how = ["-a", "-t", "open", "--context", "context:primary-signature"];
    if !proc::output(Command::new("/usr/sbin/spctl").args(how).arg(dmg), None, ASK).is_ok_and(|o| o.ok()) {
        return Err("Apple 공증을 확인하지 못했어요".into());
    }
    if team(dmg).as_deref() != Some(&ours) {
        return Err("서명한 팀이 지금 plop 과 달라요".into());
    }
    Ok(())
}

/// $1 디스크 이미지, $2 그 판, $3 못 바꾼 까닭을 적을 파일
const REPLACE: &str = r#"
SAY=$(/usr/bin/mktemp); AT=$(/usr/bin/mktemp -d); CODE=1
if /usr/bin/hdiutil attach -nobrowse -readonly -mountpoint "$AT" "$1"; then
  PLOP_BACKED=1 PLOP_NO_OPEN=1 PLOP_PROGRESS=1 /bin/bash "$AT/plop.app/Contents/Resources/install.command" >"$SAY" 2>&1; CODE=$?
  /bin/cat "$SAY"
  /usr/bin/hdiutil detach "$AT" || /usr/sbin/diskutil eject "$AT"
fi
[ $CODE = 0 ] || printf '%s %s' "$2" "$(/usr/bin/sed -n 's/^@plop fail //p' "$SAY" | /usr/bin/tail -1)" > "$3"
/bin/rm -f "$SAY" "$1"; /bin/rmdir "$AT"
exit $CODE"#;

/// 맡긴다. plop 이 꺼져도 남는다. 한 말은 updates 의 run.log 에 적힌다.
fn hand(what: &str, args: &[&Path], env: &[(&str, &str)]) -> io::Result<Child> {
    let whole = format!("exec >>\"$0\" 2>&1\n{what}");
    let mut cmd = Command::new("/bin/bash");
    proc::leave(cmd.arg("-c").arg(whole).arg(dir().join("run.log")).args(args).envs(env.iter().copied()).current_dir("/"))
}

pub fn replace(dmg: &Path, version: &str) -> io::Result<Child> {
    hand(REPLACE, &[dmg, Path::new(version), &swap::failed()], &[])
}

/// 스크립트가 든 폴더도 함께 바뀌므로 베껴 둔 것을 돌린다.
const FROM_COPY: &str = r#"
AT=$(/usr/bin/mktemp -d) && /bin/cp "$1" "$AT/run.command" && shift && sleep 1
/bin/bash "$AT/run.command" "$@"; CODE=$?
/bin/rm -rf "$AT"
exit $CODE"#;

pub fn go_back() -> io::Result<Child> {
    hand(FROM_COPY, &[&script("install"), Path::new("undo")], &[("PLOP_NO_OPEN", "1")])
}

pub fn remove(keep: bool) -> io::Result<Child> {
    let drop = if keep { "0" } else { "1" };
    hand(FROM_COPY, &[&script("uninstall")], &[("PLOP_DEL_DATA", drop), ("PLOP_DEL_KEYS", drop)])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_whole_copy_of_the_version_before_can_come_back() {
        let d = crate::temp::folder("before");
        assert_eq!(before(&d), None);
        std::fs::create_dir(d.join("before")).unwrap();
        std::fs::write(d.join("before/version"), "1.18.0\n").unwrap();
        assert_eq!(before(&d), None, "켜는 글이 없으면 되돌려도 켜지지 않는다");
        std::fs::write(d.join("before/server.plist"), "x").unwrap();
        assert_eq!(before(&d).as_deref(), Some("1.18.0"));
    }

    #[test]
    fn a_signature_without_a_team_is_nobody() {
        assert_eq!(signer("Identifier=app.plop.server\nTeamIdentifier=ABCDE12345\n").as_deref(), Some("ABCDE12345"));
        assert_eq!(signer("Signature=adhoc\nTeamIdentifier=not set\n"), None);
        assert_eq!(signer(""), None);
    }

    #[test]
    fn a_plop_run_from_its_source_was_not_installed() {
        assert_eq!(installed(), None);
    }

    /// 스크립트가 멈춘 까닭을 plop 이 읽는 꼴로 남기나. hdiutil 이 없거나 못 여는 파일이면 까닭은 비어 있다
    #[cfg(unix)]
    #[test]
    fn a_disk_that_does_not_open_leaves_word() {
        let d = crate::temp::folder("replace");
        let (dmg, failed) = (d.join("plop-9.0.0.dmg"), d.join("failed"));
        std::fs::write(&dmg, "x").unwrap();
        let script = format!("exec >>\"$0\" 2>&1\n{REPLACE}");
        let done = Command::new("bash").arg("-c").arg(script).arg(d.join("run.log")).args([&dmg, Path::new("9.0.0"), &failed]).status().unwrap();
        assert_eq!(done.code(), Some(1));
        assert_eq!(std::fs::read_to_string(&failed).unwrap(), "9.0.0 ");
        assert!(!dmg.exists());
    }
}
