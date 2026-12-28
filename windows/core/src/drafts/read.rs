//! 일이 끝나면 마지막 글의 "시안: A | 이름 | 한 줄 | 파일" 줄을 읽어 고르기를 띄운다(server/drafts.py 의 parse·after_run).
use super::{ask, Item, Old, Rec, PICK_TITLE};
use crate::prelude::*;
use crate::result::files::{look, relative, unwrap};
use crate::result::lines;
use crate::store::Finish;

/// 시안을 내는 일이 아닌가: 검토, 바로 답하는 말, 나눠 받은 미션.
pub fn never(j: &Row) -> bool {
    ["review", "quick", "mission", "project"].contains(&j.s("kind")) || j.b("parent")
}

/// 정말 있는 파일을 가리키는 줄만. 같은 글자는 처음 것만.
pub fn items(text: &str) -> Vec<Item> {
    let mut out: Vec<Item> = vec![];
    for line in lines::all(text, "시안") {
        let mut parts: Vec<&str> = line.split(['|', '｜']).map(str::trim).collect();
        let key = parts.remove(0).trim_matches(['*', '`', ' ']).to_uppercase();
        if key.len() != 1 || !key.as_bytes()[0].is_ascii_uppercase() || out.iter().any(|i| i.key == key) {
            continue;
        }
        // 파일 자리는 보통 맨 끝이지만 차례를 바꿔 적기도 한다
        let at = parts.iter().enumerate().rev().find_map(|(n, p)| Some((n, look(&unwrap(p)).filter(|f| f.kind != "file")?)));
        let Some((n, file)) = at else { continue };
        parts.remove(n);
        let said = |n: usize, max: usize| head(parts.get(n).copied().unwrap_or(""), max);
        let name = Some(said(0, 24)).filter(|s| !s.is_empty()).unwrap_or_else(|| format!("{key}안"));
        out.push(Item { name, desc: said(1, 80), path: relative(&file.path), key });
    }
    out
}

/// 시안이 둘 이상 나왔으면 적어 두고 결과 파일을 첫 시안으로. 고른 뒤라면 마무리한 결과를 적는다.
pub fn finishing(app: &A, j: &Row, fin: &mut Finish) {
    if never(j) {
        return;
    }
    let (s, id) = (&app.store, j.i("id"));
    let found = items(fin.text.as_deref().unwrap_or(""));
    let old = Rec::of(s, id);
    // 직접 쓰는 결과를 원했는데 이전 안내를 따라 시안 줄이 섞여도 선택을 강제하지 않는다.
    let direct = match &old {
        Some(r) if r.state == "again" => {
            let note = r.note.as_deref().unwrap_or("");
            super::want::direct(note)
        }
        _ => super::want::direct(if crate::work::renames(j) { j.s("followup") } else { super::want::request(j) }),
    };
    if direct || found.len() < 2 {
        return settle(s, id, old, fin, direct);
    }
    let old = old.unwrap_or_default();
    close(s, &old);
    let mut history = old.history;
    if !old.items.is_empty() {
        history.push(Old { round: old.round.max(1), items: old.items });
    }
    let from = history.len().saturating_sub(3);
    let first = found[0].path.clone();
    let mine = ask(s, id, found.len());
    s.note_quiet(id, &format!("시안 {}개를 만들었어요. 고르면 그 안으로 이어서 마무리해요.", found.len()));
    let rec = Rec {
        round: old.round + 1,
        items: found,
        state: "open".into(),
        at: now(),
        mine: Some(mine),
        history: history.split_off(from),
        path: first.clone(),
        ..Default::default()
    };
    rec.save(s, id);
    fin.path = Some(first);
}

/// 시안이 새로 나오지 않은 끝: 고른 안의 마무리이거나, 다시 만들지 못했거나, 시안 없는 일.
fn settle(s: &Store, id: i64, old: Option<Rec>, fin: &Finish, direct: bool) {
    match old {
        Some(mut rec) if rec.state == "picked" && rec.final_at.is_none() => {
            rec.final_at = Some(now());
            rec.last = fin.path.clone();
            rec.save(s, id);
        }
        Some(mut rec) if rec.state == "again" && direct && fin.path.is_some() => {
            rec.final_at = Some(now());
            rec.last = fin.path.clone();
            rec.state = "done".into();
            rec.save(s, id);
        }
        Some(rec) if rec.state == "again" => {
            super::undone(s, id);
            s.note_quiet(id, "새 시안을 만들지 못했어요. 앞 시안에서 고를 수 있어요.");
        }
        _ => {}
    }
}

/// 앞 판의 "시안 고르기" 줄을 끝난 것으로.
pub fn close(s: &Store, rec: &Rec) {
    if let Some(m) = rec.mine {
        s.set_mine(m, true);
    }
}

/// AI 가 안내와 달리 고르기를 또 적었으면 plop 이 붙인 것 하나만 남긴다.
pub fn finished(app: &A, j: &Row, _: &Finish) {
    let s = &app.store;
    let Some(keep) = Rec::of(s, j.i("id")).filter(|r| r.state == "open").and_then(|r| r.mine) else { return };
    let rows = s.q("SELECT id,title FROM mine WHERE job_id=? AND status='open' AND id!=? AND created>?", (j.i("id"), keep, now() - 900.0));
    let has = |t: &str, words: &[&str]| words.iter().any(|w| t.contains(w));
    for r in
        rows.iter().filter(|r| r.s("title") == PICK_TITLE || (has(r.s("title"), &["시안", "후보"]) && has(r.s("title"), &["고르", "골라", "선택", "정하"])))
    {
        s.x("UPDATE mine SET status='dropped', done_at=? WHERE id=?", (now(), r.i("id")));
    }
}
