//! 겹친 자리 보기: 지금 원본에 합치면 어디가 부딪히는지, 두 쪽의 글을 나란히 준다. 아무것도 바꾸지 않는다.
use super::git::git;
use super::rec::{self, Site, State};
use super::{clash, landed};
use crate::prelude::*;
use crate::store::scrub;

/// 한 파일에서 보일 자리의 수와, 한 쪽의 줄 수
const SPOTS: usize = 40;
const LINES: usize = 60;

/// GET /site/N/clash → {code, line, files: [{site, path, spots: [{line, origin: [글], job: [글]}]}]}
pub fn show(app: &A, rq: &Rq) -> Res {
    let id = app.store.job(rq.n(0)).map_or(rq.n(0), |j| rec::owner(&j));
    let sites: Vec<Site> = rec::load(id).sites.into_iter().filter(|s| s.state.waits() && s.origin.is_dir()).collect();
    let left = sites.iter().find(|s| s.state == State::Held);
    let files: Vec<Value> = sites.iter().flat_map(files).collect();
    Ok(json!({
        "code": left.map(landed::code), "line": left.map(landed::line), "files": files,
        "branch": left.map(|s| s.branch.as_str()), "base": left.and_then(|s| s.base_branch.as_deref()),
    })
    .into())
}

fn files(s: &Site) -> Vec<Value> {
    let row = |path: &str, text: &str| json!({"site": s.name, "path": path, "spots": spots(text)});
    let (tree, names) = clash::tried(s);
    if let Some(tree) = tree.filter(|_| !names.is_empty()) {
        let g = git(&s.origin);
        return names.iter().map(|f| row(f, &g.run(&["show", &format!("{tree}:{f}")]).out)).collect();
    }
    // AI 가 풀다 만 것은 자리의 파일에 표시가 남아 있다. 원본에서 고치던 것은 겹친 줄을 셈할 수 없어 이름만 준다
    let torn = landed::code(s) == "torn" && s.standing();
    let read = |f: &String| if torn { std::fs::read_to_string(s.dir.join(f)).unwrap_or_default() } else { String::new() };
    s.stuck.iter().map(|f| row(f, &read(f))).collect()
}

/// 겹침 표시가 든 글 → 자리마다 두 쪽의 줄. line 은 원본 쪽 파일의 줄 번호.
fn spots(text: &str) -> Vec<Value> {
    #[derive(PartialEq)]
    enum At {
        Out,
        Origin,
        Old,
        Job,
    }
    let (mut at, mut n, mut from) = (At::Out, 1, 0);
    let (mut origin, mut job, mut out) = (vec![], vec![], vec![]);
    for l in text.lines() {
        match () {
            _ if l.starts_with("<<<<<<< ") => (at, from) = (At::Origin, n),
            _ if l.starts_with("||||||| ") && at == At::Origin => at = At::Old,
            _ if l == "=======" && (at == At::Origin || at == At::Old) => at = At::Job,
            _ if l.starts_with(">>>>>>> ") && at == At::Job => {
                out.push(json!({"line": from, "origin": std::mem::take(&mut origin), "job": std::mem::take(&mut job)}));
                at = At::Out;
            }
            _ => {
                let side = match at {
                    At::Origin => Some(&mut origin),
                    At::Job => Some(&mut job),
                    _ => None,
                };
                if let Some(side) = side.filter(|s| s.len() < LINES) {
                    side.push(scrub(l, 400));
                }
                n += i64::from(at == At::Out || at == At::Origin);
            }
        }
    }
    out.truncate(SPOTS);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_sides_of_each_spot_are_told_with_the_line() {
        let text = "가\n<<<<<<< main\n나\n다\n=======\n라\n>>>>>>> plop-3\n마\n<<<<<<< main\n||||||| base\n옛\n=======\n바\n>>>>>>> plop-3\n";
        assert_eq!(spots(text), [json!({"line": 2, "origin": ["나", "다"], "job": ["라"]}), json!({"line": 5, "origin": [], "job": ["바"]})]);
        assert_eq!(spots("그냥 글\n=======\n"), [Value::Null; 0]);
    }
}
