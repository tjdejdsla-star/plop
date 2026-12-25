//! 명령을 껍질처럼 낱말로 나눈다. 풀이는 하지 않고 따옴표만 벗긴다.
use crate::permissions::Shell;

/// 그 껍질에서 다음 글자를 그대로 읽게 하는 글자.
fn escape(sh: Shell) -> char {
    match sh {
        Shell::Bash => '\\',
        Shell::Power => '`',
        Shell::Cmd => '^',
    }
}

/// glue 의 글자는 붙여 써도 따로 뗀다. 따옴표가 맞지 않으면 None.
pub fn words(text: &str, sh: Shell, glue: &str) -> Option<Vec<String>> {
    let (esc, mut out, mut word) = (escape(sh), vec![], None::<String>);
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            _ if c.is_whitespace() => out.extend(word.take()),
            '\'' if sh != Shell::Cmd => {
                let word = word.get_or_insert_default();
                loop {
                    match chars.next()? {
                        '\'' => break,
                        c => word.push(c),
                    }
                }
            }
            '"' => {
                let word = word.get_or_insert_default();
                loop {
                    match chars.next()? {
                        '"' => break,
                        c if c == esc => match chars.next()? {
                            next if next == esc || next == '"' => word.push(next),
                            next => word.extend([c, next]),
                        },
                        c => word.push(c),
                    }
                }
            }
            _ if c == esc => word.get_or_insert_default().push(chars.next()?),
            _ if glue.contains(c) => {
                out.extend(word.take());
                let same = std::iter::from_fn(|| chars.next_if(|n| glue.contains(*n)));
                out.push(std::iter::once(c).chain(same).collect());
            }
            _ => word.get_or_insert_default().push(c),
        }
    }
    out.extend(word);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_come_off_and_odd_ones_are_refused() {
        let bash = |s: &str| words(s, Shell::Bash, "");
        assert_eq!(bash(r#"rm 'a b' "c \" d" e\ f"#).unwrap(), ["rm", "a b", "c \" d", "e f"]);
        assert_eq!(bash("a '' b").unwrap(), ["a", "", "b"]);
        assert_eq!(bash("a 'b"), None);
        assert_eq!(words("cd /a&&(git push);ls", Shell::Bash, ";|&()").unwrap(), ["cd", "/a", "&&(", "git", "push", ");", "ls"]);
        assert_eq!(words(r"type C:\a\b.txt", Shell::Power, "").unwrap(), ["type", r"C:\a\b.txt"]);
        assert_eq!(words("echo it's", Shell::Cmd, "").unwrap(), ["echo", "it's"]);
    }
}
