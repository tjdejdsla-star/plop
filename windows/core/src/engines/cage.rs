//! 일 샌드박스: 맡긴 일을 하는 프로그램이 작업 폴더, 임시 폴더, 제 자료 밖에는 쓰지 못하게 운영체제가 막는다(server/jobsbox.py 와 같은 자리).
//! 설정 "job_sandbox": {"on": true, "write": ["더 열 폴더"]} 로 켠다. 처음에는 꺼져 있고, macOS 에서만 된다.
//! 남의 결과를 직접 돌려 보는 검토(Req.only)는 설정과 상관없이 늘 가둔다. 작업 폴더도 열지 않는다.
use super::{set, Req};
use crate::conf;
use crate::os::mac_cage::{around, Places};
use crate::prelude::*;
use std::path::{Path, PathBuf};
use std::process::Command;

pub fn on() -> bool {
    truthy(&conf::get()["job_sandbox"]["on"])
}

/// 모든 도구를 쥐여 주고도 가둘 수 있는 AI 인가: 도구가 모두 따로 도는 프로그램 안에 있는 것만.
pub fn holds(kind: &str) -> bool {
    ["claude_code", "codex", "agy"].contains(&kind)
}

/// 켜져 있거나 가두라고 한 것이면 상자 안에서 도는 명령으로. cwd 는 일이 도는 폴더.
/// 샌드박스는 겹쳐 쓰지 못한다. 화면 찍기(appshot.mjs)는 PLOP_CAGE 를 보고 크롬의 것을 끈다.
pub fn wrap(mut cmd: Command, req: &Req, cwd: &Path) -> Command {
    if on() || req.only.is_some() {
        around(cmd.env("PLOP_CAGE", "1"), &places(req, cwd))
    } else {
        cmd
    }
}

/// 일의 지시문에 덧붙일 말.
pub fn note() -> String {
    if !on() {
        return String::new();
    }
    format!(
        "\n\n[샌드박스] 이 일의 프로그램은 macOS 샌드박스 안에서 돈다. 파일은 작업 폴더({})와 임시 폴더에만 쓸 수 있고, 그 밖은 운영체제가 막는다(읽기는 된다). \
         막히면 다른 길로 돌아가 쓰려 하지 말고 작업 폴더 안에서 할 길을 찾는다. 가상 아이폰(xcrun simctl)과 xcodebuild 는 이 안에서 돌지 않고, Chrome 은 plop 의 화면 찍기 도구로만 열린다. \
         꼭 필요하면 요약의 '못 한 것'에 한 줄로 적는다.",
        conf::work_dir().display()
    )
}

fn places(req: &Req, cwd: &Path) -> Places {
    let (home, c) = (conf::home(), conf::get());
    let at = |list: &[&str]| list.iter().map(|p| home.join(p)).collect::<Vec<_>>();
    let mut open = match &req.only {
        // 가상 아이폰과 Xcode 가 제 기록을 적는 자리
        Some(only) => [only.clone(), at(&["Library/Developer"])].concat(),
        None => {
            let more = c["job_sandbox"]["write"].as_array().into_iter().flatten().filter_map(Value::as_str);
            let more = more.map(|p| p.strip_prefix("~/").map_or_else(|| p.into(), |t| home.join(t)));
            [conf::work_dir(), cwd.to_path_buf()].into_iter().chain(records(cwd)).chain(more).collect()
        }
    };
    open.extend(["/tmp", "/var/tmp", "/var/folders"].map(PathBuf::from));
    open.push(std::env::temp_dir());
    open.extend(at(&[".cache", "Library/Caches", ".npm"]));
    // AI 도구가 대화와 로그인을 적어 두는 자리. 로그인을 새로 받으면 키체인에 적는데, 막으면 다음부터 로그인이 풀린다
    open.extend(at(&[".claude", ".codex", ".gemini", "Library/Keychains"]));
    // 여기를 고치면 상자 밖에서 도는 것이 바뀐다
    let mut shut = at(&[".claude/settings.json", ".claude/settings.local.json", ".claude/hooks"]);
    shut.push(conf::data());
    // 계정을 여럿 두면 그 계정의 자료는 plop 의 자료 안에 있다
    let over = c["engines"].as_object().into_iter().flatten().filter_map(|(_, e)| set::profile_dir(e)).collect();
    Places { open, heads: at(&[".claude.json"]), shut, over }
}

/// 따로 만든 자리(git worktree)의 기록은 원본 폴더의 .git 에 적힌다.
fn records(cwd: &Path) -> Option<PathBuf> {
    let text = std::fs::read_to_string(cwd.join(".git")).ok()?;
    let dir = PathBuf::from(text.trim().strip_prefix("gitdir:")?.trim());
    dir.ancestors().find(|d| d.file_name().is_some_and(|n| n == ".git")).map(Path::to_path_buf)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engines::Role;
    use crate::os::proc;
    use crate::temp;
    use std::time::Duration;

    #[test]
    fn a_job_is_boxed_only_when_the_setting_says_so() {
        let data = temp::data("cage");
        let run = |cwd: &Path| {
            let mut sh = Command::new("/bin/sh");
            sh.args(["-c", &format!("echo x > in.txt; echo x > '{}/out.txt'; echo done", data.display())]).current_dir(cwd);
            proc::output(&mut wrap(sh, &Req::new(Role::Work, String::new()), cwd), None, Duration::from_secs(20)).unwrap()
        };
        let cwd = temp::folder("cage-work");
        assert!(run(&cwd).ok() && data.join("out.txt").is_file() && note().is_empty());
        std::fs::remove_file(data.join("out.txt")).unwrap();
        conf::save(json!({"job_sandbox": {"on": true}})).unwrap();
        let said = run(&cwd);
        assert!(said.out.contains("done") && cwd.join("in.txt").is_file(), "{}", said.err);
        // 임시 폴더 안에 있어도 plop 의 자료는 막는다
        assert!(!data.join("out.txt").exists() && note().contains("[샌드박스]"), "{}", said.err);
    }

    #[test]
    fn one_who_tries_out_the_work_of_another_cannot_change_it() {
        temp::data("cage-only");
        let (work, seat) = (conf::home().join("work"), temp::folder("cage-seat"));
        let req = Req { only: Some(vec![seat.clone()]), ..Req::new(Role::Work, String::new()) };
        let open = places(&req, &work).open;
        assert!(open.contains(&seat) && !open.contains(&work) && !open.contains(&conf::work_dir()), "{open:?}");
        assert!(!on() && holds("codex") && !holds("openai"));
    }

    #[test]
    fn a_worktree_may_write_the_records_of_its_repository() {
        let at = temp::folder("cage-tree");
        std::fs::write(at.join(".git"), "gitdir: /Users/me/code/app/.git/worktrees/one\n").unwrap();
        assert_eq!(records(&at), Some("/Users/me/code/app/.git".into()));
        assert_eq!(records(Path::new("/")), None);
    }
}
