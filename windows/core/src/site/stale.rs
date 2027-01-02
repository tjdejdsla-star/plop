//! 합치기 바로 앞에 보는 것: 다른 일이 원본에서 바꾼 파일이 이 일의 가지에서 바뀌기 앞의 내용으로 돌아가 있나.
//! 원본을 받은 뒤에 파일만 옛 모습이 되면 git 은 이 일이 일부러 되돌린 것으로 알고 겹침 없이 합쳐, 다른 일이 한 것이 말없이 지워진다.
use super::git::git;
use super::rec::{self, Site};
use std::collections::{HashMap, HashSet};

pub const CODE: &str = "stale";
pub const WHY: &str = "다른 작업이 바꾼 파일이 예전 내용으로 돌아가 있어요";
/// AI 에게 이름을 적어 주는 파일 수
const SHOWN: usize = 20;

/// 돌아가 있는 파일들. 자리를 낸 뒤에 받은 원본이 없으면 그럴 수 없다.
pub fn files(s: &Site) -> Vec<String> {
    let g = git(&s.origin).at_home();
    let Some(met) = met(s).filter(|m| !s.base.is_empty() && *m != s.base) else { return vec![] };
    let raw = ["--raw", "--no-abbrev", "--no-renames", "-z"];
    let log = g.long(&[&["log", "-m", "--first-parent", "--format="], &raw[..], &[&format!("{}..{met}", s.base)]].concat());
    let mut before: HashMap<String, HashSet<String>> = HashMap::new();
    for (path, was, _) in rows(&log.out) {
        before.entry(path).or_default().insert(was);
    }
    if before.is_empty() {
        return vec![];
    }
    let own = g.long(&[&["diff"], &raw[..], &[&met, &s.branch]].concat());
    rows(&own.out).into_iter().filter(|(path, was, is)| was != is && before.get(path).is_some_and(|b| b.contains(is))).map(|x| x.0).collect()
}

/// 마지막으로 받은 원본의 커밋.
fn met(s: &Site) -> Option<String> {
    git(&s.origin).word(&["merge-base", s.base_branch.as_deref().unwrap_or("HEAD"), &s.branch])
}

/// 바뀐 파일마다 (이름, 앞의 내용, 뒤의 내용). 없던 파일이거나 지웠으면 내용의 이름이 모두 0 이다.
fn rows(raw: &str) -> Vec<(String, String, String)> {
    let mut parts = raw.split('\0').map(|p| p.trim_start_matches('\n'));
    let mut out = vec![];
    while let Some(head) = parts.next() {
        let mut ids = head.split(' ').skip(2);
        if let (true, Some(was), Some(is)) = (head.starts_with(':'), ids.next(), ids.next()) {
            out.extend(parts.next().map(|path| (path.to_string(), was.into(), is.into())));
        }
    }
    out
}

/// 되살리라고 이어서 시키는 말.
pub fn again(job: i64, name: &str, files: &[String]) -> String {
    let rec = rec::load(job);
    let site = rec.sites.iter().find(|s| s.name == name);
    let (dir, met) = (site.map(|s| s.dir.display().to_string()).unwrap_or_default(), site.and_then(met).unwrap_or_else(|| "원본 가지".into()));
    let shown = files.iter().take(SHOWN).cloned().collect::<Vec<_>>().join(", ");
    let n = files.len();
    format!("[각자 자리] 다른 작업이 원본에서 바꾼 파일 {n}개가 이 일의 가지에서는 바뀌기 앞의 옛 내용이다(돌아간 파일: {shown}). 이대로 합치면 다른 작업이 한 것이 원본에서 지워진다. 자리 {dir} 에서 `git diff {met}` 로 이 일이 바꾼 것을 모두 보고, 이 일이 일부러 되돌린 것이 아니면 받은 원본({met})의 내용으로 되살린다. 이 일이 고친 파일에서 다른 작업의 줄만 빠진 곳도 함께 살리고, 이 일이 고친 것은 그대로 남긴다. 일부러 되돌린 것이면 그대로 두고 까닭을 답에 적는다. 관련 시험·빌드를 다시 돌린 뒤 커밋하고 같은 형식(요약: / 파일:)으로 끝맺어라. 원본 폴더는 건드리지 않는다.")
}
