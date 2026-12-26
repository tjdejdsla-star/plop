//! 여러 AI 에게 같이 묻기(server/askmany.py). "둘 다한테 물어봐"처럼 말하면 저마다 따로 답하고 답이 AI 마다 한 줄씩 선다.
//! 서로의 답과 하던 대화를 보지 않게 새 대화로 묻는다. 나은 답을 고르면(POST /talk/N/pick) 그 AI 와 이어서 말한다.
use super::reply::{self, Seat};
use super::{session, Line, Turn};
use crate::engines::{self, Auth, Role, E};
use crate::prelude::*;
use crate::route::words::neun_apart;
use crate::threads;
use regex::Regex;
use std::sync::LazyLock;

/// 최근 묶음: [{id, key(하던 대화의 이름), who[]}]. 고른 AI 와 이어 말하려고 남긴다.
const GROUPS: &str = "many:groups";
const KEEP: usize = 8;
const ALONE: &str = "(같은 물음에 다른 AI 도 따로 답한다. 다른 AI 에게 묻거나 넘기지 말고 네 답만 쓴다.)";
const BEFORE: &str = "바로 앞에서 물은 것에 답해 줘.";

macro_rules! ask {
    ($head:expr) => {
        LazyLock::new(|| Regex::new(&format!("(?i){}{}", $head, ASK)).expect("고정 정규식"))
    };
}
/// 묻는 말. 뒤에 다른 말이 이어지면("물어볼 것", "물어보고 싶은") 시키는 말이 아니다.
const ASK: &str = r"(?:\s+[^\s.?!,]+){0,5}?\s*(?:물어\s*(?:봐|보자|볼래|볼까|줘)|여쭤\s*봐|질문해|의견(?:을|들)?\s*(?:들어|받아|비교해|모아)|답(?:을|변을?)?\s*(?:들어|받아|비교해|모아))(?:\s*(?:봐|줘|주세요|요|줄래))*\s*(?:[.!?~,\n]|$)";
const TO: &str = r"\s*(?:한테|에게|께|보고)";
static BOTH: LazyLock<Regex> = ask!(format!(r"(?:둘\s*(?:다|모두)|양쪽(?:\s*(?:다|모두))?|두\s*AI(?:\s*(?:다|모두))?){TO}"));
static ALL: LazyLock<Regex> = ask!(format!(r"(?:(?:모든|여러|세|네|[3-4])\s*AI\s*들?|AI\s*들)\s*(?:모두|전부|다)?(?:{TO})?(?:\s*(?:모두|전부|다))?"));
static JOIN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*(?:이?랑|와|과|하고|,|및|·|&|\+|그리고)\s*$").expect("고정 정규식"));
static AFTER: LazyLock<Regex> = ask!(format!("^(?:\\s*(?:둘\\s*다|모두|다))?{TO}"));

/// 같이 물어 달라는 말.
#[derive(Debug, PartialEq)]
struct Call {
    /// 짚어 말한 AI. 비어 있으면 plop 이 고른다
    who: Vec<String>,
    /// 둘이 아니라 여럿에게
    all: bool,
    /// 물음만 남긴 글
    question: String,
}

/// names: (엔진 이름, 사람이 부르는 말들)
fn asked(text: &str, names: &[(String, Vec<String>)]) -> Option<Call> {
    let low = text.to_lowercase();
    let mut hits: Vec<(usize, usize, &String)> = names
        .iter()
        .filter_map(|(name, words)| {
            let first = words.iter().filter_map(|w| low.find(&w.to_lowercase()).map(|at| (at, at + w.to_lowercase().len()))).min()?;
            Some((first.0, first.1, name))
        })
        .collect();
    hits.sort();
    // 소문자로 바꾸며 길이가 달라지는 글자가 섞이면 자리를 믿을 수 없다
    let same = low.len() == text.len();
    let joined = same && hits.len() >= 2 && hits.windows(2).all(|w| JOIN.is_match(&text[w[0].1..w[1].0]));
    let named = joined.then(|| hits.last().and_then(|l| Some((hits[0].0, l.1 + AFTER.find(&text[l.1..])?.end())))).flatten();
    let (both, all) = (BOTH.find(text).map(|m| (m.start(), m.end())), ALL.find(text).map(|m| (m.start(), m.end())));
    let (from, to) = named.or(both).or(all)?;
    // 물어봐 달라는 말만 있는 문장은 물음에서 뺀다
    let inside = |c: char| !".?!\n".contains(c);
    let start = text[..from].char_indices().rev().take_while(|(_, c)| inside(*c)).last().map_or(from, |(i, _)| i);
    let only = text[start..from].trim().is_empty() && !text[from..to].contains([',']) && short(&text[from..to]);
    let question = if only { format!("{}{}", &text[..start], &text[to..]) } else { text.to_string() };
    let question = question.trim().trim_start_matches([',', ':', ' ']).to_string();
    Some(Call { who: if named.is_some() { hits.iter().map(|h| h.2.clone()).collect() } else { vec![] }, all: named.is_none() && both.is_none(), question })
}

/// 묻는 말과 AI 이름 사이에 물음의 알맹이가 없나("클로드랑 제미나이한테 물어봐").
fn short(call: &str) -> bool {
    static GIST: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?:한테|에게|께|보고)\s*(?:(?:모두|전부|다|각각|각자|따로|같이|한번|좀|다시|똑같이|이거|이걸)\s*)*(?:물어|여쭤|질문|의견|답)")
            .expect("고정 정규식")
    });
    GIST.is_match(call) || !call.contains(' ')
}

/// 사람이 AI 를 부르는 말.
fn names() -> Vec<(String, Vec<String>)> {
    let more = |kind: &str| -> &'static [&'static str] {
        match kind {
            "claude_code" => &["클로드", "claude"],
            "gemini" => &["제미나이", "재미나이", "gemini"],
            "codex" => &["코덱스", "codex"],
            _ => &[],
        }
    };
    engines::all()
        .iter()
        .map(|e| {
            (
                e.name().to_string(),
                [e.name().to_string(), e.label()].into_iter().chain(more(e.kind()).iter().map(|w| w.to_string())).filter(|w| w != "AI").collect(),
            )
        })
        .collect()
}

/// 물을 AI 들과, 뺀 것의 까닭. 내 컴퓨터의 AI 는 메모리를 많이 써서 짚어 말했을 때만 넣는다.
fn choose(app: &A, call: &Call) -> (Vec<Seat>, Vec<String>) {
    let mut pool: Vec<(E, String)> = engines::chain(app, Role::Talk, None);
    pool.extend(engines::chain(app, Role::Work, None).into_iter().map(|(e, _)| (e, String::new())));
    let mut seen = vec![];
    pool.retain(|(e, _)| {
        !seen.contains(&e.name().to_string()) && {
            seen.push(e.name().to_string());
            true
        }
    });
    let seat = |(ai, model): (E, String)| Seat { ai, model, effort: String::new(), why: String::new(), link: None };
    if call.who.is_empty() {
        let most = if call.all { int(&conf::get()["many"]["max"]).clamp(0, 4) as usize } else { 2 };
        pool.retain(|(e, _)| e.auth() != Auth::Local);
        return (pool.into_iter().take(if most < 2 { 3 } else { most }).map(seat).collect(), vec![]);
    }
    let (mut seats, mut left_out) = (vec![], vec![]);
    for name in &call.who {
        if let Some(at) = pool.iter().position(|(e, _)| e.name() == name) {
            seats.push(seat(pool.remove(at)));
            continue;
        }
        let label = neun_apart(&engines::get(name).map_or_else(|| name.clone(), |e| e.label()));
        left_out.push(if engines::resting(app, name).is_some() {
            format!("{label} 한도에 닿아 쉬는 중이라 뺐어요.")
        } else {
            format!("{label} 지금 쓸 수 없어서 뺐어요.")
        });
    }
    (seats, left_out)
}

/// 여러 AI 에게 같이 물어 달라는 말이면 저마다 답하게 세운다 → 화면에 줄 번호. 그런 말이 아니거나 물을 AI 가 없으면 None.
pub(super) fn take(app: &A, line: &Line, bare: &str) -> Option<Value> {
    if conf::get()["many"]["on"] == false {
        return None;
    }
    let call = asked(bare, &names())?;
    let (seats, left_out) = choose(app, &call);
    (!seats.is_empty()).then(|| ask(app, line, &call.question, seats, &left_out))
}

pub(super) fn ask(app: &A, line: &Line, question: &str, seats: Vec<Seat>, left_out: &[String]) -> Value {
    let (s, here, of) = (&app.store, &line.here, seats.len());
    let mut lines = vec![s.add_talk("me", &format!("{}{}", line.text.trim(), line.att), true, line.extra())];
    let me = lines[0];
    if !left_out.is_empty() {
        lines.push(s.add_talk("hub", &left_out.join(" "), true, json!({"reply_to": me})));
    }
    let question = if question.is_empty() { BEFORE } else { question };
    let text = format!("{question}\n\n{ALONE}{}{}", st(&here["refs"]), line.att);
    let replies: Vec<i64> = seats.iter().map(|_| s.add_talk("hub", "", false, json!({"reply_to": me}))).collect();
    let group = replies.first().copied().unwrap_or(me);
    if of > 1 {
        for (n, id) in replies.iter().enumerate() {
            s.x("UPDATE talk SET many=? WHERE id=?", (json!({"id": group, "n": n + 1, "of": of}).to_string(), id));
        }
        remember(s, json!({"id": group, "key": session::key(here), "who": seats.iter().map(|x| x.ai.name()).collect::<Vec<_>>()}));
    }
    lines.extend(&replies);
    if let Some(t) = here["thread"].as_i64() {
        lines.iter().for_each(|id| threads::attach(s, "talk", *id, t));
    }
    s.changed();
    for (seat, reply) in seats.into_iter().zip(&replies) {
        let mut here = here.clone();
        here["many"] = json!(format!("{group}:{}", seat.ai.name()));
        let turn = Turn { me, reply: *reply, text: text.clone(), src: line.src.clone(), forced: true, here, ..Turn::default() };
        reply::ask_one(app, turn, seat, of);
    }
    json!({"id": me, "reply_id": group, "replies": replies})
}

/// 오래된 묶음의 대화는 잊는다.
fn remember(s: &Store, group: Value) {
    let _one = s.lock();
    let mut all = s.get(GROUPS).as_array().cloned().unwrap_or_default();
    all.push(group);
    for old in all.drain(..all.len().saturating_sub(KEEP)) {
        for who in old["who"].as_array().into_iter().flatten() {
            s.del(&own(int(&old["id"]), st(who)));
        }
    }
    s.set(GROUPS, json!(all));
}

/// 그 묶음에서 그 AI 와 나눈 대화의 이름.
fn own(group: i64, engine: &str) -> String {
    session::key(&json!({"many": format!("{group}:{engine}")}))
}

/// 나란히 온 답 가운데 하나를 고른다. 그 AI 의 기록에 좋아요로 남고 대화는 그 AI 와 이어진다.
pub(super) fn pick(app: &A, rq: &Rq) -> Res {
    let (s, id) = (&app.store, rq.n(0));
    let row = s.one("SELECT * FROM talk WHERE id=?", [id]).filter(|r| r.b("done") && !r.b("failed") && r.b("engine") && r.json("many").is_object());
    let Some(row) = row else { return bad(404, "나란히 온 답이 아니거나 아직 답하는 중이에요.") };
    let (group, engine) = (int(&row.json("many")["id"]), row.s("engine").to_string());
    {
        let _one = s.lock();
        for r in s.q("SELECT id, many FROM talk WHERE many IS NOT NULL AND id BETWEEN ? AND ?", [group, group + 40]) {
            let mut many = r.json("many");
            if int(&many["id"]) != group {
                continue;
            }
            if let Some(m) = many.as_object_mut() {
                m.shift_remove("picked");
                if r.i("id") == id {
                    m.insert("picked".into(), json!(true));
                }
            }
            s.x("UPDATE talk SET many=? WHERE id=?", (many.to_string(), r.i("id")));
        }
        // 한 묶음에 좋아요는 하나. 다시 고르면 옮긴다
        s.x("DELETE FROM marks WHERE job_id=? AND what='up'", [-group]);
        s.x("INSERT INTO marks(engine,kind,what,job_id,at) VALUES(?,'ask','up',?,?)", (&engine, -group, now()));
        let key = s.get(GROUPS).as_array().into_iter().flatten().find(|g| int(&g["id"]) == group).map(|g| st(&g["key"]).to_string());
        let talk = s.get(&own(group, &engine));
        if let Some(key) = key.filter(|_| talk.is_object()) {
            s.set(&key, talk);
        }
    }
    s.changed();
    Ok(json!({"ok": true, "engine": engine, "label": engines::get(&engine).map_or(engine.clone(), |e| e.label())}).into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn call(text: &str) -> Option<(Vec<String>, bool, String)> {
        let names = [("claude", "클로드"), ("gemini", "제미나이"), ("codex", "Codex")].map(|(n, w)| (n.to_string(), vec![n.to_string(), w.to_string()]));
        asked(text, &names).map(|c| (c.who, c.all, c.question))
    }

    #[test]
    fn words_that_ask_several_ais_are_understood() {
        let to = |who: &[&str], all: bool, q: &str| Some((who.iter().map(|w| w.to_string()).collect::<Vec<_>>(), all, q.to_string()));
        assert_eq!(call("클로드랑 제미나이한테 물어봐. 고래는 왜 물을 뿜어?"), to(&["claude", "gemini"], false, "고래는 왜 물을 뿜어?"));
        assert_eq!(call("고래는 왜 물을 뿜어? 둘 다한테 물어봐 줘"), to(&[], false, "고래는 왜 물을 뿜어?"));
        assert_eq!(call("AI들한테 다 물어봐"), to(&[], true, ""));
        assert_eq!(call("Codex, 클로드에게 이 이름 의견 들어 봐"), to(&["codex", "claude"], false, "Codex, 클로드에게 이 이름 의견 들어 봐"));
        assert_eq!(call("여러 AI한테 제주 날씨 물어봐줘"), to(&[], true, "여러 AI한테 제주 날씨 물어봐줘"));
    }

    #[test]
    fn other_words_are_left_alone() {
        for text in [
            "클로드한테 물어봐",
            "둘 다 좋아",
            "가격이랑 위치 둘 다 물어봐",
            "클로드랑 제미나이 차이가 뭐야?",
            "친구들한테 물어볼 것 정리해 줘",
            "AI 들이 답을 잘 못해",
            "양쪽 다 예뻐",
        ] {
            assert_eq!(call(text), None, "{text}");
        }
    }
}
