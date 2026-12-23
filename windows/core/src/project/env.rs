//! 프로젝트의 환경 값(server/projhome.py 의 import_env·env_for). 비밀로 보이는 것은 적지 않는다: 키 보관소의 몫이다.
use super::{folders, note, rules};
use crate::paths;
use crate::prelude::*;
use crate::result::files;
use regex::Regex;
use std::sync::LazyLock;

const MOST: u64 = 64 * 1024;
static SECRET: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)(KEY|TOKEN|SECRET|PASS(WORD)?|PWD|CREDENTIAL|PRIVATE|AUTH|COOKIE|SESSION|DSN)").unwrap());
static NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[A-Za-z_][A-Za-z0-9_]{0,60}$").unwrap());

pub fn secret(name: &str) -> bool {
    SECRET.is_match(name)
}

pub fn named(name: &str) -> bool {
    NAME.is_match(name)
}

/// 이 일을 맡은 AI 에게 줄 환경 값.
pub fn of_job(app: &A, j: &Row) -> Vec<(String, String)> {
    let Some(name) = note::project(app, j) else { return vec![] };
    let all = rules::own(&name)["env"].as_object().cloned().unwrap_or_default();
    all.into_iter().filter(|(k, _)| named(k) && !secret(k)).map(|(k, v)| (k, st(&v).to_string())).collect()
}

/// .env 한 장을 읽어 (넣을 값, 비밀로 보여 두고 온 이름).
fn read(text: &str) -> (Map<String, Value>, Vec<String>) {
    let (mut out, mut secrets) = (Map::new(), vec![]);
    for line in text.lines().map(str::trim).filter(|l| !l.starts_with('#')) {
        let Some((k, v)) = line.split_once('=') else { continue };
        let k = k.trim().strip_prefix("export ").unwrap_or(k).trim();
        let v = v.trim().trim_matches('"').trim_matches('\'');
        if secret(k) && named(k) {
            secrets.push(k.to_string());
        } else if named(k) && v.chars().count() <= 300 {
            out.insert(k.into(), json!(v));
        }
    }
    (out, secrets)
}

pub fn import(app: &A, rq: &Rq) -> Res {
    let name = rules::named(rq.s(0));
    let said = st(&rq.json()?["path"]).trim().to_string();
    let at = Some(said).filter(|p| paths::plain(p)).map(|p| conf::expand(&p)).filter(|p| p.is_absolute()).and_then(|p| files::real(&p));
    let Some(at) = at.filter(|p| p.metadata().is_ok_and(|m| m.is_file() && m.len() <= MOST)) else {
        return bad(400, ".env 파일이 없거나 너무 커요.");
    };
    if !folders::here(&app.store, &name).iter().filter_map(|d| files::real(d)).any(|d| at.starts_with(d)) {
        return bad(400, "이 프로젝트에 묶은 폴더 안의 .env 만 읽어요.");
    }
    let bytes = std::fs::read(&at).map_err(|e| Bad::new(400, format!(".env 를 읽지 못했어요: {e}")))?;
    let (new, secret) = read(String::from_utf8_lossy(&bytes).trim_start_matches('\u{feff}'));
    let added: Vec<&String> = new.keys().collect();
    let mut env = rules::own(&name)["env"].as_object().cloned().unwrap_or_default();
    env.extend(new.clone());
    rules::save(app, &name, &json!({"env": env}))?;
    let mut say = format!("값 {}개를 이 프로젝트 일에 넣어 둘게요.", added.len());
    if !secret.is_empty() {
        let shown = secret.iter().take(5).cloned().collect::<Vec<_>>().join(", ");
        say += &format!(" 비밀로 보이는 {}개({shown})는 읽지 않았어요. 키 보관소에 넣고 프로젝트에 이어 주세요.", secret.len());
    }
    Ok(json!({"added": added, "secret": secret, "say": say}).into())
}
