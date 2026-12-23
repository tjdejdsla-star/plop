//! 대화와 잇는 자리(server/memo.py take·take_shared, server/linkmemo.py learn·parse_marker, server/keep.py): 말에서 담을 것을 알아보고, 답에 적힌 표시를 읽는다.
use super::link::{self, Kind};
use super::save::{self, Draft, New};
use super::{desk, offers, words};
use crate::prelude::*;
use crate::{rules, threads};
use regex::Regex;
use std::sync::LazyLock;

const LINK: &str = "[링크메모]";
const OFFER: &str = "[적용제안]";
/// 답 하나에서 담는 링크 수
const LEARN: usize = 3;
/// 프로젝트에 쓰려고 보낸 말
static APPLIES: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"적용|반영|넣어\s*줘|붙여\s*줘|도입|고쳐\s*줘|구현|만들어\s*줘|바꿔\s*줘").expect("고정 정규식"));

// ---------------------------------------------------------------- 조용히 담기
/// 링크만 던졌거나 메모로 적어 달라는 말이면 담고, 화면에 줄 답을 준다. 아니면 None(대화 AI 가 읽는다).
/// text 는 말풍선에 남길 글, bare 는 프로젝트 표시를 뗀 글. by_ai 는 대화 AI 가 이 말을 읽을 수 있는가.
pub fn take(app: &A, text: &str, bare: &str, by_ai: bool, thread: Option<i64>) -> Option<Value> {
    let c = desk::conf();
    if !c.on || !c.quiet {
        return None;
    }
    // "메모: …" 말고는("아까 그거 메모해 둬") 대화 AI 가 앞뒤를 읽고 넘긴다
    let what = if !link::find(bare).is_empty() {
        (words::thrown(bare) || words::asks_to_keep(bare, by_ai)).then(|| bare.to_string())
    } else {
        words::marked(bare).or_else(|| if by_ai { None } else { words::noted(bare) })
    }?;
    Some(keep(app, text, New { text: &what, ..Default::default() }, thread))
}

/// 담고, 내 말과 plop 의 답을 대화에 남긴다.
fn keep(app: &A, said: &str, new: New, thread: Option<i64>) -> Value {
    let s = &app.store;
    let me = s.add_talk("me", said, true, json!({}));
    let got = save::capture(s, New { talk: Some(me), ..new });
    let (ids, say) = got.map_or_else(|why| (vec![], why), |k| (k.ids, k.say));
    let extra = ids.first().map_or(json!({}), |id| json!({"memo": {"id": id, "n": ids.len()}}));
    let reply = s.add_talk("hub", say, true, extra);
    for id in [me, reply] {
        if let Some(t) = thread {
            threads::attach(s, "talk", id, t);
        }
    }
    s.changed();
    desk::poke(app);
    json!({"parts": [], "memo": if ids.is_empty() { "fail" } else { "keep" }, "memo_ids": ids, "talk": {"id": me, "reply_id": reply}})
}

/// 공유 창에서 온 것: 링크와 '왜 담는지' 한 줄. 말이 있어도 일로 나누지 않고 메모로 담는다.
pub fn shared(app: &A, text: &str, why: &str, files: Vec<Value>) -> Value {
    let (s, why) = (&app.store, head(&one_line(why), 300));
    let said = if why.is_empty() { text.to_string() } else { format!("{text}\n{why}") };
    let mut out = keep(app, &said, New { text, files, ..Default::default() }, None);
    let ids: Vec<i64> = out["memo_ids"].as_array().into_iter().flatten().map(int).collect();
    if !why.is_empty() {
        for id in &ids {
            note_why(s, *id, &why);
        }
        s.changed();
    }
    let reply = s.one("SELECT text FROM talk WHERE id=?", [int(&out["talk"]["reply_id"])]);
    out["say"] = json!(reply.map(|r| r.s("text").to_string()).unwrap_or_default());
    out["memo_id"] = json!(ids.first());
    out
}

/// 보낸 까닭을 적는다. 전에 담은 것이면 있던 말 뒤에 잇는다.
fn note_why(s: &Store, id: i64, why: &str) {
    let Some(m) = super::table::row(s, id) else { return };
    let old = m.s("body");
    if old.contains(why) && m.s("reason") == why {
        return;
    }
    let body = if old.is_empty() || m.s("state") == "reading" { why.to_string() } else { format!("{old} {why}") };
    super::table::set(s, id, json!({"body": body, "reason": why}));
}

/// 간직해 달라는 줄(`[적어 두기] …`)을 메모로 담고, 어디에 적었는지 말한다.
pub fn put(app: &A, line: &str) -> String {
    let s = &app.store;
    let line = rules::strip_tag(line).0;
    let marked = words::marked(line);
    let text = marked.as_deref().unwrap_or(line);
    // "할 일: 빨래 돌리기" 는 제목만 "빨래 돌리기" 로, 적은 말은 그대로 둔다
    let title = Some(rules::mine_title(text)).filter(|t| !t.is_empty()).unwrap_or(head(&one_line(text), 70));
    let said = match save::capture(s, New { text, ..Default::default() }) {
        Err(why) => return why.into(),
        Ok(k) => k,
    };
    let one = said.ids.first().filter(|_| !said.again && link::find(text).is_empty());
    if let Some(id) = one {
        super::table::set(s, *id, json!({"title": title}));
    }
    s.changed();
    desk::poke(app);
    noted(&title)
}

/// 어디에 적었는지 하는 말.
pub fn noted(title: &str) -> String {
    format!("메모에 담았어요. {title}")
}

// ---------------------------------------------------------------- 답에 적힌 표시
/// 답 끝의 `[링크메모] 적용|메모 | 제목 | 보낸 이유 | 프로젝트 | 적용 제안 | 태그` 와 `[적용제안] 프로젝트 | 할 일 | 효과`.
#[derive(Debug, Default, PartialEq)]
struct Marks {
    apply: Option<bool>,
    title: String,
    intent: String,
    program: String,
    plan: String,
    summary: String,
    source: String,
    tags: Vec<String>,
    offers: Vec<Value>,
}

fn marks(answer: &str) -> Option<Marks> {
    let bare = |l: &str| l.trim().trim_start_matches(['-', '*', '•', '`', ' ']).trim_end_matches(['`', '*']).to_string();
    let after =
        |mark: &str| answer.lines().map(bare).filter_map(|l| l.strip_prefix(mark).map(|r| r.trim().to_string())).filter(|r| !r.is_empty()).collect::<Vec<_>>();
    let (link, more) = (after(LINK).into_iter().next(), after(OFFER));
    if link.is_none() && more.is_empty() {
        return None;
    }
    let mut out = link
        .map(|l| if l.starts_with('{') { of_json(&crate::util::parse(&l)) } else { of_line(&l) })
        .unwrap_or(Marks { apply: Some(true), ..Default::default() });
    let more: Vec<Value> = more.into_iter().map(Value::String).collect();
    out.offers = offers::clean(out.offers.iter().chain(&more));
    Some(out)
}

fn of_line(line: &str) -> Marks {
    let cells: Vec<&str> = line.split('|').collect();
    let cell = |i: usize, most: usize| offers::clean_field(cells.get(i).unwrap_or(&""), most);
    let apply = cell(0, 20).to_lowercase();
    let tags = cells.get(5).unwrap_or(&"").split([',', '，', '#', '·', '/']).map(|t| t.trim().to_string()).collect();
    Marks {
        apply: Some(apply.contains("적용") || apply.contains("apply")),
        title: cell(1, 80),
        intent: cell(2, 220),
        program: cell(3, 40),
        plan: cell(4, 220),
        tags,
        ..Default::default()
    }
}

fn of_json(d: &Value) -> Marks {
    let text = |keys: &[&str], most: usize| offers::clean_field(keys.iter().map(|k| st(&d[*k])).find(|v| !v.is_empty()).unwrap_or(""), most);
    let tags = d["tags"].as_array().map(|a| a.iter().map(|t| st(t).to_string()).collect());
    Marks {
        apply: Some(["apply", "적용"].contains(&st(&d["action"]).trim())),
        title: text(&["title"], 80),
        intent: text(&["intent"], 220),
        program: text(&["program"], 40),
        plan: text(&["apply", "apply_plan"], 220),
        summary: text(&["summary"], 320),
        source: text(&["source"], 48),
        tags: tags.unwrap_or_else(|| st(&d["tags"]).split([',', '#', '/']).map(|t| t.trim().to_string()).collect()),
        offers: d["proposals"].as_array().cloned().unwrap_or_default(),
    }
}

/// 링크가 든 말의 답에서 메모를 남긴다. AI 가 표시를 빠뜨렸어도 링크가 있었으면 답의 앞부분으로 적는다.
/// 돌려주는 것은 말풍선에 붙일 링크 카드.
pub fn learn(app: &A, said: &str, shown: &str, whole: &str, talk: Option<i64>) -> Option<Value> {
    if !desk::conf().on {
        return None;
    }
    let (s, mark, mut urls) = (&app.store, marks(whole), link::find(said));
    if urls.is_empty() && mark.as_ref().is_none_or(|m| m.title.is_empty()) {
        return None;
    }
    urls.truncate(LEARN);
    let (mut mark, words) = (mark.unwrap_or_default(), link::rest(said));
    let mut first = None;
    for url in if urls.is_empty() { vec![String::new()] } else { urls } {
        let draft = draft(s, std::mem::take(&mut mark), &url, &words, shown, talk);
        if let Ok(put) = save::put(s, draft) {
            if !put.again {
                super::table::log(s, put.id, "담았어요.");
            }
            super::think::again(s, put.id);
            first = first.or(Some(put.id));
        }
    }
    desk::poke(app);
    let m = super::table::row(s, first?)?;
    // 말풍선에는 담아 둔 링크라는 것만 보인다. 따져 본 것은 메모에서 본다
    Some(
        json!({"id": m.i("id"), "title": m.s("title"), "kind": m.s("kind"), "kind_label": Kind::named(m.s("kind")).map_or("링크", Kind::label), "url": m.s("url"),
        "intent": m.s("intent"), "program": m.s("program"), "action": "memo", "apply_plan": "", "proposals": [], "tags": m.json("tags")}),
    )
}

/// 표시에 적힌 것으로 채우고, 빈 칸은 말과 답에서 어림한다.
fn draft(s: &Store, m: Marks, url: &str, words: &str, shown: &str, talk: Option<i64>) -> Draft {
    let or = |a: String, b: String| if a.is_empty() { b } else { a };
    let lines: Vec<String> =
        shown.lines().map(|l| l.trim().trim_start_matches(['-', '•', ' ']).trim().to_string()).filter(|l| !l.is_empty() && !l.starts_with('[')).collect();
    let kind = if url.is_empty() { Kind::Note } else { Kind::of(url) };
    let program = or(m.program, or(m.offers.first().map(|o| st(&o["program"]).to_string()).unwrap_or_default(), offers::named_in(s, words)));
    let head_line = lines.first().and_then(|l| l.split(". ").next()).unwrap_or("").to_string();
    let intent = match (program.is_empty(), words.is_empty()) {
        (false, false) => format!("{program}에 참고·적용하려고 보낸 자료 ({words})"),
        (false, true) => format!("{program}에 적용하거나 참고할 만한 {} 자료", kind.label()),
        (true, false) => words.to_string(),
        (true, true) => format!("필요할 때 꺼내 쓰려고 보낸 {} 자료", kind.label()),
    };
    let mut tags = m.tags;
    tags.push(kind.label().into());
    tags.push(program.clone());
    Draft {
        url: url.into(),
        kind: Some(kind),
        title: or(m.title, head(&or(head_line, words.to_string()), 70)),
        source: m.source,
        summary: or(m.summary, head(&lines.iter().take(3).cloned().collect::<Vec<_>>().join(" / "), 320)),
        intent: or(m.intent, intent),
        apply: m.apply == Some(true) || (!program.is_empty() && APPLIES.is_match(words)),
        program,
        plan: m.plan,
        offers: m.offers,
        tags,
        notes: shown.into(),
        talk,
    }
}

/// 일의 결과 글에서 표시 줄을 떼고 메모로 남긴다 → 뗀 글. 표시가 없으면 None.
pub fn from_result(app: &A, job: &Row, text: &str) -> Option<String> {
    marks(text)?;
    let shown: Vec<&str> = text.lines().filter(|l| !l.contains(LINK) && !l.contains(OFFER)).collect();
    let shown = shown.join("\n").trim().to_string();
    learn(app, job.s("raw"), &shown, text, job.oi("talk_id"));
    Some(shown)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_at_the_end_of_an_answer_are_read() {
        let m = marks("글이에요.\n- [링크메모] 적용 | 봄 길 | 걷고 싶어서 | 여행 | 지도에 넣기 | 봄, 길\n[적용제안] 여행 | 표 사기 | 싸다").unwrap();
        assert_eq!((m.apply, m.title.as_str(), m.program.as_str(), m.plan.as_str()), (Some(true), "봄 길", "여행", "지도에 넣기"));
        assert_eq!((m.tags.len(), m.offers.len()), (2, 1));
        let j = marks(r#"[링크메모] {"action":"memo","title":"봄 길","tags":["봄"],"proposals":[{"program":"여행","idea":"지도에 넣기"}]}"#).unwrap();
        assert_eq!((j.apply, j.title.as_str(), j.offers.len()), (Some(false), "봄 길", 1));
        assert_eq!(marks("[링크메모] 메모 | 없음 | 없음").unwrap().title, "");
        assert_eq!(marks("그냥 답"), None);
    }
}
