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
    line: String,
    detail: String,
    /// 접어 둔 것의 이름
    label: String,
    acts: Vec<Value>,
    /// 이 컴퓨터 밖으로 나가는 일인가
    out: bool,
    /// 잃는 것이 있는 일인가. 화면이 한 줄을 또렷하게 보인다
    grave: bool,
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
        return choose(a);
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
    let c = match a.s("kind") {
        _ if is_ship(a) => ship_card(a, &more),
        "시작 전" => before_start(a, &more),
        "키" => key(a, &more),
        _ if a.b("tool_name") => tool(a, &more),
        _ => told(a, &more),
    };
    let ship = is_ship(a);
    let mut out = json!({
        "kind": if ship { "ship" } else { "ask" }, "text": c.text, "acts": later(c.acts, c.out),
        "ref": format!("ask:{id}"), "step": if ship { ship::KIND } else { "확인하기" },
    });
    if ship {
        out["sub"] = json!(format!("{} {}", c.text, c.line).trim()); // 목록의 한 줄에는 무엇을 올리는지까지
        let seen = s.job(a.i("job_id")).map(|j| crate::result::show::screens(s, &j)).unwrap_or_default();
        if !seen.is_empty() {
            out["show"] = json!(seen); // 고친 화면을 보고 정하게
        }
    }
    if c.grave {
        out["grave"] = json!(true);
    }
    let line = c.line.lines().map(|l| clean(l, Some(LINE_MAX))).collect::<Vec<_>>().join("\n");
    if !line.is_empty() {
        out["line"] = json!(line);
        out["note"] = json!(line);
    }
    let detail = head(c.detail.trim(), DETAIL_MAX);
    if !detail.is_empty() && detail != c.text && detail != c.line.trim() {
        out["detail"] = json!(detail);
        out["detail_label"] = json!(c.label);
    }
    if a.b("blocking") && (0.0..UNTIL_MAX).contains(&(a.f("expires") - now())) {
        out["until"] = json!(a.f("expires") as i64);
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
fn choose(a: &Row) -> Value {
    let id = a.i("id");
    let mut c = choice::need_of(a);
    if a.json("more")["race"].is_null() {
        c["write"] = json!({"path": format!("/ask/{id}"), "body": {}, "key": "text", "hint": "다르게 쓰기"});
    }
    if truthy(&c["note"]) {
        c["line"] = c["note"].clone();
    }
    c["close"] = call(id, json!({"allow": false}));
    c
}

fn ship_card(a: &Row, more: &Value) -> Card {
    let id = a.i("id");
    let what = clean(first(&[st(&more["does"][0]), a.s("what")]), Some(60));
    let answer = |name: &str, label: &str, allow: bool| act(name, label, call(id, json!({"allow": allow})));
    let mut skip = act("skip", "반영하지 않고 끝내기", json!({"path": "/guard/skip", "body": {"ref": format!("ask:{id}")}}));
    skip["place"] = json!("more");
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
        let mut always = act("always", "늘 빌려주기", yes("always"));
        always["place"] = json!("more");
        vec![act("allow", "빌려주기", call(id, json!({"allow": true}))), deny, once(yes("once")), always]
    };
    Card {
        text: question(a.s("title")),
        line: "키 값은 AI에게 보이지 않아요.".into(),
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

/// 도구를 쓰려는 것. 밖으로 나가거나 잃는 것이 있는 일은 단추가 그 일을 말하고, 나머지는 허용과 거절이다.
fn tool(a: &Row, more: &Value) -> Card {
    let id = a.i("id");
    let own = plain::of(more);
    let said = own.clone().unwrap_or_else(|| Plain::told(&question(a.s("title")), first(&[st(&more["say"]), st(&more["if_yes"])])));
    let mut acts = two(id, more, "허용", "거절");
    if a.b("sig") && a.s("kind") != IMPORTANT && !by_hand(a) {
        acts.push(once(call(id, json!({"allow": true, "scope": "once"}))));
    }
    let grave = loses(&said.line);
    let mut text = said.text;
    if let Some((asks, does)) = own.filter(|p| grave || p.out).and_then(|p| plain::will(&p.text)) {
        text = asks;
        (acts[0]["label"], acts[1]["label"]) = (json!(does), json!("그만두기"));
    }
    let hand = if by_hand(a) { pc!(" PC에 허용 창이 뜨면 PC에서 눌러야 해요.") } else { "" };
    Card { text, line: format!("{}{hand}", said.line), detail: st(&more["detail"]).into(), label: said.label, acts, out: said.out, grave }
}

/// 도구 없이 글로만 온 물음. 물음을 되풀이하지 않는 첫 말이 한 줄이고 나머지는 접는다.
fn told(a: &Row, more: &Value) -> Card {
    let (id, kind, what) = (a.i("id"), a.s("kind"), a.s("what").trim());
    let text = question(a.s("title"));
    let say = first(&[st(&more["say"]), st(&more["if_yes"])]);
    let (top, rest) = what.split_once('\n').unwrap_or((what, ""));
    let given = st(&more["detail"]);
    let (line, detail) = if [MAIL, BODY].contains(&kind) {
        let rows = what.lines().filter_map(|l| ["받는 사람  ", "제목  ", "파일  "].iter().find_map(|h| l.strip_prefix(h)));
        let rows = rows.map(str::trim).collect::<Vec<_>>().join(" · ");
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
    let grave = loses(&line);
    Card { text, line, detail: detail.into(), label: "내용".into(), acts: two(id, more, yes, no), out: kind == MAIL, grave }
}

fn or(s: String, other: &str) -> String {
    if s.is_empty() {
        other.into()
    } else {
        s
    }
}
