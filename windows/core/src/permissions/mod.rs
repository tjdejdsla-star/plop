//! 맡긴 일이 도구를 쓰기 앞에 해도 되는지 정한다. 묻는 것은 허용 카드(asks)로.
//!
//! 도구 부르기 → 종류(classify) → 지금 단계와 설정의 방식(levels) → 통과, 거절, 카드(judge).
//! 모르는 것은 늘 묻는 쪽으로 기운다.
pub mod again;
mod aim;
mod apple;
pub mod caged;
mod card;
pub mod chrome;
mod classify;
mod code;
mod command;
pub(crate) use apple::{apple_upload, installation, installation_in, local_mac_install};
mod doing;
mod flow;
pub mod glob;
mod judge;
pub mod kept;
pub mod kinds;
mod labels;
pub mod levels;
mod life;
mod look;
#[cfg(target_os = "macos")]
mod mac;
#[cfg(not(target_os = "macos"))]
#[path = "mac_off.rs"]
mod mac;
pub mod memory;
mod outbox;
mod overview;
mod own;
mod place;
pub mod plain;
mod pressgate;
mod reach;
mod records;
mod review;
pub mod round;
mod routes;
mod runs;
mod script;
pub mod services;
mod settled;
mod shell;
mod strong;
mod touch;
mod trial;
mod tweak;
mod web;
pub mod words;

/// 이 명령이 통째로 plop 의 기록을 보기만 하는가.
pub fn keeps_diary(shell: Shell, text: &str) -> bool {
    shell::scan(shell, text).is_some_and(|res| look::keeps_diary(&res))
}

#[cfg(test)]
mod tests;

pub use classify::shell_of;
pub(crate) use doing::{recorded_tool, step_for};
pub use judge::{EXPIRED, REFUSED};
pub use overview::wait_min;
pub use place::real;
pub use routes::look_first;
pub use routes::START;
pub use shell::Shell;
pub use strong::IMPORTANT;

use crate::app::A;
use crate::prelude::Piece;
use crate::{conf, os, prompts};
use serde_json::{Map, Value};
use std::path::PathBuf;

pub const PIECE: Piece = Piece { name: "permissions", also: &[("cardrole", 1)], routes: routes::add, every: 60, tick: judge::tick, ..Piece::NONE };

/// 지금 기본 단계: read, basic, manual, auto, super.
pub fn level() -> &'static str {
    levels::stored(&crate::conf::get()).id()
}

/// 가둔 채 돌려 보는 검토 중인가.
pub fn trying(app: &A, job: i64) -> bool {
    caged::holds(app, job)
}

/// 묻지 않고 허용해 두었나.
fn open(k: kinds::Kind) -> bool {
    let c = crate::conf::get();
    levels::Policy::new(&c, levels::stored(&c)).mode(k) == kinds::Mode::Allow
}

/// 인터넷에서 찾고 읽는 것을 묻지 않고 허용해 두었나.
pub fn web_open() -> bool {
    open(kinds::Kind::Web)
}

/// 대화가 작업 폴더 밖에서도 열어 볼 수 있는 폴더들. plop 쓰는 법은 늘, 그 밖은 작업 폴더 밖 읽기를 묻지 않고 허용해 두었을 때만.
/// 처음에는 문서, 데스크탑, 다운로드이고 설정(talk_read_dirs)에서 바꾼다.
pub fn open_dirs() -> Vec<PathBuf> {
    let mut dirs = match conf::get()["talk_read_dirs"].as_array() {
        _ if !open(kinds::Kind::ReadOut) => vec![],
        Some(mine) => mine.iter().filter_map(Value::as_str).map(conf::expand).collect(),
        None => os::known_folders().into_iter().flatten().collect::<Vec<PathBuf>>(),
    };
    dirs.retain(|d| d.is_absolute() && *d != conf::home() && !os::asks_first(d) && d.is_dir());
    dirs.push(prompts::guide());
    dirs
}

/// 기본 단계를 바꿀 때 설정에 적을 조각(옛 스위치까지 함께 맞춘다). 없는 단계면 까닭.
pub fn level_patch(level: &Value) -> Result<Map<String, Value>, String> {
    overview::patch(&Map::from_iter([("level".to_string(), level.clone())]), &crate::conf::get())
}

/// 이름이 바뀐 프로젝트에 정해 둔 단계를 새 이름으로 옮긴다. 이미 있던 프로젝트와 합쳐지면(joined) 어느 쪽 일의 권한도 넓어지지 않게 좁은 쪽을 둔다.
pub fn project_renamed(from: &str, to: &str, joined: bool) -> Result<(), String> {
    let c = crate::conf::get();
    let mut levels = c["perm_projects"].as_object().cloned().unwrap_or_default();
    let Some(mut level) = levels.shift_remove(from) else { return Ok(()) };
    if joined {
        let of = |v: Option<&Value>| v.and_then(Value::as_str).and_then(levels::Level::from).unwrap_or_else(|| levels::stored(&c));
        level = of(Some(&level)).min(of(levels.get(to))).id().into();
    }
    levels.insert(to.into(), level);
    crate::conf::save(serde_json::json!({"perm_projects": levels}))
}

/// 이 이름의 프로젝트에 정해 둔 단계를 지운다.
pub fn project_gone(name: &str) -> Result<(), String> {
    let mut levels = crate::conf::get()["perm_projects"].as_object().cloned().unwrap_or_default();
    if levels.shift_remove(name).is_none() {
        return Ok(());
    }
    crate::conf::save(serde_json::json!({"perm_projects": levels}))
}

/// 도구를 쓰겠다는 것 하나.
pub struct Call<'a> {
    pub job: Option<i64>,
    /// 도구 이름(Claude 의 이름으로 맞춘다: Bash, PowerShell, Cmd, Write, Edit, WebFetch, mcp__…)
    pub tool: &'a str,
    pub input: &'a Value,
    /// AI 가 그 부르기에 붙인 이름표. 훅과 허락 도구가 같은 것을 두 번 물을 때 알아본다. 모르면 빈 글
    pub id: &'a str,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Verdict {
    Allow,
    /// 까닭(AI 가 읽는다)
    Deny(String),
    /// 카드를 냈다(asks 번호). wait 로 답을 기다린다
    Ask(i64),
}

/// 해도 되는지 정한다. 물어야 하면 카드를 내고 Ask 를 준다.
pub fn judge(app: &A, call: &Call<'_>) -> Verdict {
    judge_in(app, call, None)
}

/// 일이 도는 폴더(cwd)를 아는 쪽은 이것을 부르거나 입력의 "cwd" 칸에 적는다. 상대 길을 바르게 푼다.
pub fn judge_in(app: &A, call: &Call<'_>, cwd: Option<&str>) -> Verdict {
    judge::decide(app, call, cwd.or(call.input["cwd"].as_str())).verdict
}

/// 읽고 찾기만 하는 것인가(비밀 파일은 아니다). 카드를 낼 수 없는 자리, 곧 묻고 답하는 중에 쓴다.
pub fn only_reads(app: &A, call: &Call<'_>) -> bool {
    matches!(judge::kind_of(app, call), kinds::Kind::ReadWork | kinds::Kind::ReadOut)
}

/// 읽는 것이고, 지금 단계에서 묻지 않고 되는가. 카드 없이 묻는 자리에서는 물어야 하는 것도 하지 않는다.
pub fn reads_freely(app: &A, call: &Call<'_>) -> bool {
    let kind = judge::kind_of(app, call);
    matches!(kind, kinds::Kind::ReadWork | kinds::Kind::ReadOut) && open(kind)
}

/// 울타리 없이 돌아도 이 컴퓨터의 파일을 읽어 보이기만 하는 것인가. 이름을 찾는 물음처럼 바깥에 닿는 읽기는 아니다.
pub fn sits_still(app: &A, call: &Call<'_>) -> bool {
    only_reads(app, call) && command::sits_still(call)
}

/// 비밀 파일을 열거나, 바깥에 닿거나, 이 컴퓨터를 바꾸려는 것인가. 이미 시작한 것을 옆에서 지켜볼 때 쓴다.
pub fn strays(app: &A, call: &Call<'_>) -> bool {
    use kinds::Kind::*;
    !matches!(judge::kind_near(app, call), ReadWork | ReadOut) || command::goes_out(call)
}

/// 카드의 답을 기다린다. 허용이면 Ok, 아니면 AI 에게 줄 말.
pub fn wait(app: &A, ask: i64) -> Result<(), String> {
    judge::wait(app, ask)
}

/// judge 하고, 물어야 하면 답까지 기다린다. 스레드 하나를 붙잡고 있으므로 일하는 스레드에서만 부른다.
pub fn ask(app: &A, call: &Call<'_>) -> Result<(), String> {
    ask_in(app, call, None)
}

pub fn ask_in(app: &A, call: &Call<'_>, cwd: Option<&str>) -> Result<(), String> {
    if crate::gate::ours(call.tool) {
        return Ok(());
    }
    match judge_in(app, call, cwd) {
        Verdict::Allow => Ok(()),
        Verdict::Deny(m) => Err(m),
        Verdict::Ask(id) => wait(app, id),
    }
}
