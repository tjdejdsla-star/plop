//! 확인 하나(asks 한 줄) → 카드 한 장: 물음(text), 누르면 생기는 일(line), 접어 둔 원문(detail), 단추(acts).
use super::hold;
use crate::permissions::plain::{self, Plain};
use crate::permissions::{look_first, IMPORTANT};
use crate::prelude::*;
use crate::ship;
use crate::site::{self, landed};
use crate::threads::text::{plain as clean, rx};
use crate::work::before;
use crate::{choice, lastask};

/// 밖으로 보내는 허용이 기다리는 초
pub const HOLD: f64 = 5.0;
/// 접어 둔 메일 본문의 앞부분을 카드에 보이는 길이
const PEEK: usize = 100;
/// 이보다 오래 남은 물음에는 남은 때를 적지 않는다
const UNTIL_MAX: f64 = 6.0 * 3600.0;
const LINE_MAX: usize = 200;
const DETAIL_MAX: usize = 1500;
const LABEL_MAX: usize = 12;
/// 내 메일 계정에서 바로 보내거나 문서를 바꾸는 물음. 받는 사람이 든 여러 줄 글이 온다
pub const MAIL: &str = "플롭 직접 전송";
const BODY: &str = "플롭 본문 변경";
// 누르면 잃는 것이 있다고 적힌 카드
rx!(GONE, "덮어써|사라져|사라질|되돌릴 수 없");

/// 카드 한 장을 채워 가는 것.
#[derive(Default)]
struct Card {
    text: String,
    /// 왜 하는지. 모르면 빈 글
    why: String,
    line: String,
    /// 줄의 이름표를 plop 이 달았는가. AI 가 쓴 글에서는 받는 사람을 읽어 내지 않는다
    named: bool,
    detail: String,
    /// 접어 둔 것의 이름
    label: String,
    acts: Vec<Value>,
    /// 이 컴퓨터 밖으로 나가는 일인가
    out: bool,
    /// 잃는 것이 있는 일인가. 화면이 한 줄을 또렷하게 보인다
    grave: bool,
}

impl Card {
    /// 이유까지 담은 글. 조각을 모르는 화면은 이것을 그대로 보인다.
    fn whole(&self) -> String {
        plain::rows(&[("이유", &self.why)], &self.line)
    }
}

fn call(id: i64, body: Value) -> Value {
    json!({"path": format!("/ask/{id}"), "body": body})
}

fn act(id: &str, label: &str, call: Value) -> Value {
    json!({"id": id, "label": label, "call": call})
}

fn question(title: &str) -> String {
    let t = title.trim();
    if t.ends_with("까요") {
        format!("{t}?")
    } else {
        t.into()
    }
}

/// 허용한 뒤에 "이번만으로" 바꾸는 화면은 그리지 않고, 그것을 모르는 앱만 단추로 그린다.
fn once(call: Value) -> Value {
    let mut a = act("once", "이번만", call);
    a["place"] = json!("after");
    a
}

fn first<'a>(of: &[&'a str]) -> &'a str {
    of.iter().copied().find(|t| !t.trim().is_empty()).unwrap_or("")
}

/// 허용과 거절. 이름을 따로 준 카드는 그 이름으로.
fn two(id: i64, more: &Value, yes: &str, no: &str) -> Vec<Value> {
    let label = |k: &str, or: &str| head(first(&[st(&more[k]), or]), LABEL_MAX);
    vec![act("allow", &label("yes_label", yes), call(id, json!({"allow": true}))), act("deny", &label("no_label", no), call(id, json!({"allow": false})))]
}

pub fn is_ship(a: &Row) -> bool {
    a.s("kind") == ship::KIND || truthy(&a.json("more")["ship"])
}

/// 이 컴퓨터 앞에서 해 주셔야 하는 것인가.
fn by_hand(a: &Row) -> bool {
    a.b("mac") || a.s("kind") == pc!("PC에서 직접")
}

/// 원본에 못 합친 일의 물음은 자리의 기록에서 만든 카드로 보인다.
fn merge(s: &Store, a: &Row) -> Option<Value> {
    let job = a.oi("job_id").filter(|_| a.s("kind") == site::ASK)?;
    let need = landed::need(job, &s.get(&format!("{}{job}", landed::KEY)), &Default::default())?;
    Some(super::dress(need, super::thread_of(s, job).unwrap_or(0)))
}

/// 카드 한 장.
pub fn of(s: &Store, a: &Row) -> Value {
    if a.s("kind") == choice::KIND {
        return choose(s, a);
    }
    if let Some(c) = merge(s, a) {
        return c;
    }
    if a.s("kind") == lastask::KIND {
        let mut out = lastask::need_of(a);
        if let Some(h) = hold::of(s, a.i("id")) {
            out["hold"] = h;
        }
        return out;
    }
    let (id, more) = (a.i("id"), a.json("more"));
    let mut c = made(a, &more);
    let (whole, parts) = words(a, &mut c);
    let ship = is_ship(a);
    let mut out = json!({
        "kind": if ship { "ship" } else { "ask" }, "text": c.text, "acts": later(std::mem::take(&mut c.acts), c.out),
        "ref": format!("ask:{id}"), "step": if ship { ship::KIND } else { "확인하기" },
    });
    if ship {
        with_ship(s, a, &c, &mut out);
    }
    if let Some(v) = impact(s, a, &c) {
        out["impact"] = v
    }
    if c.grave {
        out["grave"] = json!(true);
    }
    let line = whole.lines().map(|l| clean(l, Some(LINE_MAX))).collect::<Vec<_>>().join("\n");
    if !line.is_empty() {
        out["line"] = json!(line);
        out["note"] = json!(line);
    }
    if !parts.is_empty() {
        out["parts"] = json!(parts);
    }
    let detail = crate::util::cut(c.detail.trim(), DETAIL_MAX);
    if ![c.text.trim(), c.line.trim(), whole.trim(), ""].contains(&detail.as_str()) {
        out["detail"] = json!(detail);
        out["detail_label"] = json!(c.label);
    }
    // 답을 받는 기준과 같은 시각을 쓴다. 만료 처리 직전까지 남아 있는 카드에도 시각을 보낸다.
    if let Some(end) = a.of("expires").filter(|end| a.b("blocking") && *end - now() < UNTIL_MAX) {
        out["until"] = json!(end);
    }
    if a.b("tool_name") && !by_hand(a) && !look_first(a.s("kind")) && !c.out && !truthy(&more["src"]) {
        out["batch"] = json!(true);
    }
    if !a.b("blocking") {
        out["close"] = call(id, json!({"allow": false}));
    }
    if let Some(h) = hold::of(s, id) {
        out["hold"] = h;
    }
    out
}

// 카드를 위해 임의의 파일을 열지 않고 도구가 제시한 두 값만 쓴다.
// 메일 주소와 첨부는 parts 안의 원래 줄을 그대로 둔다.
fn impact(s: &Store, a: &Row, c: &Card) -> Option<Value> {
    let mut v = json!({});
    let input = a.json("tool_input");
    let field = |names: &[&str]| names.iter().find_map(|key| input[*key].as_str()).unwrap_or_default();
    let target = field(&["file_path", "path", "filePath", "source", "old_path"]);
    if !target.is_empty() && a.b("tool_name") {
        let (before, after) = match (input["old_string"].as_str(), input["new_string"].as_str()) {
            (Some(b), Some(n)) => (b, n),
            _ => (target, field(&["new_name", "newName", "new_path", "newPath", "destination", "destinationPath"])),
        };
        if !after.is_empty() && before != after {
            let secret = [".env", ".pem", "password", "token", "id_rsa", "secret"].iter().any(|word| target.to_ascii_lowercase().contains(word));
            if !secret {
                let clean = |t: &str| crate::store::scrub(&one_line(t), 200);
                if before != target {
                    v["target"] = json!(clean(target))
                }
                v["before"] = json!(clean(before));
                v["after"] = json!(clean(after));
                v["undo"] = json!("되돌릴 수 있는지 확인하지 못했어요.");
            }
        }
    }
    if c.out || c.grave {
        if let Some(id) = a.oi("job_id") {
            let todo = site::preview::unchecked(s, id);
            if !todo.is_empty() {
                v["unchecked"] = json!(todo)
            }
        }
    }
    truthy(&v).then_some(v)
}

/// 무엇을 묻는지에 맞는 카드.
fn made(a: &Row, more: &Value) -> Card {
    match a.s("kind") {
        _ if is_ship(a) => ship_card(a, more),
        "시작 전" => before_start(a, more),
        "키" => key(a, more),
        _ if a.b("tool_name") => tool(a, more),
        _ => told(a, more),
    }
}

/// 이유까지 담은 글과, 이름표와 칸으로 그릴 조각들. 한마디뿐이면 글이 이미 그것이라 조각은 비운다.
fn words(a: &Row, c: &mut Card) -> (String, Vec<Value>) {
    let mut parts = if c.named { plain::parts(&c.whole()) } else { vec![] };
    if c.out && c.label == "내용" {
        mail_parts(a, c, &mut parts);
    }
    if parts.iter().all(|p| p["as"] == "note") {
        parts.clear();
    }
    (c.whole(), parts)
}

/// 올리기 카드에 더 싣는 것: 목록의 한 줄과, 보고 정할 화면.
fn with_ship(s: &Store, a: &Row, c: &Card, out: &mut Value) {
    let release = &a.json("more")["release"];
    out["sub"] = json!(format!("{} {}", c.text, c.line).trim()); // 목록의 한 줄에는 무엇을 올리는지까지
    if release.is_object() {
        out["release_review"] = json!(true);
        out["job"] = a.v("job_id").clone();
        out["show"] = release["show"].clone();
        return;
    }
    let seen = s.job(a.i("job_id")).map(|j| crate::result::show::screens(s, &j)).unwrap_or_default();
    if !seen.is_empty() {
        out["show"] = json!(seen); // 고친 화면을 보고 정하게
    }
}

/// 밖으로 보내는 허용은 조금 뒤에. 거절은 바로.
fn later(acts: Vec<Value>, out: bool) -> Vec<Value> {
    let wait = |mut a: Value| {
        if out && a["call"]["body"]["allow"] == true {
            a["call"]["body"]["after"] = json!(HOLD as i64);
        }
        a
    };
    acts.into_iter().map(wait).collect()
}

/// 일이 하다가 물은 것. 고르지 않기는 단추가 아니라 X 다.
fn choose(s: &Store, a: &Row) -> Value {
    let id = a.i("id");
    let mut c = choice::need_of(a);
    let m = a.json("more");
    if m["race"].is_null() {
        c["write"] = json!({"path": format!("/ask/{id}"), "body": {}, "key": "text", "hint": "다르게 쓰기"});
    }
    if choice::required(&m) {
        c["required"] = json!(true);
        c["step"] = json!("답을 기다리고 있어요");
        let why = st(&c["note"]).trim().trim_end_matches('.');
        c["note"] =
            json!(if why.is_empty() { "답을 주시면 이어서 할게요.".to_string() } else { format!("{why}. 답을 주시면 이어서 할게요.") });
    }
    if truthy(&c["note"]) {
        c["line"] = c["note"].clone();
    }
    if !choice::required(&m) || !choice::is_active(s, a.i("job_id")) {
        c["close"] = call(id, json!({"allow": false}));
    }
    c
}

fn ship_card(a: &Row, more: &Value) -> Card {
    let id = a.i("id");
    let what = clean(first(&[st(&more["does"][0]), a.s("what")]), Some(60));
    let answer = |name: &str, label: &str, allow: bool| act(name, label, call(id, json!({"allow": allow})));
    let mut skip = act("skip", "반영하지 않고 끝내기", json!({"path": "/guard/skip", "body": {"ref": format!("ask:{id}")}}));
    skip["place"] = json!("more");
    if let release @ Value::Object(_) = &more["release"] {
        let ready = release["ready"] == true;
        let mut acts = vec![answer("later", "나중에", false), skip];
        if ready {
            acts.insert(0, act("ship", "올리기", call(id, json!({"allow":true,"seen":true}))));
        }
        return Card {
            text: st(&release["question"]).into(),
            line: if ready { st(&release["line"]) } else { ship::review::MISSING }.into(),
            detail: what,
            label: "올릴 곳".into(),
            acts,
            out: true,
            ..Card::default()
        };
    }
    Card {
        text: "올릴까요?".into(),
        acts: vec![answer("ship", ship::where_to(&what), true), answer("later", "나중에", false), skip],
        line: what,
        out: true,
        ..Card::default()
    }
}

/// 새로 만드는 일을 시작하기 앞. 바꿀 점은 카드가 아니라 그 스레드의 쓰는 칸에 적는다(before::go).
fn before_start(a: &Row, more: &Value) -> Card {
    let (line, detail) = before::words(more);
    let (text, yes) = before::asking(a.s("frm"));
    Card { text, line, detail, label: "자세히".into(), acts: two(a.i("id"), more, &yes, "나중에"), ..Card::default() }
}

/// 보관한 키 빌려주기.
fn key(a: &Row, more: &Value) -> Card {
    let id = a.i("id");
    let yes = |note: &str| call(id, json!({"allow": true, "note": note}));
    let deny = two(id, more, "허용", "거절").remove(1);
    let acts = if more["if_yes"] == "이번만" {
        vec![act("allow", "빌려주기", yes("once")), deny] // 쓸 때마다 묻기로 한 키
    } else {
        let mut always = act("always", "항상 빌려주기", yes("always"));
        always["place"] = json!("more");
        vec![act("allow", "빌려주기", call(id, json!({"allow": true}))), deny, once(yes("once")), always]
    };
    let text = question(a.s("title"));
    let line = plain::rows(&[("받는 곳", st(&more["to"])), ("보내는 내용", st(&more["sent"]))], "키 값은 AI에게 보이지 않아요.");
    Card {
        why: plain::purpose(&text, st(&more["why"]), &line).into(),
        text,
        line,
        named: true,
        detail: st(&more["detail"]).into(),
        label: "주소".into(),
        acts,
        ..Card::default()
    }
}

/// 보낸 것을 되돌릴 수 없다는 말은 치지 않는다. 보내는 것은 5초 안에 취소할 수 있다.
fn loses(line: &str) -> bool {
    GONE.is_match(line) && !line.contains("보낸 것")
}

/// 요약에서 줄인 항목은 실제 전송 값과 가림 처리된 원문이 일치할 때만 채운다.
/// 옛 화면에는 원문을 그대로 두고, 이름표가 있는 화면에서만 중복을 뺀다.
fn complete_headers(a: &Row, rest: &str, parts: &mut [Value]) -> String {
    if rest.is_empty() || !a.b("tool_name") {
        return rest.into();
    }
    let input = a.json("tool_input");
    let mut left: Vec<&str> = rest.lines().collect();
    for (label, value) in lastask::letter_headers(&input) {
        if value.contains(['\r', '\n']) || (label == "첨부" && value.contains(['/', '\\'])) {
            continue;
        }
        let row = crate::store::scrub(&plain::rows(&[(label, &value)], ""), 0);
        let Some(n) = left.iter().position(|s| *s == row) else { continue };
        let Some(p) = parts.iter_mut().find(|p| p["label"] == label) else { continue };
        let Some(mut full) = plain::parts(&row).pop() else { continue };
        if label == "제목" {
            let Some(title) = row.strip_prefix("제목: ").filter(|s| s.starts_with(st(&p["text"]))) else { continue };
            full["text"] = json!(title);
        } else if let (Some(old), Some(all)) = (p["tags"].as_array(), full["tags"].as_array()) {
            if !all.starts_with(old) || !full["more"].is_null() {
                continue;
            }
        } else {
            continue;
        }
        *p = full;
        left.remove(n);
    }
    left.join("\n")
}

/// 카드에 온전히 보인 머리말만 원문에서 덜어 낸다. 본문 안의 같은 말은 건드리지 않는다.
fn mail_parts(a: &Row, c: &mut Card, parts: &mut Vec<Value>) {
    let has = |prefix: &str| c.line.lines().any(|l| l.strip_prefix(prefix).is_some_and(|s| !s.trim().is_empty()));
    if !has("받는 사람: ") || !has("제목: ") {
        return;
    }
    let Some((head, body)) = ["\n본문:\n", "\n\n"].iter().filter_map(|sep| c.detail.split_once(sep)).min_by_key(|(h, _)| h.len()) else { return };
    let preview = format!("내용: {}", plain::quote(body));
    if body.is_empty() || !c.line.lines().any(|l| l == preview) {
        return;
    }
    let visible = |row: &str| clean(row, Some(LINE_MAX)) == row && c.line.lines().any(|l| l == row);
    let rest = head.lines().filter(|row| !visible(row) && !visible(&row.replacen("  ", ": ", 1))).collect::<Vec<_>>().join("\n");
    let inline = preview == format!("내용: \"{body}\"") && visible(&preview);
    let body = body.to_owned();
    if inline {
        c.detail = rest.clone();
        c.label = "자세히".into();
        if rest.is_empty() {
            return;
        }
    } else {
        c.detail = if rest.is_empty() { body.clone() } else { format!("{rest}\n\n{body}") };
    }
    let said = one_line(&crate::store::scrub(&body, 0));
    let whole = said.chars().count() <= PEEK;
    let short = one_line(&body).chars().count() <= plain::SEEN;
    // 원문을 끝까지 볼 수 있을 때만 긴 미리보기를 접는다.
    if c.detail.chars().count() > DETAIL_MAX {
        return;
    }
    if !short {
        c.line = c.line.lines().filter(|l| *l != preview).collect::<Vec<_>>().join("\n");
    }
    // 조각으로 그리는 화면은 글 칸에 앞부분을 두고, 그 자리에서 펼친다
    if let Some(i) = parts.iter().position(|p| p["as"] == "text") {
        let extra = complete_headers(a, &rest, parts);
        parts[i] = json!({"as": "text", "label": parts[i]["label"], "text": crate::util::cut(&said, PEEK), "whole": whole});
        // 옛 화면의 원문은 그대로 두되, 펼친 본문에 보내는 계정 등 머리말이 섞이지 않게 한다.
        if !rest.is_empty() {
            parts[i]["detail"] = json!(body);
            if let Some(account) = sender(&extra) {
                parts.splice(i..i, account);
            } else if !extra.is_empty() {
                parts.insert(i, json!({"as": "raw", "label": "기타 항목", "text": extra}));
            }
        }
    }
}

fn sender(rest: &str) -> Option<Vec<Value>> {
    let account = rest.strip_prefix("보내는 계정  ").filter(|s| !s.contains('\n') && !s.trim().is_empty())?;
    Some(plain::parts(&plain::rows(&[("보내는 계정", account)], "")))
}

/// 도구를 쓰려는 것. 왜 하는지가 먼저 오고 plop 이 읽은 사실이 뒤를 잇는다.
/// 밖으로 나가거나 잃는 것이 있는 일은 단추가 그 일을 말하고, 나머지는 허용과 거절이다.
fn tool(a: &Row, more: &Value) -> Card {
    let id = a.i("id");
    let own = plain::of(more);
    let mut said = own.clone().unwrap_or_else(|| Plain::told(&question(a.s("title")), first(&[st(&more["say"]), st(&more["if_yes"])])));
    let mut named = own.is_some();
    let mut detail = st(&more["detail"]).to_owned();
    if said.out && said.label == "내용" && said.line.starts_with("받는 사람: ") && said.line.contains(". 제목: ") && !said.line.contains('\n') {
        // 옛 한 줄 전체를 받는 사람 이름표에 넣지 않는다. 원래 항목이 없으면 문장 그대로 둔다.
        named = false;
        if let Some((line, original)) = plain::saved_mail(a) {
            said.line = line;
            named = true;
            if detail.is_empty() {
                detail = original;
            }
        }
    }
    let mut acts = two(id, more, "허용", "거절");
    if a.b("sig") && a.s("kind") != IMPORTANT && !by_hand(a) {
        acts.push(once(call(id, json!({"allow": true, "scope": "once"}))));
    }
    let grave = loses(&said.line) || said.text.ends_with("지워도 될까요?");
    let hand = if by_hand(a) { pc!("PC에 허용 창이 뜨면 PC에서 눌러야 해요.") } else { "" };
    let line = plain::stack(&[said.line, hand.into()]);
    let why = plain::purpose(&said.text, &said.why, &line).to_string();
    let mut text = said.text;
    if let Some((asks, does)) = own.filter(|p| grave || p.out).and_then(|p| plain::will(&p.text)) {
        text = asks;
        (acts[0]["label"], acts[1]["label"]) = (json!(does), json!("그만두기"));
    }
    Card { text, why, line, named, detail, label: said.label, acts, out: said.out, grave }
}

/// 도구 없이 글로만 온 물음. 물음을 되풀이하지 않는 첫 말이 한 줄이고 나머지는 접는다.
fn told(a: &Row, more: &Value) -> Card {
    let (id, kind, what) = (a.i("id"), a.s("kind"), a.s("what").trim());
    let text = question(a.s("title"));
    let say = first(&[st(&more["say"]), st(&more["if_yes"])]);
    let (top, rest) = what.split_once('\n').unwrap_or((what, ""));
    let given = st(&more["detail"]);
    let (mut why, mut tagged) = ("", false);
    let (line, detail) = if [MAIL, BODY].contains(&kind) {
        let heads = || what.lines().take_while(|l| !l.trim().is_empty());
        let mut named = ["받는 사람", "제목", "첨부", "파일"].map(|h| (h, heads().find_map(|l| l.strip_prefix(h)?.strip_prefix("  ")).unwrap_or("")));
        if kind == MAIL && !named[0].1.is_empty() && named[1].1.trim().is_empty() {
            named[1].1 = "제목 없음";
        }
        why = st(&more["why"]);
        let body = what.split_once("\n\n").filter(|_| kind == MAIL).map_or("", |x| x.1);
        let said = plain::quote(body);
        let named = [&named[..2], &[("내용", said.as_str())], &named[2..]].concat();
        // 메일은 되돌릴 수 없다는 말로, Drive 에 두는 것은 남에게 보이는지로 끝난다
        let kept = heads().find(|l| *l == "새 파일로 저장하며 공유하지 않아요.").unwrap_or("");
        let last = if named[0].1.is_empty() { kept } else { "보낸 것은 되돌릴 수 없어요." };
        let rows = plain::rows(&named, last);
        tagged = !rows.is_empty();
        (or(rows, top), first(&[given, what]))
    } else if kind == "estimate" || say.is_empty() || text.starts_with(say) {
        (first(&[top, a.s("why")]).to_string(), first(&[given, rest]))
    } else {
        (say.to_string(), first(&[given, what]))
    };
    let (yes, no) = match kind {
        "estimate" => ("시작", "그만두기"),
        _ if by_hand(a) && !a.b("blocking") => ("했어요", "나중에"),
        _ => ("허용", "거절"),
    };
    let (grave, why) = (loses(&line), plain::purpose(&text, why, &line).to_string());
    Card { text, why, line, named: tagged, detail: detail.into(), label: "내용".into(), acts: two(id, more, yes, no), out: kind == MAIL, grave }
}

fn or(s: String, other: &str) -> String {
    if s.is_empty() {
        other.into()
    } else {
        s
    }
}
