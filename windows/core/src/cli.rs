//! 실행 파일 하나가 하는 여러 노릇. 부속 이름(`gate`, `hook`, `tools`, `swap`, `import`, `film`, `seek`, `listen`, `version`, `forget-keys`, `allowed`)으로 불리면 그것만 하고 끝난다.

/// 아는 부속 명령이면 돌리고 끝 번호를 준다. 아니면 None(보통대로 plop 을 켠다).
/// `args` 는 프로그램 이름을 뺀 것.
pub fn run(args: impl IntoIterator<Item = String>) -> Option<i32> {
    let args: Vec<String> = args.into_iter().collect();
    let fills = args.first().is_none_or(|w| w.starts_with('-') || w == "import");
    if let Some(why) = misplaced().filter(|_| fills) {
        eprintln!("{why}");
        return Some(2);
    }
    // 1.18.0 까지의 plop 이 AI 의 설정에 걸어 둔 고리. 새 판으로 바꾸는 사이에 불려도 그 AI 를 막지 않는다
    if args.iter().any(|a| a.ends_with("tools/ai_hook.py")) {
        return Some(0);
    }
    match args.first().map(String::as_str) {
        Some("gate") => Some(crate::gate::main(&args[1..])),
        Some("hook") => Some(crate::terminal_ai::hook::main(&args[1..])),
        Some("tools") => Some(crate::agents::mcp::main(&args[1..])),
        Some("swap") => Some(crate::update::swap(&args[1..])),
        Some("import") => Some(crate::moving::main(&args[1..])),
        Some("film") => Some(crate::os::media::main(&args[1..])),
        Some("seek") => Some(crate::command::client::main()),
        Some("listen") => Some(crate::listen::main(&args[1..])),
        // Chrome 은 부른 확장의 주소만 붙여 띄운다
        Some(who) if who.starts_with("chrome-extension://") => Some(crate::chrome::meet::main(who)),
        // 설치와 지우기(mac/install.command, mac/uninstall.command)가 부른다. 이 컴퓨터에서 도는지도 이것으로 안다
        Some("version") => {
            println!("{}", crate::app::VERSION);
            Some(0)
        }
        Some("forget-keys") => {
            crate::os::secret_clear();
            Some(0)
        }
        #[cfg(target_os = "macos")]
        Some("allowed") => Some(crate::os::mac_allow::main(&args[1..])),
        _ => None,
    }
}

/// 시험은 늘 제 임시 폴더를 쓴다.
fn misplaced() -> Option<&'static str> {
    let (given, inside) = (std::env::var_os("PLOP_DATA"), std::env::var_os("PLOP_INSIDE").is_some());
    crate::conf::misplaced(given.as_deref(), inside).filter(|_| !cfg!(test))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unknown_word_opens_plop_as_usual() {
        assert_eq!(run([]), None);
        assert_eq!(run(["--hidden".to_string()]), None);
    }

    #[test]
    fn a_hook_left_by_the_old_plop_lets_the_ai_go_on() {
        assert_eq!(run(["-s", "/a/plop/app/tools/ai_hook.py", "--app", "claude"].map(String::from)), Some(0));
    }

    #[test]
    fn a_plop_tried_out_by_a_job_never_opens_the_real_data() {
        use crate::conf::misplaced;
        use std::ffi::OsStr;
        assert_eq!(misplaced(None, false), None);
        assert_eq!(misplaced(Some(OsStr::new("/tmp/a")), true), None);
        assert!(misplaced(None, true).is_some());
        assert!(misplaced(Some(OsStr::new("")), false).is_some());
    }
}
