//! 같은 곳을 손대는 일의 차례. 스레드는 따로 두고, 먼저 받은 일이 끝난 뒤에 시작한다.
//! 늘 먼저 받은 일만 기다리므로 서로 기다리다 함께 멈추는 일이 없다.
use crate::prelude::*;
use crate::site::git;
use crate::talk::race;
use crate::{result, workfolders};

fn key(job: i64) -> String {
    format!("kin_after:{job}")
}

/// 아직 끝나지 않아 같은 곳을 더 고칠 수 있는 일인가. 멈추거나 그만둔 일은 붙잡지 않는다.
pub fn live(j: &Row) -> bool {
    ["planning", "queued", "running"].contains(&j.s("status"))
}

/// 따로 만든 작업 사본이 아니라, 실제로 이어 고칠 문서나 작업을 맡긴 원본 폴더를 비교한다.
pub(crate) fn apart(s: &Store, a: &Row, b: &Row) -> bool {
    let document = |j: &Row| j.os("path").and_then(result::files::full);
    let (left, right) = match (document(a), document(b)) {
        (Some(x), Some(y)) => (x, y),
        _ => (workfolders::job_dir(s, a), workfolders::job_dir(s, b)),
    };
    left != right && !git::same(&left, &right)
}

/// 이름이나 부탁이 같아도 서로 다른 원본의 사본을 고치면 기다릴 까닭이 없다.
fn separate_copy(s: &Store, a: &Row, b: &Row) -> bool {
    ["title", "raw"].iter().any(|k| !a.s(k).trim().is_empty() && a.s(k).trim() == b.s(k).trim()) && apart(s, a, b)
}

/// 나누는 AI 가 같은 곳을 손댄다고 짚은 앞 일(번호 하나나 여럿) 가운데 known 에 있고 아직 도는 것을 기다리게 한다.
pub(super) fn earlier(s: &Store, job: i64, said: &Value, known: &[i64]) -> Vec<Row> {
    let one = std::slice::from_ref(said);
    let said = said.as_array().map_or(one, Vec::as_slice).iter().filter_map(Value::as_i64);
    let mut seen = std::collections::HashSet::new();
    said.filter(|n| *n < job && known.contains(n) && seen.insert(*n)).filter_map(|n| s.job(n)).filter(live).collect()
}

pub fn keep(s: &Store, job: i64, said: &Value, known: &[i64]) {
    let Some(me) = s.job(job) else { return };
    let mut before = earlier(s, job, said, known);
    before.retain(|p| !separate_copy(s, &me, p));
    remember(s, job, &before);
}

/// 계획에서 받은 차례와 시작 직전에 찾은 차례를 합친다. 줄을 다시 살펴도 같은 기록은 한 번만 남긴다.
fn remember(s: &Store, job: i64, before: &[Row]) {
    if before.is_empty() {
        return;
    }
    let _one = s.lock();
    let mut ids = stored(s, job);
    let Some(first) = before.iter().find(|j| !ids.contains(&j.i("id"))) else { return };
    for j in before {
        if !ids.contains(&j.i("id")) {
            ids.push(j.i("id"));
        }
    }
    s.set(&key(job), json!(ids));
    s.note_quiet(job, &format!("「{}」 일과 같은 곳을 고쳐서, 그 일이 끝나면 이어서 해요", name(first)));
}

fn stored(s: &Store, job: i64) -> Vec<i64> {
    s.get(&key(job)).as_array().into_iter().flatten().filter_map(Value::as_i64).collect()
}

/// 대기 중에 원본이 정해졌거나 예전 판에서 이름만으로 묶인 경우도 다시 가른다.
fn previous(s: &Store, job: i64) -> Vec<Row> {
    let ids = stored(s, job);
    if ids.is_empty() {
        return vec![];
    }
    let Some(me) = s.job(job) else { return vec![] };
    ids.into_iter().filter_map(|n| s.job(n)).filter(|p| !separate_copy(s, &me, p)).collect()
}

pub fn of(s: &Store, job: i64) -> Vec<i64> {
    previous(s, job).iter().map(|p| p.i("id")).collect()
}

/// 계획을 거치지 않은 일도 시작 직전에 대조한다. 제목만 같은 일이나 따로 맡긴 비교 작업은 묶지 않는다.
fn duplicate(s: &Store, job: i64) -> Option<Row> {
    let rows = s.q(
        "WITH active AS (
            SELECT j.id, j.title, j.raw, CASE WHEN t.id IS NULL THEN j.topic ELSE t.project END AS project
            FROM jobs j LEFT JOIN thread_items i ON i.kind='job' AND i.ref=j.id
            LEFT JOIN threads t ON t.id=i.thread
            WHERE j.id<=?1 AND j.status IN ('planning','queued','running')
              AND IFNULL(j.parent,0)=0 AND IFNULL(j.kind,'') IN ('','project')
              AND IFNULL(t.state,'')!='hidden'
              AND NOT EXISTS (SELECT 1 FROM entries e WHERE e.id=j.entry_id AND e.src='room')
         )
         SELECT p.id FROM active me JOIN active p ON p.project=me.project AND p.id<me.id
         WHERE me.id=?1 AND TRIM(me.project)!='' AND TRIM(me.title)!='' AND TRIM(me.raw)!=''
           AND TRIM(p.title)=TRIM(me.title) AND TRIM(p.raw)=TRIM(me.raw)
         ORDER BY p.id DESC",
        [job],
    );
    if rows.is_empty() {
        return None;
    }
    let me = s.job(job)?;
    rows.into_iter().filter_map(|p| s.job(p.i("id"))).find(|p| live(p) && !race::side_by_side(s, p.i("id"), job) && !apart(s, &me, p))
}

/// 아직 기다려야 하면 화면에 보일 까닭.
pub fn wait(s: &Store, job: i64) -> Option<String> {
    let first = previous(s, job).into_iter().find(live).or_else(|| {
        let same = duplicate(s, job)?;
        remember(s, job, std::slice::from_ref(&same));
        Some(same)
    })?;
    Some(format!("같은 곳을 고치는 「{}」 일이 끝나면 시작", name(&first)))
}

pub(super) fn forget(s: &Store, job: i64) {
    s.del(&key(job));
}

fn name(j: &Row) -> String {
    cut(&one_line(j.s("title")), 24)
}
