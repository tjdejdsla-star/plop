//! 고르지 않고 말로 고치거나 더 내 달라고 한 시안. 앞 시안은 그 말을 받은 때부터 내 차례에서 내리고, 파일과 기록은 스레드에 그대로 둔다.
use super::{read, want, Item, Rec};
use crate::prelude::*;
use crate::result::lines;
use crate::talk::ATT_MARK;
use crate::turn::close::{self, Closed};
use crate::work;

/// 이 일의 시안을 두고 새로 시킨 말을 받았다. j 는 다시 줄에 서기 앞의 일이다.
pub fn told(s: &Store, j: &Row, text: &str) {
    if work::is_auto(text) {
        return; // plop 이 스스로 잇는 말은 시안을 바꿔 달라는 말이 아니다
    }
    let id = j.i("id");
    let Some(mut rec) = Rec::of(s, id).filter(|r| ["open", "again"].contains(&r.state.as_str())) else { return };
    let said = head(text.split(ATT_MARK).next().unwrap_or("").trim(), 2000);
    if rec.state == "open" {
        rec.skipped = Closed::read(s).has(&card(id), j.f("finished").max(rec.at));
        if !rec.skipped {
            read::close(s, &rec);
        }
        rec.note = Some(said);
    } else {
        rec.note = Some(rec.note.map_or(said.clone(), |was| format!("{was}\n{said}")));
    }
    rec.state = "again".into();
    rec.told = true;
    rec.save(s, id);
    s.changed();
}

/// 고쳐 달라는 말을 새 일이 이어받았다. 앞 일의 시안은 넘어간 것으로 둔다('다시 고르기'로 되돌릴 수 있다).
pub fn passed(s: &Store, job: i64) {
    let Some(mut rec) = Rec::of(s, job).filter(|r| r.final_at.is_none()) else { return };
    if rec.state == "open" {
        close::set(s, &card(job), true);
        super::closed(s, job, true);
    } else {
        rec.skipped = true; // 고치거나 마무리하던 것을 그만둬도 되살아나지 않게
        rec.save(s, job);
    }
}

/// 새 시안 없이 끝났지만 앞 시안을 다시 고르게 하지 않아도 되나: 하나로 좁혀 결과 파일을 냈거나, 이미 넘어간 시안이다.
/// listed 는 답에 앞 시안을 도로 적었다는 뜻이다. 시안은 그대로라는 말이라 다시 고르게 한다.
pub(super) fn settled(rec: &Rec, text: &str, listed: bool) -> bool {
    let file = lines::raw(text, "파일").pop().is_some_and(|p| !["", "없음"].contains(&p.trim().trim_end_matches('.')));
    rec.told && (rec.skipped || file && !listed)
}

/// 주제 이름은 띄어쓰기만 다르면 같은 주제다.
fn same(a: &str, b: &str) -> bool {
    a.replace(' ', "") == b.replace(' ', "")
}

impl Rec {
    /// 앞 시안을 두고 고치거나 더 내는 차례인가. 고르기가 끝난 일에 시안을 하나 더 달라는 말도 그렇다.
    pub(super) fn goes_on(&self, said: Option<&str>) -> bool {
        self.state == "again" || said.is_some_and(|t| !t.trim_start().starts_with('[') && t.contains("시안") && want::one_more(t))
    }

    /// 답에 적힌 시안 가운데 새로 만든 것만. 앞 글자를 다시 쓴 것은 안 쓴 글자로, 주제를 빠뜨린 것은 지금 고르던 주제로 맞춘다.
    pub(super) fn only_new(&self, job: i64, found: Vec<Item>) -> Vec<Item> {
        let groups = self.groups();
        let mut new: Vec<Item> = found.into_iter().filter(|i| self.fresh(job, &i.path)).collect();
        let mut used: Vec<String> = self.all().chain(&new).map(|i| i.key.clone()).collect();
        for i in &mut new {
            if self.all().any(|was| was.key == i.key) {
                if let Some(key) = ('A'..='Z').map(String::from).find(|k| !used.contains(k)) {
                    used.push(key.clone());
                    i.rekey(key);
                }
            }
            if groups.len() > 1 {
                let now = groups.get(self.choices.len()).filter(|_| i.group.is_empty());
                if let Some(g) = now.or_else(|| groups.iter().find(|g| same(g, &i.group))) {
                    i.group = g.to_string();
                }
            }
        }
        new
    }

    /// 새 판의 (시안, 고른 것, 덧붙인 말). 주제마다 고르던 시안이면 말하지 않은 주제는 앞 시안과 이미 고른 것을 잇는다.
    pub(super) fn with_topics(&self, new: Vec<Item>) -> (Vec<Item>, Vec<String>, Vec<String>) {
        let groups = self.groups();
        if !self.told || groups.len() < 2 {
            return (new, vec![], vec![]);
        }
        let (mut items, mut rest, mut choices, mut notes) = (vec![], vec![], vec![], vec![]);
        for (n, g) in groups.iter().enumerate().filter(|(_, g)| !new.iter().any(|i| i.group == **g)) {
            let old = self.items.iter().filter(|i| i.group == *g).cloned();
            let Some(key) = self.choices.get(n) else {
                rest.extend(old);
                continue;
            };
            items.extend(old);
            choices.push(key.clone());
            notes.push(self.notes.get(n).cloned().unwrap_or_default());
        }
        items.extend(new);
        items.extend(rest);
        (items, choices, notes)
    }
}

fn card(job: i64) -> String {
    format!("job:{job}")
}
