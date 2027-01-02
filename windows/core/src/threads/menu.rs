//! 입력칸에서 골라 넣는 것(server/compose.py): @ 로 가리키기, / 로 저장한 부탁과 시작말. 찾기 창의 단축키 목록도 여기(server/addons.py).
use super::show::base_name;
use crate::prelude::*;

const SNIPPETS: &str = "snippets";
/// 세 번 되풀이한 부탁을 저장하자고 권한 기록
const SEEN: &str = "snippets:seen";
const SNIPPETS_MAX: usize = 40;
const SEEN_MAX: usize = 200;
const LIST_MAX: usize = 30;
/// / 를 눌렀을 때의 시작말: (이름, 보이는 글, 넣을 글)
const STARTS: [(&str, &str, &str); 4] = [
    ("schedule", "예약 만들기", "매일 아침 7시에 "),
    ("memo", "메모로 저장하기", "메모해 둬: "),
    ("remember", "기억해 두기", "기억해 둬: "),
    ("addon", "내 기능 만들기", "에이전트 만들어 줘: "),
];
/// plop 이 쓰는 단축키. 내 기능에는 줄 수 없다.
const CMD: &str = "123456789acfhklmnopqrstvwxz";
const CMD_MORE: [&str; 7] = ["comma", "period", "shift+f", "shift+k", "shift+n", "shift+z", "slash"];
const CTRL: &str = "acfknqsvwxz";

/// 띄어쓰기와 문장부호를 뺀 견줄 꼴.
pub(super) fn norm(t: &str) -> String {
    t.chars().filter(|c| !c.is_whitespace() && !".,!?~·…\"'“”‘’()[]".contains(*c)).collect::<String>().to_lowercase()
}

pub(super) fn snippets(s: &Store) -> Vec<Value> {
    s.get(SNIPPETS).as_array().into_iter().flatten().filter(|x| truthy(&x["text"])).cloned().collect()
}

pub(super) fn project_renamed(s: &Store, from: &str, to: &str) {
    let _one = s.lock();
    let mut all = snippets(s);
    let mine: Vec<&mut Value> = all.iter_mut().filter(|x| st(&x["project"]) == from).collect();
    if !mine.is_empty() {
        mine.into_iter().for_each(|x| x["project"] = json!(to));
        keep(s, all);
    }
}

pub(super) fn keep(s: &Store, all: Vec<Value>) {
    s.set(SNIPPETS, json!(all));
    s.changed();
}

/// 부탁 하나를 맨 앞에 저장한다. 같은 프로젝트에 같은 글이 있으면 바꾼다.
pub(super) fn add(s: &Store, text: &str, name: &str, project: &str) -> Result<Value, Bad> {
    let text = head(text.trim(), 2000);
    if text.is_empty() {
        return bad(400, "저장할 글이 없어요.");
    }
    let (name, project) = (head(&one_line(name), 30), head(&one_line(project), 80));
    let name = if name.is_empty() { head(text.lines().next().unwrap_or(""), 30) } else { name };
    let _one = s.lock();
    let mut all = snippets(s);
    // 같은 밀리초에 둘을 저장해도 번호가 겹치지 않게
    let last = all.iter().filter_map(|x| st(&x["id"]).get(1..)?.parse::<i64>().ok()).max().unwrap_or(0);
    let mut item = json!({"id": format!("s{}", ((now() * 1000.0) as i64).max(last + 1)), "text": text, "name": name, "at": now()});
    if !project.is_empty() {
        item["project"] = json!(project);
    }
    all.retain(|x| norm(st(&x["text"])) != norm(&text) || st(&x["project"]) != project);
    all.insert(0, item.clone());
    all.truncate(SNIPPETS_MAX);
    keep(s, all);
    Ok(item)
}

pub(super) fn remove(s: &Store, id: &str) -> bool {
    let _one = s.lock();
    let mut all = snippets(s);
    let n = all.len();
    all.retain(|x| x["id"] != id);
    let hit = all.len() < n;
    if hit {
        keep(s, all);
    }
    hit
}

fn matching(items: Vec<Value>, q: &str, keys: [&str; 2]) -> Value {
    let q = norm(q);
    let hit = |x: &Value| q.is_empty() || keys.iter().any(|k| norm(st(&x[*k])).contains(&q));
    json!({"items": items.into_iter().filter(hit).take(LIST_MAX).collect::<Vec<_>>()})
}

/// 저장한 부탁(이 프로젝트 것 먼저, 다른 프로젝트 것은 뺀다)과 시작말.
fn slash(s: &Store, q: &str, project: &str) -> Value {
    let all = snippets(s);
    let of = |p: &str| all.iter().filter(|x| st(&x["project"]) == p).collect::<Vec<_>>();
    let mut out: Vec<Value> = vec![];
    if !project.is_empty() {
        out.extend(of(project).iter().map(|x| json!({"kind": "snippet", "id": x["id"], "label": x["name"], "insert": x["text"], "project": project})));
    }
    out.extend(of("").iter().map(|x| json!({"kind": "snippet", "id": x["id"], "label": x["name"], "insert": x["text"]})));
    out.extend(STARTS.iter().map(|(id, label, insert)| json!({"kind": "start", "id": id, "label": label, "insert": insert})));
    matching(out, q, ["label", "insert"])
}

/// 프로젝트, 스레드, 메모, 결과 파일.
fn mention(s: &Store, q: &str) -> Value {
    let item = |kind: &str, id: &Value, label: String, sub: String| json!({"kind": kind, "id": id, "label": label, "sub": sub});
    let mut out: Vec<Value> = vec![];
    for p in s.q("SELECT name,about FROM projects WHERE state!='hidden' ORDER BY updated DESC LIMIT 40", []) {
        out.push(item("project", p.v("name"), p.s("name").into(), head(p.s("about"), 40)));
    }
    for t in s.q("SELECT id,title,project FROM threads WHERE state!='hidden' ORDER BY updated DESC LIMIT 40", []) {
        out.push(item("thread", t.v("id"), t.os("title").map_or_else(|| format!("줄 {}", t.i("id")), String::from), t.s("project").into()));
    }
    for m in s.try_q("SELECT id,title FROM memos WHERE archived=0 ORDER BY id DESC LIMIT 20", []).unwrap_or_default() {
        out.push(json!({"kind": "memo", "id": m.v("id"), "label": m.s("title")}));
    }
    let mut seen = std::collections::HashSet::new();
    for j in s.q("SELECT id,title,path FROM jobs WHERE IFNULL(path,'')!='' ORDER BY id DESC LIMIT 60", []) {
        let path = j.s("path").trim();
        if seen.insert(path.to_string()) && conf::work_dir().join(path).exists() {
            out.push(item("file", j.v("id"), base_name(path).into(), j.s("title").into()));
        }
    }
    matching(out, q, ["label", "sub"])
}

/// @ 로 가리킨 것을 지시문 끝에 붙일 글로. refs: [{kind, id}]
pub fn refs_text(s: &Store, refs: &Value) -> String {
    let lines: Vec<String> = refs.as_array().into_iter().flatten().take(8).filter_map(|r| ref_line(s, st(&r["kind"]), &r["id"])).collect();
    if lines.is_empty() {
        return String::new();
    }
    format!("\n\n[사용자가 @ 로 가리킨 것]\n{}", lines.join("\n"))
}

fn ref_line(s: &Store, kind: &str, id: &Value) -> Option<String> {
    let n = int(id);
    Some(match kind {
        "project" => {
            let p = s.one("SELECT name,about FROM projects WHERE name=?", [st(id)])?;
            let dir = crate::workfolders::kept(s, p.s("name")).map(|d| format!("\n  폴더: {d}")).unwrap_or_default();
            format!("- 프로젝트 {}: {}{dir}", p.s("name"), head(p.s("about"), 120))
        }
        "thread" => {
            let t = s.one("SELECT id,title FROM threads WHERE id=?", [n])?;
            let last = "SELECT j.summary FROM thread_items i JOIN jobs j ON j.id=i.ref WHERE i.kind='job' AND i.thread=? AND j.status='done' ORDER BY j.id DESC LIMIT 1";
            let last = s.one(last, [n]).map(|j| head(&format!(" (최근 결과: {})", j.s("summary")), 160)).unwrap_or_default();
            format!("- 줄 #{n} {}{last}", t.s("title"))
        }
        "memo" => {
            let m = s.try_q("SELECT title,summary FROM memos WHERE id=?", [n]).ok()?.into_iter().next()?;
            format!("- 메모: {} {}", m.s("title"), head(m.s("summary"), 160))
        }
        "file" => {
            let j = s.one("SELECT id,title,path FROM jobs WHERE id=? AND IFNULL(path,'')!=''", [n])?;
            format!("- 파일(일 #{n} {}): {}", j.s("title"), j.s("path").lines().next().unwrap_or(""))
        }
        _ => return None,
    })
}

fn r_add(app: &A, rq: &Rq) -> Res {
    let d = rq.json()?;
    let item = add(&app.store, st(&d["text"]), st(&d["name"]), st(&d["project"]))?;
    Ok(json!({"ok": true, "item": item}).into())
}

fn r_delete(app: &A, rq: &Rq) -> Res {
    if !remove(&app.store, rq.s(0)) {
        return bad(404, "그런 부탁이 없어요.");
    }
    ok()
}

/// 같은 부탁(띄어쓰기와 문장부호는 보지 않는다)을 세 번째 하면 저장하자고 한 번 권한다. 받은 말마다 부른다.
pub fn often(s: &Store, text: &str) -> Option<Value> {
    let (text, k) = (text.trim(), norm(text));
    if !(8..=300).contains(&k.chars().count()) || text.contains("\n- ") || snippets(s).iter().any(|x| norm(st(&x["text"])) == k) {
        return None;
    }
    let mut seen = s.get(SEEN).as_object().cloned().unwrap_or_default();
    let n = seen.get(&k).map(|x| int(&x[0])).unwrap_or(0) + 1;
    seen.insert(k, json!([n, now(), text]));
    if seen.len() > SEEN_MAX {
        let oldest = seen.iter().min_by(|a, b| num(&a.1[1]).total_cmp(&num(&b.1[1]))).map(|(k, _)| k.clone());
        oldest.map(|k| seen.remove(&k));
    }
    s.set(SEEN, json!(seen));
    (n == 3).then(|| json!({"text": text, "say": "자주 하는 부탁이에요. 저장해 두면 / 에서 바로 골라요."}))
}

/// 저장하자는 권유를 사양하면 다시 권하지 않는다.
fn r_decline(app: &A, rq: &Rq) -> Res {
    let (s, k) = (&app.store, norm(st(&rq.json()?["text"])));
    let mut seen = s.get(SEEN);
    if let Some(n) = seen.get_mut(&k).and_then(|x| x.get_mut(0)) {
        *n = json!(-999);
        s.set(SEEN, seen);
    }
    ok()
}

/// plop 이 쓰는 단축키.
pub fn reserved() -> Vec<String> {
    let keys = |mods: &str, of: &str| of.chars().map(|c| format!("{mods}+{c}")).collect::<Vec<_>>();
    let mut all = keys("cmd", CMD);
    all.extend(CMD_MORE.iter().map(|k| format!("cmd+{k}")));
    all.extend(keys("ctrl", CTRL));
    all.sort();
    all
}

/// 찾기 창에 더할 명령과 단축키. 내 기능이 적어 둔 것이다.
fn r_palette(app: &A, _: &Rq) -> Res {
    let (items, keys) = crate::addons::palette(&app.store);
    Ok(json!({"items": items, "keys": keys, "reserved": reserved()}).into())
}

pub fn routes(r: &mut Router) {
    r.get("/palette", r_palette);
    r.get("/slash", |app, rq| Ok(slash(&app.store, rq.q("q").unwrap_or(""), rq.q("project").unwrap_or("").trim()).into()));
    r.get("/mention", |app, rq| Ok(mention(&app.store, rq.q("q").unwrap_or("")).into()));
    r.get("/snippets", |app, _| Ok(json!({"items": snippets(&app.store)}).into()));
    r.post("/snippets", r_add);
    r.post("/snippets/decline", r_decline);
    r.post("/snippets/{s}/delete", r_delete);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::memory_store;

    #[test]
    fn a_saved_request_of_another_project_is_not_shown() {
        let s = memory_store();
        s.set(SNIPPETS, json!([{"id": "a", "text": "요약해 줘", "name": "요약"}, {"id": "b", "text": "숙소", "name": "숙소", "project": "여행"}]));
        let labels = |v: Value| v["items"].as_array().unwrap().iter().map(|x| st(&x["label"]).to_string()).collect::<Vec<_>>();
        assert_eq!(labels(slash(&s, "", ""))[0], "요약");
        assert_eq!(labels(slash(&s, "", "여행"))[..2], ["숙소", "요약"]);
        assert_eq!(labels(slash(&s, "예 약", "")), ["예약 만들기"]);
    }

    #[test]
    fn what_i_point_at_goes_along() {
        let s = memory_store();
        let t = crate::threads::open(&s, None, "표지 만들기");
        assert_eq!(mention(&s, "표지")["items"][0]["id"], t);
        assert_eq!(
            refs_text(&s, &json!([{"kind": "thread", "id": t}, {"kind": "file", "id": 9}])),
            format!("\n\n[사용자가 @ 로 가리킨 것]\n- 줄 #{t} 표지 만들기")
        );
        assert_eq!(refs_text(&s, &json!([])), "");
    }
}
