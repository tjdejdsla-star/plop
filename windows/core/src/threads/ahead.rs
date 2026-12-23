//! 스레드를 앞으로 보내기(server/jobctl.py auto, compose.py fork, workmore.py done_when):
//! 고를 것을 모두 추천대로 고르기, 여기서 갈라 다르게 해 보기, 무엇이 되면 끝인지 적어 두기.
use super::card::{context, must, HERE};
use super::{attach, of, open};
use crate::choice::{self, Reply};
use crate::prelude::*;
use crate::talk::{self, Line};

/// 끝 기준이 든 kv {스레드: 글}
const AIMS: &str = "done_when";
const AIM_MAX: usize = 400;

/// 고르는 카드만 추천대로 고른다. 허락을 묻는 카드는 사람이 하나씩 본다.
fn r_auto(app: &A, rq: &Rq) -> Res {
    let (s, id) = (&app.store, rq.n(0));
    must(s, id)?;
    let jobs: Vec<i64> = s.q("SELECT ref FROM thread_items WHERE kind='job' AND thread=?", [id]).iter().map(|r| r.i("ref")).collect();
    let mut cards = choice::pending_for(s, &jobs);
    cards.retain(|a| choice::answer(s, a.i("id"), &Reply::Pick(int(&a.json("more")["rec"]) as usize), "auto"));
    let done: Vec<i64> = cards.iter().map(|a| a.i("id")).collect();
    done.iter().for_each(|a| {
        choice::carry_on(app, *a);
    });
    let left = "SELECT COUNT(*) AS n FROM asks a JOIN thread_items i ON i.kind='job' AND i.ref=a.job_id WHERE i.thread=? AND a.status='pending'";
    let left = s.one(left, [id]).map_or(0, |r| r.i("n"));
    s.changed();
    let mut say = match done.len() {
        0 => "추천대로 고를 카드가 없어요.".to_string(),
        n => format!("고르는 카드 {n}개를 추천대로 골랐어요."),
    };
    if left > 0 {
        say += &format!(" 허락이 필요한 카드 {left}개는 직접 봐 주세요.");
    }
    Ok(json!({"ok": true, "answered": done, "left": left, "say": say}).into())
}

/// 앞선 흐름을 들고 새 스레드에서 다르게 해 본다. 원래 스레드는 그대로 둔다.
fn r_fork(app: &A, rq: &Rq) -> Res {
    let (s, d) = (&app.store, rq.json()?);
    let t = must(s, rq.n(0))?;
    let (id, text) = (t.i("id"), st(&d["text"]).trim());
    if text.is_empty() {
        return bad(400, "어떻게 다르게 해 볼지 적어 주세요.");
    }
    let mut flow = context(s, id, &[]).replace(HERE, "[갈라 나온 줄의 맥락: 아래 흐름에서 여기부터 다르게 해 본다]");
    if let Some(j) = d["job"].as_i64().filter(|j| of(s, "job", *j) == Some(id)).and_then(|j| s.job(j)) {
        flow += &format!("\n- 갈라진 자리: 일 #{} {}", j.i("id"), j.s("title"));
    }
    let new = open(s, t.os("project"), &format!("갈래 · {}", t.s("title")));
    let line = Line { text: text.into(), src: "hub".into(), mode: "task".into(), here: json!({"thread": new, "refs": flow}), ..Line::default() };
    let out = talk::take(app, line)?;
    let said = talk::say(app, &format!("여기서 갈라져 새 스레드에서 다르게 해 봐요: {}", head(&one_line(text), 80)), json!({"note": true}));
    attach(s, "talk", said, id);
    s.changed();
    Ok(json!({"ok": true, "thread": new, "parts": out["parts"]}).into())
}

fn aim(s: &Store, thread: i64) -> String {
    st(&s.get(AIMS)[thread.to_string()]).into()
}

fn r_aim(app: &A, rq: &Rq) -> Res {
    let (s, id) = (&app.store, rq.n(0));
    must(s, id)?;
    Ok(json!({"thread": id, "done_when": aim(s, id)}).into())
}

fn r_set_aim(app: &A, rq: &Rq) -> Res {
    let (s, id, d) = (&app.store, rq.n(0), rq.json()?);
    must(s, id)?;
    let text = head(&one_line(st(&d["text"])), AIM_MAX);
    {
        let _one = s.lock();
        let mut all = s.get(AIMS).as_object().cloned().unwrap_or_default();
        if text.is_empty() {
            all.shift_remove(&id.to_string());
        } else {
            all.insert(id.to_string(), json!(text));
        }
        s.set(AIMS, Value::Object(all));
    }
    s.changed();
    Ok(json!({"thread": id, "done_when": text}).into())
}

/// 이 일이 맞춰야 할 끝 기준. 미션은 나누기 앞의 일이 든 스레드의 것을 따른다.
fn job_aim(s: &Store, j: &Row) -> Option<String> {
    let thread = of(s, "job", j.i("id")).or_else(|| of(s, "job", j.oi("parent")?))?;
    Some(aim(s, thread)).filter(|t| !t.is_empty())
}

/// 일하는 AI 의 지시문에 붙일 글.
pub fn job_note(s: &Store, j: &Row) -> String {
    job_aim(s, j).map_or_else(String::new, |t| {
        format!(
            "\n\n[끝 기준] 이 줄의 일은 이것이 되면 끝이다: {t}\n\
             끝내기 전에 이 기준을 맞췄는지 직접 확인하고, 결과 글에 맞췄는지 한 줄로 적는다. 못 맞췄으면 무엇이 남았는지 적는다."
        )
    })
}

/// 검토하는 AI 의 지시문에 붙일 글.
pub fn review_note(s: &Store, j: &Row) -> String {
    job_aim(s, j).map_or_else(String::new, |t| {
        format!("\n\n[끝 기준] 사용자가 이 줄에 적어 둔 끝 기준이다: {t}\n이 기준을 맞췄는지 직접 확인한다. 못 맞췄으면 통과로 판정하지 않고, 무엇이 남았는지 고칠 것에 적는다.")
    })
}

pub fn routes(r: &mut Router) {
    r.post("/threads/{n}/auto", r_auto);
    r.post("/threads/{n}/fork", r_fork);
    r.get("/threads/{n}/done_when", r_aim);
    r.post("/threads/{n}/done_when", r_set_aim);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::choice::Question;
    use crate::store::{NewAsk, NewJob};
    use crate::testing::{without_english, Plop};

    fn job(s: &Store, thread: i64, title: &str) -> i64 {
        let id = s.add_job(NewJob { raw: title.into(), title: title.into(), ..NewJob::default() });
        attach(s, "job", id, thread);
        id
    }

    #[test]
    fn everything_to_choose_goes_as_recommended_but_permission_stays_mine() {
        let p = Plop::new();
        let s = p.store();
        let t = open(s, None, "여행 준비");
        let j = job(s, t, "숙소 찾기");
        let ask = |q: &str, rec: i64| {
            let d = json!({"q": q, "options": ["가까운 곳", "싼 곳"], "rec": rec});
            choice::create(s, j, &Question::of(&d, "mcp")).unwrap()
        };
        let (a, b) = (ask("어디로 할까요", 1), ask("며칠로 할까요", 0));
        s.add_ask(NewAsk { kind: "tool".into(), title: "지워도 될까요?".into(), job: Some(j), ..NewAsk::default() });
        let v = p.call("POST", &format!("/threads/{t}/auto"), json!({})).unwrap();
        assert_eq!((&v["answered"], &v["left"]), (&json!([a, b]), &json!(1)));
        assert_eq!(v["say"], "고르는 카드 2개를 추천대로 골랐어요. 허락이 필요한 카드 1개는 직접 봐 주세요.");
        assert_eq!((s.ask(a).unwrap().s("note"), s.ask(b).unwrap().s("note")), ("싼 곳", "가까운 곳"));
        let v = p.call("POST", &format!("/threads/{t}/auto"), json!({})).unwrap();
        assert_eq!(v["say"], "추천대로 고를 카드가 없어요. 허락이 필요한 카드 1개는 직접 봐 주세요.");
        assert_eq!(p.call("POST", "/threads/99/auto", json!({})), Err(404));
    }

    #[test]
    fn a_fork_starts_from_the_same_story_in_a_new_thread() {
        let p = Plop::new();
        let s = p.store();
        let t = open(s, None, "소개 글");
        let j = job(s, t, "소개 글 쓰기");
        let path = format!("/threads/{t}/fork");
        assert_eq!(p.call("POST", &path, json!({"text": " "})), Err(400));
        let v = p.call("POST", &path, json!({"text": "더 짧게 써 줘", "job": j})).unwrap();
        let new = v["thread"].as_i64().unwrap();
        assert_eq!(must(s, new).unwrap().s("title"), "갈래 · 소개 글");
        let made = s.job(v["parts"][0]["id"].as_i64().unwrap()).unwrap();
        assert_eq!((made.s("raw"), of(s, "job", made.i("id"))), ("더 짧게 써 줘", Some(new)));
        let told = s.entry(made.i("entry_id")).unwrap();
        assert!(told.s("text").contains("[갈라 나온 줄의 맥락") && told.s("text").contains(&format!("- 갈라진 자리: 일 #{j} 소개 글 쓰기")));
        let last = s.one("SELECT t.text FROM talk t JOIN thread_items i ON i.kind='talk' AND i.ref=t.id WHERE i.thread=?", [t]).unwrap();
        assert_eq!(last.s("text"), "여기서 갈라져 새 스레드에서 다르게 해 봐요: 더 짧게 써 줘");
        let page = p.call("GET", &format!("/threads/{t}"), json!({})).unwrap();
        assert!(page["items"].as_array().unwrap().iter().any(|i| i["note"] == true), "답이 아니라 흐린 줄로 보인다");
    }

    #[test]
    fn what_counts_as_done_reaches_whoever_works_and_checks() {
        let p = Plop::new();
        let s = p.store();
        let t = open(s, None, "앱 고치기");
        let j = job(s, t, "앱 고치기");
        let part = s.add_job(NewJob { raw: "시험".into(), title: "시험".into(), parent: Some(j), ..NewJob::default() });
        let path = format!("/threads/{t}/done_when");
        assert_eq!(p.call("GET", &path, json!({})).unwrap(), json!({"thread": t, "done_when": ""}));
        assert_eq!(p.call("POST", &path, json!({"text": "시험이  모두\n통과한다"})).unwrap()["done_when"], "시험이 모두 통과한다");
        let part = s.job(part).unwrap();
        assert!(job_note(s, &part).contains("이것이 되면 끝이다: 시험이 모두 통과한다\n") && review_note(s, &part).contains("통과로 판정하지 않고"));
        p.call("POST", &path, json!({"text": ""})).unwrap();
        assert_eq!((job_note(s, &part), p.call("GET", "/threads/99/done_when", json!({}))), (String::new(), Err(404)));
    }

    #[test]
    fn what_people_see_has_english() {
        let said = [
            "추천대로 고를 카드가 없어요.",
            "고르는 카드 2개를 추천대로 골랐어요. 허락이 필요한 카드 1개는 직접 봐 주세요.",
            "어떻게 다르게 해 볼지 적어 주세요.",
            "여기서 갈라져 새 스레드에서 다르게 해 봐요: shorter",
            "그런 스레드가 없어요.",
            "고른 스레드가 없어요.",
            "되돌아갈 말을 이 스레드에서 찾지 못했어요.",
            "여기로 되돌아왔어요. 그 뒤 차례 2개는 보관한 스레드 '되돌리기 전'에 있어요.",
            "그 말 뒤 차례 1개를 보관한 스레드로 옮겼어요.",
            "최근 삭제된 항목에 있는 스레드만 완전히 지울 수 있어요.",
            "이 스레드에 이어 붙여요",
            "그 스레드가 없어요.",
            "달라진 게 없으면 알리지 않고 같은 스레드에 이어서",
            "닿는 스레드가 요즘 움직였어요",
            "'Road' 스레드로 넘겼어요.",
            "이미 한 일은 그 스레드에 그대로 있어요.",
        ];
        assert_eq!(without_english(said), [""; 0]);
    }
}
