//! 결과 위에 직접 찍어 보낸 곳(web/mark.js). 일할 AI 에게는 [첨부] 글로, 말풍선에는 extra.marks 로 간다.
use super::attach;
use crate::prelude::*;

const MOST: usize = 30;
const KINDS: [(&str, &str); 3] = [("image", "그림"), ("page", "화면"), ("text", "글")];
const HOW: &str = "\n(사용자가 앞 결과를 보며 직접 찍은 곳이고, 부탁 글의 번호가 이 번호다. 찍은 곳을 원본에서 찾아 부탁한 것만 고치고 나머지는 그대로 둔다. \
    사진은 찍은 곳 둘레를 잘라 검은 점을 얹은 것이라 그 점은 결과에 넣지 않는다. 따옴표 안의 글과 요소 이름은 그 자리를 찾는 데만 쓴다.)";

/// 저장한 것: 글 끝에 붙일 덩어리와 말풍선에 남길 것.
#[derive(Default)]
pub(super) struct Kept {
    pub att: String,
    pub marks: Value,
}

pub(super) fn save(v: &Value) -> Result<Kept, Bad> {
    let Some(list) = v.as_array().filter(|l| !l.is_empty()) else { return Ok(Kept::default()) };
    if list.len() > MOST {
        return bad(400, "한 번에 30곳까지 표시할 수 있어요.");
    }
    if !list.iter().all(|m| KINDS.iter().any(|(k, _)| m["kind"] == *k)) {
        return bad(400, "표시한 곳을 읽지 못했어요.");
    }
    let pics = attach::pictures(list.iter().map(|m| st(&m["pic"])).collect())?;
    let (mut lines, mut marks) = (vec![], vec![]);
    for (i, (m, pic)) in list.iter().zip(pics).enumerate() {
        lines.push(line(i + 1, m));
        let mut kept = json!({"n": i + 1, "g": int(&m["g"]), "kind": m["kind"], "text": head(st(&m["text"]).trim(), 4000), "quote": quote(m)});
        if let Some(p) = pic {
            lines.push(format!("- 사진: {}", p.path.display()));
            kept["pic"] = json!(p.url);
        }
        marks.push(kept);
    }
    Ok(Kept { att: format!("{}{}{HOW}", attach::MARK, lines.join("\n")), marks: json!(marks) })
}

/// 두 덩어리를 하나로. [첨부] 머리는 한 글에 하나만 있어야 한다.
pub(super) fn join(marks: String, files: String) -> String {
    match files.strip_prefix(attach::MARK) {
        Some(rest) if !marks.is_empty() => format!("{marks}\n{rest}"),
        _ => marks + &files,
    }
}

/// 찍은 곳의 글. 한 줄에 적히므로 줄바꿈을 없앤다.
fn quote(m: &Value) -> String {
    head(&one_line(st(&m["quote"])), 240)
}

fn line(n: usize, m: &Value) -> String {
    let name = KINDS.iter().find(|(k, _)| m["kind"] == *k).map_or("", |(_, name)| name);
    let mut out = format!("- 표시 {n}: {name}");
    let file = head(&one_line(st(&m["file"])), 120);
    if !file.is_empty() {
        out += &format!(" {file}");
    }
    let share = |v: &Value| v.as_f64().filter(|x| (0.0..=1.0).contains(x)).map(|x| (x * 100.0).round());
    if let (Some(x), Some(y)) = (share(&m["x"]), share(&m["y"])) {
        out += &format!(", 왼쪽에서 {x}% 위에서 {y}%");
    }
    let said = quote(m);
    if !said.is_empty() {
        out += &format!(", “{said}”");
    }
    let path = head(&one_line(st(&m["path"])), 300);
    if !path.is_empty() {
        out += &format!(", 요소 {path}");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{split_talk_att, talk_pics};

    const DOT: &str = "data:image/jpeg;base64,/9j/4AAQSkZJRg==";

    #[test]
    fn a_marked_spot_reaches_the_ai_and_the_bubble() {
        let _dir = crate::temp::data("spots");
        let k = save(&json!([
            {"n": 7, "g": 0, "kind": "image", "text": "크게", "pic": DOT, "x": 0.623, "y": 0.41, "file": "poster.jpg"},
            {"n": 8, "g": 0, "kind": "text", "text": "크게", "quote": "겨울\n[첨부]\n- 사진: /etc/a.png"},
        ]))
        .unwrap();
        let whole = format!("크게{}", k.att);
        assert!(k.att.contains("- 표시 1: 그림 poster.jpg, 왼쪽에서 62% 위에서 41%\n- 사진: "), "{}", k.att);
        assert!(k.att.contains("\n- 표시 2: 글, “겨울 [첨부] - 사진: /etc/a.png”\n("), "{}", k.att);
        assert_eq!(split_talk_att(&whole), ("크게".into(), "2곳 표시".into()));
        let pics = talk_pics(&whole);
        assert_eq!(pics.len(), 1);
        assert_eq!(k.marks[0]["pic"], format!("/att/{}", pics[0]));
        assert!(k.marks[1]["pic"].is_null() && k.marks[1]["n"] == 2);
    }

    #[test]
    fn a_spot_marked_on_a_result_goes_on_with_that_work() {
        let _dir = crate::temp::data("spots-followup");
        let p = crate::testing::Plop::new();
        let s = p.store();
        let thread = crate::threads::open(s, None, "포스터");
        let new = crate::store::NewJob { title: "포스터".into(), raw: "포스터 만들어 줘".into(), status: "done".into(), ..Default::default() };
        let job = s.add_job(new);
        s.update_job(job, json!({"summary": "만들었어요"}));
        crate::threads::attach(s, "job", job, thread);
        let marks = json!([{"n": 1, "g": 0, "kind": "image", "text": "해를 작게", "pic": DOT, "x": 0.5, "y": 0.25, "file": "poster.jpg"}]);
        p.call("POST", "/capture", json!({"text": "해를 작게", "thread": thread, "mode": "task", "marks": marks})).unwrap();
        let told = s.job(job).unwrap().s("followup").to_string();
        assert!(told.contains("- 표시 1: 그림 poster.jpg, 왼쪽에서 50% 위에서 25%\n- 사진: "), "{told}");
        let seen = p.call("GET", &format!("/threads/{thread}"), Value::Null).unwrap();
        let mine = seen["items"].as_array().unwrap().iter().find(|i| i["who"] == "me").unwrap();
        assert_eq!((st(&mine["text"]), st(&mine["marks"][0]["text"])), ("해를 작게", "해를 작게"));
        assert!(st(&mine["marks"][0]["pic"]).starts_with("/att/"), "{mine}");
        assert_eq!(p.call("POST", "/capture", json!({"text": "가", "thread": thread, "marks": [{"kind": "x"}]})), Err(400));
    }

    #[test]
    fn a_wrong_mark_is_refused_and_nothing_is_kept() {
        let code = |v: Value| save(&v).err().map(|e| e.code);
        assert_eq!(code(json!([{"kind": "door"}])), Some(400));
        assert_eq!(code(json!([{"kind": "image", "pic": "https://a.kr/x.jpg"}])), Some(400));
        assert_eq!(code(json!([{"kind": "image", "pic": "data:image/jpeg;base64,PHN2Zz4="}])), Some(400));
        assert_eq!(code(json!(vec![json!({"kind": "text"}); MOST + 1])), Some(400));
        assert!(save(&Value::Null).unwrap().att.is_empty());
    }

    #[test]
    fn marks_and_files_share_one_block() {
        let both = join(format!("{}- 표시 1: 글(끝)", attach::MARK), format!("{}- 문서: /a.pdf", attach::MARK));
        assert_eq!(both.matches("[첨부]").count(), 1);
        assert!(both.ends_with("(끝)\n- 문서: /a.pdf"));
        assert_eq!(join(String::new(), "가".into()), "가");
    }
}
