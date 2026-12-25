//! 결과를 말로 전하는 글과 그림(카드의 blocks, server/saying.py). 화면은 받은 차례대로 그리기만 한다.
//! 일한 AI 가 내용에 맞게 쓴 글(prompts/work.md 의 [답 쓰기])을 그대로 쓰고, 그림을 놓는 모양은 여기서 수와 비율로 고른다.
//! 덩이는 대화의 답과 같은 꼴이고 하나가 더 있다: {t: "pics", look: one|pair|row|wall|list, items: [{kind, url, thumb, ratio, name, say, word}]}
use super::finish::bare;
use super::text::rx;
use crate::prelude::*;
use crate::result::{blocks, files, lines};
use std::cell::RefCell;
use std::collections::HashMap;

/// 눈으로 보는 것. 나머지(소리, 파일, 글)는 카드의 show 와 files 로 그대로 간다
const SEEN: [&str; 3] = ["image", "page", "video"];
/// 그림마다 설명이 이보다 길면 줄마다 하나씩 놓는다
const LONG: usize = 48;

rx!(MACHINE, r"(?m)^\s*(?:(?:직접\s*)?확인할\s*것|검토(?:\s*확인)?|확인|일정\s*적기|아이폰|고르기|시안)\s*[:：].*$");
rx!(NOTES, r"(?ms)^\s*#+\s*기술\s*메모.*\z");
rx!(DRESSED, r"(?m)\*\*\S|^\s*(?:#{1,6}\s|\||```|>|[-*]\s|\d+[.)]\s|!\[)");
rx!(GAP, r"\n\s*\n");
rx!(END, r"([.!?](?:\*\*)?)\s");
rx!(EXT, r"\.\w{2,4}$");

/// 마지막 답에서 사람에게 쓴 글만. [보고] 표시가 없으면 꾸밈이 처음 나오는 문단부터(그 앞은 일하며 한 혼잣말이다).
fn body(text: &str) -> String {
    let t = lines::last_words(lines::reported(text));
    let t = NOTES.replace(&MACHINE.replace_all(&t, ""), "").trim().to_string();
    if lines::is_said(text) || t.is_empty() {
        return t;
    }
    let rows: Vec<&str> = GAP.split(&t).collect();
    let at = rows.iter().position(|x| DRESSED.is_match(x));
    at.map(|at| rows[at..].join("\n\n").trim().to_string()).unwrap_or_default()
}

/// 그림을 놓는 모양. 하나면 제 비율대로, 전후면 짝, 설명이 길면 줄마다, 넷까지는 한 줄에 같은 높이로, 더 많으면 벽처럼.
fn pics(items: Vec<Value>) -> Value {
    let said: usize = items.iter().map(|i| st(&i["say"]).chars().count()).sum();
    let look = match items.len() {
        1 => "one",
        2 if items.iter().all(|i| truthy(&i["word"])) => "pair",
        n if said > LONG * n => "list",
        n if n < 5 => "row",
        _ => "wall",
    };
    json!({"t": "pics", "look": look, "items": items})
}

/// 볼 것 한 칸 → 그림 한 칸.
fn pic(s: &Value, name: &str, say: &str) -> Value {
    let name = [name, st(&s["caption"]), st(&s["title"])].into_iter().find(|n| !n.is_empty()).unwrap_or("");
    let ratio = if s["ratio"].is_null() && s["kind"] == "page" { json!(crate::choice::pics::PAGE) } else { s["ratio"].clone() };
    let word = if ["전", "후"].contains(&name) { name } else { "" };
    let mut out = json!({"kind": s["kind"], "url": s["url"], "thumb": s["thumb"], "ratio": ratio, "name": name, "say": say, "word": word});
    out.as_object_mut().into_iter().for_each(|o| o.retain(|_, v| truthy(v)));
    out
}

/// 고치기 전과 후.
fn pair(s: &Value) -> Vec<Value> {
    let sides = [("before", "전"), ("after", "후")].into_iter().filter(|(k, _)| truthy(&s[*k]));
    sides.map(|(k, word)| json!({"kind": "image", "url": s[k], "name": st(&s["name"]), "word": word})).collect()
}

/// 글 속의 ![이름 | 한마디](경로) 가 가리키는 것. 보여 줄 것에 없는 파일은 그리지 않는다.
fn place<'a>(rep: &Value, show: &'a [Value]) -> impl Fn(&str) -> Option<&'a Value> {
    let listed = rep["show_files"].as_array().into_iter().flatten().enumerate();
    let real: HashMap<_, _> = listed.filter_map(|(n, f)| Some((files::seen(st(&f["path"]))?.path, format!("/show/{n}")))).collect();
    move |place| {
        let end = real.get(&files::seen(&files::unwrap(place))?.path)?;
        show.iter().find(|s| SEEN.contains(&st(&s["kind"])) && st(&s["url"]).ends_with(end.as_str()))
    }
}

/// 잇따른 그림은 한 덩이로.
fn grouped(list: Vec<Value>, show: &[Value]) -> Vec<Value> {
    let mut out: Vec<Value> = vec![];
    for b in list {
        let Some(s) = show.iter().find(|s| b["t"] == "img" && s["url"] == b["url"]) else {
            out.push(b);
            continue;
        };
        let (name, say) = st(&b["alt"]).split_once('|').unwrap_or((st(&b["alt"]), ""));
        let one = pic(s, name.trim(), say.trim());
        match out.last_mut().filter(|l| l["t"] == "pics") {
            Some(last) => {
                let before = last["items"].as_array().cloned().unwrap_or_default();
                *last = pics(before.into_iter().chain([one]).collect());
            }
            None => out.push(pics(vec![one])),
        }
    }
    out
}

/// 글이 없는 결과(짧은 일, 예전 일): 알아야 할 것. 이름이 같은 그림에는 그 설명을 붙인다.
fn plain(points: &Value, items: &mut [Value]) -> Vec<Value> {
    let mut left = vec![];
    for p in points.as_array().into_iter().flatten() {
        let name = st(&p["name"]);
        match items.iter_mut().find(|i| !name.is_empty() && EXT.replace(st(&i["name"]), "").trim() == name) {
            Some(i) => (i["name"], i["say"]) = (p["name"].clone(), p["text"].clone()),
            None => left.push(p),
        }
    }
    if left.len() > 1 && left.iter().all(|p| truthy(&p["name"])) {
        let rows: Vec<Value> = left.iter().map(|p| json!([p["name"], p["text"]])).collect();
        return vec![json!({"t": "table", "head": false, "rows": rows})];
    }
    left.iter().map(|p| json!({"t": "p", "text": p["text"]})).collect()
}

/// 글의 첫 문장이 결론이다. 그 문장을 떼어 (결론, 나머지)로. 글이 표나 그림으로 시작하면 None.
fn lead(list: &[Value]) -> Option<(String, Vec<Value>)> {
    let first = list.first().filter(|b| b["t"] == "p" && b.as_object().is_some_and(|o| o.len() == 2))?;
    let text = st(&first["text"]).trim();
    let at = END.captures(text).and_then(|c| c.get(1)).map_or(text.len(), |m| m.end());
    let (head, mut more) = (&text[..at], text[at..].trim().to_string());
    if head.matches("**").count() % 2 == 1 && !more.is_empty() {
        more = format!("**{more}"); // 굵은 글씨가 문장을 넘어 이어진다
    }
    let rest = (!more.is_empty()).then(|| json!({"t": "p", "text": more}));
    Some((head.replace("**", "").replace('`', ""), rest.into_iter().chain(list[1..].iter().cloned()).collect()))
}

/// 결과 카드에 결론(head)과 그 아래 놓을 글과 그림(blocks)을 넣는다. card 에는 head, points, missed, show 가 있다.
pub fn tell(j: &Row, card: &mut Map<String, Value>, show: &[Value], rep: &Value) {
    let text = body(j.s("result_text"));
    let used = RefCell::new(vec![]);
    let at = place(rep, show);
    let image = |place: &str| {
        let url = st(&at(place)?["url"]).to_string();
        used.borrow_mut().push(url.clone());
        Some(url)
    };
    let mut said = blocks::blocks(&text, false, Some(&image));
    crate::rich::links(&mut said);
    let mut said = grouped(said, show);
    let wrote = !said.is_empty();
    if let Some((head, rest)) = lead(&said) {
        card.insert("head".into(), json!(head));
        said = rest;
    }
    let used = used.into_inner();
    let left: Vec<Value> =
        card.get("show").and_then(Value::as_array).into_iter().flatten().filter(|s| !used.iter().any(|u| s["url"] == **u)).cloned().collect();
    let seen = |s: &&Value| SEEN.contains(&st(&s["kind"])) && truthy(&s["url"]) && (s["kind"] == "image" || truthy(&s["thumb"]));
    let mut items: Vec<Value> = left.iter().filter(seen).map(|s| pic(s, "", "")).collect();
    if !wrote {
        said = plain(card.get("points").unwrap_or(&Value::Null), &mut items);
    }
    said.extend(Some(items).filter(|i| !i.is_empty()).map(pics));
    said.extend(left.iter().filter(|s| s["kind"] == "pair").map(pair).filter(|p| !p.is_empty()).map(pics));
    let missed = card.get("missed").map(st).unwrap_or("");
    if !missed.is_empty() && !bare(&text).contains(&bare(missed)) {
        said.push(json!({"t": "p", "text": missed}));
    }
    card.insert("blocks".into(), json!(said));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn told(text: &str, card: Value) -> Map<String, Value> {
        let mut card = card.as_object().cloned().unwrap();
        let show = card.get("show").and_then(Value::as_array).cloned().unwrap_or_default();
        let j = crate::store::memory_store();
        let id = j.ins("INSERT INTO jobs(title,status,result_text) VALUES('일','done',?)", [text]);
        tell(&j.job(id).unwrap(), &mut card, &show, &Value::Null);
        card
    }

    #[test]
    fn the_first_sentence_is_the_conclusion_and_the_rest_follows() {
        let card = told(
            "이제 써 볼게요.\n\n[보고]\n**첫차는 6시예요. 막차는 11시**예요.\n\n| 역 | 시각 |\n|---|---|\n| 가 | 6:00 |\n\n요약: 시각을 찾았어요",
            json!({"head": "시각을 찾았어요"}),
        );
        assert_eq!(card["head"], "첫차는 6시예요.");
        let kinds: Vec<&str> = card["blocks"].as_array().unwrap().iter().map(|b| st(&b["t"])).collect();
        assert_eq!((kinds, st(&card["blocks"][0]["text"])), (vec!["p", "table"], "**막차는 11시**예요."));
    }

    #[test]
    fn talking_to_itself_is_not_passed_on() {
        let card = told(
            "파일을 읽어 볼게요.\n\n고쳤어요.\n\n요약: 고쳤어요",
            json!({"head": "고쳤어요", "points": [{"name": "속도", "text": "빨라요"}, {"name": "크기", "text": "작아요"}]}),
        );
        assert_eq!((st(&card["head"]), &card["blocks"][0]["rows"]), ("고쳤어요", &json!([["속도", "빨라요"], ["크기", "작아요"]])));
    }

    #[test]
    fn pictures_are_laid_out_by_how_many_and_how_much_is_said() {
        let look = |items: Value| st(&pics(items.as_array().cloned().unwrap())["look"]).to_string();
        let many = |n: usize| json!(vec![json!({"url": "/a"}); n]);
        assert_eq!([look(many(1)), look(many(4)), look(many(5))], ["one", "row", "wall"]);
        assert_eq!(look(json!([{"word": "전"}, {"word": "후"}])), "pair");
        assert_eq!(look(json!([{"say": "가".repeat(60)}, {"say": "나".repeat(60)}])), "list");
    }

    #[test]
    fn what_the_words_did_not_show_comes_after_them() {
        let show = json!([{"kind": "pair", "name": "설정", "before": "/a", "after": "/b"}, {"kind": "image", "url": "/c", "title": "한눈에"}]);
        let card = told("", json!({"head": "고쳤어요", "show": show, "missed": "하나는 못 했어요"}));
        let got: Vec<&str> = card["blocks"].as_array().unwrap().iter().map(|b| if b["t"] == "pics" { st(&b["look"]) } else { st(&b["text"]) }).collect();
        assert_eq!(got, ["one", "pair", "하나는 못 했어요"]);
    }

    #[test]
    fn a_picture_sits_where_the_words_put_it() {
        let room = files::tests::room();
        let app = room.app();
        for n in ["ga", "na", "da"] {
            image::RgbImage::new(40, 20).save(room.join(format!("작업실/drafts/{n}.png"))).unwrap();
        }
        let at = |n: &str| format!("작업실/drafts/{n}.png");
        let text = format!(
            "[보고]\n두 곳이 좋아요.\n\n![가 언덕 | 바다가 보여요]({})\n![나 언덕]({})\n![없는 것](작업실/drafts/x.png)\n\n둘 다 가까워요.",
            at("ga"),
            at("na")
        );
        let rep = json!({"show_files": [{"path": at("ga")}, {"path": at("na")}, {"path": at("da")}]});
        let id = app.store.ins("INSERT INTO jobs(title,status,result_text,report) VALUES('언덕','done',?,?)", (text, rep.to_string()));
        let j = app.store.job(id).unwrap();
        let show = crate::result::show::list(&app.store, &j, &rep);
        let mut card = Map::from_iter([("head".to_string(), json!("찾았어요")), ("show".to_string(), json!(show))]);
        tell(&j, &mut card, &show, &rep);
        assert_eq!(card["head"], "두 곳이 좋아요.");
        let b = &card["blocks"];
        assert_eq!((st(&b[0]["look"]), st(&b[0]["items"][0]["say"]), st(&b[1]["text"])), ("row", "바다가 보여요", "둘 다 가까워요."), "{b}");
        assert_eq!((st(&b[2]["look"]), b.as_array().unwrap().len()), ("one", 3), "글이 놓지 않은 그림은 뒤에");
    }
}
