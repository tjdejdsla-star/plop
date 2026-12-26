//! 깃과 GitHub: 무엇이 어디로 나가는지. 나가는 파일 수와 저장소가 공개인지는 물어봐야 안다.
use super::*;
use crate::gitpr;
use crate::permissions::shell::progs::{git_args, plain};
use crate::permissions::shell::Prog;
use crate::site::git::git;
use parking_lot::Mutex;
use regex::Regex;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::LazyLock;
use std::time::Duration;

/// 카드가 늦게 뜨지 않게, 이만큼 안에 답이 없으면 그 말은 빼고 묻는다
const WAIT: Duration = Duration::from_millis(1500);
const DAY: f64 = 86400.0;
const EVERYONE: &str = "저장소를 보는 사람이 모두 볼 수 있어요.";
const BACK: &str = "되돌리기 어려워요.";

pub fn ask(at: &Scene<'_>, p: &Prog, here: &str) -> Option<Plain> {
    let args = git_args(&p.args);
    let (sub, rest) = args.split_first()?;
    let has = |f: &str| rest.iter().any(|a| a == f);
    let moved = p.args.iter().position(|a| a == "-C").and_then(|i| p.args.get(i + 1)).filter(|d| !d.contains('$'));
    let here = moved.and_then(|d| at.g.spot(Some(&at.g.make(here.into())), d)).map_or(here.to_string(), |s| s.show);
    Some(match sub.as_str() {
        "clean" => Plain::cmd(95, "저장하지 않은 파일을 지워도 될까요?", "기록에 없는 파일이 사라져요. 되돌릴 수 없어요."),
        "push" => push(at, rest, &here),
        "reset" if !has("--hard") => return None,
        "checkout" if !(has("--") || has(".")) => return None,
        "reset" | "restore" | "checkout" => Plain::cmd(75, "고친 것을 되돌려도 될까요?", "저장하지 않은 바뀜이 사라져요."),
        "merge" | "rebase" | "cherry-pick" => {
            let names: Vec<&str> = plain(rest).into_iter().take(2).collect();
            Plain::cmd(40, "가지를 합쳐도 될까요?", dot(&head(&names.join(" "), 60)))
        }
        "commit" => Plain::cmd(20, "바뀐 것을 기록해도 될까요?", pc!("이 PC 안에만 남아요.")),
        "clone" => {
            let url = plain(rest).first().copied().unwrap_or("");
            Plain::cmd(20, "저장소를 받아 와도 될까요?", dot(&head(&slug(url).map_or(host(url), |s| s.1), 60)))
        }
        "pull" | "fetch" => Plain::cmd(15, "저장소의 새 내용을 받아 와도 될까요?", "나가는 것은 없어요."),
        _ => return None,
    })
}

/// 원격 주소 → (누리집 이름, "주인/저장소").
pub fn slug(url: &str) -> Option<(String, String)> {
    static URL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?:[a-z+]+://)?(?:[^@/]+@)?([\w.-]+)(?::\d+)?[:/]+([\w.-]+/[\w.-]+?)(?:\.git)?/?$").unwrap());
    let m = URL.captures(url.trim())?;
    let site = match m[1].to_lowercase().as_str() {
        "github.com" => "GitHub".to_string(),
        "gitlab.com" => "GitLab".to_string(),
        "bitbucket.org" => "Bitbucket".to_string(),
        _ => m[1].to_string(),
    };
    Some((site, m[2].to_string()))
}

/// 무엇을 어디로 올리는가.
struct Push<'a> {
    remote: &'a str,
    /// 올리는 가지
    from: &'a str,
    /// 받는 가지. 적지 않았으면 빈 글
    to: &'a str,
    /// 가지 하나가 아니라 여럿이나 이름표를 올리는가
    wide: bool,
    force: bool,
    remove: bool,
}

impl<'a> Push<'a> {
    fn read(rest: &'a [String]) -> Push<'a> {
        let names = plain(rest);
        let has = |f: &[&str]| rest.iter().any(|a| f.contains(&a.split('=').next().unwrap_or("")));
        let given = names.get(1).copied().unwrap_or("");
        let (from, to) = given.trim_start_matches('+').split_once(':').unwrap_or((given.trim_start_matches('+'), ""));
        Push {
            remote: names.first().copied().unwrap_or("origin"),
            from: if from.is_empty() { "HEAD" } else { from },
            to: to.trim_start_matches("refs/heads/"),
            wide: has(&["--all", "--mirror", "--tags"]),
            force: has(&["--force", "-f", "--force-with-lease", "--mirror"]) || given.starts_with('+'),
            remove: has(&["--delete", "-d"]) || given.starts_with(':'),
        }
    }

    /// 나가는 파일 수. 셀 수 없으면 None.
    fn files(&self, repo: &Path) -> Option<usize> {
        if self.wide {
            return None;
        }
        let run = |args: &[&str]| Some(git(repo).call(args, WAIT)).filter(|o| o.ok()).map(|o| o.out.trim().to_string());
        let to = match (self.to, self.from) {
            ("", "HEAD") => run(&["rev-parse", "--abbrev-ref", "HEAD"])?,
            ("", from) => from.trim_start_matches("refs/heads/").to_string(),
            (to, _) => to.to_string(),
        };
        let base = format!("{}/{to}", self.remote);
        let list = if run(&["rev-parse", "--verify", "--quiet", &base]).is_some() {
            run(&["diff", "--name-only", &format!("{base}...{}", self.from)])?
        } else {
            // 처음 올리는 가지: 이 원격에 없는 커밋이 바꾼 파일
            run(&["log", "--name-only", "--format=", self.from, "--not", &format!("--remotes={}", self.remote)])?
        };
        Some(list.lines().filter(|l| !l.trim().is_empty()).collect::<HashSet<_>>().len()).filter(|n| *n > 0)
    }
}

fn push(at: &Scene<'_>, rest: &[String], here: &str) -> Plain {
    let p = Push::read(rest);
    let repo = Some(Path::new(here)).filter(|d| at.g.disk && d.is_dir());
    let url = if p.remote.contains("://") || p.remote.contains('@') {
        Some(p.remote.to_string())
    } else {
        repo.and_then(|d| git(d).word(&["remote", "get-url", p.remote]))
    };
    let (place, name) = match url.as_deref().map(|u| (u, slug(u))) {
        Some((_, Some(found))) => found,
        Some((u, None)) if Path::new(u).exists() => (pc!("이 PC의 다른 폴더").to_string(), String::new()),
        Some(_) => ("저장소".to_string(), String::new()),
        None => ("GitHub".to_string(), String::new()),
    };
    if p.remove {
        let gone = if p.to.is_empty() { p.from } else { p.to };
        return Plain::cmd(94, format!("{place}의 가지를 지워도 될까요?"), dot(if gone == "HEAD" { "고른 가지" } else { gone })).out();
    }
    if p.force {
        return Plain::cmd(93, format!("{place} 기록을 덮어써도 될까요?"), "거기 있던 기록이 사라지고, 되돌릴 수 없어요.").out();
    }
    let mut line = match repo.and_then(|d| p.files(d)) {
        Some(n) => format!("바뀐 파일 {n}개가 나가요."),
        None => "이 폴더에서 고친 것이 나가요.".to_string(),
    };
    match open(at, &place, &name) {
        Some(true) => line += " 공개 저장소라 누구나 볼 수 있어요.",
        Some(false) => line += " 비공개 저장소예요.",
        None => {}
    }
    Plain::cmd(93, format!("{place}에 올려도 될까요?"), line).out()
}

/// GitHub 저장소가 공개인가. 하루 동안 기억하고, 물어볼 수 없으면 None(공개 여부를 말하지 않는다).
fn open(at: &Scene<'_>, place: &str, repo: &str) -> Option<bool> {
    let app = at.app.filter(|_| place == "GitHub" && !repo.is_empty())?;
    let known = app.of::<Known>();
    if let Some((_, open)) = known.0.lock().get(repo).filter(|(until, _)| *until > now()) {
        return *open;
    }
    let open = match gitpr::visibility(app, repo).as_deref() {
        Some("public") => Some(true),
        Some("private" | "internal") => Some(false),
        _ => None,
    };
    let keep = if open.is_some() { DAY } else { 600.0 };
    known.0.lock().insert(repo.to_string(), (now() + keep, open));
    open
}

/// 저장소마다 공개인지 물어 둔 것: (이때까지, 공개인가)
#[derive(Default)]
struct Known(Mutex<HashMap<String, (f64, Option<bool>)>>);

/// --이름 값, --이름=값
fn flag(args: &[String], names: &[&str]) -> String {
    let at = args.iter().position(|a| names.contains(&a.as_str())).and_then(|i| args.get(i + 1).cloned());
    at.or_else(|| args.iter().find_map(|a| a.split_once('=').filter(|(k, _)| names.contains(k)).map(|(_, v)| v.to_string()))).unwrap_or_default()
}

/// GitHub 프로그램(gh). 읽기만 하는 것은 None.
pub fn gh(p: &Prog) -> Option<Plain> {
    let words = plain(&p.args);
    let (a, b, third) = (words.first().copied().unwrap_or(""), words.get(1).copied().unwrap_or(""), words.get(2).copied().unwrap_or(""));
    let title = one_line(&flag(&p.args, &["--title", "-t"]));
    let title = if title.is_empty() { title } else { format!("제목: {}. ", head(&title, 60)) };
    let num = words.iter().skip(2).map(|w| w.trim_start_matches('#')).find(|w| !w.is_empty() && w.chars().all(|c| c.is_ascii_digit()));
    let which = |what: &str| num.map_or(String::new(), |n| format!("{what} #{n}."));
    let third = dot(&head(third, 60));
    let one = |rank, text: &str, line: String| Some(Plain::cmd(rank, text, line).out());
    match (a, b) {
        ("pr", "create") => one(91, "GitHub에 PR을 만들어도 될까요?", format!("{title}{EVERYONE}")),
        ("pr", "merge") => one(92, "PR을 합쳐도 될까요?", join(&[which("PR"), "원본 가지에 들어가요.".into()])),
        ("pr", "close" | "reopen" | "edit" | "ready") => one(88, "GitHub의 PR을 바꿔도 될까요?", which("PR")),
        ("pr" | "issue", "comment" | "review" | "create") => one(88, "GitHub에 글을 남겨도 될까요?", format!("{title}{EVERYONE}")),
        ("issue", "close" | "reopen" | "edit" | "delete") => one(88, "GitHub의 이슈를 바꿔도 될까요?", which("이슈")),
        ("release", "delete") => one(92, "GitHub의 판을 지워도 될까요?", third),
        ("release", "create" | "upload" | "edit") => one(92, "GitHub에 새 판을 공개해도 될까요?", third),
        ("repo", _) => repo(p, b, &third),
        ("gist", "create") => one(88, "GitHub에 글을 올려도 될까요?", "주소를 아는 사람은 볼 수 있어요.".into()),
        ("secret" | "variable", "set") => one(88, "GitHub에 비밀 값을 넣어도 될까요?", third),
        ("secret" | "variable", "delete") => one(88, "GitHub의 비밀 값을 지워도 될까요?", third),
        ("workflow", "run" | "enable" | "disable") | ("run", "rerun" | "cancel" | "delete") => one(85, "GitHub의 자동 실행을 돌려도 될까요?", third),
        ("api", _) => {
            let sends = p.args.iter().any(|x| ["-f", "-F", "--field", "--raw-field", "--input"].contains(&x.as_str()));
            let how = or(flag(&p.args, &["--method", "-X"]), if sends { "POST" } else { "GET" });
            (!how.eq_ignore_ascii_case("GET")).then(|| Plain::cmd(88, "GitHub의 내용을 바꿔도 될까요?", BACK).out())
        }
        _ => None,
    }
}

fn repo(p: &Prog, what: &str, name: &str) -> Option<Plain> {
    let has = |f: &str| p.args.iter().any(|a| a == f);
    let (rank, text, line) = match what {
        "delete" => (99, "GitHub 저장소를 지워도 될까요?", join(&[or(name.into(), "이 저장소."), "되돌릴 수 없어요.".into()])),
        "create" => {
            let seen = if has("--public") {
                "누구나 볼 수 있는 공개 저장소예요."
            } else if has("--private") {
                "비공개예요."
            } else {
                ""
            };
            (90, "GitHub에 저장소를 만들어도 될까요?", join(&[name.into(), seen.into()]))
        }
        "edit" if flag(&p.args, &["--visibility"]) == "public" => (96, "GitHub 저장소를 공개해도 될까요?", "누구나 볼 수 있게 돼요.".into()),
        "edit" | "rename" | "transfer" | "archive" => (88, "GitHub 저장소 설정을 바꿔도 될까요?", name.into()),
        _ => return None,
    };
    Some(Plain::cmd(rank, text, line).out())
}
