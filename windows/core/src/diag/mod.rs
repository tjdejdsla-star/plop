//! 막힌 것을 plop 이 먼저 알아채 쉬운 말 한 줄로 보이고(state.problems), 물어볼 때 붙일 진단 글을 만든다(server/diag.py).
//!
//! 다른 조각은 `raise` 로 문제를 올리고 풀리면 `clear` 로 내린다. plop 은 진단 글을 스스로 보내지 않는다.
use crate::app::VERSION;
use crate::prelude::*;
use crate::{backup, engines, os};
use parking_lot::Mutex;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};

const REPO: &str = "tjdejdsla-star/plop";
/// 이보다 적게 남으면 알린다(GB). 설정 prefs.disk_low_gb
const LOW_DISK: f64 = 30.0;
/// 기록 파일을 살피는 것은 디스크를 많이 읽으므로 여섯 번에 한 번(한 시간)만
const DEEP: u64 = 6;

/// 단추의 이름과 누르면 할 일
pub type Fix = (&'static str, fn(&A) -> Res);

#[derive(Clone)]
pub struct Problem {
    pub id: String,
    /// data, link, login, update, perm. 화면이 이것을 보고 어느 설정 장에 띄울지 정한다
    pub kind: &'static str,
    pub name: String,
    pub say: String,
    pub fix: Option<Fix>,
}

#[derive(Default)]
struct Now {
    list: Mutex<BTreeMap<String, Problem>>,
    looked: AtomicU64,
}

pub fn raise(app: &A, p: Problem) {
    let new = app.of::<Now>().list.lock().insert(p.id.clone(), p.clone()).is_none_or(|was| was.say != p.say);
    if new {
        app.store.changed();
    }
}

pub fn clear(app: &A, id: &str) {
    if app.of::<Now>().list.lock().remove(id).is_some() {
        app.store.changed();
    }
}

fn settle(app: &A, id: &str, p: Option<Problem>) {
    match p {
        Some(p) => raise(app, p),
        None => clear(app, id),
    }
}

fn cards(app: &A) -> Vec<Value> {
    let card = |p: &Problem| {
        let mut v = json!({"id": p.id, "kind": p.kind, "name": p.name, "say": p.say});
        if let Some((label, _)) = p.fix {
            v["action"] = json!({"do": "fix", "label": label});
        }
        v
    };
    app.of::<Now>().list.lock().values().map(card).collect()
}

/// 자료에 생긴 문제 하나.
pub fn data(id: &str, name: &str, say: String) -> Problem {
    Problem { id: id.into(), kind: "data", name: name.into(), say, fix: None }
}

/// 가볍게 살피기. deep 이면 기록 파일까지.
pub fn look(app: &A, deep: bool) {
    let settings = conf::error().map(|_| {
        data("data:config", "설정", "설정 파일(config.json)을 읽지 못해 이전 설정으로 실행 중이에요. 백업에서 복원하거나 plop 에 고쳐 달라고 해 주세요.".into())
    });
    settle(app, "data:config", settings);
    let low = conf::get()["prefs"]["disk_low_gb"].as_f64().unwrap_or(LOW_DISK);
    let free = os::disk(&conf::data()).map(|d| d.0 as f64 / 1e9).filter(|f| *f < low);
    let disk =
        free.map(|f| data("disk", "디스크", format!("{} 디스크가 {f:.0}GB 남았어요. 큰 파일을 정리해 작업 결과를 저장할 공간을 확보해 주세요.", pc!("PC"))));
    settle(app, "disk", disk);
    if deep {
        let bad = record_broken().then(|| Problem {
            fix: Some(("백업 만들기", |app| Ok(backup::make(app, "기록 파일 살핀 뒤")?.into()))),
            ..data("data:db", "기록", "대화·일 기록에 깨진 곳이 있어요. 지금은 돌지만, 백업을 하나 만들어 두고 plop 에 고쳐 달라고 해 주세요.".into())
        });
        settle(app, "data:db", bad);
    }
}

/// 따로 열어 살핀다. 그동안에도 plop 은 기록을 읽고 쓴다.
fn record_broken() -> bool {
    let read = rusqlite::Connection::open_with_flags(conf::data().join("plop.db"), rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY);
    let said = read.and_then(|c| c.query_row("PRAGMA quick_check", [], |r| r.get::<_, String>(0)));
    said.is_ok_and(|s| s != "ok")
}

// ---------------------------------------------------------------- 진단 글
fn report(app: &A) -> String {
    let mut out = vec![format!("plop 진단 정보 · {}", fmt("%Y-%m-%d %H:%M", now())), format!("판 {VERSION} · {} · {}", os::version(), std::env::consts::ARCH)];
    out.extend(engines::all().iter().map(|e| format!("AI {}: {}", e.label(), if e.available() { "연결됨" } else { "연결 안 됨" })));
    if let Some((free, all)) = os::disk(&conf::data()) {
        out.push(format!("저장 공간: 남은 {}GB / {}GB", free / 1_000_000_000, all / 1_000_000_000));
    }
    let week = app.store.q("SELECT status, COUNT(*) n FROM jobs WHERE created>? GROUP BY status", [now() - 7.0 * 86400.0]);
    let week: Vec<String> = week.iter().map(|r| format!("{} {}", r.s("status"), r.i("n"))).collect();
    out.push(format!("이번 주 일: {}", if week.is_empty() { "없음".into() } else { week.join(", ") }));
    let problems = cards(app);
    out.push(format!("\n지금 문제 {}개", problems.len()));
    out.extend(problems.iter().map(|p| format!("- [{}] {}", st(&p["kind"]), st(&p["say"]))));
    let errors = recent_errors();
    if !errors.is_empty() {
        out.push("\n최근 서버 오류 줄".into());
        out.extend(errors);
    }
    let text = crate::store::scrub(&out.join("\n"), 0);
    text.replace(&*conf::home().to_string_lossy(), "~")
}

/// 기록 끝에서 안 된 일만. 같은 말은 한 번만 적고 몇 번인지 센다. 따옴표 속에는 사용자의 글이 섞일 수 있어 뺀다.
fn recent_errors() -> Vec<String> {
    static QUOTED: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| regex::Regex::new(r#"'[^']*'|"[^"]*""#).unwrap());
    let text = std::fs::read(conf::log()).unwrap_or_default();
    let tail = String::from_utf8_lossy(&text[text.len().saturating_sub(60_000)..]).into_owned();
    let mut seen: Vec<(String, usize, String)> = vec![];
    for line in tail.lines().filter(|l| ["못했어요", "멈췄어요", "틀렸어요"].iter().any(|w| l.contains(w))) {
        let (Some(at), Some(said)) = (line.get(..14), line.get(15..)) else { continue };
        let said = head(&QUOTED.replace_all(said, "'…'"), 160);
        match seen.iter_mut().find(|s| s.0 == said) {
            Some(s) => (s.1, s.2) = (s.1 + 1, at.into()),
            None => seen.push((said, 1, at.into())),
        }
    }
    seen.iter().rev().take(15).rev().map(|(said, n, at)| format!("- {said} {n}번 (마지막 {at})")).collect()
}

/// 보낼 것을 덩어리로 나눠 보여 주고, 고른 것만 담은 GitHub 새 글 주소를 만든다. 올리는 것은 사람이 한다.
fn preview(text: &str, skip: &[&str]) -> Value {
    let parts: Vec<Value> = text
        .split("\n\n")
        .map(str::trim)
        .filter(|b| !b.is_empty())
        .enumerate()
        .map(|(i, b)| {
            let id = format!("p{i}");
            json!({"title": head(b.lines().next().unwrap_or(""), 40), "text": b, "send": !skip.contains(&id.as_str()), "id": id})
        })
        .collect();
    let body = parts.iter().filter(|p| truthy(&p["send"])).map(|p| st(&p["text"])).collect::<Vec<_>>().join("\n\n");
    let shown = if body.chars().count() > 6000 { format!("{}\n…(길어서 줄였어요)", head(&body, 6000)) } else { body.clone() };
    let url = format!(
        "https://github.com/{REPO}/issues/new?title={}&body={}",
        url_part(&format!("문제 알리기 (plop {VERSION}, {})", pc!("Windows"))),
        url_part(&format!("무슨 일이 있었는지:\n\n\n```\n{shown}\n```"))
    );
    let say = "보낼 내용을 확인하고 '보내기'를 누르면 GitHub 새 이슈 화면이 열려요. 거기서 고치고 올리면 돼요.";
    json!({"parts": parts, "text": body, "url": url, "repo": REPO, "say": say})
}

fn show(app: &A, _: &Rq) -> Res {
    look(app, false);
    Ok(json!({"text": report(app), "problems": cards(app)}).into())
}

/// 지금 다시 살핀다. 사람이 눌렀으니 기록 파일까지 본다.
fn check(app: &A, _: &Rq) -> Res {
    look(app, true);
    Ok(json!({"problems": cards(app)}).into())
}

fn send(app: &A, rq: &Rq) -> Res {
    let skip: Vec<&str> = rq.q("skip").unwrap_or("").split(',').collect();
    Ok(preview(&report(app), &skip).into())
}

fn fix(app: &A, rq: &Rq) -> Res {
    let body = rq.body()?;
    let run = app.of::<Now>().list.lock().get(body.get("id").map(st).unwrap_or("")).and_then(|p| p.fix);
    match run {
        Some((_, run)) => run(app),
        None => bad(404, "고칠 수 있는 문제가 아니에요."),
    }
}

pub const PIECE: Piece = Piece {
    name: "diag",
    routes: |r| {
        r.get("/diag", show);
        r.post("/diag/check", check);
        r.get("/diag/send", send);
        r.post("/diag/fix", fix);
    },
    state: |app, out| {
        out.insert("problems".into(), json!(cards(app)));
    },
    every: 600,
    tick: |app| look(app, app.of::<Now>().looked.fetch_add(1, Ordering::Relaxed) % DEEP == 0),
    ..Piece::NONE
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn looking_again_takes_down_what_was_solved() {
        let p = crate::testing::Plop::new();
        raise(&p.app, data("data:config", "설정", "설정 파일을 읽지 못했어요.".into()));
        let v = p.call("POST", "/diag/check", json!({})).unwrap();
        assert!(v["problems"].as_array().unwrap().iter().all(|x| x["id"] != "data:config"), "{v}");
    }

    #[test]
    fn what_the_person_leaves_out_is_not_in_the_link() {
        let v = preview("plop 진단 묶음\n판 1\n\n지금 문제 1개\n- [data] 비밀 이야기", &["p1"]);
        assert_eq!((v["parts"].as_array().unwrap().len(), &v["parts"][1]["send"]), (2, &json!(false)));
        assert_eq!(v["text"], "plop 진단 묶음\n판 1");
        assert!(!st(&v["url"]).contains(&url_part("비밀")) && st(&v["url"]).starts_with("https://github.com/"));
    }
}
