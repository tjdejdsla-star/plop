//! 시안 하나를 고르거나 다시 만들게 한다(server/drafts.py 의 pick·said_key). 같은 일을 그 말로 다시 줄 세운다.
use super::{read::close, want, words, Item, Rec};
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
        return Ok(skip(app, rq.n(0), off, d.get("round"), d.get("shown"))?.into());
    }
    let word = |k: &str| d.get(k).and_then(Value::as_str).unwrap_or("").trim().to_uppercase();
    let key = word("key");
    let note = d.get("note").and_then(Value::as_str).unwrap_or("");
    let choice = if d.get("again") == Some(&json!(true)) { Choice::Again } else { Choice::Take(&key) };
    Ok(take(app, rq.n(0), choice, note, d.get("round"))?.into())
}

fn already(rec: &Rec) -> Result<Value, Bad> {
    match &rec.picked {
        Some(_) if rec.choices.len() > 1 => bad(409, super::PICKED_PER_TOPIC),
        Some(k) => bad(409, format!("이미 {k}안으로 이어서 하고 있어요.")),
        None => bad(409, "이미 다시 만들고 있어요."),
    }
}

fn skip(app: &A, id: i64, off: bool, round: Option<&Value>, shown: Option<&Value>) -> Result<Value, Bad> {
    let turn = app.of::<Turn>();
    let _one = turn.0.lock();
    let s = &app.store;
    let (Some(j), Some(rec)) = (s.job(id), Rec::of(s, id)) else { return bad(404, "고를 시안이 없어요.") };
    if !rec.open(j.s("status")) {
        return already(&rec);
    }
    if ["planning", "queued", "running"].contains(&j.s("status")) {
        return bad(409, "이 일은 아직 하는 중이에요.");
    }
    if round.is_some_and(|v| v.as_i64() != Some(rec.round.max(1))) {
        return bad(409, "시안이 바뀌었어요. 새 시안을 확인해 주세요.");
    }
    // ‘다시 고르기’는 본 판과 서버가 검증한 키가 같을 때만 연다. 클라이언트가 경로나 이름을 보낼 수 없다.
    if let Some(keys) = shown {
        let ready = super::groups::resumable(s, &j, &rec);
        let Some(ready) = ready.filter(|r| !off && round.is_some() && keys == &json!(r.items.iter().map(|it| &it.key).collect::<Vec<_>>())) else {
            return bad(409, "시안이 바뀌었어요. 새 시안을 확인해 주세요.");
        };
        ready.save(s, id);
    }
    crate::turn::close::set(s, &format!("job:{id}"), off);
    super::closed(s, id, off);
    if off {
        crate::turn::looked(s, Some(id));
    }
    let mut out = json!({"ok": true, "skipped": off, "job": id});
    if shown.is_some() {
        out["say"] = json!("시안을 다시 열었어요");
    }
    Ok(out)
}

fn take(app: &A, id: i64, choice: Choice, note: &str, round: Option<&Value>) -> Result<Value, Bad> {
    let turn = app.of::<Turn>();
    let _one = turn.0.lock();
    let s = &app.store;
    let (Some(j), Some(mut rec)) = (s.job(id), Rec::of(s, id)) else { return bad(404, "고를 시안이 없어요.") };
    if !rec.open(j.s("status")) {
        return already(&rec);
    }
    if ["planning", "queued", "running"].contains(&j.s("status")) {
        return bad(409, "이 일은 아직 하는 중이에요.");
    }
    if crate::turn::close::Closed::read(s).has(&format!("job:{id}"), j.f("finished").max(rec.at)) {
        return bad(409, "넘어간 시안이에요. 다시 고르기를 먼저 눌러 주세요.");
    }
    // 다시 만들어도 같은 A·B가 올 수 있다. 고른 판과 지금 판을 잠금 안에서 대조한다.
    if round.is_some_and(|v| v.as_i64() != Some(rec.round.max(1))) {
        return bad(409, "시안이 바뀌었어요. 새 시안을 확인해 주세요.");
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
            if !rec.choose(&it, &note)? {
                rec.save(s, id);
                s.changed();
                return Ok(json!({"ok": true, "job": id, "pending": true, "say": "다음 주제의 시안을 골라 주세요."}));
            }
            let Item { key, name, .. } = &it;
            let many = !rec.choices.is_empty();
            let mut result = json!({"ok": true, "picked": key, "name": name, "job": id});
            if many {
                result["say"] = json!(super::PICKED_PER_TOPIC);
            }
            (
                if many { rec.instructions(id) } else { words::picked(id, &it, &note) },
                if many { "고른 시안으로 마무리".into() } else { format!("{key}안으로 마무리") },
                if many {
                    format!("고른 시안: {}", rec.selection())
                } else {
                    format!("고른 시안: {key}안 「{name}」. 이 안으로 이어서 마무리해요.")
                },
                json!({"to": "job", "job": id, "act": "pick", "key": key}),
                result,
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
    (rec.told, rec.skipped) = (false, false);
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
static NOT_PICK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(?:은|는|을|를|이|가|으?로)?\s*(?:말고|빼고|아니|대신|싫|별로|(?:선택|확정|결정|진행|마무리)?\s*하지\s*[마말])").unwrap());

/// 이름만 답하거나 마음에 든다고 한 말. "A안이 좋아, 이 느낌으로 더 그려 줘"는 끝까지 읽는다.
static SHORT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\s*(?:으?로|(?:이|가)?\s*(?:(?:제일|가장|더)\s*)?(?:좋아|좋네|좋다|괜찮아|마음에\s*들어|맘에\s*들어|나아))?\s*(?:이?요)?[.!~\s]*$").unwrap()
});
/// 선택 뒤에 덧붙일 말은 허용하되 "할지"나 "해서"를 "할게"나 "해 줘"로 읽지 않는다.
static SETTLED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?x)^(?:
            으?로\s*(?:하자|하고|(?:할|갈)(?:게|래)요?|해(?:요|\s*줘요?|\s*주세요)?|가자|가고|갑시다)
            | (?:으?로|을|를)?\s*(?:최종\s*)?
              (?:(?:선택|확정|결정|채택|마무리|진행|부탁)(?:하고|하자|할게요?|합니다|해(?:요|서|\s*줘요?|\s*주세요)?)?
                 |정하자|정하고|(?:정할|고를)(?:게|래)요?|(?:정해|골라)(?:요|서|\s*줘요?|\s*주세요)?)
        )(?:$|[\s,.!~])",
    )
    .unwrap()
});
static FINISH: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"마무리\s*(?:해|하자|해\s*줘|해\s*주세요)?[.!~\s]*$").unwrap());
static ANOTHER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?:새로운|새|다른|추가|여러)\s*(?:시안|버전|후보)|(?:시안|버전|후보)\s*(?:을|를|도)?\s*(?:더|추가|다시)").unwrap());

/// 이름을 언급한 것만으로는 확정하지 않는다. 새 시안을 요청하면 수정 차례로 넘긴다.
fn said(text: &str, items: &[Item]) -> Option<String> {
    let key = |c: &regex::Captures| {
        if let Some(m) = c.get(1).or(c.get(2)) {
            return items.iter().find(|i| i.key.eq_ignore_ascii_case(m.as_str())).map(|i| i.key.clone());
        }
        let word = c.get(3)?.as_str();
        let n = ["첫", "두", "세", "네", "다섯"].iter().position(|w| *w == word).map(|n| n + 1).or_else(|| word.parse().ok())?;
        items.get(n - 1).map(|i| i.key.clone())
    };
    let mut finish = None;
    for c in SAID.captures_iter(text) {
        let name = c.get(0)?;
        let tail = text[name.end()..].trim_start();
        let Some(k) = key(&c) else { continue };
        // "시안 두 개 중 A안"의 수는 앞 시안 수다. 이름 뒤에 새로 청한 수와 가른다.
        if NOT_PICK.is_match(tail) || ANOTHER.is_match(tail) || want::wanted(tail).is_some() {
            continue;
        }
        if SETTLED.is_match(tail) || SHORT.is_match(tail) && !want::changes(&text[..name.start()]) {
            return Some(k);
        }
        // "A안에 B안 색을 넣어서 마무리"는 받는 쪽인 A를 고른 것이다.
        if finish.is_none() && FINISH.is_match(tail) {
            finish = Some(k);
        }
    }
    finish
}

/// 글에 이 시안들 가운데 하나가 글자로 처음 나오는 자리("B안").
pub(super) fn named(text: &str, rec: &Rec) -> Option<usize> {
    let own = |c: &regex::Captures| c.get(1).or(c.get(2)).is_some_and(|m| rec.all().any(|i| i.key.eq_ignore_ascii_case(m.as_str())));
    SAID.captures_iter(text).find(own).and_then(|c| c.get(0)).map(|m| m.start())
}

/// 끝난 시안 일에 이어 시킨 말이 하나를 고른 말이면 고른 것으로 하고 그 글자를 돌려준다.
pub fn heard(app: &A, id: i64, text: &str) -> Option<String> {
    let rec = Rec::of(&app.store, id).filter(|r| r.state == "open")?;
    let key = said(text, &rec.current())?;
    take(app, id, Choice::Take(&key), text, Some(&json!(rec.round.max(1)))).ok().map(|_| key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reference_for_more_or_revised_drafts_is_not_a_pick() {
        let items = ["A", "B"].map(|k| Item { key: k.into(), ..Default::default() });
        let requests = [
            "A안 느낌으로 새 시안 두 개 더 추가해 줘",
            "b안 참고해서 3개 더",
            "두 번째 거 느낌으로 시안 여섯 가지 보여 줘",
            "시안 A로 다른 버전도 만들어 줘",
            "A안으로 하나 더 만들어 줘",
            "B안으로 하고 시안 두 개 더 보고 싶어",
            "B안으로 하고 두 가지 더 만들어 줘",
            "B안으로 하고 다른 버전도 그려 줘",
            "A안 느낌으로 다시 그려 줘",
            "B안 제목을 크게 고쳐 줘",
            "첫 번째 시안에서 글씨만 키워 줘",
            "A안으로 하되 더 다듬자",
            "A안으로 해서 더 다듬어 봐",
            "A안으로 할지 보게 제목을 좀 고쳐 줘",
            "A안으로 진행하지 말고 조금 더 다듬자",
            "A안으로 해도 될까?",
            "B안으로 하자. 새로운 버전도 그려 줘",
            "A안으로 확정하지 말고 조금 더 다듬자",
            "시안 두 개 더 추가해 줘. 참고할 건 A안",
            "A안을 수정해서 다시 보여 줘",
            "A안이랑 B안 색을 바꿔 줘",
            "A안이 더 낫나?",
        ];
        let picked: Vec<_> = requests.iter().filter_map(|t| Some((*t, said(t, &items)?))).collect();
        assert!(picked.is_empty(), "{picked:?}");
    }

    #[test]
    fn a_draft_can_be_named_in_words() {
        let items: Vec<Item> = ["A", "B", "G"].iter().map(|k| Item { key: k.to_string(), ..Default::default() }).collect();
        let said = |t: &str| said(t, &items);
        assert_eq!(said("b안으로 해 줘").as_deref(), Some("B"));
        assert_eq!(said("B안으로 할게요").as_deref(), Some("B"));
        assert_eq!(said("B안으로 진행해 주세요").as_deref(), Some("B"));
        assert_eq!(said("시안 G 가 좋아").as_deref(), Some("G"));
        assert_eq!(said("두 번째 거로 해 줘").as_deref(), Some("B"));
        assert_eq!(said("B 버전 말고 A안").as_deref(), Some("A"));
        assert_eq!(said("2번 줄 고쳐 줘"), None);
        assert_eq!(said("PLAN 안을 다시 봐 줘"), None);
        assert_eq!(said("A안에 B안 색을 넣어서 마무리해 줘").as_deref(), Some("A"));
        assert_eq!(said("B안으로 하고 버튼 하나 더 넣어 줘").as_deref(), Some("B"));
        assert_eq!(said("B안으로 하고 버튼 두 개 더 추가해 줘").as_deref(), Some("B"));
        assert_eq!(said("A안을 골라서 제목만 수정해 줘").as_deref(), Some("A"));
        assert_eq!(said("A안 느낌을 살려서 B안으로 확정해 줘").as_deref(), Some("B"));
        assert_eq!(said("두 번째 안으로").as_deref(), Some("B"));
        assert_eq!(said("시안 두 개 중 B안으로 해 줘").as_deref(), Some("B"));
        assert_eq!(said("A안으로 하고 글자를 모두 더 크게 해 줘").as_deref(), Some("A"));
        for more in
            ["B안 같은 느낌으로 하나 더 보여 줘", "A안이랑 B안 둘 다 더 진하게 고쳐 줘", "A, B안 글자를 더 크게 바꿔 줘", "A안 말고 다른 느낌으로 한 개만 더"]
        {
            assert_eq!(said(more), None, "{more}");
        }
    }
}
