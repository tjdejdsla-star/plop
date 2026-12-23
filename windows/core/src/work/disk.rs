//! 저장 공간이 모자라면 코드 일을 기다리게 한다(server/resultguard.py 의 low, worker.py 의 _bulky). 도는 일은 건드리지 않는다.
//! 앱을 짓는 일은 몇 GB 씩 쓰니 넉넉할 때, 나머지 코드 일은 정말 모자랄 때만 기다린다.
use super::folders;
use crate::app::A;
use crate::conf;
use crate::store::Row;
use regex::Regex;
use std::path::Path;
use std::sync::LazyLock;

const GB: u64 = 1_000_000_000;
/// (이 아래로 떨어지면 기다린다, 이만큼 되찾으면 다시 시작한다). 둘을 띄워 두어 켜졌다 꺼졌다 하지 않게 한다
const BUILDS: (u64, u64) = (15, 25);
const CODE: (u64, u64) = (5, 8);

#[derive(Default)]
pub struct Gate {
    builds: bool,
    code: bool,
}

impl Gate {
    /// 남은 곳을 보고 다시 정한다. 재지 못하면 막지 않는다.
    pub fn look(&mut self, free: Option<u64>) {
        let short = |was: bool, (from, to): (u64, u64)| free.is_some_and(|f| f < if was { to } else { from } * GB);
        self.builds = short(self.builds, BUILDS);
        self.code = short(self.code, CODE);
    }

    /// 이 코드 일이 기다려야 하면 그 까닭.
    pub fn wait(&self, app: &A, j: &Row) -> Option<String> {
        if !self.builds {
            return None;
        }
        let builds = bulky(j) || makes_app(&folders::home_of(app, j));
        let need = if builds { BUILDS.1 } else { CODE.1 };
        (builds || self.code).then(|| format!("PC 저장 공간이 {need}GB 이상 확보되면 시작"))
    }
}

/// 부탁의 말로 보아 앱을 짓는 일인가.
fn bulky(j: &Row) -> bool {
    static WORDS: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)Visual Studio|\.NET|WinUI|WPF|Unity|Unreal|Android|안드로이드|에뮬레이터|Flutter|Electron|Tauri|(윈도우|네이티브) ?앱|빌드|Docker|도커|\bRust\b").unwrap()
    });
    ["title", "raw", "body"].iter().any(|k| WORDS.is_match(j.s(k)))
}

/// 그 폴더나 바로 아래에 앱을 짓는 설정이 있나. 작업 폴더에는 여러 프로젝트가 섞여 있어 보지 않는다.
fn makes_app(dir: &Path) -> bool {
    let has = |d: &Path| {
        let names = std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().to_lowercase());
        names.into_iter().any(|n| n == "cargo.toml" || n.starts_with("build.gradle") || [".sln", ".slnx", ".csproj", ".vcxproj"].iter().any(|e| n.ends_with(e)))
    };
    let below = || std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).any(|p| p.is_dir() && has(&p));
    dir != conf::work_dir() && (has(dir) || below())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn work_waits_until_there_is_clearly_enough_room() {
        let mut g = Gate::default();
        let mut at = |free: Option<u64>| {
            g.look(free.map(|f| f * GB));
            (g.builds, g.code)
        };
        assert_eq!(at(Some(16)), (false, false));
        assert_eq!(at(Some(14)), (true, false));
        assert_eq!(at(Some(4)), (true, true));
        assert_eq!(at(Some(7)), (true, true), "조금 늘었다고 바로 시작하지 않는다");
        assert_eq!(at(Some(9)), (true, false));
        assert_eq!(at(Some(24)), (true, false));
        assert_eq!(at(Some(25)), (false, false));
        assert_eq!(at(None), (false, false));
    }

    #[test]
    fn building_an_app_is_told_from_the_words_or_the_folder() {
        let job = |raw: &str| Row(serde_json::json!({"title": "", "raw": raw}).as_object().unwrap().clone());
        assert!(bulky(&job("윈도우 앱 하나 만들어 줘")) && !bulky(&job("글자 하나만 고쳐 줘")));
        let dir = std::env::temp_dir().join(format!("plop-builds-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("app")).unwrap();
        assert!(!makes_app(&dir));
        std::fs::write(dir.join("app").join("Cargo.toml"), "").unwrap();
        assert!(makes_app(&dir));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
