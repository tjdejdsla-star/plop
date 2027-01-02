//! 새 일이 들어갈 스레드 정하기(server/dispatch.py on_item·move): 보낸 자리, 이어 하는 일, 같은 대상의 프로젝트, 처음 보는 이름, 새로 열기.
use super::page::Page;
use super::projects::{self, auto_about, clean, find, same_target, sync_topics, touch};
use super::text::{ask_text, key};
use super::{edit, flow, handed};
use crate::prelude::*;

/// 사람이 옮긴 것들: 나누는 AI 가 이 사람의 기준으로 삼는다. [{"text","from","to","at"}]
const MOVES: &str = "dispatch_moves";
const MOVES_MAX: usize = 40;

/// 일이 속할 곳. 처음 보는 이름은 후보(cand)로만 두고, 다른 때 다시 나오면 프로젝트가 된다.
#[derive(Default)]
struct Home {
    project: Option<String>,
    cand: Option<String>,
}

/// 새 일이 들어갈 스레드를 정해 붙이고, 그 번호를 준다.
///
/// here 는 보낸 자리(thread, room, project. 떠나온 스레드는 from)와 나누는 AI 의 답(line 이어 갈 스레드, line_title 제목, topic_about 프로젝트 설명)이다.
pub fn place(s: &Store, jid: i64, here: &Value) -> i64 {
    let Some(j) = s.job(jid) else { return 0 };
    let _g = s.lock();
    let from = here["thread"].as_i64();
    let said = ["project", "room"].iter().map(|k| clean(st(&here[*k]))).find(|n| !n.is_empty());
    let about = st(&here["topic_about"]);
    let next = line_no(&here["line"]).and_then(|i| open_thread(s, i)).or_else(|| from.and_then(|i| open_thread(s, i)));
    // 앞 일을 따라간 몫과 부탁한 자리에 남은 몫은 주제를 다르게 짐작해도 다시 옮기지 않는다.
    let waits = here["waits"] == true && next.is_some();
    let stays = (here["stays"] == true || here["left"] == true) && next.as_ref().is_some_and(|t| Some(t.i("id")) == from);
    let planned = if waits || stays { String::new() } else { clean(j.s("topic")) };
    // 나누는 AI 가 다른 대상으로 본 일은 그 스레드에 잇지 않는다
    let next = next.filter(|t| {
        let home = t.os("project").or(t.os("cand")).unwrap_or("");
        planned.is_empty() || home.is_empty() || same_target(&planned, home)
    });
    let mut home = match &said {
        Some(name) => Home { project: Some(touch(s, name, "on", about)), cand: None },
        None => home_of(s, &j, &planned, about, next.as_ref()),
    };
    if let Some(p) = next.as_ref().and_then(|t| t.os("project")) {
        home.project = Some(p.into()); // 이어 가는 일은 그 스레드의 프로젝트를 따른다
    }
    let title = Some(st(&here["line_title"]).trim()).filter(|t| !t.is_empty() && !["null", "none"].contains(&t.to_lowercase().as_str()));
    let thread = match &next {
        Some(t) => join(s, &j, t, &home, title),
        None => {
            let id = super::open(s, home.project.as_deref(), title.unwrap_or(j.s("title")));
            s.x("UPDATE threads SET cand=?, origin='job' WHERE id=?", (&home.cand, id));
            id
        }
    };
    super::attach(s, "job", jid, thread);
    if let Some(src) = here["from"].as_i64().or(from).filter(|f| *f != thread) {
        // 앞 일이 이미 끝났으면 기다린다고 하지 않는다
        say_moved(s, src, jid, thread, next.is_some(), waits && here["over"] != true);
    }
    s.x("UPDATE jobs SET topic=? WHERE id=?", (&home.project, jid));
    if let Some(p) = &home.project {
        touch(s, p, "on", about);
    }
    thread
}

/// "L12" 또는 12
fn line_no(v: &Value) -> Option<i64> {
    v.as_i64().or_else(|| v.as_str()?.trim().trim_start_matches(['L', 'l']).parse().ok())
}

fn open_thread(s: &Store, id: i64) -> Option<Row> {
    super::card::row(s, id).filter(|t| t.s("state") != "hidden")
}

fn home_of(s: &Store, j: &Row, name: &str, about: &str, next: Option<&Row>) -> Home {
    if name.is_empty() {
        return Home::default();
    }
    let project = |p: String| Home { project: Some(p), cand: None };
    match find(s, name) {
        Some(p) if p.s("state") == "on" => project(p.s("name").into()),
        Some(p) => {
            let again = "SELECT COUNT(*) FROM threads t JOIN thread_items i ON i.thread=t.id AND i.kind='job' JOIN jobs j ON j.id=i.ref \
                         WHERE t.cand=? AND IFNULL(j.entry_id,-1)!=?";
            // 한 말 안의 여러 일은 한 번으로 친다
            if s.n(again, (p.s("name"), j.oi("entry_id").unwrap_or(-2))) > 0 {
                return project(promote(s, p.s("name")));
            }
            Home { project: None, cand: Some(p.s("name").into()) }
        }
        None if next.is_some_and(|t| t.b("project")) => project(touch(s, name, "on", about)),
        None => Home { project: None, cand: Some(touch(s, name, "maybe", about)) },
    }
}

/// 후보가 프로젝트가 된다. 기다리던 스레드와 그 일도 함께 옮긴다.
fn promote(s: &Store, name: &str) -> String {
    s.x("UPDATE projects SET state='on', updated=? WHERE name=?", (now(), name));
    s.x("UPDATE threads SET project=cand, cand=NULL WHERE cand=?", [name]);
    sync_topics(s, None);
    name.into()
}

/// 있던 스레드에 잇는다.
fn join(s: &Store, j: &Row, t: &Row, home: &Home, title: Option<&str>) -> i64 {
    let id = t.i("id");
    if let Some(p) = home.project.as_ref().filter(|_| !t.b("project")) {
        s.x("UPDATE threads SET project=?, cand=NULL WHERE id=?", (p, id));
        sync_topics(s, Some(id));
    }
    // 이어받을 결과를 따로 정하지 않았으면 같은 스레드의 앞 결과를 바탕으로 한다(work 가 읽는다)
    let base =
        "SELECT j.id FROM thread_items i JOIN jobs j ON j.id=i.ref WHERE i.kind='job' AND i.thread=? AND j.id!=? AND j.status IN ('done','failed','canceled') \
                AND (IFNULL(j.summary,'')!='' OR IFNULL(j.path,'')!='') ORDER BY j.id DESC LIMIT 1";
    let carry = format!("carry:{}", j.i("id"));
    if let Some(b) = s.one(base, (id, j.i("id"))).filter(|_| s.get(&carry).is_null()) {
        s.set(&carry, json!({"job": b.i("id")}));
    }
    if let Some(title) = title {
        edit::set_title(s, id, title, false);
    }
    id
}

/// 보낸 자리와 다른 곳에서 처리하면 보낸 자리에 어디로 왜 갔는지 한 줄 남긴다. joined 는 하던 스레드에 이은 것, waits 는 거기서 앞 일을 기다리는 것.
fn say_moved(s: &Store, from: i64, jid: i64, to: i64, joined: bool, waits: bool) {
    let (Some(src), Some(dst)) = (super::card::row(s, from), super::card::row(s, to)) else { return };
    let home = |t: &Row| t.os("project").or(t.os("cand")).unwrap_or("").to_string();
    let there = home(&dst);
    let why = match joined {
        true => handed::NEXT,
        false if !there.is_empty() && !same_target(&there, &home(&src)) => handed::HOME,
        false => handed::APART,
    };
    let text = format!("{}.", handed::moved(if waits { handed::WAITS } else { why }, dst.s("title"), &there));
    let extra = json!({"relocated": {"job": jid, "thread": to, "project": dst.v("project"), "from": from, "why": why, "waits": waits}});
    let line = s.add_talk("hub", &text, true, extra);
    super::attach(s, "talk", line, from);
}

/// 사람이 다른 프로젝트로 옮긴다. 빈 이름이면 프로젝트에서 뺀다. 옮긴 프로젝트 이름을 준다.
pub fn move_to(s: &Store, t: &Row, project: &str) -> Option<String> {
    let _g = s.lock();
    let id = t.i("id");
    let to = Some(clean(project)).filter(|p| !p.is_empty()).map(|p| touch(s, &p, "on", ""));
    s.x("UPDATE threads SET project=?, cand=NULL, updated=? WHERE id=?", (&to, now(), id));
    sync_topics(s, Some(id));
    let first = s.one("SELECT j.raw FROM thread_items i JOIN jobs j ON j.id=i.ref WHERE i.thread=? AND i.kind='job' ORDER BY j.id LIMIT 1", [id]);
    let said = first.map(|r| ask_text(r.s("raw"))).filter(|x| !x.is_empty()).unwrap_or_else(|| t.s("title").into());
    let mut moves = s.get(MOVES).as_array().cloned().unwrap_or_default();
    moves.push(json!({"text": head(&one_line(&said), 80), "from": t.os("project").or(t.os("cand")), "to": to, "at": now()}));
    s.set(MOVES, json!(moves[moves.len().saturating_sub(MOVES_MAX)..]));
    to
}

// ---------------------------------------------------------------- 나누는 AI 에게 줄 것(plan.md)
/// {projects}: 프로젝트와 후보. 없으면 빈 글.
pub fn projects_text(s: &Store) -> String {
    let rows = s.q("SELECT name,about,state FROM projects WHERE updated>? OR state='on' ORDER BY updated DESC LIMIT 24", [now() - 60.0 * 86400.0]);
    let recent = s.q(
        "SELECT home,title FROM (SELECT COALESCE(project,cand) AS home, title, updated, ROW_NUMBER() OVER (PARTITION BY COALESCE(project,cand) ORDER BY updated DESC) AS n \
         FROM threads WHERE state!='hidden' AND COALESCE(project,cand) IS NOT NULL) WHERE n<=3 ORDER BY updated DESC",
        [],
    );
    let line = |p: &Row| {
        let name = p.s("name");
        let about = p.os("about").map(String::from).unwrap_or_else(|| auto_about(s, name));
        let titles: Vec<&str> = recent.iter().filter(|r| r.s("home") == name).map(|r| r.s("title")).collect();
        let titles = if titles.is_empty() { String::new() } else { format!(" / 최근 줄: {}", titles.join(", ")) };
        let about = if about.is_empty() { "목적 모름" } else { &about };
        format!("  - {name}{}: {about}{titles}", if p.s("state") == "maybe" { " (후보)" } else { "" })
    };
    rows.iter().map(line).collect::<Vec<_>>().join("\n")
}

/// {lines}: 이어 갈 수 있는 스레드. prefer 프로젝트의 것이 먼저.
pub fn lines_text(s: &Store, prefer: &str) -> String {
    let mut rows =
        s.q("SELECT * FROM threads WHERE state='open' AND archived_at IS NULL AND updated>? ORDER BY updated DESC LIMIT 14", [now() - 14.0 * 86400.0]);
    rows.sort_by_key(|t| prefer.is_empty() || key(t.s("project")) != key(prefer));
    let page = Page::read(s, &rows.iter().map(|t| t.i("id")).collect::<Vec<_>>());
    let home = |t: &Row| t.os("project").map(String::from).or_else(|| t.os("cand").map(|c| format!("{c} 후보"))).unwrap_or_else(|| "프로젝트 없음".into());
    rows.iter().map(|t| format!("  L{} [{}] {} · {}", t.i("id"), home(t), t.s("title"), flow::state(&page, t.i("id")))).collect::<Vec<_>>().join("\n")
}

/// {moves}: 사람이 옮긴 것(이 사람의 기준).
pub fn moves_text(s: &Store) -> String {
    let all = s.get(MOVES).as_array().cloned().unwrap_or_default();
    let line = |m: &Value| format!("  \"{}\" → {}", head(st(&m["text"]), 50), m["to"].as_str().unwrap_or("프로젝트 없음"));
    all[all.len().saturating_sub(8)..].iter().map(line).collect::<Vec<_>>().join("\n")
}

/// 바로잡는 말: 새 일(new)이 앞 일(old)을 이어받는다. 둘을 한 스레드에 두고 새 일의 프로젝트로 옮긴다.
pub fn redirect(s: &Store, old: i64, new: i64) -> Option<i64> {
    let _g = s.lock();
    let (jo, jn) = (s.job(old)?, s.job(new)?);
    let to = Some(projects::clean(jn.s("topic"))).filter(|t| !t.is_empty()).map(|t| touch(s, &t, "on", ""));
    let (t_old, t_new) = (super::of(s, "job", old), super::of(s, "job", new));
    let alone = t_old.filter(|t| s.n("SELECT COUNT(*) FROM thread_items WHERE thread=? AND kind='job' AND ref NOT IN (?,?)", (*t, old, new)) == 0);
    let was = t_old.and_then(|t| super::card::row(s, t)).and_then(|t| t.os("project").or(t.os("cand")).map(String::from));
    let thread = match alone {
        Some(t) => {
            // 앞 일만 있던 스레드면 통째로(대화도 함께) 옮긴다
            if let Some(n) = t_new.filter(|n| *n != t) {
                s.x("UPDATE thread_items SET thread=? WHERE thread=?", (t, n));
                s.x("UPDATE threads SET state='hidden' WHERE id=?", [n]);
            }
            s.x("UPDATE threads SET project=?, cand=NULL, title=? WHERE id=?", (&to, head(jn.s("title"), 40), t));
            t
        }
        None => {
            let t = t_new.unwrap_or_else(|| super::open(s, to.as_deref(), jn.s("title")));
            super::attach(s, "job", old, t);
            t
        }
    };
    super::attach(s, "job", new, thread);
    sync_topics(s, Some(thread));
    if was != to {
        let mut moves = s.get(MOVES).as_array().cloned().unwrap_or_default();
        moves.push(json!({"text": head(&one_line(&ask_text(jo.s("raw"))), 80), "from": was, "to": to, "at": now(), "by": "correct"}));
        s.set(MOVES, json!(moves[moves.len().saturating_sub(MOVES_MAX)..]));
    }
    s.changed();
    Some(thread)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::memory_store;

    fn job(s: &Store, title: &str, topic: &str, entry: i64) -> i64 {
        s.ins(
            "INSERT INTO jobs(title,raw,status,topic,entry_id,created,plan,notes) VALUES(?1,?1,'planning',NULLIF(?2,''),?3,1,'[]','[]')",
            (title, topic, entry),
        )
    }

    fn home(s: &Store, t: i64) -> (String, String) {
        let t = super::super::card::row(s, t).unwrap();
        (t.s("project").into(), t.s("cand").into())
    }

    #[test]
    fn a_new_name_becomes_a_project_the_second_time() {
        let s = memory_store();
        let a = place(&s, job(&s, "표지", "제주 책자", 1), &json!({}));
        assert_eq!(home(&s, a), ("".into(), "제주 책자".into()));
        let b = place(&s, job(&s, "목차", "제주 책자", 2), &json!({}));
        assert_eq!(home(&s, b).0, "제주 책자");
        assert_eq!(home(&s, a).0, "제주 책자");
        assert_eq!(s.n("SELECT COUNT(*) FROM jobs WHERE topic='제주 책자'", []), 2);
    }

    #[test]
    fn work_sent_from_a_thread_stays_there() {
        let s = memory_store();
        touch(&s, "여행", "on", "");
        let t = super::super::open(&s, Some("여행"), "표지");
        let j = job(&s, "더 크게", "", 1);
        assert_eq!(place(&s, j, &json!({"thread": t})), t);
        assert_eq!(s.job(j).unwrap().s("topic"), "여행");
        // 같은 대상을 다르게 부른 이름이면 그대로 잇는다
        assert_eq!(place(&s, job(&s, "더 작게", "여행 고치기", 2), &json!({"thread": t})), t);
    }

    #[test]
    fn work_about_something_else_leaves_a_note_behind() {
        let s = memory_store();
        for p in ["여행", "가게"] {
            touch(&s, p, "on", "");
        }
        let t = super::super::open(&s, Some("여행"), "표지");
        let to = place(&s, job(&s, "간판", "가게", 1), &json!({"thread": t, "line_title": "가게 간판 바꾸기"}));
        assert_ne!(to, t);
        assert_eq!(home(&s, to).0, "가게");
        let said = s.one("SELECT a.text FROM thread_items i JOIN talk a ON a.id=i.ref WHERE i.kind='talk' AND i.thread=?", [t]).unwrap();
        assert_eq!(said.s("text"), "이 부탁은 '가게'에 관한 일이라 '가게 간판 바꾸기' 스레드로 옮겼어요.");
        assert!(projects_text(&s).contains("가게") && lines_text(&s, "여행").starts_with(&format!("  L{t} [여행]")));
    }

    #[test]
    fn work_that_waits_goes_to_that_thread_whatever_it_is_about() {
        let s = memory_store();
        for p in ["여행", "가게"] {
            touch(&s, p, "on", "");
        }
        let (a, b) = (super::super::open(&s, Some("가게"), "차림표"), super::super::open(&s, Some("여행"), "표지"));
        let j = job(&s, "안내문", "여행 글", 1);
        assert_eq!(place(&s, j, &json!({"thread": a, "from": b, "waits": true})), a);
        assert_eq!((home(&s, a).0, s.job(j).unwrap().s("topic")), ("가게".into(), "가게"));
        let said = || {
            let d = super::super::view::items(&s, &super::super::page::Page::detail(&s, b), b);
            let it = d.iter().find(|i| i["relay"] == true).cloned().unwrap();
            (it["text"] == "이 부탁은 '차림표'에서 앞 일이 끝나면 시작해요.", it["relocated"]["waits"] == true)
        };
        assert_eq!(said(), (true, true));
        s.update_job_quiet(j, json!({"status": "running"}));
        assert_eq!(said(), (true, false), "시작한 뒤에는 기다린다고 하지 않는다");
    }

    #[test]
    fn one_request_split_into_several_jobs_is_told_once() {
        let s = memory_store();
        let (a, b) = (super::super::open(&s, None, "차림표"), super::super::open(&s, None, "표지"));
        let wait = |title: &str, entry: i64| {
            let j = job(&s, title, "", entry);
            s.update_job_quiet(j, json!({"created": now()}));
            place(&s, j, &json!({"thread": a, "from": b, "waits": true}));
            j
        };
        let told = || super::super::view::items(&s, &Page::detail(&s, b), b).iter().filter(|i| i["relay"] == true).count();
        (wait("안내문", 1), wait("값", 1));
        assert_eq!(told(), 1);
        let (me, apart) = (s.add_talk("me", "사진도 넣고 글꼴도 바꿔 줘", true, json!({})), [wait("사진", 2), wait("글꼴", 3)]);
        assert_eq!(told(), 3, "다른 때 한 부탁은 따로 알린다");
        // 한 답에서 나온 일이면 나눈 글이 달라도 한 부탁이다
        let reply = s.add_talk("hub", "둘 다 할게요.", true, json!({"reply_to": me, "then": {"jobs": apart.map(|id| json!({"id": id}))}}));
        [me, reply].iter().for_each(|t| super::super::attach(&s, "talk", *t, b));
        assert_eq!(told(), 2);
    }

    #[test]
    fn the_note_left_behind_says_why_it_moved() {
        let s = memory_store();
        ["여행", "가게"].iter().for_each(|p| drop(touch(&s, p, "on", "")));
        let (from, packing) = (super::super::open(&s, Some("여행"), "표지"), super::super::open(&s, Some("여행"), "짐 싸기"));
        let left = |here: Value, topic: &str, n: i64| {
            place(&s, job(&s, "우산", topic, n), &here);
            let r = s.one("SELECT text, extra FROM talk ORDER BY id DESC LIMIT 1", []).unwrap();
            (r.s("text").to_string(), st(&r.json("extra")["relocated"]["why"]).to_string())
        };
        let next = left(json!({"thread": from, "line": packing}), "", 1);
        assert_eq!(next, ("이 부탁은 '짐 싸기'에 이어지는 일이라 그 스레드로 옮겼어요.".into(), handed::NEXT.into()));
        // 프로젝트는 사람이 정해 준 대로 두고, 하던 일과만 나눈다
        let apart = left(json!({"thread": from, "project": "여행", "line_title": "간판"}), "가게", 2);
        assert_eq!(apart, ("이 부탁은 하던 일과 달라서 '간판' 스레드로 옮겼어요.".into(), handed::APART.into()));
    }

    #[test]
    fn a_project_named_by_hand_is_used_as_it_is() {
        let s = memory_store();
        let t = place(&s, job(&s, "숙소", "제주", 1), &json!({"room": "여행", "project": "여행"}));
        assert_eq!(home(&s, t).0, "여행");
        let row = super::super::card::row(&s, t).unwrap();
        assert_eq!(move_to(&s, &row, "가게").as_deref(), Some("가게"));
        assert_eq!(moves_text(&s), "  \"숙소\" → 가게");
        assert_eq!(s.n("SELECT COUNT(*) FROM jobs WHERE topic='가게'", []), 1);
    }

    #[test]
    fn a_correction_takes_the_earlier_job_with_it() {
        let s = memory_store();
        let (a, b) = (job(&s, "가게 간판", "여행", 1), job(&s, "가게 간판", "가게", 2));
        touch(&s, "여행", "on", "");
        touch(&s, "가게", "on", "");
        let (ta, _) = (place(&s, a, &json!({})), place(&s, b, &json!({})));
        assert_eq!(redirect(&s, a, b), Some(ta));
        assert_eq!(home(&s, ta).0, "가게");
        assert_eq!(super::super::of(&s, "job", b), Some(ta));
    }
}
