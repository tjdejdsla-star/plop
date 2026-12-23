//! 일의 AI 와 하던 대화를 사람이 터미널에서 이어 여는 명령(server/compose.py 의 terminal).
use super::{get, link, set};

/// 이어 열 수 없는 AI 면 None. 명령의 꼴은 plop 의 터미널이 띄우는 껍데기(윈도우는 PowerShell)를 따른다.
pub fn resume(engine: &str, session: &str) -> Option<String> {
    let e = get(engine)?;
    let (maker, word) = match e.kind() {
        "claude_code" => ("claude", "--resume"),
        "codex" => ("codex", "resume"),
        _ => return None,
    };
    // 계정을 따로 둔 AI 는 그 계정의 자료 폴더에 대화가 있다
    let home = set::profile_dir(&set::conf_of(engine)).map(|d| (link::maker(maker).map_or("", |m| m.profile), d.to_string_lossy().into_owned()));
    Some(line(&e.place()?, home, &format!("{word} {session}"), cfg!(windows)))
}

fn line(program: &str, home: Option<(&str, String)>, words: &str, power: bool) -> String {
    let quoted = |s: &str| format!("'{}'", s.replace('\'', if power { "''" } else { r"'\''" }));
    let env = home.map(|(k, v)| if power { format!("$env:{k}={}; ", quoted(&v)) } else { format!("{k}={} ", quoted(&v)) }).unwrap_or_default();
    format!("{env}{}{} {words}", if power { "& " } else { "" }, quoted(program))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_command_fits_the_shell() {
        let home = || Some(("CODEX_HOME", "/자료/둘째".to_string()));
        assert_eq!(line("/opt/it's/claude", None, "--resume a1", false), r"'/opt/it'\''s/claude' --resume a1");
        assert_eq!(line("/b/codex", home(), "resume a1", false), "CODEX_HOME='/자료/둘째' '/b/codex' resume a1");
        assert_eq!(line(r"C:\it's\codex.exe", home(), "resume a1", true), r"$env:CODEX_HOME='/자료/둘째'; & 'C:\it''s\codex.exe' resume a1");
    }
}
