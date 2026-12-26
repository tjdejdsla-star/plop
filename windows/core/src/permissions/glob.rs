//! 별표로 적은 이름을 껍질처럼 푼다. 점으로 시작하는 것은 넣지 않는다.
use regex::Regex;
use std::path::{Path, PathBuf};

pub fn wild(s: &str) -> bool {
    s.contains(['*', '?'])
}

/// 이름의 틀 하나. [!a] 는 a 가 아닌 글자.
fn shape(pattern: &str) -> Option<Regex> {
    let mut re = String::from("^");
    let mut rest = pattern;
    while let Some(c) = rest.chars().next() {
        rest = &rest[c.len_utf8()..];
        match (c, rest.find(']')) {
            ('*', _) => re += ".*",
            ('?', _) => re += ".",
            ('[', Some(end)) if end > 0 => {
                let (set, not) = rest[..end].strip_prefix('!').map_or((&rest[..end], ""), |s| (s, "^"));
                re += &format!("[{not}{}]", set.replace('\\', r"\\"));
                rest = &rest[end + 1..];
            }
            _ => re += &regex::escape(&c.to_string()),
        }
    }
    Regex::new(&(re + "$")).ok()
}

/// 이 이름이 틀에 맞는가.
pub fn fits(pattern: &str, name: &str) -> bool {
    pattern == name || (wild(pattern) || pattern.contains('[')) && shape(pattern).is_some_and(|s| s.is_match(name))
}

fn names(dir: &Path) -> Vec<String> {
    let all = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned());
    let mut all: Vec<String> = all.filter(|n| !n.starts_with('.')).collect();
    all.sort();
    all
}

/// 그 폴더와 그 아래의 모든 폴더. 링크는 따라가지 않는다.
fn below(dir: PathBuf, most: usize) -> Vec<PathBuf> {
    let mut out = vec![dir];
    let mut k = 0;
    while k < out.len() && out.len() < most {
        let here = out[k].clone();
        out.extend(names(&here).into_iter().map(|n| here.join(n)).filter(|p| p.symlink_metadata().is_ok_and(|m| m.is_dir())));
        k += 1;
    }
    out
}

/// 틀에 맞는 것들. 단계마다 most 개까지만 본다. 별표가 없는 끝 이름은 있는지 보지 않는다.
pub fn glob(path: &Path, most: usize) -> Vec<PathBuf> {
    let mut at = vec![PathBuf::new()];
    for part in path.components().map(|c| c.as_os_str().to_string_lossy().into_owned()) {
        at = match part.as_str() {
            "**" => at.into_iter().flat_map(|dir| below(dir, most)).take(most).collect(),
            p if wild(p) || p.contains('[') && !at.iter().any(|dir| dir.join(p).exists()) => {
                let Some(shape) = shape(p) else { return vec![] };
                at.into_iter()
                    .flat_map(|dir| names(&dir).into_iter().filter(|n| shape.is_match(n)).map(|n| dir.join(n)).collect::<Vec<_>>())
                    .take(most)
                    .collect()
            }
            p => at.into_iter().map(|dir| dir.join(p)).collect(),
        };
    }
    at
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stars_and_sets_open_like_in_a_shell() {
        let dir = crate::temp::folder("glob");
        for f in ["a1.sh", "a2.sh", "b1.sh", ".a3.sh", "in/a4.sh", "in/deep/a5.sh"] {
            std::fs::create_dir_all(dir.join(f).parent().unwrap()).unwrap();
            std::fs::write(dir.join(f), "").unwrap();
        }
        let found = |p: &str| glob(&dir.join(p), 100).iter().map(|f| f.strip_prefix(&*dir).unwrap().to_string_lossy().replace('\\', "/")).collect::<Vec<_>>();
        assert_eq!(found("a*.sh"), ["a1.sh", "a2.sh"]);
        assert_eq!(found("[!a]?.sh"), ["b1.sh"]);
        assert_eq!(found("**/a*.sh"), ["a1.sh", "a2.sh", "in/a4.sh", "in/deep/a5.sh"]);
        assert_eq!(found("c*"), [""; 0]);
    }
}
