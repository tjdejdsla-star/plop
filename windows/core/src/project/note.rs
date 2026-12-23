//! 프로젝트에 정해 둔 것을 그 프로젝트의 일에 건넨다: AI 에게 하는 말과 커밋 첫 줄(server/projhome.py 의 job_note·commit_title).
use super::{folders, rules};
use crate::prelude::*;
use crate::site::git;
use crate::{memory, threads, work};
use regex::Regex;
use std::path::Path;
use std::sync::LazyLock;

static HEAD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"^["'`]?([\w()!/-]{1,20})[:：]"#).unwrap());
static RULE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^\s*[-*]?\s*커밋\s*(?:문구|메시지|규칙)?\s*[:：]\s*(\S.*)$").unwrap());

/// 이 일에 걸리는 프로젝트. 그 프로젝트에 묶지 않은 폴더에서 하는 일이면 없다: 다른 저장소에 값이 새지 않게.
pub fn project(app: &A, j: &Row) -> Option<String> {
    let s = &app.store;
    let name = threads::job_topic(s, j).filter(|n| !n.is_empty())?;
    let (home, bound) = (work::home_of(app, j), folders::bound(s, &name));
    let ours = home == conf::work_dir() || bound.is_empty() || bound.iter().any(|d| git::within(&home, Path::new(d)));
    ours.then_some(name)
}

/// 지시문에 붙일 안내. 정해 둔 것이 없으면 빈 글.
pub fn job_note(app: &A, j: &Row) -> String {
    let Some(name) = project(app, j) else { return String::new() };
    let mine = rules::own(&name);
    let mut parts = vec![];
    // 폴더를 정한 일은 폴더 안내가 따로 있다
    if work::home_of(app, j) == conf::work_dir() {
        let dirs: Vec<String> = folders::here(&app.store, &name).iter().map(|d| d.to_string_lossy().into_owned()).collect();
        match &dirs[..] {
            [] => {}
            [one] => parts.push(format!("[이 프로젝트의 폴더] {one}")),
            _ => parts.push(format!("[이 프로젝트의 폴더들] {} (여러 저장소를 함께 쓰는 프로젝트다. 고칠 곳에 맞는 폴더를 고른다.)", dirs.join(" · "))),
        }
    }
    let keys: Vec<&str> = mine["keys"].as_array().into_iter().flatten().map(st).take(10).collect();
    if !keys.is_empty() {
        parts.push(format!("[이 프로젝트에 이어 둔 키] {} (키 보관소에서 빌려 쓴다. 진짜 값은 묻지 않는다.)", keys.join(", ")));
    }
    let mut env: Vec<&str> = mine["env"].as_object().into_iter().flatten().map(|(k, _)| k.as_str()).collect();
    env.sort_unstable();
    if !env.is_empty() {
        env.truncate(20);
        parts.push(format!("[이 프로젝트 환경 변수] {} 가 일 환경에 들어 있다.", env.join(", ")));
    }
    if parts.is_empty() {
        String::new()
    } else {
        format!("\n\n{}", parts.join("\n"))
    }
}

/// 이 프로젝트의 기억 한 장에 적힌 "커밋: …" 줄.
pub fn remembered(s: &Store, name: &str) -> Option<String> {
    RULE.captures(&memory::project_text(s, name)).map(|c| head(c[1].trim(), 120))
}

/// 틀에 맞춘 커밋 첫 줄. "feat: 로 시작" 처럼 말로 적은 것은 앞머리만 쓴다. 틀이 아니면 None.
pub fn commit_line(form: &str, job: i64, title: &str) -> Option<String> {
    let form = form.trim();
    let line = if form.contains("{title}") || form.contains("{n}") {
        form.replace("{title}", title).replace("{n}", &job.to_string())
    } else {
        format!("{}: {title}", &HEAD.captures(form)?[1])
    };
    Some(head(&line, 100)).filter(|l| !l.trim().is_empty())
}
