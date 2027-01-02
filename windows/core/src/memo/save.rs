//! 메모에 적는다(server/linkmemo.py save_memo, server/memo.py capture·adopt_found). 같은 링크는 하나로 모은다.
use super::table::{self, State};
use super::{files, offers, thought, words};
use crate::memory;
use crate::prelude::*;
use crate::reading::link::{self, Kind};
use crate::threads::projects;

pub const NO_SECRET: &str = "비밀번호나 개인정보처럼 보이는 내용은 메모장에 적지 않아요.";
const NOTHING: &str = "저장할 내용이 비어 있어요.";
/// 읽어 둔 글을 남기는 길이
pub const NOTES: usize = 8000;
/// 한 번에 담는 링크 수
const LINKS: usize = 6;
const TAGS: usize = 6;

/// 적을 것. 빈 칸은 있던 것을 그대로 둔다.
#[derive(Clone, Debug, Default)]
pub struct Draft {
    pub url: String,
    pub kind: Option<Kind>,
    pub title: String,
    pub source: String,
    pub summary: String,
    pub intent: String,
    pub program: String,
    /// 프로젝트에 적용하려고 보낸 것인가
    pub apply: bool,
    pub plan: String,
    pub offers: Vec<Value>,
    pub tags: Vec<String>,
    pub notes: String,
    pub talk: Option<i64>,
}

impl Draft {
    /// 칸마다 길이를 맞추고, 서로 채워 줄 수 있는 칸을 채운다.
    fn tidy(mut self) -> Draft {
        self.url = link::trim(&self.url).to_string();
        for (v, most) in
            [(&mut self.title, 100), (&mut self.source, 48), (&mut self.summary, 500), (&mut self.intent, 240), (&mut self.program, 40), (&mut self.plan, 240)]
        {
            *v = head(&one_line(v), most);
        }
        self.offers = offers::clean(&self.offers);
        if self.offers.is_empty() && !self.plan.is_empty() {
            self.offers = offers::clean([&json!({"program": self.program, "idea": self.plan})]);
        }
        if let Some(first) = self.offers.first() {
            for (v, k) in [(&mut self.program, "program"), (&mut self.plan, "idea")] {
                if v.is_empty() {
                    *v = st(&first[k]).into();
                }
            }
        }
        self.notes = head(&self.notes, NOTES);
        self
    }

    fn secret(&self) -> bool {
        [&self.title, &self.summary, &self.intent, &self.plan].iter().any(|t| memory::secret(t))
    }
}

/// 적은 메모의 번호와, 전에 저장한 것이었는지.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Put {
    pub id: i64,
    pub again: bool,
}

pub fn put(s: &Store, d: Draft) -> Result<Put, &'static str> {
    let d = d.tidy();
    if d.secret() {
        return Err(NO_SECRET);
    }
    if d.url.is_empty() && d.title.is_empty() && d.summary.is_empty() {
        return Err(NOTHING);
    }
    let _one = s.lock();
    let norm = link::norm(&d.url);
    let put = match same(s, &norm) {
        Some(old) => {
            renew(s, &old, &d);
            Put { id: old.i("id"), again: true }
        }
        None => Put { id: add(s, &d, &norm), again: false },
    };
    s.changed();
    Ok(put)
}

/// 같은 링크를 담아 둔 메모.
fn same(s: &Store, norm: &str) -> Option<Row> {
    s.one("SELECT * FROM memos WHERE norm_url=? AND norm_url!='' ORDER BY archived, id DESC LIMIT 1", [norm])
}

fn add(s: &Store, d: &Draft, norm: &str) -> i64 {
    let kind = d.kind.unwrap_or_else(|| Kind::of(&d.url));
    let site = if d.url.is_empty() { "직접 적음".into() } else { link::site(&d.url) };
    let source = if d.source.is_empty() { &site } else { &d.source };
    let title = [&d.title, &d.summary, &d.intent, source, &d.url].into_iter().find(|t| !t.is_empty()).map(|t| clip(t, 100)).unwrap_or_default();
    let (tags, offers, at) = (json!(tags(d.tags.iter())).to_string(), json!(d.offers).to_string(), now());
    let id =
        s.ins("INSERT INTO memos(url,norm_url,kind,state,created,updated,talk_id) VALUES(?,?,?,'kept',?,?,?)", (&d.url, norm, kind.name(), at, at, d.talk));
    let action = if d.apply { "apply" } else { "memo" };
    let cols = json!({"title": title, "source": source, "summary": d.summary, "intent": d.intent, "program": d.program, "action": action,
        "apply_plan": d.plan, "proposals": offers, "tags": tags, "raw_notes": d.notes});
    table::set(s, id, cols);
    id
}

/// 있던 메모에 새로 알게 된 것만 얹는다.
fn renew(s: &Store, old: &Row, d: &Draft) {
    let mut cols = json!({"archived": 0, "updated": now()});
    for (k, v) in [
        ("url", &d.url),
        ("title", &d.title),
        ("source", &d.source),
        ("summary", &d.summary),
        ("intent", &d.intent),
        ("program", &d.program),
        ("apply_plan", &d.plan),
        ("raw_notes", &d.notes),
    ] {
        if !v.is_empty() {
            cols[k] = json!(v);
        }
    }
    let was: Vec<String> = old.json("tags").as_array().into_iter().flatten().map(|t| st(t).to_string()).collect();
    cols["tags"] = json!(json!(tags(d.tags.iter().chain(&was))).to_string());
    cols["proposals"] = json!(json!(offers::clean(d.offers.iter().chain(&offers::of(old)))).to_string());
    if d.apply {
        cols["action"] = json!("apply");
    }
    if let Some(t) = d.talk {
        cols["talk_id"] = json!(t);
    }
    table::set(s, old.i("id"), cols);
}

fn tags<'a>(raw: impl Iterator<Item = &'a String>) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for t in raw.map(|t| offers::clean_field(t.trim_start_matches('#'), 20)) {
        if !t.is_empty() && !out.contains(&t) && out.len() < TAGS {
            out.push(t);
        }
    }
    out
}

/// 담았던 것을 물린다: 찾아온 것으로 만든 메모만 보관으로 보낸다.
pub fn put_back(s: &Store, url: &str) {
    let sql = "SELECT id FROM memos WHERE norm_url=? AND origin='found' AND state IN ('kept','reading')";
    if let Some(m) = s.one(sql, [link::norm(url)]) {
        put_away(s, m.i("id"));
    }
}

/// 보관한다.
pub fn put_away(s: &Store, id: i64) {
    table::set(s, id, json!({"state": "folded", "archived": 1, "fresh": 0, "out_thread": null, "updated": now()}));
    table::log(s, id, "보관하셨어요.");
}

// ---------------------------------------------------------------- 조용히 담기
/// 담을 말.
#[derive(Default)]
pub struct New<'a> {
    pub text: &'a str,
    pub talk: Option<i64>,
    /// 붙인 것(files::from_att 꼴). 첫 메모에 둔다
    pub files: Vec<Value>,
    /// 왜 담는지 따로 적은 한 줄(공유 창)
    pub why: &'a str,
}

/// 담은 메모들과 화면에 할 한마디.
#[derive(Debug)]
pub struct Kept {
    pub ids: Vec<i64>,
    pub again: bool,
    pub say: &'static str,
}

/// 읽지 않고 먼저 담는다. 링크면 링크마다 하나, 아니면 글 하나.
pub fn capture(s: &Store, new: New) -> Result<Kept, &'static str> {
    let mut body = new.text.split(crate::talk::ATT_MARK).next().unwrap_or("").trim().to_string();
    if body.is_empty() && !new.files.is_empty() {
        body = files::label(&new.files);
    }
    let mut urls = link::find(&body);
    urls.truncate(LINKS);
    let said = head(one_line(&words::without_save(&link::rest(&body))).trim_matches([' ', '.', ',', ':', ';']), 600);
    let said = match new.why {
        "" if said.chars().count() < 2 => "",
        "" => said.as_str(),
        why => why,
    };
    let _one = s.lock();
    let (mut ids, mut again, mut applied, mut why) = (vec![], false, false, NOTHING);
    let list: Vec<&str> = if urls.is_empty() { vec![""] } else { urls.iter().map(String::as_str).collect() };
    for url in list {
        let draft = match url {
            "" => Draft {
                kind: Some(Kind::Note),
                title: clip(&one_line(&body), 70),
                summary: body.clone(),
                notes: body.clone(),
                talk: new.talk,
                ..Default::default()
            },
            _ => Draft { url: url.into(), talk: new.talk, ..Default::default() },
        };
        match put(s, draft) {
            Err(e) => why = e,
            Ok(p) if p.again => {
                again = true;
                applied |= once_more(s, p.id, said) == State::Applied;
                ids.push(p.id);
            }
            Ok(p) => {
                let note = url.is_empty();
                let words = if note && new.why.is_empty() { head(&body, 2000) } else { said.into() };
                table::set(s, p.id, json!({"state": "reading", "origin": if note { "note" } else { "link" }, "body": words}));
                table::log(s, p.id, "저장했어요.");
                ids.push(p.id);
            }
        }
    }
    let first = *ids.first().ok_or(why)?;
    for id in ids.iter().filter(|_| !new.why.is_empty()) {
        table::set(s, *id, json!({"reason": new.why}));
    }
    files::attach(s, first, &new.files);
    s.changed();
    let say = match (again && ids.len() == 1, applied) {
        (true, true) => "전에 저장해서 이미 적용한 거예요.",
        (true, false) => "전에 저장한 거예요. 다시 볼게요.",
        _ => "저장했어요.",
    };
    Ok(Kept { ids, again, say })
}

/// 전에 담아 둔 링크를 다시 보냈다: 보관해 둔 것이면 꺼내고, 덧붙인 말을 얹어 다시 보게 한다.
fn once_more(s: &Store, id: i64, said: &str) -> State {
    let m = table::row(s, id).unwrap_or_default();
    let state = if State::of(&m) == State::Folded { table::unfolded(&m) } else { State::of(&m) };
    let new = !said.is_empty() && !m.s("body").contains(said);
    let body = if new { format!("{} {said}", m.s("body")).trim().to_string() } else { m.s("body").into() };
    let mut cols = json!({"state": state.name(), "body": body, "redo": (state != State::Applied) as i64, "try_at": null});
    if m.b("lack") {
        cols["read_at"] = Value::Null; // 전에 못 연 것이면 다시 열어 본다
    }
    table::set(s, id, cols);
    table::log(s, id, &format!("다시 보내셨어요.{}", if new { format!(" 덧붙인 말: {said}") } else { String::new() }));
    state
}

/// 찾아온 것을 나중에 대어 보았으면, 그것을 저장해 둔 메모에도 얹는다. 메모가 스스로 따져 본 뒤거나 이미 맡겼으면 그대로 두고, 제목은 손대지 않았을 때(was 그대로일 때)만 바꾼다.
pub fn fill(s: &Store, it: &Value, was: &str) {
    let Some(m) = same(s, st(&it["key"])).filter(|m| m.s("origin") == "found" && State::of(m) == State::Kept) else { return };
    if m.json("think")["old"] != true {
        return;
    }
    table::set(s, m.i("id"), json!({"title": if m.s("title") == was { st(&it["title"]) } else { m.s("title") }}));
    settle(s, m.i("id"), it);
}

/// 찾아온 자료의 이야기를 메모의 생각으로 적는다. 대어 본 것이면 메모가 다시 따져 볼 것이 없다.
fn settle(s: &Store, id: i64, it: &Value) {
    let text = |k: &str| st(&it[k]).to_string();
    let first = |a: String, b: String| if a.is_empty() { b } else { a };
    let project = Some(text("project")).filter(|p| !p.is_empty()).and_then(|p| projects::exact(s, &p)).map(|r| r.s("name").to_string());
    let place = first(first(text("place"), project.clone().unwrap_or_default()), "아직 없어요".into());
    let (fitted, step) = (truthy(&it["fit_at"]), text("apply"));
    let mut think = json!({"gist": head(&first(text("sum"), text("why")), 500), "line": text("one"), "where": place, "project": project, "step": step});
    for k in ["act", "gets", "why", "points", "more", "install", "ask"] {
        think[k] = it[k].clone();
    }
    if fitted {
        // 대어 본 일은 보고 고를 것을 만들어 오는 데까지라 작고 되돌릴 수 있다
        let small = json!({"title": text("title"), "fit": it["fit"], "small": true, "safe": !thought::risky(&step), "read": "all", "at": it["fit_at"]});
        small.as_object().into_iter().flatten().for_each(|(k, v)| think[k] = v.clone());
    } else {
        think["old"] = json!(true);
    }
    table::set(s, id, json!({"think": think.to_string(), "ponder_n": fitted as i64, "pondered_at": if fitted { it["fit_at"].clone() } else { Value::Null }}));
}

/// plop 이 찾아온 것 가운데 사용자가 담은 것(suggest)을 메모로 들인다.
pub fn adopt(s: &Store, it: &Value) -> Option<i64> {
    let text = |k: &str| st(&it[k]).to_string();
    let put = put(s, Draft { url: text("url"), title: text("title"), summary: text("why"), source: text("source"), ..Default::default() }).ok()?;
    let m = table::row(s, put.id)?;
    if m.s("origin") == "found" || (put.again && m.i("ponder_n") > 0) {
        return Some(put.id);
    }
    table::set(s, put.id, json!({"state": "kept", "origin": "found", "fresh": 0, "archived": 0, "log": "[]"}));
    settle(s, put.id, it);
    table::log(s, put.id, "plop 이 찾아온 것을 저장하셨어요.");
    Some(put.id)
}
