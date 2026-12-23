//! 껍질마다 같은 뜻의 말이 같은 목록으로 읽히는지.
use super::*;

fn names(shell: Shell, text: &str) -> Vec<String> {
    scan(shell, text).map(|r| r.progs.into_iter().map(|p| p.name).collect()).unwrap_or_default()
}

#[test]
fn a_wrapper_gives_way_to_what_it_runs() {
    assert_eq!(names(Shell::Bash, "bash -lc 'git status && ls'"), ["git", "ls"]);
    assert_eq!(names(Shell::Bash, "powershell.exe -NoProfile -Command \"Get-ChildItem\""), ["get-childitem"]);
    assert_eq!(names(Shell::Power, "cmd /c dir"), ["dir"]);
    assert_eq!(names(Shell::Cmd, "powershell -c \"gci | ri\""), ["get-childitem", "remove-item"]);
}

#[test]
fn a_script_file_keeps_its_shell() {
    assert_eq!(names(Shell::Bash, "bash a.sh"), ["bash"]);
    assert_eq!(names(Shell::Power, "powershell -File a.ps1"), ["powershell"]);
}

#[test]
fn what_cannot_be_read_gives_nothing() {
    for (shell, text) in [(Shell::Bash, "echo 'a"), (Shell::Bash, "$X a"), (Shell::Power, "& $x"), (Shell::Power, "iex 'a'"), (Shell::Cmd, "%X% a")] {
        assert!(scan(shell, text).is_none(), "{text}");
    }
}

#[test]
fn names_lose_their_folder_and_ending() {
    assert_eq!(base(r"C:\Windows\System32\CMD.EXE"), "cmd");
    assert_eq!(base("/usr/bin/python3.12"), "python");
    assert_eq!(base("\"Git Bash.exe\""), "git bash");
}

#[test]
fn an_encoded_command_is_opened() {
    let text = "Remove-Item a.txt";
    let raw: Vec<u8> = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let code = base64::engine::general_purpose::STANDARD.encode(raw);
    assert_eq!(names(Shell::Bash, &format!("powershell -enc {code}")), ["remove-item"]);
    assert_eq!(decode("!!"), None);
}
