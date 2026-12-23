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
    memo::adopt(s, &item);
    let shown = shelf::public(s, &item);
    let a = app.clone();
    App::thread("더 알아보기", move || {
        let mut found = json!({"state": "failed", "fail": "문제가 생겼어요. 다시 눌러 주세요."});
        crate::pieces::safely("suggest", "더 알아보기", || found = look(&a, &item));
        found["at"] = json!(now());
        Shelf::change(&a.store, |shelf| shelf.item(id).map(|i| i["more_res"] = found.clone()));
        tell(&a.store, &item, &found);
    });
    Some((shown, "알아보기 시작했어요. 다 되면 담은 것의 이 자료 아래에 정리해 두고 알릴게요."))
}

fn look(app: &A, i: &Value) -> Value {
    let know = know::gather(&app.store);
    let few = |list: &[String]| lines(&list[..list.len().min(12)]);
    let text = |k: &str| st(&i[k]).to_string();
    let why = if text("why").is_empty() { "(없음)".into() } else { text("why") };
    let fills = [
        ("{title}", text("title")),
        ("{url}", text("url")),
        ("{why}", why),
        ("{source}", text("source")),
        ("{kind}", text("kind")),
        ("{me}", lines(&[])),
        ("{topics}", few(&know.topics)),
        ("{recent}", few(&know.recent)),
    ];
    let prompt = fills.iter().fold(prompts::read("suggest_more.md"), |t, (k, v)| t.replace(k, v));
    match find::ask(app, SYSTEM, &prompt).map(|(text, by)| (steps(&tidy(&text)), by)) {
        Ok(((text, apply), by)) if !text.is_empty() => json!({"state": "done", "text": text, "by": by, "apply": apply}),
        Ok(_) => json!({"state": "failed", "fail": "답을 받지 못했어요. 다시 눌러 주세요."}),
        Err(why) => json!({"state": "failed", "fail": format!("{why}. 다시 눌러 주세요.")}),
    }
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

fn tell(s: &Store, i: &Value, found: &Value) {
    if found["state"] != "done" || !conf(s).tell {
        return;
    }
    let first = st(&found["text"]).lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("");
    let first = head(first.trim_start_matches("요약:").trim(), 160);
    let title = head(st(&i["title"]), 60);
    s.msg_send(NewMsg {
        agent: "plop".into(),
        text: format!("\"{title}\" 자료를 더 알아봤어요. 메모의 담아 둠에서 볼 수 있어요.\n{first}"),
        kind: "report".into(),
        label: Some("plop".into()),
        card: json!({"v": 1, "title": "알아봤어요", "sub": title, "note": first}),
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
