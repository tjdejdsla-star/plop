//! 기억 한 장(server/memsheet.py): 사람이 읽고 고치는 마크다운 파일.
//! 나.md 는 한 줄에 기억 하나, 프로젝트/<이름>.md 는 자유 글이고 그 프로젝트의 일과 대화에만 건넨다. 비밀처럼 보이는 줄은 읽지 않는다.
use super::book::Item;
use super::words::{self, clean, has, hidden, kind, norm, refuse, rx, secret, KINDS};
use super::Memory;
use crate::prelude::*;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

/// 한 장의 글자 한도와, 손으로 적은 기억 한 줄의 한도.
pub(super) const SHEET: usize = 12_000;
const LINE: usize = 400;
/// 프로젝트 한 장을 AI 에게 건넬 때의 글자 수(설정 memory.project_chars).
const GIVE: i64 = 1500;
/// 대화 AI 가 적는 줄이 모이는 칸.
const NOTICED: &str = "plop 이 알아챈 것";

const ME_HEAD: &str = "<!-- plop 이 기억하는 나에 대한 것이에요. 한 줄에 하나씩 \"- \" 로 적어요. 고치면 다음 대화부터 그대로 써요.\n     ## 칸이 종류예요. 줄 끝에 (고정)을 붙이면 항상 AI에 전달돼요. 비밀번호·학번 같은 줄은 읽지 않고 제외해요. -->";
const PROJECT_HEAD: &str = "<!-- '{name}' 작업과 대화에만 전달되는 기억이에요. 정해 둔 것, 지킬 것, 자주 쓰는 이름처럼 이 프로젝트에서 계속 쓰일 것을 적어요.\n     자유롭게 적어도 되고, plop 이 알아챈 것은 아래 칸에 한 줄씩 추가돼요. 비밀번호·학번 같은 줄은 읽지 않고 제외해요. -->";

rx! {
    COMMENT = r"(?s)<!--.*?-->";
    BULLET = r"^\s*(?:[-*+•·]|\d{1,3}[.)])\s+";
    PIN = r"\s*[(（]\s*(?i:고정|pinned)\s*[)）]\s*$";
    TITLE = r"^#\s+(.+?)\s*$";
    SHELF = r"^#{2,6}\s*(.+?)\s*#*$";
    RULE = r"^[-=_*]{3,}$";
    UNSAFE = r#"[\\/:*?"<>|\x00-\x1f]+"#;
    DEVICE = r"(?i)^(con|prn|aux|nul|com\d|lpt\d)$";
    BLANKS = r"\n{3,}";
}

fn root(s: &Store) -> PathBuf {
    s.dir.join("memory")
}

pub(super) fn me_path(s: &Store) -> PathBuf {
    root(s).join("나.md")
}

fn shelf(s: &Store) -> PathBuf {
    root(s).join("프로젝트")
}

/// 이름을 파일 이름으로. 윈도우가 파일로 만들지 못하는 이름(CON …)은 뒤에 밑줄을 붙인다.
fn safe(name: &str) -> String {
    let n = UNSAFE.replace_all(&one_line(name), "-").trim_matches([' ', '.', '-']).to_string();
    match head(&n, 60) {
        n if n.is_empty() => "이름없음".into(),
        n if has(&DEVICE, &n) => n + "_",
        n => n,
    }
}

pub(super) fn project_path(s: &Store, name: &str) -> PathBuf {
    shelf(s).join(format!("{}.md", safe(name)))
}

/// 프로젝트 한 장의 번호. 화면은 이것으로 그 장을 연다.
pub(super) fn sid(name: &str) -> String {
    format!("p-{}", &sha256_hex(safe(name).as_bytes())[..10])
}

/// 글의 판. 다른 곳에서 먼저 바뀌었는지 이것으로 안다.
pub(super) fn ver(text: &str) -> String {
    sha256_hex(text.as_bytes())[..12].to_string()
}

/// 열어 본 뒤 다른 곳에서 바뀌었나.
pub(super) fn stale(p: &Path, base: Option<&str>) -> bool {
    base.is_some_and(|b| std::fs::read_to_string(p).is_ok_and(|now| ver(&now) != b))
}

pub(super) fn when(p: &Path) -> Option<f64> {
    p.metadata().ok()?.modified().ok()?.duration_since(UNIX_EPOCH).ok().map(|d| d.as_secs_f64())
}

fn bare(text: &str) -> String {
    COMMENT.replace_all(text, "").into_owned()
}

// ---------------------------------------------------------------- 나.md
/// 나.md 의 기억 한 줄.
#[derive(Debug, PartialEq)]
pub(super) struct Line {
    pub text: String,
    pub kind: String,
    pub pin: bool,
}

/// 나.md 를 읽는다 → (기억들, 읽지 않은 줄과 까닭). 칸 제목이 종류이고, 제목 앞의 줄은 글로 짐작한다.
pub(super) fn parse_me(text: &str) -> (Vec<Line>, Vec<Value>) {
    let (mut out, mut skipped, mut seen) = (vec![], vec![], HashSet::new());
    let mut shelf: Option<&str> = None;
    for line in bare(text).lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('>')) {
        if has(&TITLE, line) || has(&RULE, line) {
            continue;
        }
        if let Some(name) = SHELF.captures(line).ok().flatten() {
            shelf = Some(shelf_of(&name[1]));
            continue;
        }
        let t = BULLET.replace(line, "").into_owned();
        let pin = has(&PIN, &t);
        let t = clean(&PIN.replace(&t, ""));
        let n = t.chars().count();
        if n < 2 {
            continue;
        }
        if n > LINE {
            skipped.push(json!({"line": head(&t, 60), "why": format!("{LINE}자를 넘어서 읽지 않았어요. 두 줄로 나눠 주세요.")}));
        } else if secret(&t) {
            skipped.push(hidden());
        } else if let Some(why) = refuse(&head(&t, 200)) {
            skipped.push(json!({"line": head(&t, 60), "why": why}));
        } else if seen.insert(norm(&t)) {
            out.push(Line { kind: shelf.unwrap_or_else(|| kind(&t)).into(), text: t, pin });
        }
    }
    (out, skipped)
}

/// 칸 제목이 가리키는 종류. 사람이 조금 고쳐 적어도("내 기준") 알아본다.
fn shelf_of(name: &str) -> &'static str {
    let exact = KINDS.iter().find(|(_, l)| *l == name);
    exact.or_else(|| KINDS.iter().find(|(_, l)| name.contains(l) || l.contains(name))).map_or("etc", |(k, _)| k)
}

/// 기억들을 나.md 의 글로. 칸마다 고정한 것이 먼저다.
pub(super) fn render_me(items: &[Item]) -> String {
    let mut out = vec!["# 나".to_string(), String::new(), ME_HEAD.into(), String::new()];
    for (k, label) in KINDS {
        out.push(format!("## {label}"));
        let mut mine: Vec<&Item> = items.iter().filter(|i| i.kind == k || (k == "etc" && !KINDS.iter().any(|(n, _)| *n == i.kind))).collect();
        mine.sort_by(|a, b| b.pin.cmp(&a.pin).then(a.at.total_cmp(&b.at)));
        out.extend(mine.iter().map(|i| format!("- {}{}", i.text, if i.pin { " (고정)" } else { "" })));
        out.push(String::new());
    }
    out.join("\n").trim_end().to_string() + "\n"
}

// ---------------------------------------------------------------- 프로젝트 한 장
/// 사람이 고친 프로젝트 한 장을 적는다 → 뺀 줄들. base 가 지금 판과 다르면 None.
pub(super) fn replace(app: &A, path: &Path, name: &str, text: &str, base: Option<&str>) -> Result<Option<Vec<Value>>, Bad> {
    let mem = app.of::<Memory>();
    let _one = mem.one.lock();
    if stale(path, base) {
        return Ok(None);
    }
    let (mut body, skipped) = sift(text);
    if !body.lines().any(|l| has(&TITLE, l)) {
        body = format!("# {name}\n\n{body}");
    }
    write_file(path, body.as_bytes()).map_err(|e| Bad::new(500, format!("기억을 저장하지 못했어요. 자료 폴더를 확인해 주세요. ({e})")))?;
    Ok(Some(skipped))
}

/// 아직 적은 것이 없는 프로젝트에 보일 글.
pub(super) fn blank(name: &str) -> String {
    format!("# {name}\n\n{}\n", PROJECT_HEAD.replace("{name}", name))
}

/// 이름이 바뀐 프로젝트의 한 장을 새 이름으로. 새 이름의 장이 있으면 그 아래에 붙인다. 붙여서 한도를 넘으면 옛 장을 그대로 둔다.
pub fn renamed(app: &A, from: &str, to: &str) -> Result<(), String> {
    let mem = app.of::<Memory>();
    let _one = mem.one.lock();
    let (old, new) = (project_path(&app.store, from), project_path(&app.store, to));
    let Ok(text) = std::fs::read_to_string(&old) else { return Ok(()) };
    // 대소문자만 바꾼 이름은 같은 파일일 수 있다
    let same = old.canonicalize().ok().zip(new.canonicalize().ok()).is_some_and(|(a, b)| a == b);
    let text = match std::fs::read_to_string(&new) {
        Ok(there) if !same => format!("{}\n\n{}\n", there.trim_end(), body(&text)),
        _ => text.replacen(&format!("# {from}\n"), &format!("# {to}\n"), 1).replacen(&format!("<!-- '{from}' "), &format!("<!-- '{to}' "), 1),
    };
    if text.chars().count() > SHEET {
        return Ok(());
    }
    let done = if same {
        write_file(&old, text.as_bytes()).and_then(|()| move_to(&old, &new))
    } else {
        write_file(&new, text.as_bytes()).and_then(|()| std::fs::remove_file(&old))
    };
    done.map_err(|e| format!("프로젝트 기억의 이름을 바꾸지 못했어요: {e}"))
}

/// 켜진 프로젝트의 이름, 최근에 쓴 것부터.
pub(super) fn projects(s: &Store) -> Vec<String> {
    s.q("SELECT name FROM projects WHERE state='on' ORDER BY updated DESC", []).iter().map(|r| r.s("name").to_string()).collect()
}

/// 프로젝트 폴더에 있는 한 장들. 이름이 바뀌었거나 꺼진 프로젝트의 것도 남아 있다.
pub(super) fn files(s: &Store) -> Vec<PathBuf> {
    let all = std::fs::read_dir(shelf(s)).into_iter().flatten().flatten().map(|e| e.path());
    let mut out: Vec<PathBuf> = all.filter(|p| p.extension().is_some_and(|e| e == "md") && !stem(p).starts_with('.')).collect();
    out.sort();
    out
}

pub(super) fn stem(p: &Path) -> String {
    p.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// 첫 제목 줄의 이름. 없으면 파일 이름.
pub(super) fn title(p: &Path, text: &str) -> String {
    let named = text.lines().find_map(|l| TITLE.captures(l).ok().flatten().map(|c| c[1].to_string()));
    named.unwrap_or_else(|| stem(p))
}

/// 내용만: 설명과 첫 제목, 아래가 빈 칸 제목을 뺀다.
fn body(text: &str) -> String {
    let bare = bare(text);
    let lines: Vec<&str> = bare.lines().map(str::trim_end).filter(|l| !has(&TITLE, l.trim())).collect();
    let shelf = |l: &str| has(&SHELF, l.trim());
    let empty = |i: usize| lines[i + 1..].iter().find(|l| !l.trim().is_empty()).is_none_or(|l| shelf(l));
    let kept: Vec<&str> = lines.iter().enumerate().filter(|(i, l)| !(shelf(l) && empty(*i))).map(|(_, l)| *l).collect();
    BLANKS.replace_all(&kept.join("\n"), "\n\n").trim().to_string()
}

/// 적힌 줄의 수(제목 빼고).
pub(super) fn count(text: &str) -> usize {
    body(text).lines().filter(|l| !l.trim().is_empty() && !l.trim().starts_with('#')).count()
}

/// 사람이 적은 한 장에서 비밀처럼 보이는 줄을 뺀다 → (글, 뺀 줄). 설명(<!-- -->) 안의 줄은 AI 에게 가지 않으니 둔다.
pub(super) fn sift(text: &str) -> (String, Vec<Value>) {
    let (mut keep, mut skipped, mut inside) = (vec![], vec![], false);
    for line in text.lines() {
        let note = inside || line.contains("<!--");
        inside = (inside || line.contains("<!--")) && !line.contains("-->");
        if !note && secret(line) {
            skipped.push(hidden());
        } else {
            keep.push(line.trim_end());
        }
    }
    (keep.join("\n").trim().to_string() + "\n", skipped)
}

/// 그 프로젝트의 기억 한 장에 적힌 것(제목과 안내는 뺀다).
pub fn text(s: &Store, name: &str) -> String {
    body(&std::fs::read_to_string(project_path(s, name)).unwrap_or_default())
}

/// 그 프로젝트의 일과 대화에 붙일 덩어리. 적은 것이 없으면 빈 글.
pub(super) fn note(s: &Store, name: &str) -> String {
    let body = text(s, name);
    if body.is_empty() {
        return String::new();
    }
    let most = Some(int(&conf::get()["memory"]["project_chars"])).filter(|n| *n > 0).unwrap_or(GIVE) as usize;
    let part = head(&body, most);
    let body = if part.len() < body.len() { format!("{}\n…", part.rsplit_once('\n').map_or(part.as_str(), |(a, _)| a)) } else { body };
    format!("[프로젝트 '{name}' 기억] 이 프로젝트에서 정해 둔 것과 사정이다. 받은 말과 다르면 받은 말이 먼저다. 관계없는 줄은 무시하고, 기억하고 있다고 굳이 말하지 않는다.\n{body}")
}

/// 대화 AI 가 알아챈 프로젝트 사정 한 줄을 붙인다. 새로 붙였으면 참.
pub(super) fn add(app: &A, name: &str, fact: &str) -> bool {
    let t = clean(fact);
    if refuse(&t).is_some() {
        return false;
    }
    let mem = app.of::<Memory>();
    let _one = mem.one.lock();
    let path = project_path(&app.store, name);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|_| blank(name));
    if words::norm(&bare(&text)).contains(&norm(&t)) {
        return false;
    }
    let new = put_line(&text, &t);
    if new.chars().count() > SHEET {
        return false;
    }
    write_file(&path, new.as_bytes()).inspect_err(|e| crate::note!("프로젝트 기억을 저장하지 못했어요: {e}")).is_ok()
}

/// "알아챈 것" 칸의 끝에 한 줄. 칸이 없으면 맨 아래에 만든다.
fn put_line(text: &str, line: &str) -> String {
    let mut lines: Vec<String> = text.trim_end().lines().map(String::from).collect();
    let is_shelf = |l: &String| l.trim_start().strip_prefix("##").is_some_and(|r| r.trim_start().starts_with(NOTICED));
    match lines.iter().position(is_shelf) {
        Some(at) => {
            let mut end = lines[at + 1..].iter().position(|l| l.trim_start().starts_with('#')).map_or(lines.len(), |i| at + 1 + i);
            while end > at + 1 && lines[end - 1].trim().is_empty() {
                end -= 1;
            }
            lines.insert(end, format!("- {line}"));
        }
        None => lines.extend([String::new(), format!("## {NOTICED}"), format!("- {line}")]),
    }
    lines.join("\n") + "\n"
}
