//! 스레드 간 질문·답·위임을 화면에만 짧게 표시한다. 원문과 AI가 읽는 역할, 답의 연결은 그대로 둔다.
use super::lead;
use super::plain::{grp, has, hide_paths, md_plain, rx, sub, Captures};
use crate::store::Store;
use crate::threads::page::select;
use crate::util::{cut, int, one_line, st};
use serde_json::{json, Value};
use std::collections::HashMap;

rx!(ASKED, r"(?s)^\[plop 일 #(\d+)\s*이 묻는 말\]\s*(.*)$");
rx!(HANDED, r"\r?\n\(맡긴 곳: plop 일 #(\d+)\)(?: \(프로젝트: [^()\n]+\))?\s*$");
rx!(THREAD_NO, r"(?i)(?:스레드|\bthread)\s*#?\s?\d+(?!\d|\s*(?:개|곳|줄|가지|번째))(?:\s*번)?");
rx!(JOB, r"(?:(?<!\w)(?:plop )?(?:일|작업|요청)\s*)?#\s?\d+(?![0-9a-fA-F_]|\.\d|\s*(?:색|컬러|번째))(?:\s*번)?|(?<!\d)\d+번\s*(?:일|작업|요청)(?![가-힣])");
rx!(WORK, r"(?i)(?:\b(?:tmp|drafts|projects|src|server|windows|appshared)/|hub-ios-)[a-z0-9_./\-]+");
rx!(NAMED_THREAD, r"#\d+\(스레드\s*\d+,\s*(?:지금\s*)?([^()]{1,36})\)");
rx!(CONTEXT, r"^(?:일\s*)?#\d+\s*(?:에서 만든 [^.!?\n]{1,40} 기준으로|이|가|은|는)\s+");
rx!(PREFIX, r"^(?:일\s*)?#\d+\s+(?!(?:에서|에게|으로|때문|관련|까지|대신|부터))(?=[가-힣]{2,})");
rx!(POLITE, r"(알려|찾아|적어|해)\s*줘\.?$");
rx!(REQUEST, r"(?i)주세요|주십시오|부탁|(?:알려|찾아|해|말해|적어)\s*줘|\bplease\b|\btell me\b");
rx!(CLEAR, r"(?i)명령 설명|고치지 (?:말|마)|답만 |읽기만|do not edit|in korean");
rx!(BUILD_NO, r"(?:(?:판|빌드)\s*)?(?<!\d)20\d\d(0[1-9]|1[0-2])([0-2]\d|3[01])\d{4}(?!\d)(?:\s*(?:판|빌드))?");
// 앞의 https 는 건드리지 않으려고 먼저 잡는다. ascii 이름만: 한글이 섞이면 사람이 지은 이름일 때가 많다
rx!(
    INNER,
    r"(?x)
    (?P<url>https?://\S+)
    |(?P<dir>(?<![\w/.\-])[a-z][a-z0-9_.\-]*(?:/[a-z0-9_.\-]+)+/?(?![\w/]))
    |`?(?<![\w./\-])(?:
        [A-Za-z_][A-Za-z0-9]*(?:_[A-Za-z0-9]+)+(?:\([\w.,:\ ]*\))?
        |(?!(?:mac|tv|watch|vision)OS\b)[a-z]{2,}[a-z0-9]*[A-Z][A-Za-z0-9]*(?:\([\w.,:\ ]*\))?
        |[a-z]\w*\(\)
        |\.[a-z][A-Za-z]{2,}
        |(?=[0-9a-f]*\d)(?=[0-9a-f]*[a-f])[0-9a-f]{7,40}
    )(?![A-Za-z0-9_])`?"
);
rx!(DIR_LIKE, r"[_\-]|/[^/]*/|^(?:tmp|src|drafts|data|server|windows|projects)/");

fn question(raw: &str) -> Option<(i64, &str)> {
    let c = ASKED.captures(raw).ok()??;
    Some((grp(&c, 1).parse().ok()?, c.get(2)?.as_str().trim()))
}

/// 본체가 붙인 머리나 맨 끝의 위임 표지만 인식한다. 글 안에 인용한 번호는 내 말로 남긴다.
fn sent(raw: &str) -> Option<(i64, &str, &'static str)> {
    if let Some((job, text)) = question(raw) {
        return Some((job, text, "물었어요"));
    }
    let c = HANDED.captures(raw).ok()??;
    let job = grp(&c, 1).parse().ok()?;
    let text = raw[..c.get(0)?.start()].trim();
    if text.starts_with("같은 스레드의 다른 일이 물었어.") {
        if let Some((_, q)) = text.split_once("\n물음: ") {
            return Some((job, q.split("\n\n[그 일의 결과]").next()?, "물었어요"));
        }
    }
    Some((job, text, "맡겼어요"))
}

/// 파일, 폴더, 코드의 이름만 쉬운 말로.
fn hide(text: &str) -> String {
    let inner = |c: &Captures| {
        let all = grp(c, 0);
        match (c.name("url"), c.name("dir")) {
            (Some(_), _) => all.to_string(),
            (_, Some(d)) if !has(&DIR_LIKE, d.as_str()) => all.to_string(),
            (_, Some(_)) => "폴더\x03".into(),
            _ => "코드\x03".into(),
        }
    };
    let t = sub(&WORK, &hide_paths(text), |_| "폴더\x03".into());
    let t = sub(&NAMED_THREAD, &t, |c| grp(c, 1).into());
    let t = sub(&THREAD_NO, &t, |_| "다른 스레드\x03".into());
    let t = sub(&JOB, &t, |_| "다른 일\x03".into());
    let t = sub(&BUILD_NO, &t, |c| format!("{}월 {}일 판\x03", grp(c, 1).trim_start_matches('0'), grp(c, 2).trim_start_matches('0')));
    // 표시(\x03)가 붙은 낱말은 한 번 더 지나며 조사를 맞추고 되풀이를 합친다
    hide_paths(&sub(&INNER, &t, inner))
}

/// 문장마다. 5.6 처럼 숫자 사이의 점에서는 나누지 않는다.
fn sentences(text: &str) -> Vec<&str> {
    let (mut out, mut from) = (vec![], 0);
    let mut chars = text.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        let ends = c == '\n' || (".?!。？！".contains(c) && chars.peek().is_none_or(|n| n.1.is_whitespace()));
        if ends {
            out.push(text[from..i + c.len_utf8()].trim());
            from = i + c.len_utf8();
        }
    }
    out.push(text[from..].trim());
    out.retain(|x| !x.is_empty());
    out
}

/// 지시와 배경이 긴 글에서도 실제 질문을 우선한다. 답은 첫 결론부터 읽는다.
fn gist(text: &str, asking: bool) -> String {
    let rank = |s: &&str| match *s {
        a if a.ends_with(['?', '？']) => 0,
        a if has(&CLEAR, a) => 3,
        a if has(&REQUEST, a) => 1,
        _ => 2,
    };
    let parts = sentences(text);
    let best = if asking {
        parts.into_iter().min_by_key(rank)
    } else {
        parts.iter().copied().find(|s| !s.starts_with("## ") && !s.starts_with("~~~")).or_else(|| parts.first().copied())
    };
    let line = sub(&CONTEXT, best.unwrap_or_default(), |_| String::new());
    let line = sub(&PREFIX, &line, |_| String::new());
    let line = if asking { sub(&POLITE, &line, |c| format!("{} 주세요.", grp(c, 1))) } else { line };
    let plain = hide(&md_plain(&line, false));
    cut(&one_line(&plain), 72)
}

struct Note {
    thread: Option<i64>,
    title: String,
    verb: &'static str,
    body: String,
}

impl Note {
    // 대화에서 이미 보낸 곳과 이유를 나눴으면 원래의 일 번호 대신 그 이름표를 쓴다.
    fn from_parts(parts: &Value) -> Option<Self> {
        let parts = parts.as_array()?;
        let from = parts.first().filter(|p| p["as"] == "from")?;
        let thread = from["thread"].as_i64()?; // 같은 스레드 안에서 맡긴 일은 기존 표시를 유지한다.
        let words = parts.iter().find(|p| p["as"] == "text")?;
        let verb = if words["label"] == "질문" { "물었어요" } else { "맡겼어요" };
        Some(Self { thread: Some(thread), title: st(&from["title"]).into(), verb, body: gist(st(&words["text"]), true) })
    }

    fn put(self, it: &mut Value, answer: bool) {
        let whole = one_line(&hide(&self.title));
        let name = cut(&whole, 28);
        let label = if !name.is_empty() {
            format!("「{name}」")
        } else if answer {
            "이 스레드".into()
        } else {
            "다른 스레드".into()
        };
        let mut text = format!("{label}에서 {}\n{}", self.verb, self.body);
        if let Some(parts) = it.get_mut("parts").and_then(Value::as_array_mut).filter(|p| !answer && p.first().is_some_and(|v| v["as"] == "from")) {
            for part in parts {
                match st(&part["as"]) {
                    "from" => {
                        part["title"] = json!(name);
                        part["text"] = json!(format!("{label}에서 {}", self.verb));
                    }
                    "text" => part["text"] = json!(self.body),
                    "why" => {
                        let why = hide(st(&part["text"]));
                        text.push_str(&format!("\n이유: {why}"));
                        part["text"] = json!(why);
                    }
                    _ => {}
                }
            }
        }
        if it["who"] == "me" {
            it["who"] = json!("plop");
        }
        if it["role"] == "me" {
            it["role"] = json!("hub");
        }
        if it["k"] == "me" {
            it["k"] = json!("reply");
            if it["talk"].is_number() {
                it["id"] = it["talk"].clone();
            }
        }
        // 앱과 웹에서 text 대신 먼저 읽는, 원문으로 만든 꾸밈은 사용하지 않는다.
        if let Some(obj) = it.as_object_mut() {
            obj.shift_remove("blocks");
            obj.shift_remove("rich");
        }
        let say = if whole.is_empty() {
            format!("{label}에서 {}", self.verb)
        } else {
            format!("{}에서 {}", lead::chip(&whole, self.thread.unwrap_or(0)), self.verb)
        };
        lead::put(it, say, text.split_once('\n').map_or("", |t| t.1).trim());
        it["text"] = json!(text.trim_end());
        it[if answer { "reply_from" } else { "from" }] = json!({
            "thread": self.thread, "title": (!name.is_empty()).then_some(name), "text": self.body, "verb": self.verb
        });
    }
}

/// 답의 대상은 reply_to로 찾는다. 이전 기록에서만 같은 줄의 연속한 두 말을 짝짓는다.
/// 앞쪽 대화가 잘린 검색·더 보기에서도 다른 질문의 답과 섞이지 않는다.
const ANSWERS: &str = "SELECT a.id,a.text,a.done,a.failed,b.text AS asked,t.id AS thread,t.title FROM talk a
    JOIN talk b ON b.id=coalesce(CASE WHEN json_valid(a.extra) THEN json_extract(a.extra,'$.reply_to') END,a.id-1)
    JOIN thread_items i ON i.kind='talk' AND i.ref=a.id
    JOIN thread_items m ON m.kind='talk' AND m.ref=b.id AND m.thread=i.thread
    JOIN threads t ON t.id=i.thread
    WHERE a.id IN ({ids}) AND a.role='hub' AND b.role='me' AND b.text LIKE '[plop 일 #%'";
const SENDERS: &str = "SELECT j.id,t.id AS thread,coalesce(nullif(t.title,''),j.title) AS title FROM jobs j
    LEFT JOIN thread_items i ON i.kind='job' AND i.ref=j.id LEFT JOIN threads t ON t.id=i.thread
    WHERE j.id IN ({ids})";

/// 일에서 가져온 말은 끝의 위임 표시가 400자 뒤에 있을 수도 있다.
/// 말풍선을 중복 없이 배치한 다음 원래 표시를 확인한다.
pub fn thread(s: &Store, page: &crate::threads::page::Page, here: i64, items: &mut Vec<Value>) {
    let mut extra = vec![];
    for (at, it) in items.iter_mut().enumerate() {
        let job = it["kind"] == "job" && !st(&it["ask"]).is_empty();
        let id = int(&it[if job { "id" } else { "from_job" }]);
        if id <= 0 {
            continue;
        }
        let Some(j) = page.job(id) else { continue };
        let raw = crate::threads::text::bubble(j.s("raw"));
        if sent(&raw).is_none() {
            continue;
        }
        if job {
            // 예전 앱은 job.ask를 항상 내 말로 그린다. 별도 말풍선으로 보낸다.
            it["ask"] = json!("");
            let mut line = json!({"kind":"talk", "who":"me", "from_job":id, "text":raw, "at":it["at"], "done":true});
            if it["ask_parts"].is_array() {
                line["parts"] = it["ask_parts"].take();
            }
            extra.push((at, line));
        } else {
            it["text"] = json!(raw);
        }
    }
    for (at, line) in extra.into_iter().rev() {
        items.insert(at, line);
    }
    conversation(s, items);
    items.iter_mut().for_each(|it| lead::stay(it, here));
}

/// 이미 화면에 보이는 안내와 같은 스레드로 가는 자동 안내만 겹쳐 놓는다.
/// 행 수를 보존해야 하는 검색·목록의 인덱스나 저장된 대화는 바꾸지 않는다.
pub fn conversation(s: &Store, items: &mut Vec<Value>) {
    present(s, items);
    items.dedup_by(|b, a| {
        if a["lead"].is_null() || a["lead"] != b["lead"] || a["lead"]["body"] != "" {
            return false;
        }
        let say = st(&a["lead"]["say"]);
        let clean = |v: &Value| {
            (v["who"] == "plop" || v["role"] == "hub" || v["k"] == "reply")
                && lead::is_saved(st(&v["text"]))
                && v["done"] != false
                && v["failed"] != true
                && v["wait"] != true
                && ["media", "att", "parts", "card", "many", "show", "files"].iter().all(|k| v[*k].is_null())
        };
        let same_time = match (a["at"].as_f64(), b["at"].as_f64()) {
            (Some(x), Some(y)) => (y - x).abs() <= 120.0,
            _ => a["at"] == b["at"] && a["day"] == b["day"],
        };
        same_time && say.contains("](plop:thread/") && !say.contains("](plop:thread/0)") && clean(a) && clean(b)
    });
}

/// 화면에 내보내기 직전에 한 번만 부른다. 일반 대화의 말과 서식은 건드리지 않는다.
pub fn present(s: &Store, items: &mut [Value]) {
    let mut senders = vec![];
    let mut requests = vec![];
    let mut replies = vec![];
    let mut notices = vec![];
    let mut positions = HashMap::new();
    for (at, it) in items.iter_mut().enumerate() {
        if it["who"] == "me" || it["role"] == "me" || it["k"] == "me" {
            if let Some((id, words, verb)) = sent(st(&it["text"])) {
                senders.push(id);
                requests.push((at, id, gist(words, true), verb));
            } else if let Some(note) = Note::from_parts(&it["parts"]) {
                note.put(it, false);
            }
        } else if it["who"] == "plop" || it["role"] == "hub" || it["k"] == "reply" {
            let id = int(&it["id"]);
            if id > 0 {
                replies.push(id);
                positions.insert(id, at);
            }
            if lead::is_saved(st(&it["text"])) {
                notices.push((at, id));
            }
        }
    }
    let names: HashMap<_, _> = select(s, SENDERS, &senders).into_iter().map(|r| (r.i("id"), r)).collect();
    for (at, id, body, verb) in requests {
        let sender = names.get(&id);
        let thread = sender.and_then(|r| r.oi("thread"));
        let title = sender.map_or("", |r| r.s("title")).to_owned();
        Note { thread, title, verb, body }.put(&mut items[at], false);
    }
    for (id, note) in answers(s, &replies) {
        note.put(&mut items[positions[&id]], true);
    }
    name_notices(s, items, &notices);
}

/// 저장된 안내 문장: 옮긴 줄은 옮겨 간 스레드를, 나머지는 그 줄이 붙은 스레드를 이름표로 연다.
fn name_notices(s: &Store, items: &mut [Value], notices: &[(usize, i64)]) {
    let ids: Vec<i64> = notices.iter().map(|n| n.1).collect();
    // 프로젝트 대화에는 이동 정보가 빠져 있으므로 원래 말에서 목적지를 함께 읽는다.
    let rows = select(
        s,
        "SELECT t.id, i.thread, CASE WHEN json_valid(t.extra) THEN json_extract(t.extra,'$.relocated.thread') END AS dest
        FROM talk t LEFT JOIN thread_items i ON i.kind='talk' AND i.ref=t.id WHERE t.id IN ({ids})",
        &ids,
    );
    let targets: HashMap<i64, i64> = rows.iter().map(|r| (r.i("id"), r.oi("dest").filter(|id| *id > 0).unwrap_or_else(|| r.i("thread")))).collect();
    for (at, id) in notices {
        let it = &mut items[*at];
        let gone = [&it["relocated"], &it["extra"]["relocated"]].map(|r| int(&r["thread"])).into_iter().find(|t| *t > 0);
        lead::saved(it, gone.or(targets.get(id).copied()).unwrap_or(0));
    }
}

fn answers(s: &Store, ids: &[i64]) -> impl Iterator<Item = (i64, Note)> {
    select(s, ANSWERS, ids).into_iter().filter_map(|r| {
        question(r.s("asked"))?;
        let verb = if r.b("failed") {
            "답하지 못했어요"
        } else if r.b("done") {
            "답했어요"
        } else {
            "답을 쓰고 있어요"
        };
        Some((r.i("id"), Note { thread: r.oi("thread"), title: r.s("title").into(), verb, body: gist(r.s("text"), false) }))
    })
}

pub fn live(s: &Store, id: i64, event: &mut Value) {
    if let Some((_, note)) = answers(s, &[id]).next() {
        note.put(event, true);
    } else if event["done"] != false && lead::is_saved(st(&event["text"])) {
        name_notices(s, std::slice::from_mut(event), &[(0, id)]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::memory_store;

    fn trip() -> Store {
        let s = memory_store();
        s.x("INSERT INTO threads(id,title,state,created,updated) VALUES(12,'숙소 찾기','open',1,1),(13,'일정 초안','open',1,1)", []);
        s.x("INSERT INTO jobs(id,title,raw,status,created) VALUES(120,'일정 초안','','done',1),(121,'숙소 찾기','','running',1)", []);
        s.x("INSERT INTO thread_items(thread,kind,ref,at) VALUES(12,'job',121,1),(13,'job',120,1)", []);
        s
    }

    #[test]
    fn a_long_delegation_never_turns_into_a_user_message() {
        let s = trip();
        let raw = format!("숙소를 찾아 줘. {}\n(맡긴 곳: plop 일 #121)", "긴 배경. ".repeat(100));
        s.x("UPDATE jobs SET raw=? WHERE id=120", [&raw]);
        let page = crate::threads::page::Page::detail(&s, 13);
        let ask = crate::threads::text::ask_text(&raw);
        for old in [false, true] {
            let mut items =
                if old { vec![json!({"kind":"job","id":120,"ask":ask})] } else { vec![json!({"kind":"talk","from_job":120,"who":"me","text":ask})] };
            thread(&s, &page, 13, &mut items);
            assert_eq!(items[0]["who"], "plop");
            assert_eq!(items[0]["text"], "「숙소 찾기」에서 맡겼어요\n숙소를 찾아 주세요.");
            assert_eq!(items[0]["lead"], json!({"say": "[숙소 찾기](plop:thread/12)에서 맡겼어요", "body": "숙소를 찾아 주세요."}));
            assert!(!old || items[1]["ask"] == "");
        }
    }

    #[test]
    fn a_formatted_question_keeps_its_reason_and_the_senders_thread() {
        let s = trip();
        let raw = "[plop 일 #121 이 묻는 말] tmp/trip-1b 를 참고했어요. 어디에서 끝나나요?";
        let word = crate::threads::handed::shown(&s, raw, "숙소를 정하려고", Some(13)).unwrap();
        let mut items = [word.on(json!({"k":"me","talk":32}), "text", "parts")];
        present(&s, &mut items);
        let line = &items[0];
        assert_eq!(line["k"], "reply");
        assert_eq!(line["from"]["thread"], 12);
        assert_eq!(line["text"], "「숙소 찾기」에서 물었어요\n어디에서 끝나나요?\n이유: 숙소를 정하려고 해요.");
        assert_eq!(line["parts"][1]["text"], "숙소를 정하려고 해요.");
        assert_eq!(line["parts"][2]["text"], "어디에서 끝나나요?");
        assert!(!line.to_string().contains("trip-1b"));
    }

    #[test]
    fn only_adjacent_identical_plain_notices_for_the_same_destination_collapse() {
        let s = trip();
        let notice = |id| json!({"who":"plop", "at":1.0, "text":"「둘째 날」는 앞서 맡긴 「일정 초안」를 바꾸는 말로 보여서, 앞 일을 고쳐서 진행해요.", "relocated":{"thread":id}});
        let mut media = notice(13);
        media["media"] = json!([{"kind":"pdf"}]);
        let mut me = notice(13);
        me["who"] = json!("me");
        let mut later = notice(13);
        later["at"] = json!(300.0);
        let mut rows = vec![notice(13), notice(13), notice(14), notice(13), media.clone(), notice(13), me.clone(), me, notice(13), later, notice(0), notice(0)];
        conversation(&s, &mut rows);
        assert_eq!(rows.len(), 11);
        assert!(st(&rows[1]["lead"]["say"]).contains("/14)"));
        assert_eq!(rows[3]["media"], media["media"]);
    }

    #[test]
    fn a_saved_notice_names_the_thread_it_opens() {
        let s = trip();
        let add = |text: &str, extra| {
            let id = s.add_talk("hub", text, true, extra);
            s.x("INSERT INTO thread_items(thread,kind,ref,at) VALUES(13,'talk',?,1)", [id]);
        };
        add("「둘째 날」는 앞서 맡긴 「일정 초안」를 바꾸는 말로 보여서, 앞 일을 고쳐서 진행해요.", json!({}));
        add("이 부탁은 '숙소 찾기'에 이어지는 일이라 그 스레드로 옮겼어요.", json!({"relocated": {"thread": 12}}));
        add("일정을 고칠게요.", json!({}));
        let rows = s.talk_list(3);
        assert_eq!(rows[0]["lead"]["say"], "앞서 맡긴 [일정 초안](plop:thread/13) 일을 고쳐서 진행해요");
        assert_eq!(rows[1]["lead"]["say"], "[숙소 찾기](plop:thread/12)에 이어지는 일이라 그 스레드로 옮겼어요");
        assert!(rows[2]["lead"].is_null());
        let id = int(&rows[1]["id"]);
        let mut room = json!({"k":"reply", "id":id, "text":rows[1]["text"]});
        present(&s, std::slice::from_mut(&mut room));
        assert_eq!(room["lead"], rows[1]["lead"]);
        let mut event = json!({"text":"‘숙소 찾기’ 스레드에서 열어요.", "done":true});
        live(&s, id, &mut event);
        assert_eq!(event["lead"]["say"], "[숙소 찾기](plop:thread/12) 스레드에서 열어요");
    }

    #[test]
    fn sender_labels_have_english() {
        let lines = ["「Travel」에서 물었어요\nWhere?", "「Plan」에서 답했어요\nHere.", "다른 스레드에서 맡겼어요", "이 스레드에서 답을 쓰고 있어요"];
        assert!(crate::testing::without_english(lines).is_empty());
    }

    #[test]
    fn only_machine_messages_change_sides() {
        let s = trip();
        let raw = "[plop 일 #121 이 묻는 말] 안녕하세요. tmp/trip-20b 를 참고했어요. 셋째 날에 어디서 끝나나요? 답만 주세요.";
        let mine = json!({"who":"me","text":"일 #121 질문에 [plop 일 #121 이 묻는 말] 표시가 남나요?"});
        let mut lines = vec![
            mine.clone(),
            json!({"who":"me","text":raw}),
            json!({"k":"me","talk":1,"text":raw}),
            json!({"role":"me","text":"취소 규정을 찾아 줘.\n(맡긴 곳: plop 일 #121) (프로젝트: 여행)"}),
            json!({"who":"me","text":"[plop 일 #999 이 묻는 말] 끝났나요?"}),
        ];
        present(&s, &mut lines);
        assert_eq!(lines[0], mine);
        assert_eq!(lines[1]["text"], "「숙소 찾기」에서 물었어요\n셋째 날에 어디서 끝나나요?");
        assert_eq!(lines[1]["who"], "plop");
        assert_eq!(lines[2]["k"], "reply");
        assert_eq!(lines[2]["text"], lines[1]["text"]);
        assert_eq!(lines[3]["role"], "hub");
        assert_eq!(lines[3]["text"], "「숙소 찾기」에서 맡겼어요\n취소 규정을 찾아 주세요.");
        assert_eq!(lines[4]["text"], "다른 스레드에서 물었어요\n끝났나요?");
    }

    #[test]
    fn no_internal_names_in_the_visible_words() {
        assert_eq!(gist("#20 일정에 맞춰 숙소를 찾아 줘.", true), "일정에 맞춰 숙소를 찾아 주세요.");
        assert_eq!(gist("#1085 가 앱에서 더 고칠 것을 찾았나요? 짧게 답해 주세요.", true), "앱에서 더 고칠 것을 찾았나요?");
        assert_eq!(gist("#20 에서 만든 여행 일정 기준으로 어느 동네인지 알려 줘.", true), "어느 동네인지 알려 주세요.");
        for raw in [
            "일 #1084(스레드 124)에서 tmp/hub-ios-1084b 에 합치는 중인가요?",
            "#1과 #99991이 tmp/hub-ios-1084b에서 답했어요.",
            "일 #1084의 now_full 값은 AppShared/Native/Rebuild/Sample.swift 에 있어요.",
            "먼저 /Users/me/Work/trip/drafts/플롭-1100-일정.md 를 확인했어요.",
            "스레드 #12 에서는 3.5시간 걸려요.",
        ] {
            let brief = gist(raw, true);
            for hidden in ["#", "tmp/", "hub-ios", "AppShared", "now_full", ".swift", "/Users/", "플롭-1100", "124"] {
                assert!(!brief.contains(hidden), "{raw} → {brief}");
            }
        }
        assert_eq!(gist("아이폰 2.0.6에서 스레드 3개를 열었어요.", false), "아이폰 2.0.6에서 스레드 3개를 열었어요.");
        assert_eq!(gist("## 답\n\n항구에서 끝나요. 나머지는 따로 보여요.", false), "항구에서 끝나요.");
        assert!(gist(&"길어요".repeat(500), true).chars().count() <= 72);
    }

    #[test]
    fn a_reply_is_matched_by_id_not_the_last_question() {
        let s = trip();
        let add = |role, text, extra| {
            let id = s.add_talk(role, text, true, extra);
            s.x("INSERT INTO thread_items(thread,kind,ref,at) VALUES(13,'talk',?,1)", [id]);
            id
        };
        let q = add("me", "[plop 일 #121 이 묻는 말] 어디에 가나요?", json!({}));
        let own = add("me", "내가 쓴 글", json!({}));
        let a = add("hub", "**항구예요.**\n코드는 tmp/secret-123 에 있어요.", json!({"reply_to":q}));
        add("hub", "내 질문에 한 대답", json!({"reply_to":own}));
        let rows = s.talk_list(2);
        let mut event = json!({"id":a, "text":"보내는 중", "rich":"tmp/secret-123"});
        live(&s, a, &mut event);
        assert_eq!(event["text"], rows[0]["text"]);
        assert_eq!(event["lead"], json!({"say": "[일정 초안](plop:thread/13)에서 답했어요", "body": "항구예요."}));
        assert!(event["rich"].is_null());
        assert_eq!(rows[0]["text"], "「일정 초안」에서 답했어요\n항구예요.");
        assert!(rows[0]["blocks"].is_null() && rows[0]["rich"].is_null());
        assert_eq!(rows[1]["text"], "내 질문에 한 대답");
        s.set_talk(a, "", false, false, None);
        assert_eq!(s.talk_list(2)[0]["text"], "「일정 초안」에서 답을 쓰고 있어요");
        s.set_talk(a, "다시 시도해요.", true, true, None);
        assert_eq!(s.talk_list(2)[0]["text"], "「일정 초안」에서 답하지 못했어요\n다시 시도해요.");
    }
}
