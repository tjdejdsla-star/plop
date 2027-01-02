//! 결과를 보며 자리에 남기는 메모(server/diffx.py 의 메모 다시 맡기기): 줄, 글, 화면의 한 점에 적어 두었다가 모아서 같은 일에 이어 시킨다.
use super::followup;
use super::routes::find;
use crate::prelude::*;
use crate::store::Finish;

const MOST: usize = 100;

fn key(job: i64) -> String {
    format!("jobnotes:{job}")
}

fn list(s: &Store, job: i64) -> Vec<Value> {
    s.get(&key(job)).as_array().cloned().unwrap_or_default()
}

fn save(s: &Store, job: i64, all: &[Value]) {
    s.set(&key(job), json!(all[all.len().saturating_sub(MOST)..]));
    s.changed();
}

pub fn show(app: &A, rq: &Rq) -> Res {
    Ok(json!({"notes": list(&app.store, rq.n(0))}).into())
}

pub fn add(app: &A, rq: &Rq) -> Res {
    let (s, id) = (&app.store, find(app, rq)?.i("id"));
    let d = rq.json()?;
    if !["line", "text", "shot"].contains(&st(&d["at"]["kind"])) {
        return bad(400, "at.kind 는 line, text, shot 가운데 하나예요.");
    }
    let say = head(st(&d["say"]).trim(), 2000);
    if say.is_empty() {
        return bad(400, "say 가 비어 있어요.");
    }
    let plain = |v: &Value| v.is_string() || v.is_number();
    let mut at: Map<String, Value> =
        ["kind", "path", "line", "quote", "x", "y"].iter().filter(|k| plain(&d["at"][**k])).map(|k| (k.to_string(), d["at"][*k].clone())).collect();
    if truthy(&d["at"]["old"]) {
        at.insert("old".into(), json!(true)); // 고치기 전의 줄
    }
    let _one = s.lock(); // 번호를 정하고 붙이기를 한 번에
    let mut all = list(s, id);
    if let Some(old) = d["id"].as_i64() {
        let Some(n) = all.iter_mut().find(|n| n["id"] == old && n["state"] == "open") else { return bad(409, "이미 보낸 메모예요.") };
        n["say"] = json!(say);
        let note = n.clone();
        save(s, id, &all);
        return Ok(json!({"ok": true, "note": note, "notes": all}).into());
    }
    let next = all.iter().map(|n| int(&n["id"])).max().unwrap_or(0) + 1;
    let note = json!({"id": next, "at": at, "say": say, "state": "open", "made": now()});
    all.push(note.clone());
    save(s, id, &all);
    Ok(json!({"ok": true, "note": note, "notes": all}).into())
}

/// DELETE /jobs/N/notes: 모두, ?id=n 이면 그 메모 하나.
pub fn clear(app: &A, rq: &Rq) -> Res {
    let (s, id) = (&app.store, find(app, rq)?.i("id"));
    let _one = s.lock();
    let mut left = vec![];
    if let Some(one) = rq.q("id").and_then(|n| n.parse::<i64>().ok()) {
        left = list(s, id);
        left.retain(|n| n["id"] != one);
    }
    save(s, id, &left);
    Ok(json!({"ok": true, "notes": left}).into())
}

/// 아직 보내지 않은 메모를 모아 같은 일에 이어 시킨다.
pub fn send(app: &A, rq: &Rq) -> Res {
    let (s, j) = (&app.store, find(app, rq)?);
    let id = j.i("id");
    let mut all = list(s, id);
    let open: Vec<&Value> = all.iter().filter(|n| n["state"] == "open").collect();
    if open.is_empty() {
        return bad(409, "보낼 메모가 없어요.");
    }
    if ["planning", "queued", "running"].contains(&j.s("status")) {
        return bad(409, "그 일이 아직 하는 중이라 맡기지 못했어요. 끝난 뒤 다시 보내 주세요.");
    }
    let lines: Vec<String> = open.iter().enumerate().map(|(i, n)| format!("{}. {}", i + 1, line(n))).collect();
    let text = format!("결과에 남긴 메모 {}개예요. 하나씩 반영해 고쳐 주세요.\n{}", open.len(), lines.join("\n"));
    followup::say(app, id, &text).map_err(|why| Bad::new(409, why))?;
    crate::drafts::told(s, &j, &text);
    turn(&mut all, "open", "sent");
    save(s, id, &all);
    Ok(json!({"ok": true, "job": id, "notes": all}).into())
}

fn turn(all: &mut [Value], from: &str, to: &str) {
    for n in all.iter_mut().filter(|n| n["state"] == from) {
        n["state"] = json!(to);
    }
}

/// 메모 하나를 AI 가 읽을 한 줄로: [파일 3줄 "인용"] 말
fn line(n: &Value) -> String {
    let at = &n["at"];
    let word = |k: &str| at[k].as_str().map_or_else(|| at[k].to_string(), String::from).replace("null", "");
    let mut place = match st(&at["kind"]) {
        "line" => format!("{} {}{}줄", word("path"), if truthy(&at["old"]) { "고치기 전 " } else { "" }, word("line")),
        "shot" => format!("화면 ({}, {})", word("x"), word("y")),
        _ => String::new(),
    };
    if truthy(&at["quote"]) {
        place += &format!(" \"{}\"", head(&word("quote"), 200));
    }
    let place = place.trim();
    let say = st(&n["say"]);
    if place.is_empty() {
        say.into()
    } else {
        format!("[{place}] {say}")
    }
}

/// 보낸 메모를 반영한 일이 끝났다.
pub fn finished(app: &A, j: &Row, _: &Finish) {
    let mut all = list(&app.store, j.i("id"));
    if all.iter().any(|n| n["state"] == "sent") {
        turn(&mut all, "sent", "done");
        save(&app.store, j.i("id"), &all);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_says_where_it_points() {
        assert_eq!(
            line(&json!({"at": {"kind": "line", "path": "a.rs", "line": 3, "quote": "let x"}, "say": "이름을 바꿔 줘"})),
            "[a.rs 3줄 \"let x\"] 이름을 바꿔 줘"
        );
        assert_eq!(line(&json!({"at": {"kind": "shot", "x": 10, "y": 20.5}, "say": "더 크게"})), "[화면 (10, 20.5)] 더 크게");
        assert_eq!(line(&json!({"at": {"kind": "text"}, "say": "짧게"})), "짧게");
    }
}
