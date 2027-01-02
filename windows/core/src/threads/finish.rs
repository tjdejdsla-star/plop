//! 결과 카드 한 장(cards=3): 무엇을 했는지, 볼 것, 원본에 들어갔는지, 다음 할 일, "4분 · Claude".
//! 대화 속의 카드와 결과 화면(GET /jobs/N)의 카드가 같다. 같은 말이 한 화면에 두 번 나오지 않게,
//! 내 차례 카드(need)가 이미 말하는 것은 그 줄과 단추를 뺀다.
use super::page::{Page, ACTIVE};
use super::process::{self, HEAD_MAX};
use super::text::{duration, plain, report, rx};
use super::{results, saying, show, stopped};
use crate::app::A;
use crate::models;
use crate::result::next::for_failed;
use crate::result::{changes, files};
use crate::site::landed;
use crate::store::{Row, Store};
use crate::turn::{close, missed};
use crate::util::*;
use crate::work::early::{CHECK, FIX};
use crate::work::{self, hold};
use serde_json::{json, Map, Value};

/// 카드에 늘어놓는 다음 할 일. 나머지는 … 안에 둔다
const NEXT_MAX: usize = 3;
/// 누르면 바로 하는 단추
const AT_ONCE: [&str; 6] = ["follow", "reply", "rerun", "retry", "link", "post"];
const NOT_DONE: &str = "끝내지 못했어요.";

rx!(MERGED, r" · 원본에 합(?:침|치지)[^·]*");
rx!(LEAD, r"^(?:결과|요약|파일|확인)\s*[:：]\s*");
rx!(MARKS, r"[\W_]+");

/// 카드를 만들 때 함께 보는 것.
pub struct Desk<'a> {
    pub app: &'a A,
    pub page: &'a Page,
    /// 지금 떠 있는 내 차례 카드의 ref
    pub need: &'a str,
}

/// 결과가 먼저 나왔고 확인이 남았나: 무엇을 하는 중인지(wait 는 멈춰 있거나 차례를 기다림)와 카드에 적을 글.
pub fn early(j: &Row) -> Option<(&'static str, &'static str)> {
    let rep = report(j);
    match (j.s("status"), st(&rep["early"])) {
        ("queued", how) if !how.is_empty() => Some(("wait", "차례를 기다려요")),
        ("running", how) => checking(how),
        _ => None,
    }
}

fn checking(how: &str) -> Option<(&'static str, &'static str)> {
    match how {
        CHECK => Some((CHECK, "마지막 확인 중이에요")),
        FIX => Some((FIX, "확인하다 찾은 것을 고치고 있어요")),
        _ => None,
    }
}

/// 견줄 때는 글자만 본다.
pub fn bare(s: &str) -> String {
    MARKS.replace_all(s, "").into_owned()
}

/// 끝난 일 뒤에 붙은 합치기 이야기와 남은 머리말을 뗀 글.
fn said(s: &str) -> String {
    let s = plain(&MERGED.replace_all(&process::split_missed(s).0, ""), None);
    LEAD.replace(&s, "").into_owned()
}

/// "4분 · Claude". 여러 AI 가 이어서 했으면 모두 적는다.
fn foot(j: &Row, took: Option<f64>, process: &Value, ai: &str) -> String {
    let mut who: Vec<&str> = vec![];
    for w in process["used"]["who"].as_array().into_iter().flatten().filter(|w| w["role"] == "일") {
        let name = st(&w["name"]);
        if !name.is_empty() && !who.contains(&name) {
            who.push(name);
        }
    }
    if who.is_empty() {
        who.push(if ai.is_empty() { models::family(j.s("engine"), j.s("model")) } else { ai });
    }
    let names: Vec<String> = who.into_iter().filter(|f| *f != "tool").map(|f| models::label(f, "")).filter(|n| !n.is_empty()).collect();
    [took.map(duration).unwrap_or_default(), names.join(", ")].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · ")
}

/// 마지막 차례에 걸린 초.
fn span(j: &Row) -> Option<f64> {
    (j.b("started") && j.b("finished")).then(|| j.f("finished") - j.f("started"))
}

/// 단추들 → (바로 누를 것, … 안에 둘 것). 파일을 누르면 열리는 것과 합치기 줄에 있는 것은 뺀다.
fn split(all: &Value) -> (Vec<Value>, Vec<Value>) {
    let skip = |b: &&Value| ["write", "open", "mine", "cancel"].contains(&st(&b["do"])) || st(&b["id"]).starts_with("site_");
    let now = |b: &Value| AT_ONCE.contains(&st(&b["do"])) && b["level"] != "expert" && b["place"] != "more";
    let (mut first, more): (Vec<Value>, Vec<Value>) = all.as_array().into_iter().flatten().filter(|b| !skip(b)).cloned().partition(now);
    let rest = first.split_off(first.len().min(NEXT_MAX));
    (first, rest.into_iter().chain(more).collect())
}

/// 이름 없는 파일 칸과, 제목·결과 문장·파일 이름을 되풀이한 미리 보기 줄을 뺀다. 다른 결과물이 있으면 작업 기록 파일도 뺀다.
pub(super) fn once(card: &mut Map<String, Value>, title: &str) {
    let list = |v: Option<Value>| v.and_then(|v| v.as_array().cloned()).unwrap_or_default();
    let mut files: Vec<Value> = list(card.shift_remove("files")).into_iter().filter(|f| truthy(&f["name"])).collect();
    let log = |f: &Value| files::is_log(st(&f["name"]));
    let seen = || card.get("show").and_then(Value::as_array).is_some_and(|l| l.iter().any(|s| truthy(&s["url"])));
    if files.iter().any(log) && (!files.iter().all(log) || seen()) {
        files.retain(|f| !log(f));
        card.shift_remove("preview");
    }
    for k in ["head", "missed"] {
        if let Some(v) = card.get_mut(k) {
            *v = json!(said(st(v)));
        }
    }
    for p in card.get_mut("points").and_then(Value::as_array_mut).into_iter().flatten() {
        p["text"] = json!(said(st(&p["text"])));
    }
    if card.get("points").is_some_and(truthy) {
        card.shift_remove("preview"); // 알아야 할 것은 표에 쉬운 말로 있다. 문서의 첫 줄은 문서를 열면 보인다
    }
    let stem = |f: &Value| st(&f["name"]).rsplit_once('.').map_or(st(&f["name"]), |x| x.0).to_string();
    let own = [title.to_string(), st_of(card, "t"), st_of(card, "head")];
    let told: Vec<String> = own.into_iter().chain(files.iter().map(stem)).map(|s| bare(&s)).collect();
    let repeats = |l: &String| told.iter().any(|t| t.contains(&bare(l)));
    let lines: Vec<String> = list(card.shift_remove("preview")).iter().map(|l| said(st(l))).filter(|l| !repeats(l)).collect();
    if !files.is_empty() {
        card.insert("files".into(), json!(files));
    }
    // '결과' 같은 제목 한 줄만 남으면 뺀다
    if lines.len() > 1 || lines.first().is_some_and(|l| bare(l).chars().count() > 5) {
        card.insert("preview".into(), json!(lines));
    }
    card.retain(|_, v| truthy(v));
}

fn st_of(card: &Map<String, Value>, k: &str) -> String {
    card.get(k).map(st).unwrap_or("").into()
}

impl Desk<'_> {
    fn store(&self) -> &Store {
        &self.app.store
    }

    /// 결과 아래 한 줄들: 원본에 들어갔는지, PR, 봐 주세요, 답이 없어 건너뛴 일.
    fn lines(&self, j: &Row, busy: bool) -> Vec<Value> {
        let id = j.i("id");
        let own = self.page.landed.get(&id).filter(|seen| self.need != format!("site:{id}") && !(seen["code"] == "last" && self.need == format!("job:{id}")));
        let mut out: Vec<Value> = own.and_then(|seen| landed::row(id, seen, busy)).into_iter().collect();
        out.extend(crate::gitpr::line(self.app, id, busy, self.need));
        if j.json("handoff")["route"] == "fresh" {
            out.push(json!({"id":"handoff","text":"같은 AI가 새 대화에서 이어받았어요","state":"doc","acts":[]}));
        }
        if busy {
            return out;
        }
        if j.s("effort") != "finish" {
            if j.s("status") == "done" {
                out.extend(self.page.verification.get(&id).and_then(work::trial::line));
            }
            out.extend(super::need::look(self.store(), self.page, j)); // 완주는 기준의 표가 직접 볼 것을 말한다
        }
        let rows: Vec<&Row> = self.page.family(&[j]).iter().filter_map(|i| self.page.missed.get(i)).flatten().collect();
        out.extend(missed::lines(&rows, self.need));
        out
    }

    /// 바뀐 파일의 수를 원본에 들어갔다는 줄에, 그 줄이 없으면 맨 앞에 한 줄로 적는다. 바꾼 파일이 있으면 true.
    fn count(&self, j: &Row, lines: &mut Vec<Value>) -> bool {
        let sums = changes::sums(self.store(), &self.page.family(&[j]));
        let n: i64 = sums.values().map(|v| int(&v["files"])).sum();
        if n == 0 {
            return false;
        }
        let said = format!("바뀐 파일 {n}개");
        match lines.iter_mut().find(|l| l["id"] == "merge") {
            Some(l) => (l["note"], l["open"]) = (json!(said), json!("changes")),
            None => lines.insert(0, json!({"id": "changes", "state": "doc", "text": said, "open": "changes", "acts": []})),
        }
        true
    }

    /// (완주의 표, 멈춰 있는 까닭 한 줄). 한 단추는 한 곳에만 둔다. 내 차례 카드가 이미 말하는 까닭은 뺀다.
    pub fn held(&self, j: &Row) -> (Option<Value>, Option<Value>) {
        let mut fin = work::finish::card(self.app, j);
        let acts = |v: &Value| v["acts"].as_array().cloned().unwrap_or_default();
        let own = fin.as_ref().map(acts).unwrap_or_default();
        let line = hold::line(j, own.iter().filter(|a| a["id"] == "enough").cloned().collect());
        let mine = self.asks_of(j);
        let there: Vec<Value> = match &line {
            Some(l) => acts(l).iter().map(|a| a["id"].clone()).collect(),
            None if mine => vec![json!("fine")], // 직접 볼 것이 남은 완주의 "좋아요"는 내 차례 카드에 있다
            None => vec![],
        };
        if let Some(fin) = &mut fin {
            fin["acts"] = own.into_iter().filter(|a| !there.contains(&a["id"])).collect();
        }
        (fin, line.filter(|_| !mine))
    }

    /// 지금 떠 있는 내 차례 카드가 이 일의 것인가.
    fn asks_of(&self, j: &Row) -> bool {
        let id = j.i("id");
        let Some((kind, of)) = self.need.split_once(':') else { return false };
        let table = match kind {
            "job" => return self.need == format!("job:{id}"),
            "ask" => "asks",
            "mine" => "mine",
            _ => return false,
        };
        let row = of.trim_start_matches('m').parse::<i64>().unwrap_or(0);
        self.store().one(&format!("SELECT job_id FROM {table} WHERE id=?"), [row]).is_some_and(|r| r.i("job_id") == id)
    }

    /// 지금 떠 있는 내 차례 카드가 이 일의 마지막 확인인가.
    fn last(&self, j: &Row) -> bool {
        let id = self.need.strip_prefix("ask:").and_then(|n| n.parse().ok());
        id.and_then(|id| self.store().ask(id)).is_some_and(|a| a.s("kind") == crate::lastask::KIND) && self.asks_of(j)
    }

    /// 마지막 차례의 결과: 지금 상태에 맞는 줄과 단추까지.
    fn full(&self, j: &Row, card: &mut Map<String, Value>) {
        let next = card.shift_remove("next").unwrap_or(Value::Null);
        let early = early(j);
        let (fin, line) = if early.is_some() || ["done", "canceled"].contains(&j.s("status")) { self.held(j) } else { (None, None) };
        if let Some((_, say)) = early {
            let told = |f: &Value| [&f["say"], &f["sum"]].into_iter().map(st).filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · ");
            card.insert("checking".into(), json!(hold::why(j).or_else(|| fin.as_ref().map(told)).unwrap_or_else(|| say.into())));
            card.extend(line.map(|l| ("lines".to_string(), json!([l]))));
        }
        if let Some(fin) = fin {
            card.insert("fin".into(), fin);
            card.get_mut("process").and_then(Value::as_object_mut).map(|p| p.shift_remove("basis"));
            // 확인한 것은 기준의 표에 있다
        }
        if early.is_some() {
            return self.say(j, card);
        }
        let busy = ACTIVE.contains(&j.s("status"));
        let mut lines = self.lines(j, busy);
        let again = self.need.starts_with("ask:") || lines.iter().any(|l| l["id"] == "skipped");
        if again && st_of(card, "missed").contains("답이 없") {
            card.shift_remove("missed"); // 그 줄이나 내 차례 카드에 '다시 하기'와 함께 있다
        }
        if j.s("status") == "done" {
            self.say(j, card);
        }
        let (mut now, mut more) = if busy { (vec![], vec![]) } else { split(&next) };
        if card.get("drafts").is_some_and(|d| d["resume"] == true || (d["state"] == "closed" && d["picked"].is_null())) {
            // 고르기 전에는 계획서의 ‘이대로 만들기’가 선택지를 건너뛰지 않도록 한다.
            now.retain(|b| b["id"] != "build");
            more.retain(|b| b["id"] != "build");
            if let Some(d) = card.get("drafts").filter(|d| d["resume"] == true) {
                let shown: Vec<_> = d["items"].as_array().into_iter().flatten().map(|item| &item["key"]).collect();
                now.insert(
                    0,
                    json!({"id":"resume_drafts","label":"시안 다시 고르기","do":"post","place":"dock","primary":true,
                    "url":format!("/jobs/{}/pick",j.i("id")),"body":{"skip":false,"round":d["round"],"shown":shown}}),
                );
            }
        }
        if !busy && self.count(j, &mut lines) {
            more.splice(0..0, crate::gitpr::button(self.app, j.i("id")));
        }
        if lines.iter().any(|l| l["acts"].as_array().into_iter().flatten().any(|a| a["id"] == "more")) {
            now.retain(|b| b["label"] != "마저 고치기"); // 원본 줄에 같은 단추가 있다
        }
        if self.last(j) {
            // 마지막 확인이 떠 있으면 무엇에 답할지 헷갈리지 않게 그 카드의 단추만 앞에 둔다
            more.splice(0..0, now.drain(..));
        }
        if let Some(pass) = close::pass(self.store(), j.i("id"), &now) {
            card.insert("pass".into(), pass);
        }
        for (k, v) in [("lines", lines), ("next", now), ("more", more)] {
            if !v.is_empty() {
                card.insert(k.into(), json!(v));
            }
        }
    }

    /// 일한 AI 의 글과 볼 것.
    fn say(&self, j: &Row, card: &mut Map<String, Value>) {
        let rep = report(j);
        let mut list = crate::result::show::list(self.store(), j, &rep);
        crate::drafts::attach(self.store(), j, card, &mut list);
        saying::tell(j, card, &list, &rep);
    }

    /// 차례마다의 결과(results::items) 하나를 카드로.
    pub fn result(&self, it: &Value) -> Value {
        const KEEP: [&str; 20] = [
            "kind", "job", "round", "at", "born", "latest", "fresh", "t", "head", "points", "missed", "show", "preview", "files", "next", "process", "ai",
            "model", "effort", "drafts",
        ];
        let mut out: Map<String, Value> = KEEP.iter().filter(|k| !it[**k].is_null()).map(|k| (k.to_string(), it[*k].clone())).collect();
        let latest = it["latest"] == true;
        let j = self.store().job(int(&it["job"])).unwrap_or_default();
        once(&mut out, "");
        out.insert("latest".into(), json!(latest));
        let process = if latest { it["process"].clone() } else { Value::Null };
        out.insert("foot".into(), json!(foot(&j, it["took"].as_f64(), &process, st(&it["ai"]))));
        if latest {
            log(&mut out, j.i("id"));
            self.full(&j, &mut out);
            out.get_mut("process").into_iter().for_each(process::tidy);
        } else {
            ["next", "process", "preview"].iter().for_each(|k| drop(out.shift_remove(*k)));
            saying::past_comparisons(&mut out);
        }
        Value::Object(out)
    }

    /// 아직 확인하는 중인 일의 먼저 나온 결과.
    pub fn first(&self, j: &Row, step: &Value) -> Value {
        let mut out = self.bare_card(j, step);
        let (rep, path) = (report(j), j.s("path"));
        let shown = show::for_card(&crate::result::show::list(self.store(), j, &rep));
        out.extend([
            ("head".to_string(), json!(process::fit(&process::head_of(&rep, j.s("summary")), HEAD_MAX))),
            ("points".into(), json!(results::points(&rep, st(&rep["head"])))),
            ("missed".into(), json!(process::missed_of(&rep, j.s("summary")))),
            ("files".into(), json!(process::files(j.i("id"), path, &shown))),
            ("preview".into(), json!(process::preview(path))),
            ("show".into(), json!(shown)),
        ]);
        once(&mut out, "");
        // 나눈 일은 스스로 돌지 않아 맡은 AI 가 비어 있다. 결과를 낸 미션의 것을 적는다
        let kids = self.store().children(j.i("id"));
        let maker = kids.iter().rev().find(|k| k.s("kind") != "review" && k.b("engine")).unwrap_or(j);
        out.insert("foot".into(), json!(foot(maker, None, &Value::Null, "")));
        self.full(j, &mut out);
        Value::Object(out)
    }

    /// 끝내지 못한 차례: 까닭과 '다시 하기'.
    pub fn failed(&self, j: &Row, step: &Value) -> Value {
        let mut out = self.bare_card(j, step);
        out.insert("failed".into(), json!(true));
        out.insert("head".into(), json!(self.why(j)));
        out.insert("foot".into(), json!(foot(j, step["took"].as_f64().or_else(|| span(j)), &Value::Null, st(&step["ai"]))));
        let (now, more) = split(&json!(stopped::buttons(self.store(), j, for_failed(j.s("error")))));
        for (k, v) in [("next", now), ("more", more)] {
            if !v.is_empty() {
                out.insert(k.into(), json!(v));
            }
        }
        Value::Object(out)
    }

    fn why(&self, j: &Row) -> String {
        let why = stopped::of(self.store(), j).map(|x| x.why(j)).unwrap_or_default();
        Some(plain(&why, Some(120))).filter(|w| !w.is_empty()).unwrap_or_else(|| NOT_DONE.into())
    }

    fn bare_card(&self, j: &Row, step: &Value) -> Map<String, Value> {
        let mut out = Map::new();
        out.insert("kind".into(), json!("result"));
        out.insert("job".into(), json!(j.i("id")));
        out.insert("round".into(), json!(int(&step["round"]).max(1)));
        out.insert("latest".into(), json!(true));
        for k in ["at", "born", "t", "ai", "model", "effort"] {
            if truthy(&step[k]) {
                out.insert(k.into(), step[k].clone());
            }
        }
        out
    }

    /// 결과 줄이 남지 않은 옛 차례.
    pub fn old(&self, j: &Row, step: &Value) -> Value {
        let head = if truthy(&step["sum"]) { st(&step["sum"]) } else { j.s("summary").split(" · ").next().unwrap_or("") };
        json!({
            "kind": "result", "job": j.i("id"), "round": int(&step["round"]).max(1), "at": step["at"], "born": step["born"], "latest": false, "t": step["t"],
            "head": said(head), "foot": foot(j, step["took"].as_f64(), &Value::Null, st(&step["ai"])),
        })
    }
}

/// 기록 한 장의 주소. 파일이 없는 일도 AI 의 마지막 글이 있다.
fn log(card: &mut Map<String, Value>, job: i64) {
    if let Some(log) = card.get_mut("process").filter(|p| truthy(&p["log"])) {
        log["log"]["url"] = json!(format!("/done/{job}/log"));
    }
}

/// GET /jobs/N 의 card 에 새 칸을 더한다. 옛 화면이 읽는 칸은 그대로 두고, three(cards=3)면 단추도 새로 나눈다.
pub fn for_job(app: &A, j: &Row, d: &mut Value, three: bool) {
    let (id, status) = (j.i("id"), j.s("status"));
    if !["done", "failed"].contains(&status) && early(j).is_none() {
        return;
    }
    let page = Page::of_job(&app.store, id);
    let desk = Desk { app, page: &page, need: "" };
    let mut card = d["card"].as_object().cloned().unwrap_or_default();
    if status == "failed" {
        card.insert("head".into(), json!(desk.why(j)));
        card.insert("failed".into(), json!(true));
    } else if early(j).is_some() {
        card = desk.first(j, &Value::Null).as_object().cloned().unwrap_or_default();
        ["kind", "job", "round", "latest"].iter().for_each(|k| drop(card.shift_remove(*k)));
        d["card"] = Value::Object(card);
        return;
    }
    if three {
        card.insert("next".into(), d["next"].clone());
        card.insert("show".into(), json!(show::for_card(&crate::result::show::list(&app.store, j, &report(j)))));
        once(&mut card, j.s("title"));
        desk.full(j, &mut card);
        if truthy(&d["process"]["log"]) {
            d["process"]["log"]["url"] = json!(format!("/done/{id}/log"));
        }
    } else {
        if d["drafts"].is_object() {
            let mut shown = d["show"].as_array().cloned().unwrap_or_default();
            crate::drafts::attach(&app.store, j, &mut card, &mut shown);
            card.insert("show".into(), Value::Array(shown));
        }
        let lines = desk.lines(j, false);
        if !lines.is_empty() {
            card.insert("lines".into(), json!(lines));
        }
    }
    card.insert("foot".into(), json!(foot(j, span(j), &d["process"], "")));
    d["card"] = Value::Object(card);
    if three {
        d.get_mut("process").into_iter().for_each(process::tidy);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_log_file_stays_out_of_the_card_when_there_is_something_else_to_see() {
        let (log, page) = (json!({"name": "플롭-917-점검-작업기록.md", "url": "/n"}), json!({"name": "점검표.html", "url": "/p"}));
        let lines = json!(["무엇을 했는지 적은 줄이에요."]);
        let kept = |card: Value| {
            let mut card = card.as_object().cloned().unwrap();
            once(&mut card, "");
            (card.get("files").cloned().unwrap_or_default(), card.contains_key("preview"))
        };
        assert_eq!(kept(json!({"files": [log, page], "preview": lines})), (json!([page]), false));
        assert_eq!(kept(json!({"files": [log], "show": [{"kind": "doc", "url": "/done/1/show/0/doc"}]})), (Value::Null, false));
        assert_eq!(kept(json!({"files": [log], "preview": lines})), (json!([log]), true), "그것뿐이면 둔다");
    }

    #[test]
    fn a_pdf_result_card_keeps_its_file_url_for_immediate_display() {
        use crate::http::{handle, Peer, Reply, Rq};

        let dir = files::tests::room();
        let plop = crate::testing::Plop::new();
        let s = plop.store();
        let rel = "작업실/drafts/플롭-109-도시계획-기본서.pdf";
        std::fs::write(dir.join(rel), b"%PDF-1.4\n").unwrap();
        let report = json!({
            "head": "도시계획 기본서 141쪽을 가져왔어요.",
            "said": "도시계획 기본서 141쪽도 가져왔어요. 아래에서 폰으로 바로 열어 볼 수 있어요.",
            "show_files": [{"path": rel, "caption": "도시계획 기본서 141쪽"}],
        });
        let j = s.ins(
            "INSERT INTO jobs(title,raw,status,path,summary,result_text,report,created,finished) VALUES('기본서 가져오기','기본서 가져와','done',?,?,?,?,10,20)",
            (rel, "도시계획 기본서 141쪽을 가져왔어요.", "[보고]\n도시계획 기본서 141쪽도 가져왔어요. 아래에서 폰으로 바로 열어 볼 수 있어요.", report.to_string()),
        );
        s.x("INSERT INTO done(job_id,title,summary,path,at) VALUES(?,'기본서 가져오기','도시계획 기본서 141쪽을 가져왔어요.',?,20)", (j, rel));
        let t = s.ins("INSERT INTO threads(title,state,created,updated) VALUES('기본서','open',10,20)", ());
        s.x("INSERT INTO thread_items(kind,ref,thread,at) VALUES('job',?,?,10)", (j, t));
        let view = plop.call("GET", &format!("/threads/{t}?steps=3&cards=3"), Value::Null).unwrap();
        let card = view["items"].as_array().unwrap().iter().find(|it| it["kind"] == "result").unwrap();
        assert_eq!(card["files"][0]["name"], "플롭-109-도시계획-기본서.pdf");
        assert_eq!(card["files"][0]["kind"], "PDF");
        assert_eq!(card["files"][0]["url"], format!("/done/{j}/show/0"));
        assert_eq!(card["show"][0]["kind"], "pdf");
        assert_eq!(card["show"][0]["url"], format!("/done/{j}/show/0"));
        let rq = Rq::new("GET", st(&card["files"][0]["url"]), Default::default(), Default::default(), Peer::Phone("시험".into()));
        assert!(matches!(handle(&plop.app, rq), Reply::File(f) if f.path == files::real(&dir.join(rel)).unwrap()));
    }
}
