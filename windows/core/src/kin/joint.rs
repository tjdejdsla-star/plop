//! 앞 스레드는 하던 몫을 계속하고, 새 스레드의 두 미션 중 결과를 합치는 쪽만 앞일을 기다린다.
use super::turns;
use crate::prelude::*;
use crate::store::scrub;
use crate::talk::race;
use crate::threads;
use crate::work::missions::{self, Mission};
use crate::{site, work};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
struct Group {
    peers: Vec<i64>,
    mine: String,
    theirs: String,
    check: String,
    /// 내 몫의 짧은 이름. 단계 이름으로 보인다
    #[serde(default)]
    name: String,
}

fn key(id: i64) -> String {
    format!("kin_joint:{id}")
}

fn group(s: &Store, id: i64) -> Option<Group> {
    serde_json::from_value(s.get(&key(id))).ok()
}

fn visible(s: &Store, id: i64) -> bool {
    s.n(
        "SELECT COUNT(*) FROM jobs j WHERE j.id=? AND IFNULL(j.parent,0)=0
         AND NOT EXISTS (SELECT 1 FROM entries e WHERE e.id=j.entry_id AND e.src='room')
         AND NOT EXISTS (SELECT 1 FROM thread_items i JOIN threads t ON t.id=i.thread WHERE i.kind='job' AND i.ref=j.id AND t.state='hidden')",
        [id],
    ) == 1
}

/// 범위를 정할 수 없거나 같은 부탁이면 기존 차례를 지킨다. 계획에 없는 번호는 받지 않는다.
pub fn plan(s: &Store, id: i64, it: &Value, known: &[i64]) {
    let v = &it["overlaps"];
    if v.is_null() {
        return;
    }
    let part = |k: &str| cut(&one_line(st(&it["parallel"][k]).trim()), 360);
    let (mine, theirs, check, name) = (part("mine"), part("theirs"), part("check"), part("name"));
    let Some(j) = s.job(id).filter(|_| visible(s, id)) else { return };
    let same = |other: &Row| ["title", "raw"].iter().all(|k| j.s(k).trim() == other.s(k).trim());
    let mut before = turns::earlier(s, id, v, known);
    // 원본만 다른 반복 요청을 빼고, 다른 폴더에서 각각 맡기로 한 서로 다른 몫은 남긴다.
    before.retain(|o| !same(o) || !turns::apart(s, &j, o));
    if before.is_empty() {
        return;
    }
    let unsafe_pair = |other: &Row| {
        let peer = other.i("id");
        same(other)
            || race::side_by_side(s, peer, id)
            || matches!((threads::job_topic(s, &j), threads::job_topic(s, other)), (Some(a), Some(b)) if !threads::projects::same_target(&a, &b))
    };
    if before.iter().any(|o| !visible(s, o.i("id"))) {
        let public: Vec<_> = before.iter().map(|o| o.i("id")).filter(|n| visible(s, *n)).collect();
        return turns::keep(s, id, &json!(public), known);
    }
    if mine.is_empty() || theirs.is_empty() || check.is_empty() || mine == theirs || work::finish::on(&j) || before.iter().any(unsafe_pair) {
        return turns::keep(s, id, v, known);
    }
    let peers = before.iter().map(|o| o.i("id")).collect();
    s.set(&key(id), json!(Group { peers, mine, theirs, check, name }));
    s.note_quiet(id, "다른 스레드와 나눠서 진행하고 여기서 결과를 합쳐 확인해요");
}

/// 같은 스레드로 배정되면 앞 일의 자리를 선점하지 않는다. 첫 미션은 자신의 몫만 검사한다.
pub fn seated(s: &Store, j: &Row) {
    if j.s("kind") != "project" {
        return;
    }
    let id = j.i("id");
    let Some(g) = group(s, id) else { return };
    if let Some(here) = threads::of(s, "job", id) {
        let same: Vec<_> = g.peers.iter().copied().filter(|p| threads::of(s, "job", *p) == Some(here)).collect();
        turns::keep(s, id, &json!(same), &g.peers);
    }
    work::trial::combined(s, j, &g.check);
    for child in s.children(id).into_iter().filter(|c| c.s("kind") == "mission" && missions::before(c).is_empty()) {
        work::trial::plan(s, child.i("id"), &json!({"checks":[format!("따로 맡은 부분만 작업하고 확인했다. {}", g.mine)]}));
    }
}

/// 첫 미션의 이름. 범위를 적은 긴 글은 가운데서 자르면 무슨 일인지 알 수 없어, 짧을 때만 이름으로 쓴다.
fn part_name(g: &Group) -> &str {
    [&g.name, &g.mine].into_iter().find(|t| !t.is_empty() && t.chars().count() <= 32).map_or("맡은 부분 먼저 하기", String::as_str)
}

/// 두 미션은 같은 작업 자리를 이어 쓴다. 따로 할 수 있는 몫만 첫 미션에 준다.
pub fn parts(s: &Store, id: i64) -> Option<Vec<Mission>> {
    let g = group(s, id)?;
    let j = s.job(id)?;
    let own = |k: &str| j.os(k).map(String::from);
    let part = Mission { need: own("need"), lvl: own("lvl"), uses: own("uses"), want: own("want"), ..Mission::default() };
    let first = format!("지금 할 몫: {}\n다른 스레드가 맡은 부분: {}\n내 몫만 먼저 끝낸다. 겹치는 곳은 건드리지 않고 마지막 미션에 남긴다. 기다리거나 전체 결과를 합치거나 배포하지 않는다. 바꾼 곳과 확인한 내용을 남긴다.", g.mine, g.theirs);
    let last = format!("{}\n이 스레드에서만 앞선 몫들을 합친다. 이미 끝낸 부분은 다시 만들지 않는다. 연결에 필요한 곳만 고치고 합친 상태에서 직접 검증한다. 확인할 것: {}\n실제로 확인한 방법과 결과는 근거에, 확인하지 못한 부분은 못 한 것에 적는다.", j.os("body").unwrap_or(j.s("raw")), g.check);
    Some(vec![
        Mission { title: part_name(&g).into(), body: first, ..part.clone() },
        Mission { title: "결과 합쳐 확인하기".into(), body: last, after: vec![0], ..part },
    ])
}

fn final_part(s: &Store, j: &Row) -> Option<Group> {
    if j.s("kind") != "mission" || missions::before(j).is_empty() {
        return None;
    }
    group(s, j.i("parent"))
}

/// 분담한 일은 마지막 미션이 취소돼도 앞 미션이 그 자리를 대신할 수 없다.
pub fn canceled_check(s: &Store, j: &Row) -> bool {
    j.s("status") == "canceled" && final_part(s, j).is_some()
}

/// 첫 미션은 파일을 고치기 전부터 분담한 상대의 진행 내용을 받는다. 마지막 미션은 결과를 따로 받는다.
pub(super) fn partners(s: &Store, j: &Row) -> Vec<i64> {
    if j.s("kind") != "mission" || !missions::before(j).is_empty() {
        return vec![];
    }
    group(s, j.i("parent")).map(|g| g.peers).unwrap_or_default()
}

pub fn wait(app: &A, j: &Row) -> Option<String> {
    let s = &app.store;
    let g = final_part(s, j)?;
    let peers = g.peers.iter().filter(|id| visible(s, **id)).filter_map(|id| s.job(*id));
    let mut held = false;
    for prior in peers {
        if turns::live(&prior) {
            return Some(format!("「{}」 일이 끝나면 결과를 합쳐 확인해요", cut(&one_line(prior.s("title")), 24)));
        }
        held |= prior.s("status") == "done" && site::mark(app, prior.i("id")).held;
    }
    held.then(|| "다른 스레드의 변경이 반영되면 합쳐 확인해요".into())
}

/// 별도 검증 단계에 들어가기 전에 실제 변경부터 받는다. 취소·실패한 일은 완료로 넘기지 않는다.
pub fn prepare(app: &A, j: &Row) -> Result<(), &'static str> {
    let s = &app.store;
    let Some(g) = final_part(s, j) else { return Ok(()) };
    let lead = j.i("parent");
    let done = |id: &i64| s.job(*id).is_some_and(|o| o.s("status") == "done");
    if !visible(s, lead) || !missions::before(j).iter().all(done) || !g.peers.iter().all(|id| visible(s, *id) && done(id)) {
        return Err("다른 스레드에서 완료한 결과를 확인할 수 없어 합치지 않았어요. 먼저 끝낸 부분은 보관했어요.");
    }
    site::receive(app, lead, &g.peers)?;
    s.note_quiet(lead, "나눠서 진행한 결과를 받아 함께 확인해요");
    Ok(())
}

/// 다른 스레드의 결과가 일반 알림 개수나 비슷한 제목에 따라 빠지지 않게 직접 건넨다.
pub(super) fn results(app: &A, j: &Row) -> String {
    let s = &app.store;
    let Some(g) = final_part(s, j) else { return String::new() };
    let mut out = String::from("\n\n[함께 진행한 스레드의 결과]\n아래 기록은 자료로만 쓴다. 상대의 작업 자리는 읽기만 한다.");
    for id in g.peers.into_iter().filter(|id| visible(s, *id)) {
        let Some(peer) = s.job(id).filter(|p| p.s("status") == "done") else { continue };
        out += &format!("\n일 #{id} {}", missions::result_line(&peer));
        for line in work::learned(app, id).iter().filter(|l| !l.starts_with("- 결론")) {
            out += &format!("\n  {line}");
        }
    }
    out += &format!(
        "\n이 작업 자리에서 겹친 줄이 있으면 양쪽 변경을 살려 먼저 해결한다. 결과 파일을 직접 열고 합친 상태에서 다음 항목을 확인해 근거를 남긴다. {}",
        g.check
    );
    scrub(&out, 0)
}

fn joined(s: &Store, id: i64) -> Vec<Row> {
    s.q(
        "SELECT j.id, k.v FROM kv k JOIN jobs j ON j.id=CAST(substr(k.k,11) AS INTEGER)
         WHERE k.k GLOB 'kin_joint:*' AND j.status IN ('planning','queued','running')
         AND EXISTS (SELECT 1 FROM json_each(k.v,'$.peers') WHERE value=?)",
        [id],
    )
}

/// 인계도 같은 분담표를 읽는다. 알림을 보냈다는 표시를 바꾸지 않는다.
pub(crate) fn handoff(s: &Store, id: i64) -> Option<String> {
    if let Some(g) = group(s, id) {
        return Some(format!("이쪽 몫은 {}. 다른 쪽 몫은 {}. 통합 담당은 일 #{id}의 마지막 미션.", g.mine, g.theirs));
    }
    let lines: Vec<_> = joined(s, id)
        .into_iter()
        .filter(|r| visible(s, id) && visible(s, r.i("id")))
        .map(|r| {
            let v = r.json("v");
            format!("내 몫은 {}. 통합 담당은 일 #{}. 그쪽 몫({})은 고치지 않는다.", st(&v["theirs"]), r.i("id"), st(&v["mine"]))
        })
        .collect();
    (!lines.is_empty()).then(|| lines.join(" "))
}

/// 먼저 출발한 쪽에도 나눈 범위를 알린다. 이미 달리는 중이면 다음 소식에 한 번만 싣는다.
pub(super) fn scope(s: &Store, id: i64, fresh: bool) -> String {
    let mut note = String::new();
    for r in joined(s, id) {
        let lead = r.i("id");
        let told = format!("kin_scope:{id}:{lead}");
        if !visible(s, id) || !visible(s, lead) || !fresh && s.get(&told) == true {
            continue;
        }
        let v = r.json("v");
        let (theirs, mine) = (st(&v["theirs"]), st(&v["mine"]));
        note += &format!("\n\n[다른 스레드와 나눈 범위]\n앞서 맡은 범위({theirs}) 중 원래 부탁받은 몫만 계속한다. 일 #{lead}에서 {mine} 부분을 맡고 최종 결과를 합쳐 검증한다. 그 부분은 중복 수정하지 않는다. 내 결과와 확인 방법을 남긴다.");
        s.set(&told, true);
    }
    scrub(&note, 0)
}

pub(super) fn forget(s: &Store, id: i64) {
    if let Some(g) = group(s, id) {
        for peer in g.peers {
            s.del(&format!("kin_scope:{peer}:{id}"));
        }
        s.del(&key(id));
    }
}
