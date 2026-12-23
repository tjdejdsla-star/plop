//! 밖에서 온 글(AI 의 보고, 웹 주소, 화면이 보낸 이름)을 파일 자리로 쓰기 앞에 글자로만 거른다. 디스크는 만지지 않는다.
//!
//! 윈도우에서 `\\서버\나눔` 은 있는지 보기만 해도 그 서버에 이 PC 의 로그인 값(NTLM)을 보낸다. 열어 보고 나서 거르면 늦다.

/// 이 PC 의 디스크가 아닌 곳으로 이끄는 글인가: 네트워크 나눔과 장치(`\\서버\…`, `\\?\…`, `\\.\…`, `\??\…`).
pub fn away(place: &str) -> bool {
    let s = place.trim_start().replace('\\', "/");
    s.starts_with("//") || s.starts_with("/??/")
}

/// 이 PC 디스크의 여느 자리를 가리키는 글인가. 윈도우가 이름과 다른 것을 여는 꼴은 모두 거절한다:
/// 숨은 갈래(a.txt:b)와 다른 길잡이(file:…), 장치(CON.txt), 끝의 점과 빈칸(.env. 은 .env 다).
pub fn plain(place: &str) -> bool {
    if away(place) || place.contains(|c: char| c.is_control()) {
        return false;
    }
    let s = place.replace('\\', "/");
    let drive = s.as_bytes().get(1) == Some(&b':') && s.as_bytes()[0].is_ascii_alphabetic() && s.as_bytes().get(2).is_none_or(|c| *c == b'/');
    let rest = if drive { &s[2..] } else { &s };
    rest.split('/').filter(|p| !p.is_empty()).all(|p| matches!(p, "." | "..") || name(p))
}

/// 파일 하나의 이름으로 써도 되는 글인가(폴더 나눔과 `..` 도 안 된다).
pub fn name(name: &str) -> bool {
    !name.is_empty() && !name.contains(['/', '\\', ':']) && !name.contains(|c: char| c.is_control()) && !name.ends_with(['.', ' ']) && !device(name)
}

/// 윈도우가 파일이 아니라 장치로 여는 이름. 확장자가 붙어도 장치다.
fn device(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or("").trim_end().to_uppercase();
    let port = |kind: &str| stem.strip_prefix(kind).is_some_and(|n| n.chars().count() == 1 && n.contains(|c: char| c.is_ascii_digit() || "¹²³".contains(c)));
    matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$") || port("COM") || port("LPT")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_share_on_another_pc_is_never_touched() {
        for p in [r"\\evil\share\a.png", "//evil/share/a.png", r"\/evil/share", r"\\?\UNC\evil\share", r"\\.\pipe\x", r"\??\UNC\evil\share", " //evil/x"] {
            assert!(away(p) && !plain(p), "{p}");
        }
        for p in [r"C:\Work\a.md", "작업실/drafts/a.md", "/home/kim/a.md", "", "."] {
            assert!(!away(p) && plain(p), "{p}");
        }
    }

    #[test]
    fn names_that_open_something_else_are_refused() {
        for p in [".env::$DATA", "a.txt:숨은글", "file:///C:/a.txt", "C:a.txt", "글/CON", "nul.txt", "a/COM1.log", "LPT²", ".env.", "a /b", "a\0b", "a\nb"]
        {
            assert!(!plain(p), "{p:?}");
        }
        for p in ["콘.txt", "console.log", "com10.txt", "a.b.c", "../a", "d:/", "보고서 1.md", ".gitignore"] {
            assert!(plain(p), "{p}");
        }
    }

    #[test]
    fn a_name_is_only_a_name() {
        assert!(name("보고서.md") && name(".env"));
        for n in ["", "..", ".", "a/b", r"a\b", "C:", "a.txt ", "AUX"] {
            assert!(!name(n), "{n:?}");
        }
    }
}
