//! 긴 명령과 작업 중 만든 스크립트에서도 여는 파일과 문서에 적을 예문을 구분한다.
use super::{code, flow, git_args, gone, hides, vault, Desk, Prog, Spot};

/// 변경 설명만 뺀다. 설명을 읽어 올 파일(-F)과 -- 뒤의 파일 이름은 그대로 검사한다.
pub(super) fn git_paths(p: &Prog) -> Option<Vec<String>> {
    if p.name != "git" {
        return None;
    }
    let args = git_args(&p.args);
    if !matches!(args.first()?.as_str(), "commit" | "tag") {
        return None;
    }
    let first = p.args.len() - args.len() + 1;
    let mut out = p.args[..first].to_vec();
    let mut rest = p.args[first..].iter();
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "-m" | "-am" | "-qm" | "--message" => {
                rest.next();
            }
            a if a.starts_with("--message=") => {}
            "-a" | "-q" | "--quiet" | "--amend" | "--all" | "--no-verify" => out.push(arg.clone()),
            _ => {
                out.push(arg.clone());
                out.extend(rest.cloned());
                break;
            }
        }
    }
    Some(out)
}

pub fn protected_at(d: &Desk, name: &str, at: Option<&Spot>) -> bool {
    vault(name) || at.is_some_and(|s| vault(&s.show)) || hides(d.g, name, at.map(std::slice::from_ref))
}

fn protected(d: &Desk, name: &str) -> bool {
    !name.is_empty() && protected_at(d, name, d.g.spot(Some(d.cwd), name).as_ref())
}

/// 본문을 글자로만 쓰는 경우에도 저장 위치와 링크가 가리키는 위치를 확인한다.
pub(super) fn note_secret(d: &Desk, text: &str) -> Option<bool> {
    let name = flow::note_target(text)?;
    let secret = protected(d, name);
    (secret || flow::document(name)).then_some(secret)
}

pub fn script_secret(d: &Desk, code: &str) -> bool {
    vault(code) || flow::opened(code).any(|name| protected(d, name))
}

/// 읽어 내지 못한 글도 따옴표로 묶인 파일 이름은 먼저 통째로 본다.
pub fn names_secret(d: &Desk, text: &str) -> bool {
    let hit = |w: &str| !w.is_empty() && hides(d.g, w, Some(d.g.spot(Some(d.cwd), w).as_slice()));
    if script_secret(d, text) || code::quoted(text).any(|p| protected(d, p)) {
        return true;
    }
    let quote = |c: Option<char>| c.is_some_and(|c| "\"'`".contains(c));
    let there = |w: &str| d.g.spot(Some(d.cwd), w).is_some_and(|s| !gone(&s.show));
    let cuts = text.char_indices().filter(|(_, c)| c.is_whitespace() || "\"'`()<>;|&,=".contains(*c)).map(|(i, c)| (i, i + c.len_utf8()));
    let mut from = 0;
    let mut pieces = cuts.chain([(text.len(), text.len())]).map(|(end, next)| (std::mem::replace(&mut from, next), end));
    // 코드의 m.key 는 파일이 아니다. 자리가 적혔거나 통째로 따옴표에 든 것, 정말 있는 것만 이름으로 센다
    let named = |a: usize, b: usize| {
        let w = &text[a..b];
        w.starts_with('.') || w.contains(['/', '\\', '~', '$']) || quote(text[..a].chars().last()) && quote(text[b..].chars().next()) || there(w)
    };
    text.split_whitespace().any(hit) || pieces.any(|(a, b)| hit(&text[a..b]) && named(a, b))
}
