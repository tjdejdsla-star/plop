//! 프로젝트 규칙의 칸마다 맞는 값인지 보고 다듬는다(server/siteopts.py 의 _clean).
use super::env;
use super::rules::PREFIX;
use crate::prelude::*;
use crate::{engines, paths, permissions, result, workfolders};
use regex::Regex;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

type Fit = fn(&Value) -> Result<Value, String>;

/// 보내 온 이름, 다듬는 법. share 는 shared 의 옛 이름이라 앞에 두어 새 이름이 이긴다.
const FITS: [(&str, Fit); 19] = [
    ("setup", setup),
    ("share", shared),
    ("shared", shared),
    ("sparse", sparse),
    ("branch_prefix", prefix),
    ("pr", |v| one_of(v, &["ask", "never"], "pr 은 \"ask\" 또는 \"never\" 예요.")),
    ("policy", |v| one_of(v, &["ask", "run", "skip"], "policy 는 ask, run, skip 가운데 하나예요.")),
    ("term", |v| Ok(json!(head(st(v).trim(), 300)))),
    ("dir", dir),
    ("dirs", dirs),
    ("env", values),
    ("keys", |v| Ok(words(v, 20, 60))),
    ("tools", |v| Ok(words(v, 40, 80))),
    ("tools_off", |v| Ok(words(v, 40, 80))),
    ("mcp", |v| Ok(words(v, 30, 80))),
    ("commit", |v| Ok(json!(head(st(v).trim(), 120)))),
    ("icon", icon),
    ("color", color),
    ("engine", engine),
];

pub const PICTURES: [(&str, &str); 5] =
    [("png", "image/png"), ("jpg", "image/jpeg"), ("jpeg", "image/jpeg"), ("ico", "image/x-icon"), ("svg", "image/svg+xml")];

static BRANCH: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[A-Za-z0-9][A-Za-z0-9._/-]{0,30}$").unwrap());
static COLOR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(#[0-9a-f]{6}|gray|red|orange|yellow|green|teal|blue|indigo|purple|pink|brown)?$").unwrap());

/// 아는 칸마다 (적을 이름, 다듬은 값). null 은 지우라는 말이라 그대로 둔다.
fn each(d: &Value) -> impl Iterator<Item = (&'static str, Result<Value, String>)> + '_ {
    FITS.iter().filter_map(|(k, fit)| {
        let v = d.get(k)?;
        Some((if *k == "share" { "shared" } else { k }, if v.is_null() { Ok(Value::Null) } else { shaped(k, v).and_then(|()| fit(v)) }))
    })
}

/// 모양이 다른 것을 그냥 다듬으면 빈 값이 되어 적어 둔 것이 사라진다.
fn shaped(k: &str, v: &Value) -> Result<(), String> {
    match k {
        "env" if !v.is_object() => Err("env 는 이름과 값을 짝지은 묶음이어야 해요.".into()),
        "dirs" | "keys" | "tools" | "tools_off" | "mcp" if !v.is_array() => Err(format!("{k} 는 목록이어야 해요.")),
        _ => Ok(()),
    }
}

/// 사람이 적은 것: 하나라도 틀리면 까닭을 준다.
pub fn strict(d: &Value) -> Result<Value, String> {
    each(d).map(|(k, v)| Ok((k.to_string(), v?))).collect::<Result<Map<_, _>, String>>().map(Value::Object)
}

/// 저장소가 적은 것: 맞는 칸은 쓰고, 처음 틀린 칸의 까닭을 함께 준다.
pub fn lenient(d: &Value) -> (Value, Option<String>) {
    let (mut out, mut why) = (Map::new(), None);
    for (k, v) in each(d) {
        match v {
            Ok(v) => _ = out.insert(k.into(), v),
            Err(e) => _ = why.get_or_insert(e),
        }
    }
    (Value::Object(out), why)
}

fn one_of(v: &Value, all: &[&str], why: &str) -> Result<Value, String> {
    if all.contains(&st(v)) {
        Ok(v.clone())
    } else {
        Err(why.into())
    }
}

/// 글의 목록. 글 하나만 보내도 목록으로 읽는다.
fn texts<'a>(v: &'a Value, why: &str) -> Result<Vec<&'a str>, String> {
    let all: Vec<&str> = match v {
        Value::String(s) => vec![s],
        Value::Array(a) if a.iter().all(Value::is_string) => a.iter().map(st).collect(),
        _ => return Err(why.into()),
    };
    Ok(all.into_iter().map(str::trim).filter(|s| !s.is_empty()).collect())
}

/// 이름의 목록. 글이 아닌 것은 뺀다.
fn words(v: &Value, most: usize, long: usize) -> Value {
    let all = v.as_array().into_iter().flatten().map(|x| head(st(x).trim(), long)).filter(|s| !s.is_empty());
    all.take(most).collect()
}

fn setup(v: &Value) -> Result<Value, String> {
    Ok(texts(v, "setup 은 명령 목록이에요.")?.into_iter().take(10).map(|s| head(s, 300)).collect())
}

/// 저장소 안의 자리인가. 바깥이나 git 의 속은 안 된다.
fn inside(p: &str) -> bool {
    let bad = |part: &str| matches!(part, "" | "." | "..") || part.eq_ignore_ascii_case(".git");
    paths::plain(p) && !Path::new(p).is_absolute() && !p.contains(':') && !p.split(['/', '\\']).any(bad)
}

fn shared(v: &Value) -> Result<Value, String> {
    let all =
        v.as_array().map(|_| texts(v, "")).unwrap_or_else(|| Err(String::new())).map_err(|_| "함께 쓸 파일은 파일이나 폴더 이름의 목록이에요.".to_string())?;
    let one = |x: &str| {
        let x = x.trim_matches(['/', '\\']);
        if inside(x) {
            Ok(json!(x))
        } else {
            Err(format!("함께 쓸 파일에는 저장소 안의 자리만 적어요: {x}"))
        }
    };
    all.into_iter().take(20).map(one).collect()
}

fn sparse(v: &Value) -> Result<Value, String> {
    let one = |x: &str| {
        let x = x.trim_matches(['/', '\\']);
        if inside(x) && !x.starts_with('-') && x.len() <= 200 {
            Ok(json!(x.replace('\\', "/")))
        } else {
            Err(format!("sparse 에는 저장소 안 상대 폴더만 적어요: {x}"))
        }
    };
    texts(v, "sparse 는 저장소 안 폴더 목록이에요.")?.into_iter().take(30).map(one).collect()
}

fn prefix(v: &Value) -> Result<Value, String> {
    match st(v).trim() {
        "" => Ok(json!(PREFIX)),
        p if BRANCH.is_match(p) && !p.contains("..") && !p.contains("//") && !p.contains("/.") => Ok(json!(p)),
        _ => Err("브랜치 이름 앞에 붙일 말은 영문, 숫자, - _ . / 로 31자까지예요.".into()),
    }
}

/// 묶어도 되는 폴더의 진짜 자리.
pub fn folder(text: &str) -> Result<PathBuf, String> {
    workfolders::bindable(text, permissions::level() == "super")
}

/// 없는 폴더면 칸에 맞는 말로 알린다.
fn there(text: &str, gone: String) -> Result<PathBuf, String> {
    if !paths::plain(text) || !conf::expand(text).is_dir() {
        return Err(gone);
    }
    folder(text)
}

fn dir(v: &Value) -> Result<Value, String> {
    match st(v).trim() {
        "" => Ok(json!("")),
        p => there(p, "dir 폴더가 없어요.".into()).map(|p| json!(p)),
    }
}

fn dirs(v: &Value) -> Result<Value, String> {
    let mut out: Vec<PathBuf> = vec![];
    for x in v.as_array().into_iter().flatten().map(|x| st(x).trim()).filter(|x| !x.is_empty()).take(12) {
        let p = there(x, format!("dirs 에 없는 폴더가 있어요: {x}"))?;
        if !out.contains(&p) {
            out.push(p);
        }
    }
    Ok(json!(out))
}

fn values(v: &Value) -> Result<Value, String> {
    let mut out = Map::new();
    for (k, v) in v.as_object().into_iter().flatten().take(40) {
        let k = k.trim();
        if env::secret(k) {
            return Err(format!("{k} 는 비밀 값으로 보여요. 키 보관소에 넣고 keys 로 이어 주세요."));
        }
        if env::named(k) {
            let text = v.as_str().map_or_else(|| if v.is_null() { String::new() } else { v.to_string() }, String::from);
            out.insert(k.into(), json!(head(&text, 300)));
        }
    }
    Ok(Value::Object(out))
}

/// 이 프로젝트의 일을 먼저 맡을 AI: "codex" 또는 "claude:opus". 빈 글이면 plop 이 고른다.
fn engine(v: &Value) -> Result<Value, String> {
    let text = head(st(v).trim(), 80);
    let known = text.is_empty() || engines::get(text.split(':').next().unwrap_or("")).is_some();
    if known {
        Ok(json!(text))
    } else {
        Err("engine 은 연결해 둔 AI 의 이름이에요. 비우면 plop 이 골라요.".into())
    }
}

fn icon(v: &Value) -> Result<Value, String> {
    let text = st(v).trim();
    if text.is_empty() {
        return Ok(json!(""));
    }
    let at = Some(text).filter(|t| paths::plain(t)).map(conf::expand).filter(|p| p.is_absolute());
    let real = at.and_then(|p| result::files::real(&p)).filter(|p| p.is_file() && picture(p).is_some());
    real.map(|p| json!(p)).ok_or_else(|| "icon 은 png·jpg·ico·svg 그림 파일이에요.".into())
}

/// 그림 파일이면 그 종류.
pub fn picture(p: &Path) -> Option<&'static str> {
    let e = ext(p);
    PICTURES.iter().find(|(x, _)| *x == e).map(|x| x.1)
}

fn color(v: &Value) -> Result<Value, String> {
    let c = st(v).trim().to_lowercase();
    if COLOR.is_match(&c) {
        Ok(json!(c))
    } else {
        Err("color 는 이름(blue 등)이나 #rrggbb 예요.".into())
    }
}
