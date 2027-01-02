//! 일이 고친 파일. 자리에서 고쳤어도 원본의 길로 적어 서로 비교한다.
use super::lines::Span;
use crate::result::files::in_dir;
use crate::site::git::git;
use crate::site::rec::{self, Round, Site, State};
use crate::site::FILES_KEPT;
use crate::store::{Row, Store};
use crate::util::*;
use crate::work;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

pub type Paths = BTreeSet<PathBuf>;

/// 원본에 들어간 것 한 번.
pub struct Landed {
    at: f64,
    /// 원본에서 바뀐 것. 자리 없이 바로 고친 일이면 None
    pub span: Option<Span>,
    pub files: Paths,
}

#[derive(Default)]
pub struct Touched {
    /// 아직 원본에 들어가지 않은 것
    pub live: Paths,
    pub spans: Vec<Span>,
    pub landed: Vec<Landed>,
}

impl Touched {
    pub fn all(&self) -> Paths {
        self.landed.iter().flat_map(|l| &l.files).chain(&self.live).cloned().collect()
    }
}

/// 이 일이 고친 것.
pub fn of(s: &Store, j: &Row) -> Touched {
    let sites = rec::load(j.i("id")).sites;
    if sites.is_empty() {
        return in_place(s, j);
    }
    let mut out = Touched::default();
    for site in &sites {
        if site.state.waits() && site.standing() {
            let from = base(site);
            out.live.extend(edited(site, &from).into_iter().filter(|f| !site.noise.contains(f)).map(|f| site.origin.join(f)));
            out.spans.push(Span { origin: site.origin.clone(), dir: site.dir.clone(), from, to: None });
        }
        out.landed.extend(site.rounds.iter().filter(|r| r.reverted.is_none()).map(|r| Landed {
            at: r.at,
            span: Some(Span { origin: site.origin.clone(), dir: site.origin.clone(), from: r.before.clone(), to: Some(r.merge.clone()) }),
            files: round_files(&site.origin, r).iter().map(|f| site.origin.join(f)).collect(),
        }));
    }
    out
}

/// 원본에 들어간 파일. 적어 둔 목록이 잘렸으면 모두 다시 읽는다.
fn round_files(origin: &Path, r: &Round) -> Vec<String> {
    let all = if r.files.len() < FILES_KEPT { vec![] } else { git(origin).names(&["diff", "--name-only", "-z", &r.before, &r.merge]) };
    if all.is_empty() {
        r.files.clone()
    } else {
        all
    }
}

/// 자리 없이 고친 일은 AI 가 부른 도구에서 읽는다.
fn in_place(s: &Store, j: &Row) -> Touched {
    let wrote = work::wrote(s, j.i("id"));
    if wrote.is_empty() {
        return Touched::default();
    }
    let dir = crate::workfolders::job_dir(s, j);
    let files: Paths = wrote.iter().filter_map(|f| in_dir(&dir, f)).collect();
    match j.s("status") {
        "done" => Touched { landed: vec![Landed { at: j.f("finished"), span: None, files }], ..Default::default() },
        _ => Touched { live: files, ..Default::default() },
    }
}

/// 자리가 시작한 판. 원본의 새것을 받아 둔 자리에서는 받은 것까지.
fn base(s: &Site) -> String {
    let g = git(&s.dir);
    g.word(&["rev-parse", "-q", "--verify", "MERGE_HEAD"])
        .or_else(|| g.word(&["merge-base", s.base_branch.as_deref()?, "HEAD"]))
        .unwrap_or_else(|| s.base.clone())
}

/// 지금 일에 따로 내준 자리 안에서 고친 파일. 다른 일의 원본 변경은 싣지 않는다.
pub(crate) fn in_site(j: &Row, root: &Path) -> Vec<PathBuf> {
    rec::load(rec::owner(j))
        .sites
        .into_iter()
        .filter(|site| site.state.waits() && site.standing() && site.stand() == root)
        .flat_map(|site| edited(&site, &base(&site)).into_iter().filter(|f| !site.noise.contains(f)).map(|f| site.dir.join(f)).take(50).collect::<Vec<_>>())
        .collect()
}

/// 자리에서 고친 파일.
fn edited(s: &Site, base: &str) -> Vec<String> {
    let g = git(&s.dir);
    let mut out = g.names(&["diff", "--name-only", "-z", base]);
    out.extend(g.names(&["ls-files", "--others", "--exclude-standard", "-z"]));
    out
}

/// 원본에 들어간 것을 이 일이 이미 깔고 있나.
pub fn has(j: &Row, l: &Landed) -> bool {
    let sites = rec::load(j.i("id")).sites;
    let mine = l.span.as_ref().and_then(|l| Some((sites.iter().find(|s| s.origin == l.origin && s.standing() && s.state != State::Merged)?, l.to.as_deref()?)));
    match mine {
        Some((s, sha)) => git(&s.dir).ok(&["merge-base", "--is-ancestor", sha, "HEAD"]),
        None => l.at < j.f("created"),
    }
}

/// 화면과 글에 적을 짧은 길: 저장소나 작업 폴더에서부터.
pub fn short(files: &Paths, roots: &[PathBuf], most: usize) -> String {
    let name = |f: &PathBuf| roots.iter().find_map(|r| f.strip_prefix(r).ok()).unwrap_or(f).to_string_lossy().into_owned();
    let shown: Vec<String> = files.iter().take(most).map(name).collect();
    let more = files.len().saturating_sub(most);
    let tail = if more > 0 { format!(" 외 {more}곳") } else { String::new() };
    cut(&shown.join(", "), 600) + &tail
}
