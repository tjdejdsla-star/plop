//! 두 일이 같은 파일의 가까운 줄을 고쳤나. 서로 다른 판에서 시작했어도 줄을 맞춰 견준다.
use super::files::Paths;
use crate::site::git::git;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// 고친 줄 사이가 이만큼 안이면 같은 곳으로 본다
const NEAR: i64 = 10;

/// 한 일이 저장소 하나에서 바꾼 것: from 에서 to 까지. to 가 없으면 지금 폴더에 있는 그대로.
pub struct Span {
    pub origin: PathBuf,
    pub dir: PathBuf,
    pub from: String,
    pub to: Option<String>,
}

/// 바뀐 덩이 하나: 옛 글의 첫 줄과 끝 줄, 늘어난 줄 수.
#[derive(Debug, PartialEq)]
struct Hunk {
    from: i64,
    to: i64,
    more: i64,
}

type Hunks = HashMap<String, Vec<Hunk>>;

/// 함께 고친 파일 가운데 가까운 줄을 고친 것이 있나. 줄을 알 수 없으면(새 파일, 그림, 자리 없이 고친 것) 가깝다고 본다.
pub fn near(mine: &[Span], theirs: &[&Span], files: &Paths) -> bool {
    let mut unknown = files.clone();
    for a in mine {
        for b in theirs.iter().filter(|b| b.origin == a.origin) {
            let names: Vec<&str> = files.iter().filter_map(|f| f.strip_prefix(&a.origin).ok()?.to_str()).collect();
            if names.is_empty() {
                continue;
            }
            if meet(a, b, &names) {
                return true;
            }
            names.iter().for_each(|n| {
                unknown.remove(&a.origin.join(n));
            });
        }
    }
    !unknown.is_empty()
}

fn meet(a: &Span, b: &Span, names: &[&str]) -> bool {
    let (x, y) = (read(&a.dir, &a.from, a.to.as_deref(), names), read(&b.dir, &b.from, b.to.as_deref(), names));
    let moved = if a.from == b.from { Hunks::new() } else { read(&a.dir, &a.from, Some(&b.from), names) };
    names.iter().any(|n| match (x.get(*n), y.get(*n)) {
        (Some(x), Some(y)) => {
            let shift = |l: i64| l + moved.get(*n).into_iter().flatten().filter(|h| h.to < l).map(|h| h.more).sum::<i64>();
            x.iter().any(|p| y.iter().any(|q| shift(p.from) <= q.to + NEAR && q.from <= shift(p.to) + NEAR))
        }
        _ => true,
    })
}

fn read(dir: &Path, from: &str, to: Option<&str>, names: &[&str]) -> Hunks {
    let mut args = vec!["--literal-pathspecs", "diff", "-U0", "--no-color", "--no-ext-diff", "--no-textconv", "--no-renames", from];
    args.extend(to);
    args.push("--");
    args.extend(names);
    hunks(&git(dir).run(&args).out)
}

fn hunks(text: &str) -> Hunks {
    let (mut out, mut name, mut body) = (Hunks::new(), String::new(), 0);
    for l in text.lines() {
        if body > 0 {
            body -= i64::from(l.starts_with(['-', '+'])); // 글 속의 '--- a/' 를 파일 이름으로 읽지 않는다
        } else if let Some(n) = l.strip_prefix("--- a/").or_else(|| l.strip_prefix("+++ b/")) {
            name = n.trim_end_matches('\t').into();
        } else if let Some((old, new)) = l.strip_prefix("@@ -").and_then(|r| r.split_once(" @@")?.0.split_once(" +")) {
            let ((from, gone), (_, came)) = (pair(old), pair(new));
            body = gone + came;
            out.entry(name.clone()).or_default().push(Hunk { from, to: from + (gone - 1).max(0), more: came - gone });
        }
    }
    out
}

/// "12,3" → (12, 3), "12" → (12, 1)
fn pair(s: &str) -> (i64, i64) {
    let (at, n) = s.split_once(',').unwrap_or((s, "1"));
    (at.parse().unwrap_or(0), n.parse().unwrap_or(0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_are_compared_even_when_the_two_began_from_different_versions() {
        let dir = crate::temp::folder("lines");
        let g = git(&dir);
        let text = |top: usize, mark: &[usize]| {
            let line = |i: usize| if mark.contains(&i) { format!("고친 {i}\n") } else { format!("줄 {i}\n") };
            "머리\n".repeat(top) + &(1..=100).map(line).collect::<String>()
        };
        let save = |body: String| {
            std::fs::write(dir.join("가 나.txt"), body).unwrap();
            assert!(g.ok(&["add", "-A"]) && g.ok(&["-c", "user.name=kim", "-c", "user.email=kim@example.com", "commit", "-qm", "판"]));
            g.word(&["rev-parse", "HEAD"]).unwrap()
        };
        g.run(&["init", "-q"]);
        let (old, new) = (save(text(0, &[])), save(text(60, &[])));
        let span = |from: &str, to: String| Span { origin: dir.clone(), dir: dir.clone(), from: from.into(), to: Some(to) };
        let mine = [span(&old, save(text(0, &[20])))];
        let files = Paths::from([dir.join("가 나.txt")]);
        let meets = |mark: usize| near(&mine, &[&span(&new, save(text(60, &[mark])))], &files);
        assert!(meets(20) && meets(28), "머리에 60줄이 늘었어도 같은 줄");
        assert!(!meets(80), "번호만 같은 다른 줄");
        assert!(near(&mine, &[], &files), "줄을 알 수 없으면 가깝다고 본다");
    }

    #[test]
    fn a_patch_is_read_as_old_lines_and_growth() {
        let got = hunks("diff --git a/가 b/가\n--- a/가\n+++ b/가\n@@ -3 +3,2 @@ fn x\n--- a/속임\n+나\n+다\n@@ -9,0 +11 @@\n+라\n--- a/b c\t\n+++ /dev/null\n@@ -1,2 +0,0 @@\n-a\n-b\n");
        assert_eq!(got["가"], [Hunk { from: 3, to: 3, more: 1 }, Hunk { from: 9, to: 9, more: 1 }]);
        assert_eq!(got["b c"], [Hunk { from: 1, to: 2, more: -2 }]);
        assert_eq!(got.len(), 2);
    }
}
