//! 터미널의 주소. 답의 칸은 server/term.py 와 같고, 껍데기 고르기(shells, shell)와 폴더의 명령(scripts)이 더 있다.
use super::{output, scripts, shell, tty::Term, ws, Terms};
use crate::prelude::*;
use std::sync::Arc;
use std::time::Duration;

/// 새 글을 기다려 주는 최대(초).
const PATIENCE: f64 = 25.0;

pub fn routes(r: &mut Router) {
    r.get("/term", list);
    r.post("/term", open);
    r.get("/term/scripts", scripts);
    r.get("/term/job/{n}", job);
    r.get("/term/{s}", read);
    r.post("/term/{s}", rename);
    r.get("/term/{s}/ws", connect);
    r.post("/term/{s}/input", input);
    r.post("/term/{s}/resize", resize);
    r.post("/term/{s}/close", close);
    r.post("/internal/term/{s}/ai", ai);
}

fn term(app: &A, rq: &Rq) -> Result<Arc<Term>, Bad> {
    app.of::<Terms>().get(rq.s(0))
}

/// 창의 크기. 적지 않으면 보통 크기, 너무 작거나 크면 알맞게.
pub fn size(v: &Value) -> Result<(u16, u16), Bad> {
    let one = |k: &str, usual: i64, least: i64, most: i64| match &v[k] {
        Value::Null => Ok(usual),
        Value::String(s) if s.trim().parse::<i64>().is_err() => bad(400, "cols·rows 는 숫자예요."),
        n if n.is_number() || n.is_string() => Ok(if int(n) == 0 { usual } else { int(n) }.clamp(least, most)),
        _ => bad(400, "cols·rows 는 숫자예요."),
    };
    Ok((one("cols", 100, 20, 500)? as u16, one("rows", 30, 5, 200)? as u16))
}

fn list(app: &A, _: &Rq) -> Res {
    let shells: Vec<Value> = shell::all().iter().map(|s| json!({"id": s.id, "name": s.name})).collect();
    Ok(json!({"terms": app.of::<Terms>().list(), "shells": shells}).into())
}

/// 새 터미널을 열며 바로 돌릴 수 있는 명령.
fn scripts(app: &A, rq: &Rq) -> Res {
    let dir = crate::result::folder_at(app, rq.q("where").unwrap_or(""))?;
    let found: Vec<Value> = scripts::list(&dir).iter().map(|s| json!({"name": s.name, "cmd": s.cmd, "from": s.from})).collect();
    Ok(json!({"dir": dir.to_string_lossy(), "scripts": found}).into())
}

fn open(app: &A, rq: &Rq) -> Res {
    let v = rq.json()?;
    let size = size(&v)?;
    let shell = super::shell(st(&v["shell"]))?;
    let place = st(&v["where"]);
    // 프로젝트에 정해 둔 첫 명령(가상 환경 켜기 등)은 사람이 적은 것만 돌린다. 받아 온 저장소의 것은 아니다
    let first = place.strip_prefix("project:").map(|p| crate::project::rules::own(p)["term"].clone()).unwrap_or_default();
    let run = [st(&v["run"]), st(&first)].into_iter().find(|c| !c.is_empty()).unwrap_or("");
    let t = super::open(app, place, st(&v["title"]), size, shell, run)?;
    Ok(json!({"id": t.id, "cwd": t.cwd.to_string_lossy(), "title": t.title(), "where": t.place}).into())
}

/// 어디서부터(since), 새 글을 얼마나 기다릴까(wait).
fn from(rq: &Rq) -> Result<(i64, Duration), Bad> {
    let number = |k: &str, usual: f64| match rq.q(k).map(str::parse::<f64>) {
        None => Ok(usual),
        Some(Ok(n)) if n.is_finite() => Ok(n),
        _ => bad(400, "since·wait 는 숫자예요."),
    };
    Ok((number("since", 0.0)? as i64, Duration::from_secs_f64(number("wait", PATIENCE)?.clamp(0.0, PATIENCE))))
}

fn read(app: &A, rq: &Rq) -> Res {
    let t = term(app, rq)?;
    let (since, wait) = from(rq)?;
    t.wait(since, wait);
    Ok(t.read(since).into())
}

/// 맡긴 일이 낸 글.
fn job(app: &A, rq: &Rq) -> Res {
    let (since, wait) = from(rq)?;
    Ok(match output::read(app, rq.n(0), since.max(0) as u64, wait) {
        Some(s) => json!({"data": s.text, "next": s.next, "alive": s.alive, "exit": s.exit}),
        None => json!({"data": "", "next": 0, "alive": false, "exit": null, "gone": true}),
    }
    .into())
}

fn rename(app: &A, rq: &Rq) -> Res {
    let title = head(&one_line(st(&rq.json()?["title"])), 60);
    if title.is_empty() {
        return bad(400, "title 이 비어 있어요.");
    }
    let t = term(app, rq)?;
    t.rename(&title);
    Ok(t.view().into())
}

fn input(app: &A, rq: &Rq) -> Res {
    let v = rq.json()?;
    let Some(text) = v["data"].as_str() else { return bad(400, "data 는 글이에요.") };
    term(app, rq)?.write(text).map_err(|e| Bad::new(409, e))?;
    ok()
}

fn resize(app: &A, rq: &Rq) -> Res {
    let (cols, rows) = size(&rq.json()?)?;
    term(app, rq)?.resize(cols, rows);
    ok()
}

fn close(app: &A, rq: &Rq) -> Res {
    let t = term(app, rq)?;
    t.close();
    Ok(json!({"ok": true, "alive": t.alive()}).into())
}

/// 이 터미널에서 띄운 AI 가 끝났거나 사람을 기다린다.
fn ai(app: &A, rq: &Rq) -> Res {
    let v = rq.json()?;
    let state = Some(st(&v["state"])).filter(|s| ["done", "waiting"].contains(s)).unwrap_or("");
    term(app, rq)?.set_ai(state);
    ok()
}

/// 화면과 바로 잇는다. 글쇠를 보낼 수 있는 길이라 이 PC 의 plop 화면에서 온 것만 받는다.
fn connect(app: &A, rq: &Rq) -> Res {
    let t = term(app, rq)?;
    if !rq.from_own_screen() {
        return bad(403, "다른 사이트에서 연 연결은 받지 않아요.");
    }
    if !rq.header("upgrade").is_some_and(|u| u.eq_ignore_ascii_case("websocket")) {
        return bad(400, "웹소켓으로 붙어 주세요. 아니면 GET /term/<id>?since= 를 써요.");
    }
    let since = rq.q("since").and_then(|s| s.parse().ok()).unwrap_or(0);
    Ok(Reply::Socket(Box::new(move |socket| Box::pin(ws::talk(t, socket, since)))))
}
