//! 실행 파일 하나가 하는 여러 노릇. 부속 이름(`gate`, `hook`, `tools`, `swap`, `import`, `film`, `seek`, `listen`, `allowed`)으로 불리면 그것만 하고 끝난다.

/// 아는 부속 명령이면 돌리고 끝 번호를 준다. 아니면 None(보통대로 plop 을 켠다).
/// `args` 는 프로그램 이름을 뺀 것.
pub fn run(args: impl IntoIterator<Item = String>) -> Option<i32> {
    let args: Vec<String> = args.into_iter().collect();
    match args.first().map(String::as_str) {
        Some("gate") => Some(crate::gate::main(&args[1..])),
        Some("hook") => Some(crate::terminal_ai::hook::main(&args[1..])),
        Some("tools") => Some(crate::agents::mcp::main(&args[1..])),
        Some("swap") => Some(crate::update::swap(&args[1..])),
        Some("import") => Some(crate::moving::main(&args[1..])),
        Some("film") => Some(crate::os::media::main(&args[1..])),
        Some("seek") => Some(crate::command::client::main()),
        Some("listen") => Some(crate::listen::main(&args[1..])),
        #[cfg(target_os = "macos")]
        Some("allowed") => Some(crate::os::mac_allow::main(&args[1..])),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unknown_word_opens_plop_as_usual() {
        assert_eq!(run([]), None);
        assert_eq!(run(["--hidden".to_string()]), None);
    }
}
