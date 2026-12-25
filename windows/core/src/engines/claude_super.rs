//! Super 로 맡긴 Claude 일이 읽는 설정과 안내.
//!
//! 단계는 plop 이 정한다. 폴더의 .claude/settings.json 에 적힌 막기 규칙(rm, sudo 따위)이 Super 에도 걸리지 않게 그 파일을 읽지 않고,
//! 그러면 함께 빠지는 프로젝트 안내(CLAUDE.md)는 글로 붙인다.
use crate::app::A;
use crate::conf;
use crate::permissions::levels;
use crate::util::head;
use std::path::Path;

/// 붙이는 안내의 길이(글자)
const MOST: usize = 12_000;

/// 이 일이 Super 로 도나.
pub fn is(app: &A, job: Option<i64>) -> bool {
    job.and_then(|n| app.store.job(n)).is_some_and(|j| levels::is_super(&app.store, &j))
}

/// Claude Code 가 읽을 설정 파일. 사용자의 Chrome 을 붙인 일은 폴더의 것을 하나도 읽지 않는다:
/// 거기 적힌 환경 변수나 훅이 Chrome 앞의 문을 끄거나 누를 것을 바꿔칠 수 있다.
pub fn sources(free: bool, chrome: bool) -> &'static str {
    match (chrome, free) {
        (true, _) => "",
        (_, true) => "local",
        _ => "project,local",
    }
}

/// 일이 도는 폴더에서 홈까지 올라가며 찾은 안내. 가까운 것부터.
pub fn guides(cwd: &Path) -> String {
    let home = conf::ai_home();
    let up = cwd.ancestors().take_while(|d| d.starts_with(&home));
    let files = up.flat_map(|d| [d.join("CLAUDE.md"), d.join(".claude").join("CLAUDE.md")]);
    let said: Vec<String> = files.filter_map(|p| Some(format!("({})\n{}", p.display(), std::fs::read_to_string(&p).ok()?.trim()))).collect();
    match said.is_empty() {
        true => String::new(),
        false => format!("\n\n[프로젝트 안내 (CLAUDE.md)]\n{}", head(&said.join("\n\n"), MOST)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_super_job_reads_the_guide_but_not_the_rules_of_its_folder() {
        assert_eq!(sources(false, false), "project,local");
        assert_eq!(sources(true, false), "local");
        assert_eq!((sources(true, true), sources(false, true)), ("", ""));
        let home = crate::temp::data("super-guides").join("home");
        let at = home.join("Work/shop");
        std::fs::create_dir_all(at.join(".claude")).unwrap();
        std::fs::write(at.join("CLAUDE.md"), "가게 안내\n").unwrap();
        std::fs::write(home.join("Work/CLAUDE.md"), "작업실 안내\n").unwrap();
        let said = guides(&at);
        assert!(said.starts_with("\n\n[프로젝트 안내 (CLAUDE.md)]\n("));
        assert!(said.find("가게 안내") < said.find("작업실 안내") && said.contains("작업실 안내"));
        assert_eq!(guides(Path::new("/nowhere")), "");
    }
}
