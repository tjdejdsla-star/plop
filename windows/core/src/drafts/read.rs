//! 일이 끝나면 마지막 글의 "시안: A | 이름 | 한 줄 | 파일" 줄을 읽어 고르기를 띄운다(server/drafts.py 의 parse·after_run).
use super::{ask, want, Item, Old, Rec, PICK_TITLE};
use crate::prelude::*;
use crate::result::files::{look, relative, unwrap};
use crate::result::lines;
use crate::store::Finish;

/// 스레드에서 다시 열 수 있게 남기는 앞 판의 수.
const KEEP: usize = 8;

/// 시안을 내는 일이 아닌가: 검토, 바로 답하는 말, 나눠 받은 미션.
pub fn never(j: &Row) -> bool {
    ["review", "quick", "mission", "project"].contains(&j.s("kind")) || j.b("parent")
}

/// 같은 주제에서 같은 글자나 같은 파일이 반복돼도 한 번만 쓴다.
/// 주제마다 A부터 다시 적은 경우 다른 주제의 시안을 버리지 않고 남는 글자를 쓴다.
pub fn items(text: &str) -> Vec<Item> {
    let mut out: Vec<Item> = vec![];
    for line in lines::all(text, "시안") {
        let mut parts: Vec<&str> = line.split(['|', '｜']).map(str::trim).collect();
        let key = parts.remove(0).trim_matches(['*', '`', ' ']).to_uppercase();
        if key.len() != 1 || !key.as_bytes()[0].is_ascii_uppercase() {
            continue;
        }
        // 파일 자리는 보통 맨 끝이지만 차례를 바꿔 적기도 한다
        let at = parts.iter().enumerate().rev().find_map(|(n, p)| Some((n, look(&unwrap(p)).filter(|f| f.kind != "file")?)));
        let Some((n, file)) = at else { continue };
        parts.remove(n);
        let group = parts
            .iter()
            .position(|p| p.split_once(['=', '＝']).is_some_and(|(k, _)| k.trim() == "주제"))
            .and_then(|n| parts.remove(n).split_once(['=', '＝']))
            .map(|(_, v)| head(v.trim(), 40))
            .unwrap_or_default();
        let path = relative(&file.path);
        if out.iter().any(|i| i.path == path || i.group == group && i.key == key) {
            continue;
        }
        let said = |n: usize, max: usize| head(parts.get(n).copied().unwrap_or(""), max);
        let name = Some(said(0, 24)).filter(|s| !s.is_empty()).unwrap_or_else(|| format!("{key}안"));
        out.push(Item { name, desc: said(1, 80), path, key, group });
    }
    let reserved: Vec<String> = out.iter().map(|i| i.key.clone()).collect();
    let mut free = ('A'..='Z').map(String::from).filter(|k| !reserved.contains(k));
    let mut used = std::collections::HashSet::new();
    out.retain_mut(|i| {
        if !used.insert(i.key.clone()) {
            let Some(key) = free.next() else { return false };
            i.rekey(key);
        }
        true
    });
    out
}

/// 별도 결과가 없을 때만 첫 시안을 대표로 쓴다.
pub fn finishing(app: &A, j: &Row, fin: &mut Finish) {
    if never(j) {
        return;
    }
    let (s, id) = (&app.store, j.i("id"));
    let mut found = items(fin.text.as_deref().unwrap_or(""));
    let listed = !found.is_empty();
    let old = Rec::of(s, id);
    let said = crate::work::renames(j).then(|| j.s("followup"));
    let going_on = old.as_ref().filter(|r| r.goes_on(said));
    // 직접 쓰는 결과를 원했는데 이전 안내를 따라 시안 줄이 섞여도 선택을 강제하지 않는다.
    // 고르던 시안을 두고 한 말은 다르게 읽는다: '하나만 더'는 하나로 끝내라는 말이 아니다.
    let direct = match going_on {
        Some(r) => r.state == "again" && want::narrows(r.note.as_deref().unwrap_or("")),
        None => want::direct(said.unwrap_or_else(|| want::request(j))),
    };
    // 앞 시안이 답에 섞여도 새로 만든 것만 띄운다. 끝낸 일에서 앞 시안만 도로 적은 것은 다시 고르겠다는 말이라 그대로 둔다.
    if let Some(r) = &old {
        let new = r.only_new(id, found.clone());
        if new.len() > 1 || going_on.is_some_and(|r| r.told || !new.is_empty()) {
            found = new;
        }
    }
    if direct || found.len() < if going_on.is_some() { 1 } else { 2 } {
        return settle(s, id, old, fin, direct, listed);
    }
    record(s, id, old.unwrap_or_default(), found, fin);
}

/// 새 시안으로 고르기를 띄운다. 앞 판은 내 차례에서 내리고 기록에 남긴다.
fn record(s: &Store, id: i64, old: Rec, found: Vec<Item>, fin: &mut Finish) {
    close(s, &old);
    let main = fin.path.as_ref().filter(|p| !p.is_empty() && !found.iter().chain(old.all()).any(|i| &i.path == *p)).unwrap_or(&found[0].path).clone();
    let (items, choices, notes) = old.with_topics(found);
    let mut history = old.history;
    if !old.items.is_empty() {
        history.push(Old { round: old.round.max(1), path: old.path, items: old.items });
    }
    let from = history.len().saturating_sub(KEEP);
    let (state, history) = ("open".into(), history.split_off(from));
    let mut rec = Rec { round: old.round + 1, items, choices, notes, state, at: now(), history, path: main.clone(), ..Default::default() };
    rec.mine = Some(ask(s, id, &rec));
    let message = if rec.groups().len() > 1 {
        "주제마다 시안을 하나씩 골라 주세요. 모두 고르면 이어서 마무리해요.".to_string()
    } else if rec.items.len() == 1 {
        "새 시안을 만들었어요. 고르면 그 안으로 이어서 마무리해요.".to_string()
    } else {
        format!("시안 {}개를 만들었어요. 고르면 그 안으로 이어서 마무리해요.", rec.items.len())
    };
    s.note_quiet(id, &message);
    rec.save(s, id);
    super::kept::keep(id, &rec);
    fin.path = Some(main);
}

/// 시안이 새로 나오지 않은 끝: 고른 안의 마무리이거나, 다시 만들지 못했거나, 시안 없는 일.
fn settle(s: &Store, id: i64, old: Option<Rec>, fin: &mut Finish, direct: bool, listed: bool) {
    match old {
        Some(mut rec) if rec.state == "picked" && rec.final_at.is_none() => {
            rec.final_at = Some(now());
            rec.last = fin.path.clone();
            rec.save(s, id);
        }
        Some(mut rec) if rec.state == "again" && (direct && fin.path.is_some() || super::revise::settled(&rec, fin.text.as_deref().unwrap_or(""), listed)) => {
            rec.final_at = Some(now());
            rec.last = fin.path.clone();
            rec.state = "done".into();
            rec.save(s, id);
        }
        Some(mut rec) if rec.state == "again" => {
            // 앞 시안을 도로 고르게 하니, 말로만 답했거나 다른 파일을 낸 차례에도 앞 시안이 함께 보이게 한다
            match fin.path.as_ref().filter(|p| !p.is_empty()) {
                None => fin.path = Some(rec.path.clone()),
                Some(p) if rec.matches(p) => {}
                Some(p) => {
                    rec.path = p.clone();
                    rec.save(s, id);
                }
            }
            super::undone(s, id);
            if !rec.told {
                s.note_quiet(id, "새 시안을 만들지 못했어요. 앞 시안에서 고를 수 있어요.");
            }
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
