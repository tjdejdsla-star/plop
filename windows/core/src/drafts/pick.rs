//! 시안 하나를 고르거나 다시 만들게 한다(server/drafts.py 의 pick·said_key). 같은 일을 그 말로 다시 줄 세운다.
use super::{read::close, words, Item, Rec};
use crate::prelude::*;
use crate::{lastask, talk, work};
use parking_lot::Mutex;
use regex::Regex;
use std::sync::LazyLock;

/// 거의 같이 두 번 눌러도 한 번만 고른다.
#[derive(Default)]
struct Turn(Mutex<()>);

/// 사람이 한 것.
enum Choice<'a> {
    Take(&'a str),
    Again,
}

pub fn pick(app: &A, rq: &Rq) -> Res {
    let d = rq.body()?;
    if let Some(off) = d.get("skip").and_then(Value::as_bool) {
        return Ok(skip(app, rq.n(0), off, d.get("round"))?.into());
    }
    let word = |k: &str| d.get(k).and_then(Value::as_str).unwrap_or("").trim().to_uppercase();
    let key = word("key");
    let note = d.get("note").and_then(Value::as_str).unwrap_or("");
    let choice = if d.get("again") == Some(&json!(true)) { Choice::Again } else { Choice::Take(&key) };
    Ok(take(app, rq.n(0), choice, note)?.into())
}

fn skip(app: &A, id: i64, off: bool, round: Option<&Value>) -> Result<Value, Bad> {
    let turn = app.of::<Turn>();
    let _one = turn.0.lock();
    let s = &app.store;
    let (Some(j), Some(rec)) = (s.job(id), Rec::of(s, id)) else { return bad(404, "고를 시안이 없어요.") };
    if !rec.open(j.s("status")) {
        return match &rec.picked {
            Some(k) => bad(409, format!("이미 {k}안으로 이어서 하고 있어요.")),
            None => bad(409, "이미 다시 만들고 있어요."),
        };
    }
    if ["planning", "queued", "running"].contains(&j.s("status")) {
        return bad(409, "이 일은 아직 하는 중이에요.");
    }
    if round.is_some_and(|v| v.as_i64() != Some(rec.round.max(1))) {
        return bad(409, "시안이 바뀌었어요. 새 시안을 확인해 주세요.");
    }
    crate::turn::close::set(s, &format!("job:{id}"), off);
    super::closed(s, id, off);
    if off {
        crate::turn::looked(s, Some(id));
    }
    Ok(json!({"ok": true, "skipped": off, "job": id}))
}

fn take(app: &A, id: i64, choice: Choice, note: &str) -> Result<Value, Bad> {
    let turn = app.of::<Turn>();
    let _one = turn.0.lock();
    let s = &app.store;
    let (Some(j), Some(mut rec)) = (s.job(id), Rec::of(s, id)) else { return bad(404, "고를 시안이 없어요.") };
    if !rec.open(j.s("status")) {
        return match &rec.picked {
            Some(k) => bad(409, format!("이미 {k}안으로 이어서 하고 있어요.")),
            None => bad(409, "이미 다시 만들고 있어요."),
        };
    }
    if ["planning", "queued", "running"].contains(&j.s("status")) {
        return bad(409, "이 일은 아직 하는 중이에요.");
    }
    let note = head(&one_line(note), 600);
    let (said, label, line, trace, out) = match choice {
        Choice::Again => (
            words::again(id, &rec, &note),
            "시안 다시 만들기".to_string(),
            "시안을 다시 만들어요.".to_string(),
            json!({"to": "job", "job": id, "act": "again"}),
            json!({"ok": true, "again": true, "job": id}),
        ),
        Choice::Take(key) => {
            let Some(it) = rec.item(key).cloned() else { return bad(400, "그런 시안이 없어요.") };
            let Item { key, name, .. } = &it;
            (
                words::picked(id, &it, &note),
                format!("{key}안으로 마무리"),
                format!("고른 시안: {key}안 「{name}」. 이 안으로 이어서 마무리해요."),
                json!({"to": "job", "job": id, "act": "pick", "key": key}),
                json!({"ok": true, "picked": key, "name": name, "job": id}),
            )
        }
    };
    lastask::heard(s, &j, &said);
    if !s.requeue_followup(&j, &said, Some(&label), json!({"error": null, "finished": null})) {
        return bad(409, "그사이 이 일의 상태가 바뀌었어요. 다시 해 주세요.");
    }
    rec.picked = trace["key"].as_str().map(String::from);
    rec.picked_at = rec.picked.is_some().then(now);
    rec.state = if rec.picked.is_some() { "picked" } else { "again" }.into();
    rec.note = Some(note.clone()).filter(|n| !n.is_empty());
    rec.save(s, id);
    close(s, &rec);
    s.note_quiet(id, &line);
    let more = if note.is_empty() { String::new() } else { format!(" ({})", head(&note, 80)) };
    talk::tell(app, id, &format!("「{}」 {line}{more}", j.s("title")), json!({"trace": trace}));
    work::kick(app);
    Ok(out)
}

static SAID: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"([A-Za-z]+)\s*(?:안|시안|번|버전)|(?:시안|안)\s*([A-Za-z]+)|([1-5]|첫|두|세|네|다섯)\s*(?:번째|번)\s*(?:시안|안|거|것)").unwrap()
});
/// "B 버전 말고"는 고른 말이 아니다
static NOT_PICK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*(?:은|는|을|를|이|가)?\s*(?:말고|빼고|아니|대신|싫|별로)").unwrap());

/// 글에서 고른 시안("B안으로", "두 번째 거"). 모르면 None.
fn said(text: &str, items: &[Item]) -> Option<String> {
    let key = |c: &regex::Captures| {
        if let Some(m) = c.get(1).or(c.get(2)) {
            return items.iter().find(|i| i.key.eq_ignore_ascii_case(m.as_str())).map(|i| i.key.clone());
        }
        let word = c.get(3)?.as_str();
        let n = ["첫", "두", "세", "네", "다섯"].iter().position(|w| *w == word).map(|n| n + 1).or_else(|| word.parse().ok())?;
        items.get(n - 1).map(|i| i.key.clone())
    };
    SAID.captures_iter(text).filter(|c| !NOT_PICK.is_match(&text[c.get(0).map_or(0, |m| m.end())..])).find_map(|c| key(&c))
}

/// 끝난 시안 일에 이어 시킨 말이 하나를 고른 말이면 고른 것으로 하고 그 글자를 돌려준다.
pub fn heard(app: &A, id: i64, text: &str) -> Option<String> {
    let rec = Rec::of(&app.store, id).filter(|r| r.state == "open")?;
    let key = said(text, &rec.items)?;
    take(app, id, Choice::Take(&key), text).ok().map(|_| key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_draft_can_be_named_in_words() {
        let items: Vec<Item> = ["A", "B", "G"].iter().map(|k| Item { key: k.to_string(), ..Default::default() }).collect();
        let said = |t: &str| said(t, &items);
        assert_eq!(said("b안으로 해 줘").as_deref(), Some("B"));
        assert_eq!(said("시안 G 가 좋아").as_deref(), Some("G"));
        assert_eq!(said("두 번째 거로 해 줘").as_deref(), Some("B"));
        assert_eq!(said("B 버전 말고 A안").as_deref(), Some("A"));
        assert_eq!(said("2번 줄 고쳐 줘"), None);
        assert_eq!(said("PLAN 안을 다시 봐 줘"), None);
    }
}
