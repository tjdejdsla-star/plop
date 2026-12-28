//! 찾기(server/suggest.py find_now·_ask·parse·clean): 인터넷을 볼 수 있는 AI 에게 맡기고, 답에서 쓸 만한 것만 고른다.
use super::know::{self, lines, Know};
use super::shelf::{status, Shelf};
use super::{conf, LAST};
use crate::engines::{self, Auth, Req, Role, Tools};
use crate::prelude::*;
use crate::store::NewMsg;
use crate::{memo, prompts};
use std::collections::HashMap;
use std::time::Duration;

const SYSTEM: &str = "너는 plop 의 '제안' 담당이다. 인터넷 찾기 도구로 지금 찾아 본 것만 내놓고, 답은 JSON 하나만 쓴다.";
const KINDS: [&str; 5] = ["글", "영상", "도구", "소식", "자료"];
/// 한 사이트에서 이만큼까지
const PER_SITE: usize = 2;
const NOTHING_KNOWN: &str = "아직 관심사를 몰라 찾지 않았어요. 일을 몇 가지 맡기거나 \"기억해 줘: …\"로 관심사를 알려 주세요";

/// 한 번 찾아 둔다 → 새로 찾은 것의 번호.
pub fn run(app: &A) -> Vec<i64> {
    let s = &app.store;
    let (new, by, why) = match look(app) {
        Ok((new, by)) if new.is_empty() => (new, by, "새로 찾은 것이 없어요".to_string()),
        Ok((new, by)) => (new, by, String::new()),
        Err(why) => (vec![], String::new(), why),
    };
    let or_null = |t: &str| if t.is_empty() { Value::Null } else { json!(t) };
    s.set(LAST, json!({"at": now(), "n": new.len(), "by": or_null(&by), "fail": or_null(&why)}));
    new
}

fn look(app: &A) -> Result<(Vec<i64>, String), String> {
    let (s, c, know) = (&app.store, conf(&app.store), know::gather(app));
    if know.nothing() {
        return Err(NOTHING_KNOWN.into());
    }
    let (text, by) = ask(app, SYSTEM, &prompt(s, &know, c.n))?;
    let found = Shelf::change(s, |shelf| {
        let found = pick(&text, &shelf.0["seen"], c.n);
        shelf.put(found, &by)
    });
    Ok((found, by))
}

fn prompt(s: &Store, know: &Know, n: usize) -> String {
    let seen: Vec<String> = Shelf::read(s).0["seen"].as_array().into_iter().flatten().rev().take(40).map(|u| st(u).to_string()).collect();
    let fills = [
        ("{n}", n.to_string()),
        ("{today}", fmt("%Y-%m-%d (%a)", now())),
        ("{me}", lines(&know.me[..know.me.len().min(25)])),
        ("{recent}", lines(&know.recent)),
        ("{topics}", lines(&know.topics)),
        ("{liked}", lines(&know.liked)),
        ("{disliked}", lines(&know.disliked)),
        ("{seen}", lines(&seen)),
    ];
    fills.iter().fold(prompts::read("suggest.md"), |t, (k, v)| t.replace(k, v))
}

/// 인터넷을 볼 수 있는 AI 에게 차례로 묻는다 → (답, 답한 AI). 모두 쉬고 있으면 까닭.
pub fn ask(app: &A, system: &str, prompt: &str) -> Result<(String, String), String> {
    let mut why = "지금 인터넷에서 찾아 줄 AI 가 없어요".to_string();
    // 내 컴퓨터의 AI 는 인터넷을 보지 못한다
    let able = engines::chain(app, Role::Talk, None).into_iter().filter(|(e, _)| e.auth() != Auth::Local);
    for (e, model) in able.take(3) {
        let limit = Duration::from_secs(conf(&app.store).timeout);
        let req = Req { system: system.into(), model: model.clone(), tools: Tools::Read, limit, kind: "suggest", ..Req::new(Role::Talk, prompt) };
        let out = engines::quiet(app, e.as_ref(), &req);
        if out.ok() {
            return Ok((out.text, e.label()));
        }
        why = format!("{} 가 찾지 못했어요: {}", e.label(), head(&one_line(&out.why), 120));
    }
    Err(why)
}

// ---------------------------------------------------------------- 고르기
/// AI 의 답에서 새 자료만 고른다. 한 사이트에 몰리지 않게.
pub fn pick(text: &str, seen: &Value, n: usize) -> Vec<Value> {
    let inside = text.find('{').zip(text.rfind('}')).and_then(|(a, b)| text.get(a..=b)).unwrap_or("");
    let (mut keys, mut sites): (Vec<String>, HashMap<String, usize>) = (vec![], HashMap::new());
    let mut out = vec![];
    for x in parse(inside)["items"].as_array().into_iter().flatten() {
        let Some(link) = memo::link_of(st(&x["url"])) else { continue };
        let title = plain(&x["title"], 80);
        let known = keys.contains(&link.key) || seen.as_array().is_some_and(|s| s.iter().any(|u| *u == link.key.as_str()));
        let here = sites.entry(link.site.clone()).or_default();
        if title.chars().count() < 2 || known || *here >= PER_SITE || out.len() >= n {
            continue;
        }
        *here += 1;
        let text = |k: &str, most: usize| plain(&x[k], most);
        let source = if text("source", 30).is_empty() { link.site.clone() } else { text("source", 30) };
        let kind = KINDS.iter().find(|k| **k == st(&x["kind"])).copied().unwrap_or(if link.film { "영상" } else { "자료" });
        let mut item =
            json!({"title": title, "why": text("why", 160), "url": link.url, "key": link.key, "source": source, "kind": kind, "topic": text("topic", 20)});
        let step = step(st(&x["apply"]));
        if !step.is_empty() {
            item["apply"] = json!(step);
            item["act"] = json!(memo::button(st(&x["act"])));
        }
        for (k, most) in [("name", 60), ("one", 90), ("sum", 500), ("gets", 60), ("install", 30)] {
            if !text(k, most).is_empty() {
                item[k] = json!(text(k, most));
            }
        }
        for (k, list) in [("points", memo::points(&x["points"])), ("more", memo::questions(&x["more"]))] {
            if list.as_array().is_some_and(|l| !l.is_empty()) {
                item[k] = list;
            }
        }
        keys.push(link.key);
        out.push(item);
    }
    out
}

/// "바로 해 볼 일" 한 줄. 너무 짧거나 없다는 말이면 빈 글.
pub(super) fn step(v: &str) -> String {
    let t = one_line(v);
    let t = t.trim_matches(['"', '“', '”', ' ']).trim_start_matches(['-', '*', '•', ' ']);
    if t.chars().count() < 6 || t.starts_with("없음") || t.starts_with("해당 없음") {
        return String::new();
    }
    head(t, 240)
}

/// 새로 찾은 것을 메신저로 조용히 알린다.
pub fn tell(s: &Store, new: &[i64]) {
    let shelf = Shelf::read(s);
    let found: Vec<&Value> = shelf.items().iter().filter(|i| status(i) == "new" && new.contains(&int(&i["id"]))).collect();
    if !conf(s).tell || found.is_empty() {
        return;
    }
    let title = |i: &&Value| format!("- {}", st(&i["title"]));
    let rows: Vec<Value> =
        found.iter().take(5).map(|i| json!({"title": i["title"], "sub": if truthy(&i["one"]) { &i["one"] } else { &i["why"] }, "tag": i["kind"]})).collect();
    s.msg_send(NewMsg {
        agent: "plop".into(),
        text: format!("자료 {}개를 새로 찾아 왔어요.\n{}", found.len(), found.iter().take(5).map(title).collect::<Vec<_>>().join("\n")),
        kind: "report".into(),
        label: Some("plop".into()),
        card: json!({"v": 1, "title": format!("찾아온 것 {}개", found.len()), "sub": "찾아온 것", "rows": rows, "open": *super::OPEN}),
        quiet: true,
        open: Some("memo".into()),
        ..Default::default()
    });
}
