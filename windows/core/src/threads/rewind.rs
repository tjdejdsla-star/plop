//! 스레드를 앞의 말로 되돌리기(server/jobctl.py 의 rewind). 그 뒤의 차례는 지우지 않고 보관한 새 스레드로 옮긴다.
use super::card::must;
use super::page::{marks, select};
use super::{touched, view};
use crate::prelude::*;
use crate::{site, work};

/// 뗀 차례를 담아 보관하는 스레드의 이름 앞에 붙는 말
const ASIDE: &str = "되돌리기 전 · ";

/// 되돌리며 떼어 낸 말인가. 그 말로 이어 하던 일은 앞의 스레드에 남아 있다.
pub(super) fn set_apart(s: &Store, text: &str, at: f64) -> bool {
    let sql = "SELECT 1 FROM talk k JOIN thread_items i ON i.kind='talk' AND i.ref=k.id JOIN threads t ON t.id=i.thread \
               WHERE k.role='me' AND k.text=? AND ABS(k.at-?)<60 AND t.archived_at IS NOT NULL AND t.title LIKE ?";
    s.one(sql, (text, at, format!("{ASIDE}%"))).is_some()
}

/// 어디로 되돌리나.
#[derive(Clone, Copy)]
enum Point {
    /// 내가 한 이 말부터 뒤를 뗀다(고쳐서 다시 말하게)
    Talk(i64),
    /// 이 일을 맡긴 말부터 뒤를 뗀다. 말이 일에만 적혀 있을 때
    Ask(i64),
    /// 이 일까지는 남긴다
    Job(i64),
    At(f64),
}

impl Point {
    fn from(d: &Value) -> Option<Point> {
        let id = |k: &str| d[k].as_i64();
        id("talk").map(Point::Talk).or(id("ask").map(Point::Ask)).or(id("job").map(Point::Job)).or(d["at"].as_f64().map(Point::At))
    }

    /// 그 일을 만든 말이 스레드에 따로 있으면 그 말부터.
    fn said_first(self, s: &Store, rows: &[Row]) -> Point {
        let Point::Ask(job) = self else { return self };
        let made = |r: &&Row| r.s("kind") == "talk" && made_by(s, r.i("ref"), rows, r.f("at")).contains(&job);
        rows.iter().rev().find(made).map_or(self, |r| Point::Talk(r.i("ref")))
    }

    fn mine(self) -> bool {
        matches!(self, Point::Talk(_) | Point::Ask(_))
    }

    /// 이 스레드에서 그때.
    fn time(self, rows: &[Row]) -> Option<f64> {
        let (kind, id) = match self {
            Point::Talk(i) => ("talk", i),
            Point::Ask(i) | Point::Job(i) => ("job", i),
            Point::At(at) => return Some(at),
        };
        rows.iter().find(|r| r.s("kind") == kind && r.i("ref") == id).map(|r| r.f("at"))
    }

    /// 고쳐서 다시 보낼 그 말.
    fn said(self, s: &Store) -> String {
        match self {
            Point::Talk(i) => s.one("SELECT text FROM talk WHERE id=?", [i]).map(|r| r.s("text").to_string()),
            Point::Ask(i) => s.job(i).map(|j| super::text::ask_text(j.s("raw"))),
            _ => None,
        }
        .unwrap_or_default()
    }
}

/// 그 말로 새로 만든 일들. 일이 말보다 먼저 적히기도 해서 때로는 가를 수 없고, 바로 다음 대답이 가리킨다.
fn made_by(s: &Store, talk: i64, rows: &[Row], at: f64) -> Vec<i64> {
    let talks: Vec<i64> = rows.iter().filter(|r| r.s("kind") == "talk").map(|r| r.i("ref")).collect();
    let said = select(s, "SELECT id, role, extra FROM talk WHERE id IN ({ids})", &talks);
    let mine = |id: i64| said.iter().any(|r| r.i("id") == id && r.s("role") == "me");
    let Some(answer) = said.iter().filter(|r| r.i("id") > talk).min_by_key(|r| r.i("id")).filter(|r| r.s("role") != "me") else { return vec![] };
    let before = rows.iter().filter(|r| r.s("kind") == "talk" && r.f("at") < at && mine(r.i("ref"))).map(|r| r.f("at")).fold(0.0, f64::max);
    let mut jobs = view::job_refs(&answer.json("extra"));
    jobs.retain(|j| rows.iter().any(|r| r.s("kind") == "job" && r.i("ref") == *j && r.f("at") > before));
    jobs
}

/// 하던 일을 멈추고, 멈춘 일들을 준다.
fn stop(app: &A, jobs: &[i64]) -> Vec<i64> {
    let busy = "SELECT id FROM jobs WHERE id IN ({ids}) AND status IN ('planning','queued','running')";
    let out: Vec<i64> = select(&app.store, busy, jobs).iter().map(|r| r.i("id")).filter(|id| work::cancel(app, *id)).collect();
    if !out.is_empty() {
        app.store.wait_for(2.0, || work::running(app).iter().all(|id| !out.contains(id)).then_some(()));
    }
    out
}

fn rewind(app: &A, thread: i64, to: Option<Point>) -> Res {
    let s = &app.store;
    let t = must(s, thread)?;
    // 말은 늦게 붙기도 하므로 붙은 때가 아니라 한 때로 줄을 세운다
    let sql = "SELECT i.kind, i.ref, MIN(i.at, IFNULL(k.at, i.at)) AS at FROM thread_items i LEFT JOIN talk k ON i.kind='talk' AND k.id=i.ref \
               WHERE i.thread=? ORDER BY 3, 2";
    let rows = s.q(sql, [t.i("id")]);
    let Some((point, at)) = to.map(|p| p.said_first(s, &rows)).and_then(|p| Some((p, p.time(&rows)?))) else {
        return bad(400, "되돌아갈 말을 이 스레드에서 찾지 못했어요.");
    };
    let made = if let Point::Talk(i) = point { made_by(s, i, &rows, at) } else { vec![] };
    let goes = |r: &Row| if point.mine() { r.f("at") >= at - 1e-6 || r.s("kind") == "job" && made.contains(&r.i("ref")) } else { r.f("at") > at + 1e-6 };
    let (tail, stay): (Vec<&Row>, Vec<&Row>) = rows.iter().partition(|r| goes(r));
    let empty: [i64; 0] = [];
    if tail.is_empty() {
        let say = "그 말 뒤로는 아무것도 없어요.";
        return Ok(json!({"ok": true, "moved": 0, "undone": empty, "kept": empty, "stopped": empty, "old_thread": null, "say": say}).into());
    }
    let moved: Vec<i64> = tail.iter().filter(|r| r.s("kind") == "job").map(|r| r.i("ref")).collect();
    let stopped = stop(app, &moved);
    let (mut undone, mut failed) = (vec![], vec![]);
    // 나중에 넣은 것부터 되돌려야 서로 걸리지 않는다
    for (done, stuck) in moved.iter().rev().map(|j| site::take_back(app, *j)) {
        undone.extend(done);
        failed.extend(stuck);
    }
    // 그 앞에 시작해 뒤에도 이어진 일
    let before: Vec<i64> = stay.iter().filter(|r| r.s("kind") == "job" && r.f("at") <= at).map(|r| r.i("ref")).collect();
    let kept: Vec<i64> =
        select(s, "SELECT id, finished FROM jobs WHERE id IN ({ids})", &before).iter().filter(|j| j.f("finished") > at + 1.0).map(|j| j.i("id")).collect();
    let old = set_aside(s, &t, &tail);
    let note =
        s.add_talk("hub", &format!("여기로 되돌아왔어요. 그 뒤 차례 {}개는 보관한 스레드 '되돌리기 전'에 있어요.", tail.len()), true, json!({"note": true}));
    super::attach(s, "talk", note, t.i("id"));
    s.x("UPDATE thread_items SET at=? WHERE kind='talk' AND ref=?", (if point.mine() { at - 0.001 } else { at + 0.9 }, note));
    touched(app);
    let mut say = vec![format!("그 말 뒤 차례 {}개를 보관한 스레드로 옮겼어요.", tail.len())];
    if !stopped.is_empty() {
        say.push(format!("도는 일 {}개는 멈췄어요.", stopped.len()));
    }
    if !undone.is_empty() {
        say.push(format!("원본에 넣은 것 {}곳을 되돌렸어요.", undone.len()));
    }
    if let Some(why) = failed.first() {
        say.push(format!("되돌리지 못한 곳이 있어요: {why}"));
    }
    if !kept.is_empty() {
        let ids: Vec<String> = kept.iter().take(3).map(|i| format!("#{i}")).collect();
        say.push(format!("그 앞에 시작한 일 {} 의 고친 것은 그대로예요(결과 화면에서 되돌릴 수 있어요).", ids.join(", ")));
    }
    Ok(json!({
        "ok": failed.is_empty(), "moved": tail.len(), "text": point.said(s), "undone": undone, "failed": failed, "kept": kept, "stopped": stopped,
        "old_thread": old, "say": say.join(" "),
    })
    .into())
}

/// 뗀 차례를 보관한 새 스레드로 옮긴다.
fn set_aside(s: &Store, t: &Row, tail: &[&Row]) -> i64 {
    let _g = s.lock();
    let old = super::open(s, t.os("project"), &format!("{ASIDE}{}", t.s("title")));
    for kind in ["talk", "job"] {
        let ids: Vec<i64> = tail.iter().filter(|r| r.s("kind") == kind).map(|r| r.i("ref")).collect();
        for part in ids.chunks(500) {
            s.x(&format!("UPDATE thread_items SET thread={old} WHERE kind='{kind}' AND ref IN ({})", marks(part.len())), rusqlite::params_from_iter(part));
        }
    }
    s.x("UPDATE threads SET cand=?, archived_at=?, updated=? WHERE id=?", (t.os("cand"), now(), now(), old));
    s.x("UPDATE threads SET updated=? WHERE id=?", (now(), t.i("id")));
    old
}

pub fn routes(r: &mut Router) {
    r.post("/threads/{n}/rewind", |app, rq| rewind(app, rq.n(0), Point::from(&rq.json()?)));
    // 앱의 단추는 글을 싣지 않고 누를 때가 있어 일 번호를 주소에도 받는다
    r.post("/threads/{n}/rewind/{n}", |app, rq| rewind(app, rq.n(0), Some(Point::Job(rq.n(1)))));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::NewJob;
    use crate::testing::Plop;

    /// 때를 정해 말 하나를 붙인다.
    fn talk(s: &Store, t: i64, role: &str, text: &str, extra: Value, at: f64) -> i64 {
        let id = s.add_talk(role, text, true, extra);
        put(s, "talk", id, t, at)
    }

    fn put(s: &Store, kind: &str, id: i64, t: i64, at: f64) -> i64 {
        super::super::attach(s, kind, id, t);
        s.x("UPDATE thread_items SET at=? WHERE kind=? AND ref=?", (at, kind, id));
        id
    }

    fn job(s: &Store, t: i64, raw: &str, at: f64) -> i64 {
        put(s, "job", s.add_job(NewJob { raw: raw.into(), title: raw.into(), ..NewJob::default() }), t, at)
    }

    fn here(s: &Store, t: i64) -> Vec<(String, i64)> {
        s.q("SELECT kind, ref FROM thread_items WHERE thread=? ORDER BY at, ref", [t]).iter().map(|r| (r.s("kind").into(), r.i("ref"))).collect()
    }

    #[test]
    fn going_back_to_my_words_takes_what_they_made_along() {
        let p = Plop::new();
        let s = p.store();
        let t = super::super::open(s, None, "포스터");
        let first = job(s, t, "포스터 만들기", 100.0);
        // 일이 말보다 먼저 적힌 차례
        let made = job(s, t, "포스터 색 바꾸기 (프로젝트: 행사)", 199.0);
        let me = talk(s, t, "me", "색을 바꿔 줘", json!({}), 200.0);
        talk(s, t, "hub", "바꿀게요.", json!({"moved": {"jobs": [{"id": made}]}}), 201.0);
        let path = format!("/threads/{t}/rewind");
        let v = p.call("POST", &path, json!({"talk": me})).unwrap();
        assert_eq!((&v["moved"], &v["text"], &v["ok"]), (&json!(3), &json!("색을 바꿔 줘"), &json!(true)));
        assert_eq!(v["stopped"], json!([made]));
        let left = here(s, t);
        assert_eq!((left.len(), &left[0]), (2, &("job".to_string(), first)), "되돌아왔다는 한 줄만 는다");
        assert_eq!(here(s, v["old_thread"].as_i64().unwrap()).len(), 3);
        // 말이 일에만 적혀 있으면 일 번호로 가리킨다
        let v = p.call("POST", &path, json!({"ask": first})).unwrap();
        assert_eq!((&v["moved"], &v["text"]), (&json!(2), &json!("포스터 만들기")));
        assert_eq!(p.call("POST", &path, json!({"ask": first})), Err(400));
        assert_eq!(p.call("POST", &path, json!({})), Err(400));
    }

    #[test]
    fn going_back_to_a_job_keeps_it() {
        let p = Plop::new();
        let s = p.store();
        let t = super::super::open(s, None, "포스터");
        let (a, b) = (job(s, t, "하나", 100.0), job(s, t, "둘", 200.0));
        let path = format!("/threads/{t}/rewind");
        let v = p.call("POST", &path, json!({"job": a})).unwrap();
        assert_eq!((&v["moved"], &v["text"], &v["stopped"]), (&json!(1), &json!(""), &json!([b])));
        assert_eq!(here(s, t)[0], ("job".to_string(), a));
        assert_eq!(p.call("POST", &path, json!({"at": now() + 9.0})).unwrap()["moved"], 0);
        assert_eq!(p.call("POST", &format!("{path}/{a}"), json!({})).unwrap()["ok"], true);
        assert_eq!(p.call("POST", &format!("{path}/{b}"), json!({})), Err(400), "이미 옮겨 간 일");
    }

    #[test]
    fn words_taken_back_by_a_rewind_are_known() {
        let p = Plop::new();
        let s = p.store();
        let said = s.add_talk("me", "더 쉽게 고쳐 줘", true, json!({}));
        let apart = super::super::open(s, None, &format!("{ASIDE}메뉴판"));
        super::super::attach(s, "talk", said, apart);
        assert!(!set_apart(s, "더 쉽게 고쳐 줘", now()));
        super::super::edit::archive(s, apart, true).unwrap();
        assert!(set_apart(s, "더 쉽게 고쳐 줘", now()));
        assert!(!set_apart(s, "더 쉽게 고쳐 줘", now() + 100.0) && !set_apart(s, "다른 말", now()));
    }
}
