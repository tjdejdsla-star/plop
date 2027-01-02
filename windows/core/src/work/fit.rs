//! 일 지시문에서 본체나 이 컴퓨터에 없는 도구를 부르는 대목을 있는 것으로 바꿔 읽는다.
//! 지시문은 지금 plop(파이썬)과 한 벌(server/prompts)이라 그 파일은 고치지 않는다. 낱말(Mac → PC)은 담을 때 이미 바뀌어 있다.
use crate::{conf, listen, toolkit};

/// (있던 말, 이 컴퓨터의 말). 원본이 Mac 의 말이라 Mac 에서는 바꿀 것이 없다
#[cfg(target_os = "macos")]
const SWAPS: [(&str, &str); 0] = [];
#[cfg(not(target_os = "macos"))]
const SWAPS: [(&str, &str); 4] = [
    (
        "다른 프로그램은 ps 로 확인한 뒤 `kill 12345` 처럼 번호를 하나씩 적어 끈다. pkill, killall, 끄는 스크립트는 쓰지 않는다.",
        "다른 프로그램은 `tasklist` 로 확인한 뒤 `Stop-Process -Id 12345` 처럼 번호를 하나씩 적어 끈다. 이름으로 한꺼번에 끄는 명령(`taskkill /IM`, `Stop-Process -Name`, pkill)과 끄는 스크립트는 쓰지 않는다.",
    ),
    (
        "먼저 ps 로 무엇인지 확인하고 `kill 12345` 처럼 번호를 하나씩 적는다. 이름으로 한꺼번에 끄는 명령(pkill, killall)과",
        "먼저 `tasklist` 로 무엇인지 확인하고 `Stop-Process -Id 12345` 처럼 번호를 하나씩 적는다. 이름으로 한꺼번에 끄는 명령(`taskkill /IM`, `Stop-Process -Name`, pkill)과",
    ),
    ("rm 은 쓰지 않는다.", "rm, del, Remove-Item 은 쓰지 않는다."),
    ("[PC 직접 다루기]에 로그인하는 길이 있으면 먼저 써 보고, 안 되면 결과 끝에", "결과 끝에"),
];
/// 없는 도구를 부르는 줄은 통째로 뺀다
#[cfg(target_os = "macos")]
const GONE: [&str; 2] = ["/addons.py", "/skillrefine.py"];
#[cfg(not(target_os = "macos"))]
const GONE: [&str; 4] = ["osascript 로 다룰 때는", "osascript 로 조작해야 할 때는", "/addons.py", "/skillrefine.py"];
/// 화면 찍기는 도구(appshot.mjs)에 기댄 안내라, 그 도구를 쓸 수 없는 컴퓨터에서는 덩이째 바꾼다
#[cfg(target_os = "macos")]
const SCREEN: &str = include_str!("screen_mac.md");
#[cfg(not(target_os = "macos"))]
const SCREEN: &str = include_str!("screen_pc.md");
const SCREEN_HEAD: &str = "<!-- part:screen ";
/// 소리를 다루는 도구는 모두 macOS 의 것이다
const SOUND_HEAD: &str = "<!-- part:sound ";
const PART_END: &str = "<!-- /part -->";
/// 화면 찍기를 쓸 수 있는 Mac 에 더 알릴 것
const SIM: &str = "- 앱을 가상 아이폰에 띄워 볼 때는 `bash {here}/tools/simshot.sh` 의 boot → install → launch → shot 을 쓴다(인자 없이 부르면 쓰는 법이 나온다. Simulator 창은 열지 않는다). 이것으로 켠 기기는 일이 끝나면 plop 이 끈다.\n";

pub fn text(raw: &str) -> String {
    let swapped = SWAPS.iter().fold(raw.to_string(), |t, (from, to)| t.replace(from, to));
    let kept: String = swapped.split_inclusive('\n').filter(|line| !GONE.iter().any(|g| line.contains(g))).collect();
    let heard = sound(&kept, cfg!(target_os = "macos"), listen::can());
    screen(&heard, toolkit::shoots).unwrap_or(heard)
}

/// 소리 덩이는 Mac 에만 준다. 받아쓰는 프로그램이 없으면 그 줄을 뺀다.
fn sound(text: &str, mac: bool, hears: bool) -> String {
    let Some(head) = text.find(SOUND_HEAD) else { return text.into() };
    let to = text[head..].find(PART_END).map_or(text.len(), |n| head + n + PART_END.len());
    let part: String = text[head..to].split_inclusive('\n').filter(|l| hears || !l.contains("에 담긴 말은 `")).collect();
    format!("{}{}{}", &text[..head], if mac { &part } else { "" }, &text[to..])
}

/// 화면 찍기 덩이를 이 컴퓨터에 맞춘 글. 그 덩이가 없으면 None.
fn screen(text: &str, shoots: fn() -> bool) -> Option<String> {
    let head = text.find(SCREEN_HEAD)?;
    let from = head + text[head..].find('\n')? + 1;
    let to = from + text[from..].find(PART_END)?;
    let body = if shoots() {
        text[from..to].to_string() + &SIM.replace("{here}", &toolkit::root().to_string_lossy())
    } else {
        SCREEN.replace("{drafts_dir}", &conf::drafts_dir().to_string_lossy())
    };
    Some(format!("{}{body}{}", &text[..from], &text[to..]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prompts;

    #[cfg(target_os = "macos")]
    #[test]
    fn a_mac_is_told_only_of_tools_it_has() {
        let data = crate::temp::data("work-fit");
        for name in ["work.md", "quick.md"] {
            let t = text(&prompts::read(name));
            for word in ["addons.py", "skillrefine", "PowerShell", "tasklist", "Stop-Process", "윈도우", "msedge", "{here}"] {
                assert!(!t.contains(word), "{name}: {word}");
            }
            assert!(t.contains("osascript") && t.contains("`kill 12345`"), "{name}");
        }
        let work = prompts::read("work.md");
        assert!(text(&work).contains("일정 적기:"));
        let (with, without) = (screen(&work, || true).unwrap(), screen(&work, || false).unwrap());
        for tool in ["appshot.mjs", "simshot.sh"] {
            assert!(with.contains(&format!("{}/tools/{tool}", data.display())));
        }
        assert!(!with.contains("--headless"));
        assert!(!without.contains("appshot") && without.contains("--headless") && without.contains("simctl"));
    }

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn nothing_that_only_a_mac_has_is_asked_for() {
        for name in ["work.md", "quick.md"] {
            let t = text(&prompts::read(name));
            for word in
                ["osascript 로 다룰", "osascript 로 조작해야", "appshot", "simctl", "addons.py", "skillrefine", "killall", "`kill ", "afconvert", "part:sound"]
            {
                assert!(!t.contains(word), "{name}: {word}");
            }
        }
        let work = text(&prompts::read("work.md"));
        assert!(work.contains("--headless") && work.contains("일정 적기:") && work.contains("Stop-Process -Id"));
    }

    #[test]
    fn sounds_are_written_down_only_where_a_program_can() {
        let work = prompts::read("work.md");
        let (all, deaf) = (sound(&work, true, true), sound(&work, true, false));
        assert_eq!(all, work);
        assert!(all.contains(" listen 파일`") && !all.contains("listen.py") && !deaf.contains(" listen 파일`") && deaf.contains("afconvert"));
        assert!(!sound(&work, false, true).contains("[소리와 영상]"));
    }

    /// 원본의 글이 바뀌면 바꿀 자리를 못 찾아 조용히 옛말이 남는다. 그때 알아채려고 둔다.
    #[test]
    fn every_swap_still_finds_its_words() {
        let all = ["work.md", "quick.md"].map(prompts::read).concat();
        for word in SWAPS.iter().map(|(from, _)| from).chain(&GONE) {
            assert!(all.contains(word), "{word}");
        }
    }
}
