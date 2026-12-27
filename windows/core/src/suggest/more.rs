//! 더 알아보기(server/suggest.py more_now·tidy_more·split_apply): 고른 자료를 AI 가 직접 열어 읽고 쉬운 말로 정리해 그 자료에 붙여 둔다.
use super::know::{self, lines};
use super::shelf::{self, Shelf, STALE};
use super::{conf, find};
use crate::prelude::*;
use crate::store::NewMsg;
use crate::{memo, prompts};
use regex::Regex;
use std::sync::LazyLock;

const MOST: usize = 4000;
/// 자료 하나에 남겨 두는 답의 수
const DIGS: usize = 6;
const SYSTEM: &str = "너는 plop 의 '제안 더 알아보기' 담당이다. 주어진 주소를 직접 열어 읽고, 필요하면 인터넷 찾기로 더 찾아서, 읽은 것만 바탕으로 쉬운 한국어로 정리한다. 파일을 만들거나 고치지 않는다.";

/// 뒤에서 알아보기 시작한다 → (바뀐 것, 할 말). 없으면 None.
pub fn start(app: &A, id: i64) -> Option<(Value, &'static str)> {
    let s = &app.store;
    let (item, new) = Shelf::change(s, |shelf| {
        let i = shelf.item(id)?;
        let busy = i["more_res"]["state"] == "busy" && now() - num(&i["more_res"]["at"]) <= STALE;
        if !busy {
            shelf::keep(i); // 더 알아본 것은 담은 것에 남는다
            i["more_res"] = json!({"state": "busy", "at": now()});
        }
        Some((i.clone(), !busy))
    })?;
    if !new {
        return Some((shelf::public(s, &item), "지금 알아보는 중이에요. 다 되면 이 자리에 보여 줄게요."));
    }
    let memo = memo::adopt(s, &item);
    let shown = shelf::public(s, &item);
    let a = app.clone();
    App::thread("더 알아보기", move || {
        let mut found = json!({"state": "failed", "fail": "문제가 생겼어요. 다시 눌러 주세요."});
        crate::pieces::safely("suggest", "더 알아보기", || found = look(&a, &item));
        found["at"] = json!(now());
        Shelf::change(&a.store, |shelf| shelf.item(id).map(|i| i["more_res"] = found.clone()));
        tell(&a.store, &item, memo, &found);
    });
    Some((shown, "알아보기 시작했어요. 다 되면 저장한 것의 이 자료 아래에 정리해 두고 알릴게요."))
}

fn look(app: &A, i: &Value) -> Value {
    match find::ask(app, SYSTEM, &fill(app, "suggest_more.md", i)).map(|(text, by)| (steps(&tidy(&text)), by)) {
        Ok(((text, apply), by)) if !text.is_empty() => json!({"state": "done", "text": text, "by": by, "apply": apply}),
        Ok(_) => json!({"state": "failed", "fail": "답을 받지 못했어요. 다시 눌러 주세요."}),
        Err(why) => json!({"state": "failed", "fail": format!("{why}. 다시 눌러 주세요.")}),
    }
}

/// 지시문에 이 자료와 아는 것을 채운다.
fn fill(app: &A, name: &str, i: &Value) -> String {
    let know = know::gather(app);
    let few = |list: &[String]| lines(&list[..list.len().min(12)]);
    let text = |k: &str| st(&i[k]).to_string();
    let (title, why) = know::found(i);
    let why = if why.is_empty() { "(없음)" } else { why };
    let fills = [
        ("{title}", title.into()),
        ("{url}", text("url")),
        ("{why}", why.into()),
        ("{source}", text("source")),
        ("{kind}", text("kind")),
        ("{me}", few(&know.me)),
        ("{topics}", few(&know.topics)),
        ("{recent}", few(&know.recent)),
    ];
    fills.iter().fold(prompts::read(name), |t, (k, v)| t.replace(k, v))
}

/// 물음 하나로 더 알아본다. 답은 그 자료의 digs 에 [{q, state, sum, points, why, url, source}] 로 쌓인다. 없는 자료면 None.
pub fn dig(app: &A, id: i64, q: &str) -> Option<&'static str> {
    let q = head(&one_line(q), 120);
    let put = move |s: &Store, new: Value| {
        Shelf::change(s, |shelf| {
            let i = shelf.item(id)?;
            let mut all = i["digs"].as_array().cloned().unwrap_or_default();
            all.retain(|d| d["q"] != new["q"]);
            all.push(new);
            i["digs"] = json!(all[all.len().saturating_sub(DIGS)..]);
            Some(i.clone())
        })
    };
    let item = Shelf::read(&app.store).item(id).cloned()?;
    let old = item["digs"].as_array().into_iter().flatten().find(|d| d["q"] == q.as_str());
    if old.is_some_and(|d| d["state"] == "busy" && now() - num(&d["at"]) <= STALE) {
        return Some("지금 알아보는 중이에요.");
    }
    put(&app.store, json!({"q": q, "state": "busy", "at": now()}))?;
    let a = app.clone();
    App::thread("더 알아보기", move || {
        let mut found = json!({"state": "failed", "fail": "문제가 생겼어요. 다시 눌러 주세요."});
        crate::pieces::safely("suggest", "더 알아보기", || found = answer(&a, &item, &q));
        found["q"] = json!(q);
        found["at"] = json!(now());
        put(&a.store, found);
    });
    Some("알아보고 있어요. 다 되면 여기에 적어 둘게요.")
}

fn answer(app: &A, i: &Value, q: &str) -> Value {
    read(app, i, if q.is_empty() { "이 자료를 더 자세히 알고 싶어요" } else { q })
        .unwrap_or_else(|why| json!({"state": "failed", "fail": format!("{why}. 다시 눌러 주세요.")}))
}

/// 자료를 열어 읽고 물음에 답한다 → {state, sum, points, why, url, source, more, title, one, gets}
pub fn read(app: &A, i: &Value, q: &str) -> Result<Value, String> {
    let (text, _) = find::ask(app, SYSTEM, &fill(app, "suggest_dig.md", i).replace("{q}", q))?;
    heard(&text).ok_or_else(|| "답을 받지 못했어요".into())
}

fn heard(text: &str) -> Option<Value> {
    let d = parse(text.find('{').zip(text.rfind('}')).and_then(|(a, b)| text.get(a..=b)).unwrap_or(""));
    let t = |k: &str, most: usize| plain(&d[k], most);
    let url = memo::link_of(st(&d["url"])).map(|l| l.url).unwrap_or_default();
    let out = json!({"state": "done", "sum": t("sum", 500), "points": memo::points(&d["points"]), "why": t("why", 160), "url": url,
        "source": t("source", 30), "more": memo::questions(&d["more"]), "title": t("title", 80), "one": t("one", 90), "gets": t("gets", 60)});
    Some(out).filter(|d| truthy(&d["sum"]))
}

/// 굵게와 머리말 표시를 걷고 빈 줄을 하나로 모은다.
fn tidy(text: &str) -> String {
    macro_rules! rx {
        ($($name:ident = $pat:expr;)*) => { $(static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new($pat).expect("고정 정규식"));)* };
    }
    rx! {
        FENCE = r"^```\w*\s*|\s*```$";
        BOLD = r"\*\*(.+?)\*\*";
        HEADING = r"(?m)^#{1,6}\s*";
        DOT = r"(?m)^\s*[*-]\s+";
        GAP = r"\n{3,}";
    }
    let t = FENCE.replace_all(text.trim(), "");
    let t = BOLD.replace_all(&t, "$1").into_owned();
    let t = HEADING.replace_all(&t, "").into_owned();
    let t = DOT.replace_all(&t, "- ").into_owned();
    head(GAP.replace_all(&t, "\n\n").trim(), MOST)
}

/// 글 끝의 '적용 제안:' 칸을 떼어 낸다 → (나머지 글, 제안 셋까지).
fn steps(text: &str) -> (String, Vec<String>) {
    static HEAD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^\s*적용\s*제안\s*[:：]").expect("고정 정규식"));
    static OTHER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^[^\s:：-][^\n:：]{0,11}[:：]").expect("고정 정규식"));
    let Some(m) = HEAD.find(text) else { return (text.into(), vec![]) };
    let (mut body, mut tail) = (text[..m.start()].trim_end().to_string(), &text[m.end()..]);
    if let Some(next) = OTHER.find(tail) {
        body = format!("{body}\n{}", &tail[next.start()..]).trim().into(); // 뒤에 다른 칸이 더 있으면 거기까지만
        tail = &tail[..next.start()];
    }
    let mut out: Vec<String> = vec![];
    for line in tail.lines().map(|l| l.trim().trim_start_matches(['-', '*', '•', ' ']).trim_matches(['"', '“', '”'])) {
        if line.chars().count() >= 4 && out.len() < 3 {
            out.push(head(line, 160));
        }
    }
    (body, out)
}

fn tell(s: &Store, i: &Value, memo: Option<i64>, found: &Value) {
    if found["state"] != "done" || !conf(s).tell {
        return;
    }
    let first = st(&found["text"]).lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("");
    let first = head(first.trim_start_matches("요약:").trim(), 160);
    let title = head(st(&i["title"]), 60);
    s.msg_send(NewMsg {
        agent: "plop".into(),
        text: format!("\"{title}\" 자료를 더 알아봤어요. 메모의 저장한 것에서 볼 수 있어요.\n{first}"),
        kind: "report".into(),
        label: Some("plop".into()),
        card: json!({"v": 1, "title": "알아봤어요", "sub": title, "note": first, "open": *super::OPEN}),
        open: Some(memo.map_or("memo".into(), |id| format!("memo:m{id}"))),
        ..Default::default()
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_steps_at_the_end_are_taken_out_of_the_words() {
        let (text, apply) = steps(&tidy("**요약**: 좋은 글\n\n\n\n무엇인가: 표지\n적용 제안:\n* 표지 시안 만들기\n- 색 견본 정리하기\n"));
        assert_eq!((text.as_str(), apply), ("요약: 좋은 글\n\n무엇인가: 표지", vec!["표지 시안 만들기".to_string(), "색 견본 정리하기".into()]));
        assert_eq!(steps("요약: 글뿐").1.len(), 0);
    }
}
