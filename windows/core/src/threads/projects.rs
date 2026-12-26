//! 프로젝트: 이름과 대상, 찾기, 만들기, 이름 바꾸기, 합치기, 카드(server/dispatch.py, projectname.py).
//!
//! 같은 대상은 한 프로젝트다. 이름 끝의 "하는 일의 종류"는 떼고 견준다("여행 고치기" = "여행").
use super::card::cards;
use super::carry;
use super::text::key;
use crate::permissions;
use crate::prelude::*;
use crate::{conf, workfolders};

const NAME_MAX: usize = 32;
const RENAME_MAX: usize = 40;
const ABOUT_MAX: usize = 298;
const BODY_MAX: usize = 1600;
const KIND_WORDS: [&str; 10] = ["고치기", "고침", "수정", "작업", "개발", "디자인", "개선", "손보기", "다듬기", "프로젝트"];

pub fn clean(name: &str) -> String {
    let one = one_line(name);
    head(one.trim_matches([' ', '[', ']', '「', '」', '"', '\'']), NAME_MAX)
}

/// 이름에서 하는 일의 종류를 뗀 대상. 떼고 나서 두 글자가 안 되면 그대로.
pub fn target(name: &str) -> String {
    let name = clean(name);
    let mut words: Vec<&str> = name.split(' ').collect();
    while words.len() > 1 && words.last().is_some_and(|w| KIND_WORDS.contains(w)) {
        words.pop();
    }
    if let [w] = words[..] {
        let stem = KIND_WORDS.iter().filter_map(|k| w.strip_suffix(k)).find(|s| s.chars().count() >= 2);
        return stem.unwrap_or(w).to_string();
    }
    words.join(" ")
}

pub fn same_target(a: &str, b: &str) -> bool {
    key(&target(a)) == key(&target(b))
}

/// 적힌 이름 그대로(빈칸과 대소문자만 다르게 적은 것까지) 있는 프로젝트.
pub fn exact(s: &Store, name: &str) -> Option<Row> {
    let k = key(name);
    s.q("SELECT * FROM projects", []).into_iter().find(|r| !k.is_empty() && key(r.s("name")) == k)
}

/// 이름으로 찾는다. 같은 이름 → 같은 대상 → 다듬기 전 이름 차례.
pub fn find(s: &Store, name: &str) -> Option<Row> {
    if name.trim().is_empty() {
        return None;
    }
    let rows = s.q("SELECT * FROM projects ORDER BY updated DESC", []);
    let (k, t) = (key(name), key(&target(name)));
    if let Some(r) = rows.iter().find(|r| key(r.s("name")) == k) {
        return Some(r.clone());
    }
    let best = |col: &str| {
        let alike = rows.iter().filter(|r| r.b(col) && key(&target(r.s(col))) == t);
        alike.min_by_key(|r| (r.s("state") != "on", key(r.s(col)) != t)).cloned()
    };
    best("name").or_else(|| best("raw_name"))
}

/// 프로젝트를 쓴다: 있으면 마지막으로 쓴 때를 고치고, 없으면 대상 이름으로 만든다. 쓸 이름을 준다.
/// state 는 "on"(프로젝트) 또는 "maybe"(한 번 나온 후보).
pub fn touch(s: &Store, name: &str, state: &str, about: &str) -> String {
    let about = head(&one_line(about), ABOUT_MAX);
    if let Some(p) = find(s, name) {
        let name = p.s("name");
        s.x("UPDATE projects SET updated=?, state=CASE WHEN ?='on' THEN 'on' ELSE state END WHERE name=?", (now(), state, name));
        if !about.is_empty() && !p.b("about") {
            s.x("UPDATE projects SET about=?, raw_about=? WHERE name=?", (&about, &about, name));
        }
        return name.into();
    }
    let name = target(name);
    insert(s, &name, &about, "", state);
    name
}

fn insert(s: &Store, name: &str, about: &str, body: &str, state: &str) {
    let some = |t: &str| Some(t.to_string()).filter(|t| !t.is_empty());
    s.x(
        "INSERT INTO projects(name,about,state,created,updated,raw_name,raw_about,body) VALUES(?,?,?,?,?,?,?,?)",
        (name, some(about), state, now(), now(), name, some(about), some(body)),
    );
}

/// 사람이 새로 만든다.
fn add(s: &Store, d: &Map<String, Value>) -> Result<Value, Bad> {
    let text = |k: &str| d.get(k).map(st).unwrap_or("").trim().to_string();
    let name = target(&text("name"));
    if name.is_empty() {
        return bad(400, "프로젝트 이름이 비어 있어요.");
    }
    let about = head(&one_line(&if text("about").is_empty() { text("desc") } else { text("about") }), ABOUT_MAX);
    let state = if text("state") == "maybe" { "maybe" } else { "on" };
    let _g = s.lock();
    if s.n("SELECT COUNT(*) FROM projects WHERE name=?", [&name]) > 0 {
        return bad(400, format!("이미 같은 이름의 프로젝트가 있어요: {name}"));
    }
    insert(s, &name, &about, &head(&text("body"), BODY_MAX), state);
    // 같은 이름으로 지운 프로젝트에 정해 두었던 권한을 새 프로젝트가 물려받지 않게
    permissions::project_gone(&name).map_err(|e| Bad::new(500, e))?;
    s.changed();
    Ok(json!({"name": name, "about": about, "state": state, "raw_name": name, "raw_about": about, "refinement": null}))
}

/// 목적을 아직 모르는 프로젝트는 최근 일 제목으로 갈래를 보여 준다.
pub fn auto_about(s: &Store, name: &str) -> String {
    let rows = s.q("SELECT title FROM jobs WHERE topic=? AND IFNULL(kind,'') IN ('','project','quick') AND parent IS NULL ORDER BY id DESC LIMIT 4", [name]);
    let titles: Vec<String> = rows.iter().filter(|r| r.b("title")).map(|r| head(r.s("title"), 24)).collect();
    if titles.is_empty() {
        String::new()
    } else {
        format!("최근: {}", titles.join(", "))
    }
}

/// 일과 끝낸 일의 이름표(topic)를 그 스레드의 프로젝트와 맞춘다. 서랍과 묶음이 이 이름표를 본다.
pub fn sync_topics(s: &Store, thread: Option<i64>) {
    let only = thread.map(|t| format!(" AND t.id={t}")).unwrap_or_default();
    for (table, id) in [("jobs", "id"), ("done", "job_id")] {
        let from = format!("FROM thread_items i JOIN threads t ON t.id=i.thread WHERE i.kind='job' AND i.ref={table}.{id} AND t.state!='hidden'{only}");
        s.x(
            &format!(
                "UPDATE {table} SET topic=(SELECT t.project {from} LIMIT 1) WHERE EXISTS (SELECT 1 {from} AND IFNULL({table}.topic,'')!=IFNULL(t.project,''))"
            ),
            [],
        );
    }
}

/// 이름을 바꾼다. 같은 이름이 있으면 한 프로젝트로 합쳐진다.
fn rename(app: &A, from: &str, to: &str) -> Result<Value, Bad> {
    let s = &app.store;
    let (from, to) = (head(&one_line(from), RENAME_MAX), head(&one_line(to), RENAME_MAX));
    if from.is_empty() || to.is_empty() {
        return bad(400, "이름이 비어 있어요.");
    }
    if from == to {
        return Ok(json!({"ok": true, "from": from, "to": to, "jobs": 0, "done": 0}));
    }
    let one = s.lock();
    let jobs = s.x("UPDATE jobs SET topic=? WHERE topic=?", (&to, &from));
    let done = s.x("UPDATE done SET topic=? WHERE topic=?", (&to, &from));
    let there = |name: &String| s.n("SELECT COUNT(*) FROM projects WHERE name=?", [name]) > 0;
    let joined = there(&to);
    if joined && there(&from) {
        s.x("DELETE FROM projects WHERE name=?", [&from]);
    } else {
        s.x("UPDATE projects SET name=? WHERE name=?", (&to, &from));
    }
    s.x("UPDATE threads SET project=? WHERE project=?", (&to, &from));
    s.x("UPDATE threads SET cand=? WHERE cand=?", (&to, &from));
    workfolders::renamed(s, &from, &to);
    drop(one);
    carry::names(app, &from, &to, joined);
    s.changed();
    Ok(json!({"ok": true, "from": from, "to": to, "jobs": jobs, "done": done}))
}

/// 켤 때 한 번: 같은 대상인데 이름이 달라 갈라진 프로젝트를 하나로 모은다. 모은 것의 (앞 이름, 새 이름).
pub fn merge_similar(s: &Store) -> Vec<(String, String)> {
    let mut out = vec![];
    let _g = s.lock();
    let mut rows = s.q("SELECT p.*, (SELECT COUNT(*) FROM jobs j WHERE j.topic=p.name) AS n FROM projects p", []);
    rows.sort_by_key(|r| {
        let t = key(&target(r.s("name")));
        (t.clone(), key(r.s("name")) != t, r.s("state") != "on", -r.i("n"))
    });
    for pair in rows.chunk_by(|a, b| same_target(a.s("name"), b.s("name"))) {
        let to = pair[0].s("name");
        for r in &pair[1..] {
            let from = r.s("name");
            for sql in [
                "UPDATE jobs SET topic=?1 WHERE topic=?2",
                "UPDATE done SET topic=?1 WHERE topic=?2",
                "UPDATE threads SET project=?1 WHERE project=?2",
                "UPDATE threads SET cand=NULL, project=?1 WHERE cand=?2",
                "UPDATE projects SET state='on', about=COALESCE(about,(SELECT about FROM projects WHERE name=?2)) WHERE name=?1",
            ] {
                s.x(sql, (to, from));
            }
            s.x("DELETE FROM projects WHERE name=?", [from]);
            workfolders::renamed(s, from, to);
            note!("같은 프로젝트를 하나로 모았어요: {from} → {to}");
            out.push((from.to_string(), to.to_string()));
        }
    }
    out
}

/// 서랍의 프로젝트 카드: 프로젝트마다 최근 스레드 다섯.
fn r_cards(app: &A, _: &Rq) -> Res {
    let s = &app.store;
    let projects = s.q("SELECT * FROM projects ORDER BY IFNULL(pinned,0) DESC, updated DESC LIMIT 40", []);
    let groups: Vec<Vec<Row>> = projects.iter().map(|p| recent(s, p)).collect();
    let mut made = cards(s, &groups.concat()).into_iter();
    let conf = conf::get();
    let out: Vec<Value> = projects
        .iter()
        .zip(&groups)
        .map(|(p, g)| {
            let name = p.s("name");
            let about = p.os("about").map(String::from).unwrap_or_else(|| auto_about(s, name));
            let mut d = json!({"name": name, "about": about, "state": p.s("state"), "updated": p.v("updated")});
            if p.b("pinned") {
                d["pinned"] = json!(true);
            }
            if let Some(symbol) = own_symbol(&conf["project_symbols"], name) {
                d["symbol"] = json!(symbol);
            }
            d["threads"] = made.by_ref().take(g.len()).collect();
            d
        })
        .collect();
    Ok(json!({"projects": out}).into())
}

/// 설정 파일에 내가 적어 둔 낱말이 이름에 있으면 그 그림. `"project_symbols": {"pencil.line": ["낱말"]}`
fn own_symbol<'a>(own: &'a Value, name: &str) -> Option<&'a str> {
    let name = name.to_lowercase();
    let has = |words: &Value| words.as_array().is_some_and(|w| w.iter().any(|w| !st(w).is_empty() && name.contains(&st(w).to_lowercase())));
    own.as_object()?.iter().find(|(_, words)| has(words)).map(|(symbol, _)| symbol.as_str())
}

/// 고정한 것, 하고 있는 것, 최근 것 차례로 다섯.
fn recent(s: &Store, p: &Row) -> Vec<Row> {
    let col = if p.s("state") == "maybe" { "cand" } else { "project" };
    s.q(
        &format!(
            "SELECT * FROM threads WHERE {col}=? AND state!='hidden' AND archived_at IS NULL ORDER BY IFNULL(pinned,0) DESC, \
             EXISTS(SELECT 1 FROM thread_items i JOIN jobs j ON i.kind='job' AND j.id=i.ref WHERE i.thread=threads.id AND j.status IN ('running','planning','queued')) DESC, \
             updated DESC LIMIT 5"
        ),
        [p.s("name")],
    )
}

fn r_add(app: &A, rq: &Rq) -> Res {
    let project = add(&app.store, &rq.body()?)?;
    Ok(json!({"ok": true, "project": project}).into())
}

fn r_rename(app: &A, rq: &Rq) -> Res {
    let d = rq.json()?;
    Ok(rename(app, st(&d["from"]), st(&d["to"]))?.into())
}

fn r_pin(app: &A, rq: &Rq) -> Res {
    let d = rq.json()?;
    let (name, on) = (one_line(st(&d["name"])), d["on"] != false);
    if app.store.x("UPDATE projects SET pinned=? WHERE name=?", (on.then(now), &name)) == 0 {
        return bad(404, "그런 프로젝트가 없어요.");
    }
    super::touched(app);
    Ok(json!({"ok": true, "name": name, "pinned": on}).into())
}

pub fn routes(r: &mut Router) {
    r.get("/projects/cards", r_cards);
    r.post("/projects", r_add);
    r.post("/projects/rename", r_rename);
    r.post("/projects/pin", r_pin);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory;
    use crate::store::memory_store;
    use crate::testing::Plop;

    #[test]
    fn the_kind_of_work_is_not_part_of_the_name() {
        assert_eq!(
            (target("여행 고치기"), target("여행고치기"), target("[여행]"), target("고치기")),
            ("여행".into(), "여행".into(), "여행".into(), "고치기".into())
        );
    }

    #[test]
    fn a_word_of_my_own_picks_the_symbol() {
        let own = json!({"leaf": ["", "텃밭 일지"], "globe": ["Trip"]});
        assert_eq!((own_symbol(&own, "봄 텃밭 일지"), own_symbol(&own, "fall trip"), own_symbol(&own, "주문")), (Some("leaf"), Some("globe"), None));
        assert_eq!(own_symbol(&Value::Null, "봄 텃밭 일지"), None);
    }

    #[test]
    fn same_target_is_one_project() {
        let s = memory_store();
        assert_eq!(touch(&s, "여행 고치기", "on", ""), "여행");
        assert_eq!(touch(&s, "여행 디자인", "on", "제주 사흘"), "여행");
        assert_eq!(find(&s, "여 행").unwrap().s("about"), "제주 사흘");
        assert_eq!(s.n("SELECT COUNT(*) FROM projects", []), 1);
    }

    #[test]
    fn renaming_onto_another_project_joins_them() {
        let plop = Plop::new();
        let s = plop.store();
        for n in ["여행", "제주"] {
            touch(s, n, "on", "");
            s.x("INSERT INTO threads(project,title,updated) VALUES(?,?,1)", (n, n));
        }
        rename(&plop.app, "제주", "여행").unwrap();
        assert_eq!(s.n("SELECT COUNT(*) FROM threads WHERE project='여행'", []), 2);
        assert_eq!(s.n("SELECT COUNT(*) FROM projects", []), 1);
        assert_eq!(rename(&plop.app, "", "가").unwrap_err().msg, "이름이 비어 있어요.");
    }

    /// 이름을 바꾸는 부탁까지 해 보는 자리.
    fn named(levels: Value) -> Plop {
        crate::temp::data("renamed");
        conf::save(json!({"perm_level": "basic", "perm_projects": levels})).unwrap();
        Plop::new()
    }

    impl Plop {
        fn rename(&self, from: &str, to: &str) {
            self.call("POST", "/projects/rename", json!({"from": from, "to": to})).unwrap();
        }

        /// 프로젝트를 만들고 기억 한 장에 한 줄 적어 둔다.
        fn project(&self, name: &str, fact: &str) {
            touch(self.store(), name, "on", "");
            assert!(crate::memory::bring(&self.app, fact, Some(name)));
        }
    }

    #[test]
    fn what_was_kept_by_name_follows_a_renamed_project() {
        let plop = named(json!({"봄 여행": "manual"}));
        let s = plop.store();
        plop.project("봄 여행", "숙소는 바닷가로 잡는다");
        conf::save(json!({"notify": {"mute": {"projects": ["봄 여행", "가게"], "threads": []}}})).unwrap();
        plop.call("POST", "/extend/mcp/pick", json!({"scope": "project:봄 여행", "name": "notes", "use": false})).unwrap();
        super::super::menu::add(s, "표 새로 정리해 줘", "", "봄 여행").unwrap();
        crate::schedule::row::table(s);
        crate::signals::tables(s);
        s.x("INSERT INTO sched(text,project) VALUES('날씨 보기','봄 여행')", []);
        s.x("INSERT INTO signals(source,key,project) VALUES('hook','a','봄 여행')", []);

        plop.rename("봄 여행", "가족 여행");
        let now = conf::get();
        assert_eq!(now["perm_projects"], json!({"가족 여행": "manual"}));
        assert_eq!(now["notify"]["mute"]["projects"], json!(["가게", "가족 여행"]));
        assert_eq!(now["job_kit"]["mcp_pick"], json!({"project:가족 여행": {"use": [], "skip": ["notes"]}}));
        assert_eq!(super::super::menu::snippets(s)[0]["project"], "가족 여행");
        for table in ["sched", "signals"] {
            assert_eq!(s.n(&format!("SELECT COUNT(*) FROM {table} WHERE project='가족 여행'"), []), 1, "{table}");
        }
        assert!(memory::project_text(s, "가족 여행").contains("바닷가") && memory::project_text(s, "봄 여행").is_empty());
    }

    #[test]
    fn joining_never_widens_what_a_project_may_do() {
        let plop = named(json!({"봄 가게": "super", "가게": "read", "꽃집": "auto"}));
        plop.project("봄 가게", "글자는 먹색으로 한다");
        plop.project("가게", "사진은 정사각형으로 한다");
        plop.project("꽃집", "배송은 금요일에 한다");
        plop.project("빵집", "문은 여덟 시에 연다");
        plop.rename("봄 가게", "가게");
        plop.rename("꽃집", "빵집");
        assert_eq!(conf::get()["perm_projects"], json!({"가게": "read", "빵집": "basic"}), "정해 두지 않은 쪽은 기본 단계로 본다");
        let both = memory::project_text(plop.store(), "가게");
        assert!(both.contains("먹색") && both.contains("정사각형"), "{both}");
    }

    #[test]
    fn a_change_of_letter_case_keeps_the_sheet() {
        let plop = named(json!({}));
        plop.project("shop", "배송은 금요일에 한다");
        plop.rename("shop", "SHOP");
        assert!(memory::project_text(plop.store(), "SHOP").contains("금요일"));
    }

    #[test]
    fn split_projects_join_when_plop_starts() {
        let s = memory_store();
        for n in ["가게", "가게 고치기"] {
            insert(&s, n, "", "", "on");
            s.x("INSERT INTO threads(project,title,updated) VALUES(?,?,1)", (n, n));
        }
        merge_similar(&s);
        assert_eq!(s.n("SELECT COUNT(*) FROM threads WHERE project='가게'", []), 2);
    }
}
