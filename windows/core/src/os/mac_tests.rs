//! 진짜 macOS 에 물어보는 시험. 묻기만 하고, 끝내는 것은 여기서 띄운 것뿐이다. 휴지통, 열쇠고리, 전원은 부르지 않는다.
use super::*;
use std::process::Command;

#[test]
fn memory_disk_and_version_make_sense() {
    let (free, all) = memory().unwrap();
    assert!(0 < free && free < all && all >= 4 << 30, "{free} {all}");
    let (free, all) = disk(Path::new("/")).unwrap();
    assert!(0 < free && free <= all);
    assert_eq!(disk(Path::new("/no/such/place")), None);
    let v = version();
    assert!(v.starts_with("macOS ") && v.as_bytes()[6].is_ascii_digit() && v.ends_with(')'), "{v}");
}

#[test]
fn this_program_is_listed_with_its_name_and_parent() {
    let me = std::process::id();
    let all = processes();
    let own = all.iter().find(|p| p.pid == me).unwrap();
    assert_eq!(Some(own.name.clone()), name(&std::env::current_exe().unwrap()));
    assert_eq!((parent(me), Some(own.parent)), (Some(std::os::unix::process::parent_id()), parent(me)));
    assert!(started(me).unwrap() > 1_600_000_000_000_000 && started(1).unwrap() <= started(me).unwrap());
    assert_eq!((parent(0x3fff_fff0), started(0x3fff_fff0)), (None, None));
}

#[test]
fn a_program_kept_by_its_version_is_called_by_its_name() {
    let n = |p: &str| name(Path::new(p));
    assert_eq!(n("/Users/me/.local/share/claude/versions/2.1.0").as_deref(), Some("claude"));
    assert_eq!(n("/Applications/plop.app/Contents/MacOS/plop").as_deref(), Some("plop"));
}

#[test]
fn a_program_is_ended_even_when_it_does_not_listen() {
    for script in ["sleep 60", "trap '' TERM; while :; do sleep 0.1; done"] {
        let mut c = Command::new("/bin/sh").args(["-c", script]).spawn().unwrap();
        std::thread::sleep(Duration::from_millis(200));
        assert_eq!(end(c.id()), Ok(()));
        assert!(!c.wait().unwrap().success());
        assert_eq!(end(c.id()), Ok(()), "이미 끝난 것은 끝난 것이다");
    }
    assert!(end(1).is_err(), "macOS 의 것은 끌 수 없다");
}

#[test]
fn old_korean_files_are_readable() {
    assert_eq!(cp949(&[0xb0, 0xa1, 0xb0, 0xd4, b' ', b'1']).as_deref(), Some("가게 1"));
}

#[test]
fn only_disks_that_were_plugged_in_are_listed() {
    assert!(drives().iter().all(|d| d.starts_with("/Volumes") && d.is_dir()), "{:?}", drives());
}

#[test]
fn the_language_is_two_letters_and_hands_are_seen() {
    assert!(language().is_some_and(|l| (2..=3).contains(&l.len()) && l.chars().all(|c| c.is_ascii_lowercase())));
    assert!(idle().is_none_or(|s| s >= 0.0));
}

#[test]
fn a_screenshot_is_known_even_when_renamed() {
    let file = crate::temp::folder("shot-note").join("가을.png");
    std::fs::write(&file, b"x").unwrap();
    assert!(!is_screenshot(&file));
    let done = Command::new("/usr/bin/xattr").args(["-w", "com.apple.metadata:kMDItemIsScreenCapture", "1"]).arg(&file).status().unwrap();
    assert!(done.success() && is_screenshot(&file));
}

#[test]
fn whether_the_screen_is_locked_can_be_asked() {
    // 시험을 돌리는 사람이 화면을 잠가 두었을 수도 있다. 물어도 죽지 않으면 된다
    let _ = locked();
}

#[test]
fn the_proxy_and_the_timetables_can_be_asked() {
    assert!(proxy().is_none_or(|p| p.at.contains('=') && p.at.contains(':')));
    assert!(timetables().iter().all(|t| matches!(t, Timetable::Launchd(name, text) if !name.is_empty() && text.contains("plist"))));
}
