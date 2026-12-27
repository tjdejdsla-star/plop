//! 찾아온 것을 두는 자리(server/suggest.py _load·_save·act·apply_now). kv 하나에 Mac 판과 같은 꼴로 둔다.
use crate::prelude::*;
use crate::{memo, talk};

const KEY: &str = "suggest";
/// 새로 찾은 것은 일주일 지나면 목록에서 내린다
pub const FRESH: f64 = 7.0 * 86400.0;
/// 버린 것은 메모와 같이 30일 동안 되살릴 수 있다
pub const BIN: f64 = 30.0 * 86400.0;
/// 두는 수. 넘치면 관심 없다고 한 것과 오래된 것부터 지운다
const MOST: usize = 150;
/// 다시 내놓지 않을 주소 수
const SEEN: usize = 400;
/// '새로' 칸에 보이는 수
pub const NEW: usize = 8;
/// 이만큼 지나도 알아보는 중이면 끊긴 것으로 본다
pub const STALE: f64 = 15.0 * 60.0;

/// {items, seen(내놓은 주소), more·less(더·덜 찾을 주제마다 센 수), next_id}
pub struct Shelf(pub Value);

pub fn status(i: &Value) -> &str {
    st(&i["status"])
}

/// 버린 때
pub fn thrown(i: &Value) -> f64 {
    num(if truthy(&i["hid_at"]) { &i["hid_at"] } else { &i["at"] })
}

impl Shelf {
    pub fn read(s: &Store) -> Shelf {
        let mut d = s.get(KEY);
        for (k, empty) in [("items", json!([])), ("seen", json!([])), ("more", json!({})), ("less", json!({})), ("next_id", json!(1))] {
            if d[k].is_null() {
                d[k] = empty;
            }
        }
        Shelf(d)
    }

    /// 읽고 고쳐 적기를 한 번에.
    pub fn change<T>(s: &Store, f: impl FnOnce(&mut Shelf) -> T) -> T {
        let _one = s.lock();
        let mut shelf = Shelf::read(s);
        let out = f(&mut shelf);
        shelf.trim();
        s.set(KEY, shelf.0);
        s.changed();
        out
    }

    fn trim(&mut self) {
        let mut items = std::mem::take(&mut self.0["items"]).as_array().cloned().unwrap_or_default();
        for i in items.iter_mut().filter(|i| status(i) == "new" && now() - num(&i["at"]) > FRESH) {
            i["status"] = json!("old");
        }
        items.retain(|i| status(i) != "hidden" || now() - thrown(i) <= BIN);
        let rank = |i: &Value| ["hidden", "old", "new", "kept"].iter().position(|s| *s == status(i)).unwrap_or(1);
        let by_age = |a: &Value, b: &Value| num(&a["at"]).total_cmp(&num(&b["at"]));
        items.sort_by(|a, b| rank(a).cmp(&rank(b)).then(by_age(a, b)));
        items.drain(..items.len().saturating_sub(MOST));
        items.sort_by(by_age);
        self.0["items"] = json!(items);
        if let Some(seen) = self.0["seen"].as_array_mut() {
            seen.drain(..seen.len().saturating_sub(SEEN));
        }
    }

    pub fn items(&self) -> &[Value] {
        self.0["items"].as_array().map_or(&[], Vec::as_slice)
    }

    pub fn item(&mut self, id: i64) -> Option<&mut Value> {
        self.0["items"].as_array_mut()?.iter_mut().find(|i| int(&i["id"]) == id)
    }

    fn of(&self, want: &str, by: &str) -> Vec<&Value> {
        let mut out: Vec<&Value> = self.items().iter().filter(|i| status(i) == want).collect();
        let at = |i: &Value| if truthy(&i[by]) { num(&i[by]) } else { num(&i["at"]) };
        out.sort_by(|a, b| at(b).total_cmp(&at(a)));
        out
    }

    /// 새로 찾은 것. 안 본 것이 먼저.
    pub fn fresh(&self) -> Vec<&Value> {
        let mut out = self.of("new", "at");
        out.retain(|i| now() - num(&i["at"]) <= FRESH);
        out.sort_by_key(|i| truthy(&i["seen"]));
        out
    }

    pub fn kept(&self) -> Vec<&Value> {
        self.of("kept", "kept_at")
    }

    pub fn hidden(&self) -> Vec<&Value> {
        self.of("hidden", "hid_at")
    }

    /// 새로 찾은 것을 둔다 → 붙인 번호.
    pub fn put(&mut self, found: Vec<Value>, by: &str) -> Vec<i64> {
        let mut new = vec![];
        for mut i in found {
            let id = int(&self.0["next_id"]).max(1);
            for (k, v) in [("id", json!(id)), ("at", json!(now())), ("status", json!("new")), ("by", json!(by))] {
                i[k] = v;
            }
            self.0["next_id"] = json!(id + 1);
            for (list, v) in [("seen", i["key"].clone()), ("items", i)] {
                if let Some(l) = self.0[list].as_array_mut() {
                    l.push(v);
                }
            }
            new.push(id);
        }
        new
    }

    /// 그 주제를 더(more) 또는 덜(less) 찾을 것으로 세거나 물린다.
    fn count(&mut self, side: &str, topic: &str, by: i64) {
        let Some(all) = self.0[side].as_object_mut().filter(|_| !topic.is_empty()) else { return };
        let n = all.get(topic).map_or(0, int) + by;
        if n > 0 {
            all.insert(topic.into(), json!(n));
        } else {
            all.shift_remove(topic);
        }
    }
}

/// 화면에 줄 모양.
pub fn public(s: &Store, i: &Value) -> Value {
    let mut out = json!({"seen": truthy(&i["seen"]), "at": i["at"], "day": day(num(&i["at"]))});
    for k in ["id", "title", "why", "url", "source", "kind", "topic", "status", "by"] {
        out[k] = i[k].clone();
    }
    if truthy(&i["apply"]) {
        out["apply"] = i["apply"].clone();
    }
    let more = &i["more_res"];
    if more.is_object() {
        let cut = more["state"] == "busy" && now() - num(&more["at"]) > STALE;
        out["more"] =
            if cut { json!({"state": "failed", "fail": "답이 오지 않았어요. 다시 눌러 주세요.", "at": more["at"]}) } else { more.clone() };
    }
    if truthy(&i["applied"]["line"]) {
        out["applied"] = i["applied"].clone();
        let (state, told) = progress(s, &i["applied"]["jobs"]);
        out["applied"]["state"] = json!(state);
        if !told.is_empty() {
            out["applied"]["summary"] = json!(told);
        }
    }
    out
}

/// 맡긴 일이 지금 어떤지와, 끝났으면 결과 한 줄.
fn progress(s: &Store, ids: &Value) -> (&'static str, String) {
    let ids: Vec<i64> = ids.as_array().into_iter().flatten().map(int).collect();
    let jobs: Vec<Row> = ids.iter().filter_map(|j| s.job(*j)).collect();
    match () {
        _ if ids.is_empty() => ("sent", String::new()),
        _ if jobs.is_empty() => ("gone", String::new()),
        _ if jobs.iter().any(|j| j.s("status") == "failed") => ("failed", String::new()),
        _ if jobs.iter().all(|j| j.s("status") == "done") => {
            ("done", jobs.iter().map(|j| head(&one_line(j.s("summary")), 140)).find(|t| !t.is_empty()).unwrap_or_default())
        }
        _ => ("running", String::new()),
    }
}

// ---------------------------------------------------------------- 손짓
/// 하나에 손짓한다 → (바뀐 것, 할 말). 없으면 None.
pub fn act(s: &Store, id: i64, what: &str) -> Option<(Value, &'static str)> {
    let (item, say) = Shelf::change(s, |shelf| {
        let i = shelf.item(id)?;
        let topic = st(&i["topic"]).to_string();
        let back = if now() - num(&i["at"]) <= FRESH { "new" } else { "old" };
        let say = match what {
            "open" => {
                i["seen"] = json!(true);
                ""
            }
            "keep" => {
                keep(i);
                shelf.count("more", &topic, 1);
                shelf.0["less"].as_object_mut().map(|all| all.shift_remove(&topic));
                "메모에 저장했어요. 비슷한 것을 더 찾을게요."
            }
            "unkeep" => {
                i["status"] = json!(back);
                shelf.count("more", &topic, -1);
                "저장한 것에서 뺐어요."
            }
            "hide" => {
                i["status"] = json!("hidden");
                i["hid_at"] = json!(now());
                shelf.count("less", &topic, 1);
                "이런 것은 덜 찾을게요."
            }
            "unhide" if status(i) != "hidden" => "관심 없음으로 넘긴 자료가 아니에요.",
            "unhide" => {
                // 오래된 것은 목록에서 내려가 있으니, 되돌린 것이 보이게 새것으로 친다
                i["status"] = json!("new");
                if back == "old" {
                    i["at"] = json!(now());
                }
                shelf.count("less", &topic, -1);
                "관심 없음을 되돌렸어요."
            }
            _ => "나중에 다시 볼게요.",
        };
        Some((shelf.item(id)?.clone(), say))
    })?;
    match what {
        "keep" => drop(memo::adopt(s, &item)),
        "unkeep" => memo::put_back(s, st(&item["url"])),
        _ => {}
    }
    Some((public(s, &item), say))
}

/// 버린다. 저장한 것이었는지 적어 두었다가 되살릴 때 그 자리로 돌린다.
pub fn throw(s: &Store, id: i64) -> Option<Value> {
    Shelf::change(s, |shelf| {
        let i = shelf.item(id)?;
        let (topic, was) = (st(&i["topic"]).to_string(), i["status"].clone());
        if was != "hidden" {
            i["was"] = was.clone();
            i["status"] = json!("hidden");
            i["hid_at"] = json!(now());
            // 담았던 것을 버리는 것은 그 주제가 싫다는 뜻이 아니다
            let (side, by) = if was == "kept" { ("more", -1) } else { ("less", 1) };
            shelf.count(side, &topic, by);
        }
        shelf.item(id).cloned()
    })
}

/// 버린 것을 있던 자리로 되돌린다 → (자료, 저장한 것이었나).
pub fn rescue(s: &Store, id: i64) -> Option<(Value, bool)> {
    Shelf::change(s, |shelf| {
        let i = shelf.item(id).filter(|i| status(i) == "hidden")?;
        let (topic, kept) = (st(&i["topic"]).to_string(), i["was"] == "kept");
        i["status"] = json!(if kept { "kept" } else { "new" });
        if !kept && now() - num(&i["at"]) > FRESH {
            i["at"] = json!(now()); // 오래된 것은 목록에서 내려가 있으니, 되돌린 것이 보이게 새것으로 친다
        }
        let (side, by) = if kept { ("more", 1) } else { ("less", -1) };
        shelf.count(side, &topic, by);
        shelf.item(id).cloned().map(|i| (i, kept))
    })
}

/// 담은 것으로 바꾼다.
pub fn keep(i: &mut Value) {
    for (k, v) in [("status", json!("kept")), ("kept_at", json!(now())), ("seen", json!(true))] {
        i[k] = v;
    }
}

/// 이 자료로 할 일 한 줄을 일로 맡긴다. line 을 비우면 AI 가 적어 둔 한 줄. note 는 덧붙인 의견.
pub fn apply(app: &A, id: i64, line: &str, note: &str) -> Result<(Value, &'static str), Bad> {
    let s = &app.store;
    let mut item = Shelf::read(s).item(id).cloned().ok_or(Bad::new(404, super::GONE))?;
    let line = head(&one_line(if line.trim().is_empty() { st(&item["apply"]) } else { line }), 400);
    if line.chars().count() < 2 {
        return bad(400, "무엇을 할지 적어 주세요.");
    }
    if talk::nobody(app) {
        return bad(409, "일을 맡을 AI 가 아직 없어요. 설정의 AI 연결에서 이어 주세요.");
    }
    let note = head(&one_line(note), 300);
    let said = if note.is_empty() { String::new() } else { format!(" ({} 의견: {note})", conf::owner_name()) };
    let facts = [
        ("링크", st(&item["url"])),
        ("핵심 내용", st(&item["sum"])),
        ("보고 싶은 것", if line == one_line(st(&item["apply"])) { st(&item["gets"]) } else { "" }),
    ];
    let facts: Vec<String> = facts.iter().filter(|(_, v)| !v.is_empty()).map(|(k, v)| format!("{k}: {v}")).collect();
    let text = format!("{line}{said}\n[참고 메모 · {}]\n{}", head(st(&item["title"]), 60), facts.join("\n"));
    let mut applied = json!({"line": line, "jobs": talk::hand_in(app, &text, "hub", json!({})), "at": now()});
    if !note.is_empty() {
        applied["note"] = json!(note);
    }
    Shelf::change(s, |shelf| {
        if let Some(i) = shelf.item(id) {
            if status(i) == "new" {
                keep(i);
            }
            i["applied"] = applied;
            item = i.clone();
        }
    });
    Ok((public(s, &item), "맡겼어요. 진행은 프로젝트에서, 결과는 이 자료 아래에도 보여 줄게요."))
}
