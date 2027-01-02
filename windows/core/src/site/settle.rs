//! 일이 끝났을 때(server/worksite.py 의 finish·after_job): 고친 것을 원본에 합치고, 겹쳤으면 이어서 풀게 한다.
use super::merge::{keep, put, Put, Why};
use super::rec::{self, owner, Site, State};
use super::{card, stale, tidy, Sites};
use crate::app::A;
use crate::result::{files, lines};
use crate::store::Row;
use crate::talk::race;
use crate::util::*;
use crate::work::trial;
use crate::{conf, lastask};
use std::path::{Path, PathBuf};

/// 겹쳐서 다시 시키는 횟수
const AGAIN_MAX: i64 = 2;
const MERGED: &str = "원본에 합침(되돌리기 가능)";
const HELD: &str = "원본에 합치지 않고 보관함";
pub const TWICE: &str = "충돌을 두 번 해결해도 다시 충돌했어요";
/// Super 로 맡긴 일의 고침: 이름과 까닭. 마지막 카드(lastask)에서 누를 때 원본에 넣는다
pub const LAST: (&str, &str) = ("last", "마지막 확인을 기다려요");
/// 마지막 카드에서 뺐거나, 카드를 내리고 남은 고침
pub const LEFT_OUT: &str = "left";
pub const FIRST: &str = "다른 작업이 같은 곳을 먼저 바꿨어요";

/// 끝맺을 때 쓸 것.
#[derive(Debug, Default)]
pub struct Done {
    /// 요약 뒤에 붙일 말
    tail: String,
    /// 치운 자리 → 원본. 결과 글에 적힌 길을 바꾼다
    moved: Vec<(PathBuf, PathBuf)>,
}

pub enum End {
    Done(Done),
    /// 다른 작업과 겹쳤거나 다른 작업이 한 것을 지우게 된다. 이 말로 이어서 시킨다
    Again(String),
}

/// 저장소마다 합쳐 본 끝.
#[derive(Debug, Default)]
pub struct Sum {
    pub merged: Vec<(String, usize)>,
    pub held: Vec<(String, String)>,
    pub clash: Vec<(String, Vec<String>)>,
    pub stale: Vec<(String, Vec<String>)>,
    pub empty: Vec<String>,
}

impl Done {
    /// 결과 글에 적힌 자리의 길을 원본의 길로. 자리는 곧 치워진다.
    pub fn words(&self, text: &str) -> String {
        let work = conf::work_dir();
        let slash = |p: &Path| p.to_string_lossy().replace('\\', "/");
        self.moved.iter().fold(text.to_string(), |text, (from, to)| {
            let text = swap(&text, &from.to_string_lossy(), &to.to_string_lossy());
            let text = swap(&text, &slash(from), &slash(to));
            match from.strip_prefix(&work) {
                Ok(short) => swap(&text, &slash(short), &slash(to)),
                Err(_) => text,
            }
        })
    }

    pub fn summary(&self, s: String) -> String {
        if self.tail.is_empty() || s.contains(self.tail.trim_start_matches(" · ")) {
            s
        } else {
            head(&s, 240) + &self.tail
        }
    }
}

/// 길 하나를 바꾼다. 이름이 더 이어지는 다른 폴더(app 과 app-2)는 두고 간다.
fn swap(text: &str, from: &str, to: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find(from).filter(|_| !from.is_empty()) {
        let after = &rest[i + from.len()..];
        let ends = !after.starts_with(|c: char| c.is_alphanumeric() || matches!(c, '-' | '_'));
        out += &rest[..i];
        out += if ends { to } else { from };
        rest = after;
    }
    out + rest
}

/// 끝난 일의 자리를 원본에 합친다. 미션은 가지에 담기만 하고, 나누기 앞의 일이 끝날 때 한꺼번에 합친다.
/// text 는 AI 의 마지막 글. git 이 무시하는 자리에 만든 결과 파일은 여기 적힌 것을 보고 건져 둔다.
pub fn settle(app: &A, j: &Row, text: &str) -> End {
    let job = owner(j);
    if j.s("kind") == "review" || rec::load(job).sites.is_empty() {
        return End::Done(Done::default());
    }
    if job != j.i("id") {
        app.of::<Sites>().on_job(job, || {
            rec::load(job).sites.iter().filter(|s| s.state == State::Open).for_each(|s| {
                super::merge::commit(s, job, j.s("title"));
            })
        });
        return End::Done(Done::default());
    }
    let (sum, moved) = gather(app, job, j.s("title"), text, Which::Open);
    if let Some(words) = retry(app, job, &sum) {
        return End::Again(words);
    }
    app.store.del(&tries(job));
    app.store.del(&revived(job));
    let mut sum = sum;
    sum.held.extend(give_up(app, job, &sum.clash, ("clash", TWICE)));
    sum.held.extend(give_up(app, job, &sum.stale, (stale::CODE, stale::WHY)));
    if !race::waits(&app.store, job) {
        tell(app, job, &sum);
    }
    End::Done(Done { tail: tail(&sum), moved })
}

/// 같은 AI 가 이어서 풀 수 있는 것이면 시킬 말. 겹친 것은 두 번, 옛 내용으로 돌아간 것은 한 번 시킨다.
fn retry(app: &A, job: i64, sum: &Sum) -> Option<String> {
    let s = &app.store;
    let more = |key: &str, most: i64| {
        let n = int(&s.get(key));
        n < most && {
            s.set(key, n + 1);
            true
        }
    };
    let shown = |files: &[String]| files.iter().take(4).cloned().collect::<Vec<_>>().join(", ");
    if let Some((name, files)) = sum.clash.first().filter(|_| more(&tries(job), AGAIN_MAX)) {
        s.note_quiet(job, &format!("다른 작업이 {name}의 같은 곳을 먼저 바꿔서, 최신 내용을 가져와 충돌을 해결하고 이어서 하게 했어요({}).", shown(files)));
        return Some(again(job, name, files, None));
    }
    let (name, files) = sum.stale.first().filter(|_| more(&revived(job), 1))?;
    s.note_quiet(
        job,
        &format!("{name}에서 다른 작업이 바꾼 파일 {}개가 예전 내용으로 돌아가 있어서, 되살린 뒤에 합치게 했어요({}).", files.len(), shown(files)),
    );
    Some(stale::again(job, name, files))
}

/// 이어서 시켜도 풀리지 않은 자리는 그대로 두고 사람에게 묻는다.
fn give_up(app: &A, job: i64, stuck: &[(String, Vec<String>)], (code, why): (&str, &str)) -> Vec<(String, String)> {
    if stuck.is_empty() {
        return vec![];
    }
    app.of::<Sites>().on_job(job, || {
        let mut rec = rec::load(job);
        for s in &mut rec.sites {
            if let Some((_, files)) = stuck.iter().find(|c| c.0 == s.name) {
                s.hold(code, why, files.clone());
            }
        }
        rec::save(app, &rec);
    });
    let files = stuck.iter().flat_map(|c| c.1.clone()).collect::<Vec<_>>();
    card::ask(app, job, why, &files);
    stuck.iter().map(|c| (c.0.clone(), why.to_string())).collect()
}

/// 옛 내용으로 돌아간 것을 되살리라고 시킨 횟수를 적는 자리.
fn revived(job: i64) -> String {
    format!("site_revive:{job}")
}

/// 겹쳐서 다시 시킨 횟수를 적는 자리.
pub fn tries(job: i64) -> String {
    format!("site_retry:{job}")
}

/// 겹쳐서 자리에 둔 것이 있나.
pub fn clashed(rec: &rec::Rec) -> bool {
    rec.sites.iter().any(|s| s.state == State::Held && super::landed::code(s) == "clash")
}

/// 겹침을 풀라고 이어서 시키는 말. from 은 받아 합칠 것(없으면 원본의 가지).
pub fn again(job: i64, name: &str, files: &[String], from: Option<&str>) -> String {
    let rec = rec::load(job);
    let site = rec.sites.iter().find(|s| s.name == name);
    let dir = site.map(|s| s.dir.display().to_string()).unwrap_or_default();
    let base = from.map(String::from).or_else(|| site?.base_branch.clone()).unwrap_or_else(|| "원본 가지".into());
    let files = files.iter().take(8).cloned().collect::<Vec<_>>().join(", ");
    format!("[각자 자리] 고친 것을 원본에 합치려는데 다른 작업이 같은 곳을 먼저 바꿨다(겹친 파일: {files}). 자리 {dir} 에서 `git merge {base}` 로 최신 원본을 받아 겹침을 풀고(다른 작업이 바꾼 것도 살린다), 관련 시험·빌드를 다시 돌린 뒤 커밋하고 같은 형식(요약: / 파일:)으로 끝맺어라. 원본 폴더는 건드리지 않는다.")
}

/// 사람이 고르기 전에는 넣지 않을 까닭.
fn wait(app: &A, job: i64) -> Option<Why> {
    if race::waits(&app.store, job) {
        Some(("race", "여러 AI의 결과를 비교하는 중이라 고른 것만 합쳐요".into()))
    } else if app.store.job(job).is_some_and(|j| lastask::on(&app.store, &j)) {
        Some((LAST.0, LAST.1.into())) // 검토에서 안 된 것은 그 카드가 함께 말한다
    } else {
        trial::failed(&app.store, job).then_some(("review", "실행 검토를 통과하지 못한 항목이 있어요".into()))
    }
}

/// 합칠 자리.
#[derive(Clone, Copy)]
pub enum Which<'a> {
    /// 일이 끝나 저절로 합친다: 열린 자리만
    Open,
    /// 사람이 눌렀다: 자리에 둔 것까지, 고치던 것 위에 얹어서라도. 이름을 주면 그 자리만
    Hand(Option<&'a [String]>),
}

impl Which<'_> {
    pub fn has(self, s: &Site) -> bool {
        match self {
            Which::Open => s.state == State::Open,
            Which::Hand(only) => s.state.waits() && only.is_none_or(|names| names.contains(&s.name)),
        }
    }
}

/// 자리들을 원본에 합쳐 본다.
pub fn gather(app: &A, job: i64, title: &str, text: &str, which: Which<'_>) -> (Sum, Vec<(PathBuf, PathBuf)>) {
    let (sites, by_hand) = (app.of::<Sites>(), matches!(which, Which::Hand(_)));
    let wait = if by_hand { None } else { wait(app, job) };
    let (sum, moved, held) = sites.on_job(job, || {
        let mut rec = rec::load(job);
        let (mut sum, mut moved, mut held) = (Sum::default(), vec![], None);
        for s in rec.sites.iter_mut().filter(|s| which.has(s)) {
            let title = if title.is_empty() { s.title.clone() } else { title.into() };
            let got = sites.on_repo(s.origin.clone(), || match wait.clone() {
                Some(why) => keep(s, job, &title, why),
                None => put(s, job, &title, by_hand),
            });
            let got = match got {
                Put::Stale(files) if by_hand => Put::Held(stale::CODE, stale::WHY.into(), files),
                got => got,
            };
            if let (Put::Held(_, why, files), None) = (&got, &wait) {
                held = Some((why.clone(), files.clone()));
            }
            if matches!(got, Put::Merged(_) | Put::Empty) {
                moved.extend(rescue(s, job, text));
                moved.push((s.dir.clone(), s.origin.clone()));
            }
            note_put(s, got, &mut sum);
        }
        rec::save(app, &rec);
        (sum, moved, held)
    });
    card::withdraw(app, job);
    if let Some((why, files)) = held {
        card::ask(app, job, &why, &files);
    }
    (sum, moved)
}

/// 결과라고 적은 파일이 원본에는 없는 것이면(git 이 무시하는 자리) 결과물을 두는 폴더로 옮겨 둔다.
fn rescue(s: &Site, job: i64, text: &str) -> Option<(PathBuf, PathBuf)> {
    let wrote = lines::raw(text, "파일").pop().map(|w| files::unwrap(&w)).filter(|w| !w.is_empty())?;
    let from = conf::work_dir().join(wrote);
    let inside = from.strip_prefix(&s.dir).ok()?;
    if !from.is_file() || s.origin.join(inside).exists() {
        return None;
    }
    let to = conf::drafts_dir().join(format!("플롭-{job}")).join(from.file_name()?);
    std::fs::create_dir_all(to.parent()?).ok()?;
    std::fs::copy(&from, &to).ok()?;
    Some((from, to))
}

fn note_put(s: &mut Site, got: Put, sum: &mut Sum) {
    let name = s.name.clone();
    match got {
        Put::Merged(n) => {
            tidy::clear(s);
            sum.merged.push((name, n));
        }
        Put::Empty => {
            s.settled(if s.rounds.is_empty() { State::Empty } else { State::Merged });
            tidy::clear(s);
            sum.empty.push(name);
        }
        Put::Clash(files) => {
            s.stopped("clash", FIRST, files.clone());
            sum.clash.push((name, files));
        }
        Put::Stale(files) => {
            s.stopped(stale::CODE, stale::WHY, files.clone());
            sum.stale.push((name, files));
        }
        Put::Held(code, why, files) => {
            s.hold(code, &why, files);
            sum.held.push((name, why));
        }
    }
}

/// 화면에 남길 말.
fn tell(app: &A, job: i64, sum: &Sum) {
    let s = &app.store;
    for (name, n) in &sum.merged {
        s.note_quiet(job, &format!("변경 내용을 {name} 원본에 합쳤어요(파일 {n}개). 문제가 생기면 '되돌리기'로 한 번에 되돌릴 수 있어요."));
    }
    if sum.held.iter().any(|h| h.1 == LAST.1) {
        s.note_quiet(job, "변경 내용을 저장했어요. 마지막 확인에서 허용하면 원본에 합쳐요.");
    }
    for (name, why) in sum.held.iter().filter(|h| h.1 != LAST.1) {
        s.note_quiet(job, &format!("{name}: {why}. 변경 내용은 그대로 보관하고 있어요('그래도 합치기' 또는 '버리기')."));
    }
    for name in &sum.empty {
        s.note_quiet(job, &format!("{name}에는 변경 내용이 없었어요."));
    }
}

fn tail(sum: &Sum) -> String {
    let bits: Vec<&str> = [(!sum.merged.is_empty()).then_some(MERGED), sum.held.iter().any(|h| h.1 != LAST.1).then_some(HELD)].into_iter().flatten().collect();
    if bits.is_empty() {
        String::new()
    } else {
        format!(" · {}", bits.join(", "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_in_the_answer_point_to_the_original() {
        let done = Done { moved: vec![("/w/plop-sites/12/app".into(), "/home/kim/app".into())], ..Default::default() };
        assert_eq!(done.words("파일: /w/plop-sites/12/app/a.md"), "파일: /home/kim/app/a.md");
        assert_eq!(done.words("(/w/plop-sites/12/app)"), "(/home/kim/app)");
        assert_eq!(done.words("/w/plop-sites/12/app-2/a.md"), "/w/plop-sites/12/app-2/a.md");
    }

    #[test]
    fn the_end_of_the_summary_is_said_once() {
        let done = Done { tail: format!(" · {MERGED}"), ..Default::default() };
        let once = done.summary("고쳤어요.".into());
        assert_eq!(once, format!("고쳤어요. · {MERGED}"));
        assert_eq!(done.summary(once.clone()), once);
    }
}
