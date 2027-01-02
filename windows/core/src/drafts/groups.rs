//! 주제마다 한 번씩 고르되 마지막 선택까지 같은 일과 같은 내 차례를 유지한다.
use super::{Item, Rec};
use crate::prelude::*;

impl Rec {
    pub(super) fn groups(&self) -> Vec<&str> {
        let mut groups = vec![];
        for it in &self.items {
            if !groups.contains(&it.group.as_str()) {
                groups.push(it.group.as_str());
            }
        }
        groups
    }

    pub(super) fn current(&self) -> Vec<Item> {
        let groups = self.groups();
        let group = groups.get(self.choices.len()).unwrap_or(&groups[0]);
        self.items.iter().filter(|i| i.group == *group).cloned().collect()
    }

    pub(super) fn selection(&self) -> String {
        self.choices.iter().filter_map(|k| self.item(k)).map(|i| format!("{} · {}", i.group, i.name)).collect::<Vec<_>>().join(", ")
    }

    pub(super) fn choose(&mut self, it: &Item, note: &str) -> Result<bool, Bad> {
        let groups = self.groups();
        if groups.len() == 1 {
            return Ok(true);
        }
        let count = groups.len();
        if groups.get(self.choices.len()) != Some(&it.group.as_str()) {
            return bad(409, "시안이 바뀌었어요. 새 시안을 확인해 주세요.");
        }
        self.choices.push(it.key.clone());
        self.notes.push(note.to_string());
        Ok(self.choices.len() == count)
    }

    pub(super) fn instructions(&self, id: i64) -> String {
        let mut text = format!("[시안 고름]\n주제마다 고른 시안과 덧붙인 말을 모두 반영한다. 다른 시안은 그대로 보존한다.\n최종 결과는 {}/플롭-{id}-최종-짧은이름에 알맞은 확장자로 새로 저장한다. 새 시안 줄은 적지 않는다.", conf::drafts());
        for (n, key) in self.choices.iter().enumerate() {
            if let Some(it) = self.item(key) {
                text.push_str(&format!("\n{} · {}안 「{}」 · {}", it.group, key, it.name, it.path));
                if let Some(note) = self.notes.get(n).filter(|v| !v.is_empty()) {
                    text.push_str(&format!("\n덧붙인 말: {note}"));
                }
            }
        }
        text
    }
}

/// 넘어간 마지막 판만, 당시 열 수 있던 파일이 모두 남아 있을 때 다시 고른다.
/// 카드를 읽기만 할 때는 기록이나 내 차례를 바꾸지 않는다.
pub(super) fn resumable(s: &Store, j: &Row, rec: &Rec) -> Option<Rec> {
    let id = j.i("id");
    if j.s("status") != "done"
        || rec.state != "open"
        || rec.picked.is_some()
        || rec.final_at.is_some()
        || rec.last.is_some()
        || !rec.matches(j.s("path"))
        || !crate::turn::close::Closed::read(s).has(&format!("job:{id}"), j.f("finished").max(rec.at))
    {
        return None;
    }
    let mut ready = rec.clone();
    if rec.choices.is_empty() && rec.notes.is_empty() {
        if let Some(items) = catalog(id, rec) {
            ready.items = items;
        }
    }
    let groups = ready.groups();
    if groups.len() <= ready.choices.len() || ready.items.iter().any(|it| crate::result::files::look(&it.path).is_none()) {
        return None;
    }
    Some(ready)
}

/// 한 작업이 기능마다 별도 차례를 남긴 이전 형식용. 파일 경로나 주소는 받지 않는다.
/// 목록은 같은 작업·같은 차례에만 유효하며 이미 그 작업에서 열 수 있는 키만 참조한다.
pub(super) fn catalog(id: i64, rec: &Rec) -> Option<Vec<Item>> {
    use crate::result::files;
    use std::io::Read;

    if rec.history.is_empty() || rec.items.iter().any(|i| !i.group.is_empty()) {
        return None;
    }
    let root = conf::drafts_dir();
    let path = root.join(format!("플롭-{id}-시안묶음-{}.json", rec.round));
    let info = path.symlink_metadata().ok()?;
    if !info.is_file() || info.len() > 32768 {
        return None;
    }
    let file = files::look(&files::relative(&path))?;
    if file.path.parent()? != files::real(&root)? || file.path != files::real(&path)? {
        return None;
    }
    let limited = std::fs::File::open(&file.path).ok()?.take(32769);
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Entry {
        key: String,
        group: String,
        name: String,
        #[serde(default)]
        desc: String,
    }
    let entries: Vec<Entry> = serde_json::from_reader(limited).ok()?;
    if entries.len() > 26 {
        return None;
    }
    let mut items: Vec<Item> = vec![];
    for row in entries {
        let original = rec.all().find(|it| it.key == row.key)?;
        if items.iter().any(|it| it.key == row.key || it.path == original.path) || row.group.trim().is_empty() || row.name.trim().is_empty() {
            return None;
        }
        let checked = files::look(&original.path)?;
        if checked.path.metadata().ok()?.modified().ok()? > info.modified().ok()? {
            return None;
        }
        items.push(Item { group: head(row.group.trim(), 40), name: head(row.name.trim(), 24), desc: head(row.desc.trim(), 80), ..original.clone() });
    }
    rec.items.iter().all(|it| items.iter().any(|a| a.key == it.key)).then_some(items)
}
