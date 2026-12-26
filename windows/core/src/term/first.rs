//! 열자마자 칠 명령. 껍데기가 물음(프롬프트)을 띄운 뒤에 친다: 켜지는 가운데 친 글은 Git Bash 가 버리고, 너무 이르면 두 번 보인다.
use super::tty::Term;
use crate::util::*;
use std::time::{Duration, Instant};

/// 물음을 다 그렸다고 보는 고요함.
const CALM: Duration = Duration::from_millis(250);
/// 물음이 없게 꾸민 껍데기도 있다. 말을 시작하고 이만큼 지나면 그냥 친다.
const ENOUGH: Duration = Duration::from_secs(20);

pub fn run(t: &Term, line: &str) {
    let (mut at, mut spoke) = (0, None::<Instant>);
    loop {
        t.wait(at, CALM);
        let v = t.read(0);
        if v["alive"] != true {
            return;
        }
        let next = int(&v["next"]);
        let calm = next == at;
        at = next;
        if at == 0 {
            continue;
        }
        let since = *spoke.get_or_insert_with(Instant::now);
        if calm && asks(st(&v["data"])) || since.elapsed() > ENOUGH {
            let _ = t.write(&format!("{line}\r"));
            return;
        }
    }
}

/// 마지막 줄에 글이 있나. 색과 창 제목, 커서를 옮기는 표시는 글이 아니다.
fn asks(said: &str) -> bool {
    let mut line = String::new();
    let mut rest = said.chars();
    while let Some(c) = rest.next() {
        match c {
            '\x1b' => match rest.next() {
                Some('[') => drop(rest.find(|c| ('@'..='~').contains(c))),
                Some(']') => skip_title(&mut rest),
                _ => {}
            },
            '\n' => line.clear(),
            c if !c.is_control() => line.push(c),
            _ => {}
        }
    }
    !line.trim().is_empty()
}

/// 창 제목은 BEL 이나 ESC \ 로 끝난다.
fn skip_title(rest: &mut std::str::Chars) {
    while let Some(c) = rest.next() {
        if c == '\x07' || c == '\x1b' && rest.next() == Some('\\') {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::asks;

    /// 윈도우 서버 2025 의 ConPTY 는 두 물음 가운데 하나만 묻고 지나간다.
    const ASKED_ONE: &str = "\x1b[6n\x1b[?9001h\x1b[?1004h\x1b[m\x1b]0;pwsh.exe\x07\x1b[?25h\x1b]0;Administrator: pwsh.exe\x07PS C:\\일> ";

    #[test]
    fn a_shell_is_ready_once_words_stand_on_its_last_line() {
        for ready in ["C:\\일>", "\x1b[?25l\x1b[2J\x1b[m\x1b[HPS C:\\> \x1b[?25h", "\x1b]0;MINGW64:/c\x07\r\nme@pc MINGW64 ~/가게\r\n$ ", ASKED_ONE] {
            assert!(asks(ready), "{ready:?}");
        }
        for busy in [
            "",
            "\x1b[6n\x1b[c",
            "\x1b[?25l\x1b[2J\x1b[m\x1b[H",
            "\x1b]0;C:\\Program Files\\Git\\bin\\bash.exe\x07",
            "프로필을 읽는 중\r\n",
            "\x1b]0;제목\x1b\\\r\n  ",
        ] {
            assert!(!asks(busy), "{busy:?}");
        }
    }
}
