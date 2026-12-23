//! 리눅스와 윈도우에서 같은 것을 저마다의 명령으로 본다.
use super::*;

#[cfg(not(windows))]
mod unix {
    use super::*;

    #[test]
    fn a_command_gives_its_words() {
        let o = output(Command::new("sh").args(["-c", "cat; echo err >&2; exit 3"]), Some("안녕".as_bytes()), Duration::from_secs(5)).unwrap();
        assert_eq!((o.code, o.out.as_str(), o.err.trim()), (3, "안녕", "err"));
    }

    #[test]
    fn children_go_with_it() {
        let t = Instant::now();
        let r = output(Command::new("sh").args(["-c", "sleep 30 & sleep 30"]), None, Duration::from_millis(200));
        assert!(r.is_err() && t.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn a_child_left_behind_does_not_hold_us() {
        let t = Instant::now();
        let o = output(Command::new("sh").args(["-c", "echo done; sleep 8 &"]), None, Duration::from_secs(20)).unwrap();
        assert!(o.ok() && o.out.trim() == "done" && t.elapsed() < Duration::from_secs(6));
    }

    #[test]
    fn a_child_that_left_the_group_goes_too() {
        let mut p = spawn(Command::new("sh").args(["-c", "setsid sleep 30 & echo $!; wait"]).stdout(Stdio::piped())).unwrap();
        let mut said = [0u8; 16];
        let n = p.child.stdout.take().unwrap().read(&mut said).unwrap();
        let child = String::from_utf8_lossy(&said[..n]).trim().to_string();
        // 끝났지만 아직 거두어지지 않은 것은 명령줄이 비어 있다
        let runs = || std::fs::read(format!("/proc/{child}/cmdline")).is_ok_and(|c| !c.is_empty());
        std::thread::sleep(Duration::from_millis(200)); // 묶음을 나갈 틈
        assert!(runs());
        p.killer().kill();
        std::thread::sleep(Duration::from_millis(200));
        assert!(!runs());
    }

    #[test]
    fn a_grandchild_is_known_even_when_its_parent_is_gone() {
        let mut p = spawn(Command::new("sh").args(["-c", "(sleep 20 & echo $!) ; sleep 20"]).stdout(Stdio::piped())).unwrap();
        let mut line = String::new();
        io::BufRead::read_line(&mut io::BufReader::new(p.child.stdout.take().unwrap()), &mut line).unwrap();
        let lost: u32 = line.trim().parse().unwrap();
        assert_ne!(crate::os::parent(lost), Some(p.pid()));
        assert!(ours(lost) && ours(p.pid()) && !ours(std::process::id()));
        drop(p);
        assert!(!ours(lost));
    }

    #[test]
    fn a_frozen_program_stands_still_until_let_go() {
        let file = std::env::temp_dir().join(format!("plop-freeze-{}", std::process::id()));
        let script = format!("while :; do echo x >> '{}'; sleep 0.02; done", file.display());
        let p = spawn(Command::new("sh").args(["-c", &script])).unwrap();
        let size = || std::fs::metadata(&file).map(|m| m.len()).unwrap_or(0);
        let grows = |ms: u64| {
            let was = size();
            std::thread::sleep(Duration::from_millis(ms));
            size() > was
        };
        assert!(grows(500));
        assert!(p.killer().freeze(true));
        std::thread::sleep(Duration::from_millis(100)); // 막 쓰던 것이 끝나게
        assert!(!grows(300));
        assert!(p.killer().freeze(false) && grows(500));
        p.killer().kill();
        let _ = std::fs::remove_file(&file);
    }

    #[test]
    fn programs_are_found_on_the_path() {
        assert!(find("sh", &[]).is_some());
        assert!(find("no-such-program-here", &[]).is_none());
    }
}

#[cfg(windows)]
mod windows {
    use super::*;

    #[test]
    fn a_command_gives_its_words() {
        let o = output(Command::new("cmd").args(["/c", "findstr . & echo err>&2 & exit 3"]), Some("안녕\r\n".as_bytes()), Duration::from_secs(20)).unwrap();
        assert_eq!((o.code, o.out.trim(), o.err.trim()), (3, "안녕", "err"));
    }

    #[test]
    fn children_go_with_it() {
        let t = Instant::now();
        // 자식이 출력 통로를 쥐고 있어, 함께 끝나지 않으면 30초를 기다리게 된다
        let r = output(Command::new("cmd").args(["/c", "start /b ping -n 30 127.0.0.1 & ping -n 30 127.0.0.1"]), None, Duration::from_millis(700));
        assert!(r.is_err() && t.elapsed() < Duration::from_secs(10));
    }

    /// 켜 놓고 끝난 프로그램의 자식. 이름을 달리해 다른 시험의 것과 섞이지 않게 한다.
    fn left_behind(open: fn(&mut Command) -> io::Result<Proc>, name: &str, kill: bool) -> bool {
        let copy = std::env::temp_dir().join(format!("plop-{name}.exe"));
        std::fs::copy(find("ping", &[]).unwrap(), &copy).unwrap();
        let line = format!("start /b {} -n 20 127.0.0.1 >nul {}", copy.display(), if kill { "& ping -n 20 127.0.0.1 >nul" } else { "" });
        let mut p = open(Command::new("cmd").args(["/c", &line]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null())).unwrap();
        let runs = || crate::os::processes().into_iter().find(|p| p.name.eq_ignore_ascii_case(&format!("plop-{name}.exe")));
        let end = Instant::now() + Duration::from_secs(10);
        while runs().is_none() && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(50));
        }
        if !kill {
            assert_eq!(p.wait(Duration::from_secs(10)), Some(0));
        }
        drop(p);
        std::thread::sleep(Duration::from_millis(500));
        let left = runs();
        if let Some(l) = &left {
            let _ = Command::new("taskkill").args(["/f", "/pid", &l.pid.to_string()]).output();
        }
        left.is_some()
    }

    #[test]
    fn what_it_opened_stays_when_it_ends_by_itself() {
        assert!(left_behind(spawn, "stays", false));
        assert!(!left_behind(spawn, "goes", true));
        assert!(left_behind(spawn_opener, "browser", true));
    }

    /// cmd 가 ping 을 띄우고 먼저 끝난다. 그래도 ping 은 plop 이 띄운 것으로 안다.
    #[test]
    fn a_grandchild_is_known_even_when_its_parent_is_gone() {
        let hold =
            spawn(Command::new("cmd").args(["/c", "start /b cmd /c start /b ping -n 20 127.0.0.1 & ping -n 20 127.0.0.1"]).stdout(Stdio::null())).unwrap();
        let pings = || crate::os::processes().into_iter().filter(|x| x.name.eq_ignore_ascii_case("ping.exe") && ours(x.pid)).count();
        let seen = (0..50).any(|_| {
            std::thread::sleep(Duration::from_millis(100));
            pings() == 2
        });
        assert!(seen && !ours(std::process::id()));
        drop(hold);
    }

    #[test]
    fn programs_are_found_on_the_path() {
        assert!(find("cmd", &[]).is_some_and(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe"))));
        assert!(find("no-such-program-here", &[]).is_none());
    }
}
