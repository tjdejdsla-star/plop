//! 확인 카드는 같은 일이면 10분에 한 번만 울리고, 답이 없으면 한 번만 더 울린다(server/channels/apns.py 의 warn_closing). 끄기는 설정 notify.ask_once.
//!
//! 울린 기록은 kv 에 적는다. 다시 켜도 셈이 이어지고, 옛 plop 의 기록도 그대로 읽는다: {"rang": {열쇠: 울린 때}, "again": [다시 울림을 마친 카드]}
use crate::prelude::*;
use std::collections::{BTreeMap, HashSet};

const KV: &str = "push.ask";
/// 같은 일의 카드는 이만큼에 한 번 울리고, 이만큼 답이 없으면 다시 울린다.
const REPEAT: f64 = 600.0;
/// 닫히기 이만큼 앞서도 다시 울린다.
const CLOSING: f64 = 300.0;

/// 같은 일을 묶는 열쇠: 스레드, 없으면 일 번호. 둘 다 없는 카드는 묶지 않는다.
pub fn key(thread: Option<i64>, job: Option<i64>) -> Option<String> {
    thread.map(|t| format!("t:{t}")).or(job.map(|j| format!("j:{j}")))
}

fn kept(s: &Store, at: f64) -> Value {
    let was = s.get(KV);
    if was.is_object() {
        return was;
    }
    // 이 셈이 처음이다. 오래 기다린 카드는 앞서 이미 울렸다
    let old: Vec<i64> = s.q("SELECT id FROM asks WHERE status='pending' AND created<=?", [at - REPEAT]).iter().map(|r| r.i("id")).collect();
    let first = json!({"rang": {}, "again": old});
    s.set(KV, first.clone());
    first
}

pub fn rang_lately(s: &Store, key: &str, at: f64) -> bool {
    kept(s, at)["rang"][key].as_f64().is_some_and(|t| (0.0..REPEAT).contains(&(at - t)))
}

/// 열쇠가 방금 울렸다. again 은 이것으로 다시 울림을 마친 카드들.
pub fn mark(s: &Store, key: Option<&str>, again: &[i64], at: f64) {
    let _one = s.lock();
    let mut all = kept(s, at);
    if let Some(rang) = all["rang"].as_object_mut() {
        rang.retain(|_, t| (0.0..REPEAT).contains(&(at - num(t))));
        rang.extend(key.map(|k| (k.to_string(), json!(at))));
    }
    let live: HashSet<i64> = s.q("SELECT id FROM asks WHERE status='pending'", []).iter().map(|r| r.i("id")).collect();
    let done: Vec<i64> = all["again"].as_array().into_iter().flatten().map(int).chain(again.iter().copied()).filter(|id| live.contains(id)).collect();
    all["again"] = json!(done);
    s.set(KV, all);
}

/// 답을 기다리는 카드 하나.
pub struct Card {
    pub id: i64,
    pub key: Option<String>,
    pub created: f64,
    pub expires: Option<f64>,
}

/// 이번에 다시 알릴 것.
#[derive(Debug, PartialEq)]
pub struct Again {
    pub id: i64,
    pub closing: bool,
    /// 소리 없이 앞 알림만 바꿔 쓴다
    pub hush: bool,
    /// 이것으로 다시 울림을 마치는 카드들
    pub ends: Vec<i64>,
}

/// 기다리는 카드(새 것 먼저)에서 다시 알릴 것을 고른다. 같은 일의 카드는 합쳐서 한 번 울리고, 그 뒤 곧 닫힌다는 말은 소리 없이 한다.
pub fn due(s: &Store, cards: Vec<Card>, warned: &HashSet<i64>, at: f64) -> Vec<Again> {
    let (mut groups, mut out) = (BTreeMap::<String, Vec<Card>>::new(), vec![]);
    let soon = |c: &Card| c.expires.is_some_and(|e| at < e && e <= at + CLOSING);
    let unsaid = |c: &Card| soon(c) && !warned.contains(&c.id);
    for c in cards {
        match &c.key {
            Some(k) => groups.entry(k.clone()).or_default().push(c),
            None if unsaid(&c) => out.push(Again { id: c.id, closing: true, hush: false, ends: vec![] }),
            None => {}
        }
    }
    let done: HashSet<i64> = kept(s, at)["again"].as_array().into_iter().flatten().map(int).collect();
    for (key, group) in groups {
        let closing = group.iter().find(|c| unsaid(c)).or(group.iter().find(|c| soon(c)));
        let waited = group.iter().any(|c| !done.contains(&c.id) && (soon(c) || at - c.created >= REPEAT));
        if waited && !rang_lately(s, &key, at) {
            let ends = group.iter().map(|c| c.id).collect();
            out.push(Again { id: closing.unwrap_or(&group[0]).id, closing: closing.is_some(), hush: false, ends });
        } else if let Some(c) = closing.filter(|c| unsaid(c)) {
            out.push(Again { id: c.id, closing: true, hush: true, ends: vec![] });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Plop;

    fn card(id: i64, key: Option<&str>, created: f64, expires: Option<f64>) -> Card {
        Card { id, key: key.map(String::from), created, expires }
    }

    fn ask(s: &Store) -> i64 {
        s.add_ask(crate::store::NewAsk { kind: "명령".into(), title: "물음".into(), ..Default::default() })
    }

    #[test]
    fn the_same_work_rings_once_in_ten_minutes_and_once_more_without_an_answer() {
        let p = Plop::new();
        let (s, none) = (p.store(), HashSet::new());
        let (a, b, t) = (ask(s), ask(s), now());
        mark(s, Some("t:3"), &[], t);
        assert!(rang_lately(s, "t:3", t + 599.0) && !rang_lately(s, "t:3", t + 601.0) && !rang_lately(s, "j:9", t));
        let cards = |at: f64| vec![card(b, Some("t:3"), at, None), card(a, Some("t:3"), at, None)];
        assert_eq!(due(s, cards(t), &none, t + 300.0), []);
        // 새 카드로 한 번 울리고, 같은 일의 카드는 함께 마친다
        assert_eq!(due(s, cards(t), &none, t + 601.0), [Again { id: b, closing: false, hush: false, ends: vec![b, a] }]);
        mark(s, Some("t:3"), &[b, a], t + 601.0);
        assert_eq!(due(s, cards(t), &none, t + 5000.0), []);
        // 답한 카드는 기록에서 빠진다
        assert!(s.decide(a, true, None));
        mark(s, None, &[], t + 5000.0);
        assert_eq!(s.get(KV), json!({"rang": {}, "again": [b]}));
    }

    #[test]
    fn a_card_about_to_close_is_told_once_and_quietly_after_it_rang_again() {
        let p = Plop::new();
        let s = p.store();
        let (id, t, none) = (ask(s), now(), HashSet::new());
        let one = |key| vec![card(id, key, t, Some(t + 200.0))];
        assert_eq!(due(s, one(Some("j:1")), &none, t), [Again { id, closing: true, hush: false, ends: vec![id] }]);
        mark(s, Some("j:1"), &[id], t);
        assert_eq!(due(s, one(Some("j:1")), &none, t), [Again { id, closing: true, hush: true, ends: vec![] }]);
        assert_eq!(due(s, one(Some("j:1")), &HashSet::from([id]), t), []);
        // 어느 일에도 딸리지 않은 카드는 닫히기 앞에만 울린다
        assert_eq!(due(s, one(None), &none, t), [Again { id, closing: true, hush: false, ends: vec![] }]);
        assert_eq!(due(s, one(None), &HashSet::from([id]), t), []);
    }

    #[test]
    fn cards_older_than_this_record_do_not_ring_again() {
        let p = Plop::new();
        let s = p.store();
        let (id, late) = (ask(s), now() + 1200.0);
        assert_eq!(due(s, vec![card(id, Some("j:1"), now(), None)], &HashSet::new(), late), []);
        assert_eq!(key(Some(3), Some(9)).as_deref(), Some("t:3"));
        assert_eq!((key(None, Some(9)).as_deref(), key(None, None)), (Some("j:9"), None));
    }
}
