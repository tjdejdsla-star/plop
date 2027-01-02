//! 그만두거나 다른 말을 했을 때: 떠 있던 카드를 거두고, 허락하고 아직 안 한 것은 도로 적어 둔다.
use super::settle::pending;
use super::{alone, clear, go_key, going, granted, has, leaves, ok_key, Rec};
use crate::agents::left;
use crate::prelude::*;
use crate::ship;
use crate::site::{self, rec::owner};

/// 끝난 일에 이어서 시킨다. 사람이 새로 한 말이면 떠 있던 카드는 낡은 것이라 거둔다. 저장소의 자물쇠를 쥐기 앞에 부른다.
pub fn heard(s: &Store, j: &Row, text: &str) {
    let (root, text) = (owner(j), text.trim_start());
    if text.is_empty() || granted(text) || ship::granted(text) || !has(s, root) {
        return;
    }
    unsay(s, root, false);
    withdraw(s, root, "이어서 말씀하신 것을 먼저 해요");
    // 맡긴 하위 일의 결과를 돌려받은 것은 사람의 말이 아니라, 이미 답한 예약을 다시 여쭙지 않는다
    if text.starts_with(left::BACK) {
        return;
    }
    let _one = alone();
    let mut rec = Rec::load(s, root);
    if !rec.booked.is_empty() {
        rec.booked.clear();
        rec.save(s, root);
    }
}

/// 적어 둔 동작을 카드와 함께 거둔다. 아직 필요하면 AI 가 다시 시도한다.
fn withdraw(s: &Store, root: i64, note: &str) {
    let _one = alone();
    let Some(a) = pending(s, root) else { return };
    let rec = Rec::load(s, root);
    s.close_last(a.i("id"), "expired", note);
    let withdrawn = rec
        .items
        .iter()
        .map(|x| x.title.clone())
        .chain(rec.holds.iter().map(|h| h.q.clone()))
        .chain(rec.books.iter().map(|b| format!("예약: {}", b.text)))
        .collect();
    let was = rec.sites.iter().map(|x| (x.branch.clone(), x.tip.clone())).collect();
    let back = Rec { seq: 0, items: rec.items, holds: rec.holds, ship: rec.ship, chose: rec.chose, own: rec.own, books: rec.books, was, ..Rec::default() };
    Rec { seq: rec.seq, back: Some(Box::new(back)), withdrawn, ..Rec::default() }.save(s, root);
}

/// 이어 시킨 것을 그만두거나 다른 말을 했다: 허락하고 아직 안 한 것과, back 이면 거뒀던 것을 도로 적어 둔다.
/// 허락은 없어지고, 끝난 뒤 새 카드로 다시 여쭌다.
pub fn unsay(s: &Store, root: i64, back: bool) {
    let _one = alone();
    let (go, left) = (going(s, root), leaves(s, root));
    let mut rec = Rec::load(s, root);
    let old = if back { rec.back.take() } else { None };
    if go.is_none() && left.is_empty() && old.is_none() {
        return;
    }
    let (go, old) = (go.unwrap_or_default(), old.map(|b| *b).unwrap_or_default());
    rec.withdrawn.clear();
    for x in left.into_values().map(|l| l.x).chain(go.items).chain(old.items) {
        if !rec.items.iter().any(|y| y.fp == x.fp) {
            rec.items.push(x);
        }
    }
    for x in go.holds.into_iter().chain(old.holds) {
        if !rec.holds.iter().any(|y| y.q == x.q) {
            rec.holds.push(x);
        }
    }
    for x in old.books {
        if !rec.books.iter().any(|y| y.same(&x)) {
            rec.books.push(x);
        }
    }
    for x in old.chose {
        if !rec.chose.iter().any(|y| y.q == x.q) {
            rec.chose.push(x);
        }
    }
    for x in old.own {
        if !rec.own.contains(&x) {
            rec.own.push(x);
        }
    }
    rec.ship = rec.ship.or(go.ship).or(old.ship);
    rec.was = old.was;
    s.del(&go_key(root));
    s.del(&ok_key(root));
    rec.save(s, root);
}

/// 그만두거나 지운 일: 카드와 적어 둔 것을 모두 거둔다. 고친 가지는 남아 결과 카드에서 원본에 넣을 수 있다.
pub fn forget(app: &A, j: &Row, note: &str) {
    let (s, root) = (&app.store, j.i("id"));
    if j.b("parent") {
        return;
    }
    let _one = alone();
    s.del(&super::install::used_key(root));
    if !has(s, root) {
        return;
    }
    if let Some(a) = pending(s, root) {
        s.close_last(a.i("id"), "expired", note);
    }
    clear(s, root);
    site::recode(app, root, site::LEFT_OUT, |_| true);
}

/// 지시문에 붙일, 앞서 거둔 동작.
pub fn withdrawn(s: &Store, j: &Row) -> String {
    const MOST: usize = 12;
    let gone = Rec::load(s, owner(j)).withdrawn;
    if gone.is_empty() {
        return String::new();
    }
    let gone = gone.into_iter().take(MOST).collect::<Vec<_>>().join(", ");
    format!("\n\n[거둔 동작] 앞서 적어 두었던 이 동작들은 사용자가 고칠 곳을 말해서 거뒀다: {gone}. 고친 뒤에도 필요하면 같은 방법으로 한 번 다시 시도해 둔다(하지 않고 다시 적어 둔다).")
}
