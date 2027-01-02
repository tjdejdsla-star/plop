//! 받은 말을 가른다(server/worker.py capture, _capture_rules). 쓸 AI 가 있으면 대화 AI 가 앞 대화까지 읽고 정하고, 없으면 낱말 규칙이 가른다.
use super::{about, greet, hand, held, many, moves, named, plain, plan, race, reply, route_line, tasks, Line, Turn};
use crate::engines::{self, Auth, Role};
use crate::prelude::*;
use crate::rules::{self, Kind};
use crate::{addons, choice, extend, memory, own, schedule, settings, signals, threads};

/// 밖에서 온 자료와 때가 되어 온 말은 이미 맡기기로 정해진 글이다. AI 에게 다시 묻지 않는다.
const SETTLED: [&str; 2] = ["signal", "schedule"];
const MOST: usize = 8;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Mode {
    Auto,
    Ask,
    Task,
}

/// 가르는 데 쓰는 것.
struct Said<'a> {
    app: &'a A,
    line: &'a Line,
    text: &'a str,
    /// "(프로젝트: …)" 를 뗀 글과 그 표시
    bare: &'a str,
    tag: &'a str,
    want: Option<String>,
}

impl Mode {
    fn read(mode: &str) -> Mode {
        match mode {
            "ask" => Mode::Ask,
            "task" => Mode::Task,
            _ => Mode::Auto,
        }
    }
}

pub(super) fn take(app: &A, line: Line) -> Result<Value, Bad> {
    let text = line.text.trim();
    // 화면에 따라 붙는 프로젝트 표시는 답의 일부가 아니다.
    let (bare, tag) = rules::strip_tag(text);
    if !choice::visible(bare) {
        return bad(400, "보낼 글(text)이 비어 있어요.");
    }
    if line.here["race"].is_array() {
        return race::take(app, line);
    }
    if line.att.is_empty() && line.here["new"] != true {
        if let Some(out) = choice::direct(app, &line.here, bare) {
            return Ok(out);
        }
    }
    let want = line.want.clone().or_else(|| named::named(bare));
    let said = Said { app, line: &line, text, bare, tag, want };
    let asked = Mode::read(&line.mode);
    let auto = asked == Mode::Auto;
    // 답을 기다리는 질문이 있으면 낱말로 앞질러 맺지 않고 대화 AI 가 말 전체를 읽는다
    let waits = !SETTLED.contains(&line.src.as_str()) && !choice::asked(&app.store, &line.here).is_empty();
    if let Some(out) = (!waits).then(|| said.booked(asked)).flatten() {
        return out;
    }
    if let Some(mut out) = (!waits).then(|| said.at_once(asked)).flatten() {
        route_line::label(app, &line, &mut out, auto, "rule", false);
        return Ok(out);
    }
    if line.here["new"] == true {
        return in_new_thread(app, line);
    }
    let several = asked != Mode::Task && !SETTLED.contains(&line.src.as_str());
    if let Some(talk) = several.then(|| many::take(app, &line, bare)).flatten() {
        return Ok(json!({"parts": [], "talk": talk}));
    }
    let front = waits || said.front(asked);
    // 예전에 사람이 옮긴 말이면 처음부터 그쪽으로
    let fixed = if auto { route_line::fixed(&app.store, bare, front) } else { None };
    let (mode, by) = match fixed {
        _ if waits => (if asked == Mode::Ask { asked } else { Mode::Auto }, "rule"),
        Some(to) => (to, "you"),
        None => (asked, "rule"),
    };
    let drafts = said.at_drafts(mode, front);
    let job = drafts.clone().or_else(|| about::target(&app.store, &line.here));
    let follow = |j: &Row| about::follow(app, j, bare, &said.from(text));
    let mut got = match job.as_ref().filter(|_| mode == Mode::Task || drafts.is_some()).and_then(follow) {
        Some(part) => {
            greet::write(app, int(&part["id"]));
            Got { out: json!({"parts": [part]}), open: false, entry: None }
        }
        None => said.sort(mode, asked, front),
    };
    if let Some(j) = &job {
        got.out["about"] = json!({"job": j.i("id"), "title": j.s("title")});
        if mode != Mode::Task && line.here["thread"].is_null() {
            about::look(&app.store, j);
        }
    }
    route_line::label(app, &line, &mut got.out, auto, by, got.open);
    choice::said_in_thread(&app.store, &line.here, got.out["parts"].as_array().map(Vec::as_slice).unwrap_or_default());
    if let Some(e) = got.entry {
        plan::queue(app, e, line.here.clone());
    }
    Ok(got.out)
}

/// 새 스레드에서 한 말: 물음도 그 스레드의 첫 말이 되게 먼저 연다. 아무것도 붙지 않았으면(비슷한 말, 의견) 치운다.
fn in_new_thread(app: &A, mut line: Line) -> Result<Value, Bad> {
    let s = &app.store;
    let project = [&line.here["project"], &line.here["room"]].iter().find_map(|p| threads::project(s, p.as_str()?, true));
    let thread = threads::open(s, project.as_deref(), &moves::title(&line.text));
    line.here["thread"] = json!(thread);
    line.here["new"] = json!("opened"); // 이름을 나누는 AI 가 다시 지어도 된다(plan)
    let mut out = take(app, line);
    threads::drop_empty(s, thread);
    if let Ok(out) = &mut out {
        match s.one("SELECT id FROM threads WHERE id=?", [thread]) {
            Some(_) => out["thread"] = json!(thread),
            None => {
                out.as_object_mut().map(|o| o.shift_remove("thread"));
            }
        }
    }
    out
}

/// 가른 결과.
struct Got {
    out: Value,
    /// 어디로 갈지 대화 AI 가 아직 정하고 있다
    open: bool,
    /// 나눌 글
    entry: Option<i64>,
}

/// 말을 AI 가 읽고 가를 수 있나. 몇 분씩 걸리는 내 컴퓨터의 AI 뿐이면 규칙이 가른다.
pub(super) fn front(app: &A, src: &str, want: Option<&str>) -> bool {
    !SETTLED.contains(&src) && conf::get()["talk_front"] != json!(false) && engines::chain(app, Role::Talk, want).iter().any(|(e, _)| e.auth() != Auth::Local)
}

impl Said<'_> {
    /// AI 가 읽을 글: 쓴 글, @ 로 가리킨 것(내 말풍선에는 보이지 않는다), 첨부.
    fn whole(&self, text: &str) -> String {
        format!("{text}{}{}", st(&self.line.here["refs"]), self.line.att)
    }

    /// 이 글로 올릴 일의 출처.
    fn from(&self, text: &str) -> tasks::From<'_> {
        tasks::From { text: self.whole(text), src: &self.line.src, want: self.want.as_deref(), here: &self.line.here, handed: false }
    }

    /// 첫 화면에서 첨부 없이 한 말인가.
    fn plain(&self) -> bool {
        self.line.att.is_empty() && ["thread", "job", "room"].iter().all(|k| self.line.here[*k].is_null())
    }

    /// 설정을 열어 달라는 말이면 화면이 그 장을 연다. 폰에서 한 말은 PC 화면을 열 수 없어 AI 가 답한다.
    fn setting(&self, asked: Mode) -> Option<Value> {
        if asked != Mode::Auto || self.line.src != "hub" || !self.plain() {
            return None;
        }
        let page = settings::asked(self.bare, front(self.app, &self.line.src, self.want.as_deref()))?;
        let talk = told(&self.app.store, self.text, &settings::opening(&page));
        Some(json!({"parts": [], "talk": talk, "open": format!("settings:{}", st(&page["page"])), "setting": page}))
    }

    /// 예약을 다루는 말이나 때가 붙은 부탁은 예약이 먼저 처리한다. 예약이 아닌 나머지 말은 이어서 가른다.
    fn booked(&self, asked: Mode) -> Option<Result<Value, Bad>> {
        let line = self.line;
        let thread = line.here["thread"].as_i64();
        let (effort, capped) = (line.here["effort"].as_str(), truthy(&line.here["capped"]));
        let from = schedule::row::From { src: &line.src, want: line.want.as_deref(), effort, att: &line.att, thread, capped };
        let got = schedule::first(self.app, self.text, asked != Mode::Task && self.front(asked), from)?;
        let mut out = json!({"parts": []});
        if !got.rest.is_empty() {
            let rest = Line { text: got.rest.clone(), ..line.clone() };
            out = match take(self.app, rest) {
                Ok(out) => out,
                Err(e) => return Some(Err(e)),
            };
        }
        let told = self.tell(&got.say);
        if out["talk"].is_null() {
            out["talk"] = told;
        }
        if !got.made.is_empty() {
            out["schedule"] = json!(got.cards(&self.app.store));
        }
        Some(Ok(out))
    }

    /// AI 를 부르지 않고 바로 맺는 말: 설정 열기, 받아 둔 말에 잇는 말, 내 기능을 만들거나 부르는 말, 기억하거나 잊으라는 말,
    /// 서버를 지켜봐 달라는 말, 메모로 담을 말, 지금 무엇을 하는지 묻는 말.
    fn at_once(&self, asked: Mode) -> Option<Value> {
        if asked == Mode::Task || SETTLED.contains(&self.line.src.as_str()) {
            return None;
        }
        if let Some(out) = self.setting(asked) {
            return Some(out);
        }
        if let Some(out) = held::join(self.app, self.line, self.want.clone()) {
            return Some(out);
        }
        if let Some(out) = self.line.att.is_empty().then(|| self.to_addon(asked)).flatten() {
            return Some(out);
        }
        if let Some((op, say)) = self.line.att.is_empty().then(|| memory::at_once(self.app, self.bare, self.front(asked))).flatten() {
            return Some(json!({"parts": [], "me": op, "talk": self.tell(&say)}));
        }
        if let Some(w) = self.line.att.is_empty().then(|| signals::at_once(self.app, self.bare, self.front(asked))).flatten() {
            return Some(json!({"parts": [], "talk": self.tell(&w.say), "watch": w.did, "item": w.item}));
        }
        if let Some(say) = self.to_watch() {
            return Some(json!({"parts": [], "talk": self.tell(&say)}));
        }
        if let Some(out) = self.to_memo(asked) {
            return Some(out);
        }
        let say = if self.plain() { plain::answer(self.app, self.bare)? } else { return None };
        Some(json!({"parts": [], "talk": self.tell(&say)}))
    }

    /// 주소와 함께 "바뀌면 알려 줘"라고 한 말. 맡긴 일은 사용자의 Chrome 에 볼 곳을 걸어 둘 수 없다.
    fn to_watch(&self) -> Option<String> {
        (self.line.att.is_empty() && !truthy(&self.line.here["capped"])).then(|| signals::web::at_once(self.app, self.bare)).flatten()
    }

    /// 내 기능에게 가는 말. 제안을 기다리는 스레드에서 한 말은 그 제안의 것이라, 기억이나 메모보다 먼저 본다.
    /// 맡긴 일이 보낸 말은 사람의 답이 아니라 제안에 붙이지 않는다.
    fn to_addon(&self, asked: Mode) -> Option<Value> {
        if truthy(&self.line.here["capped"]) {
            return None;
        }
        let front = self.front(asked);
        if let Some((say, id)) = addons::heard(self.app, self.text, self.line.here["thread"].as_i64(), front) {
            return Some(json!({"parts": [], "talk": self.tell(&say), "addon_plan": id}));
        }
        if let Some(say) = extend::heard(self.app, self.bare, front) {
            return Some(json!({"parts": [], "talk": self.tell(&say)}));
        }
        let (say, id) = addons::at_once(self.app, self.bare, front)?;
        Some(json!({"parts": [], "talk": self.tell(&say), "addon": id}))
    }

    /// 바로 할 답을 말한 자리에 적는다. 스레드 안에서 한 말이면 그 스레드에 남긴다.
    fn tell(&self, say: &str) -> Value {
        let s = &self.app.store;
        let out = told(s, self.text, say);
        if let Some(t) = self.line.here["thread"].as_i64() {
            ["id", "reply_id"].iter().for_each(|k| threads::attach(s, "talk", int(&out[*k]), t));
        }
        s.changed();
        out
    }

    /// 링크만 던진 말과 적어 달라는 말은 메모로 조용히 담는다. 프로젝트 대화방에서 한 말은 그 방의 대화다.
    fn to_memo(&self, asked: Mode) -> Option<Value> {
        let here = &self.line.here;
        if asked != Mode::Auto || !self.line.att.is_empty() || !here["room"].is_null() {
            return None;
        }
        let read = front(self.app, &self.line.src, self.want.as_deref());
        crate::memo::take(self.app, self.text, self.bare, read, here["thread"].as_i64())
    }

    /// 대화 AI 가 읽고 가를 말인가. 할 일로 적어 달라는 말뿐이면 AI 를 기다리지 않는다.
    fn front(&self, asked: Mode) -> bool {
        let note = asked == Mode::Auto && self.plain() && plain::is_note(self.bare);
        !note && front(self.app, &self.line.src, self.want.as_deref())
    }

    /// 대화 AI 가 읽지 않고 바로 일이 될 말이 이 스레드에서 기다리는 시안을 두고 한 말이면 시안을 낸 일. 읽을 말은 그 AI 가 가른다(split).
    fn at_drafts(&self, mode: Mode, front: bool) -> Option<Row> {
        let (app, line) = (self.app, self.line);
        let by_rule = || mode == Mode::Auto && !front && rules::kind(self.bare) == Kind::Task && !reply::nobody(app);
        let direct = line.here["thread"].is_i64() && !SETTLED.contains(&line.src.as_str()) && (mode == Mode::Task || by_rule());
        direct.then(|| about::meant(&app.store, &line.here, self.bare)).flatten()
    }

    fn sort(&self, mode: Mode, asked: Mode, front: bool) -> Got {
        let here = &self.line.here;
        // 프로젝트 대화방에서 한 말은 AI 가 쉬고 있어도 그 방의 대화로 남긴다
        let room = asked == Mode::Auto && !here["room"].is_null() && here["thread"].is_null();
        if !room && (!front || mode == Mode::Task) {
            return self.by_rules(mode, front);
        }
        let open = mode == Mode::Auto;
        Got { out: json!({"parts": [], "talk": self.to_talk(self.text, mode == Mode::Ask, open)}), open, entry: None }
    }

    /// 말을 대화 기록에 적고, 답할 자리를 만들어 대화 AI 의 차례에 세운다.
    fn to_talk(&self, text: &str, forced: bool, open: bool) -> Value {
        let s = &self.app.store;
        let me = s.add_talk("me", &format!("{text}{}", self.line.att), true, self.line.extra());
        let reply = s.add_talk("hub", "", false, json!({"reply_to": me}));
        if let Some(t) = self.line.here["thread"].as_i64() {
            crate::threads::attach(s, "talk", me, t);
            crate::threads::attach(s, "talk", reply, t);
        }
        s.changed();
        if open {
            route_line::open(self.app, reply); // 답이 먼저 와도 알릴 수 있게 차례에 세우기 전에
        }
        let turn = Turn {
            me,
            reply,
            text: self.whole(text),
            src: self.line.src.clone(),
            forced,
            want: self.want.clone(),
            here: self.line.here.clone(),
            ..Turn::default()
        };
        reply::ask(self.app, turn);
        json!({"id": me, "reply_id": reply})
    }

    /// 낱말 규칙으로 가른다. 곧 나누는 AI 가 읽을 글(front)은 미리 쪼개지 않는다.
    fn by_rules(&self, mode: Mode, front: bool) -> Got {
        let whole = self.line.src == "signal" || (front && mode == Mode::Task);
        let mut pieces = if whole { vec![self.bare.to_string()] } else { rules::split(self.bare) };
        pieces.truncate(MOST);
        if mode == Mode::Auto && pieces.len() > 1 {
            pieces.retain(|p| match memory::keep_line(self.app, p) {
                Some(say) => self.app.store.add_talk("hub", &say, true, json!({})) == 0,
                None => true,
            });
        }
        let mut mode = mode;
        let mut mine: Vec<String> = vec![];
        if mode == Mode::Auto {
            mine = pieces.iter().filter(|p| rules::is_mine(p)).cloned().collect();
        }
        if !mine.is_empty() && !self.line.att.is_empty() {
            // 첨부에 적힌 것을 적어 달라는 말은 첨부를 읽을 AI 의 일이다
            (pieces, mine, mode) = (vec![self.bare.to_string()], vec![], Mode::Task);
        }
        let ends = [pieces.first(), pieces.last()];
        if mine.len() < pieces.len() && ends.iter().flatten().any(|p| mine.contains(p) && matches!(rules::todo(p), rules::Todo::Mine(_))) {
            mine = pieces.clone(); // "할 일: 우유 사기, 서류 제출"은 늘어놓은 것 모두 사람 몫
        }
        pieces.retain(|p| !mine.contains(p));
        let mut notes: Vec<String> = if mode == Mode::Auto { pieces.iter().filter(|p| rules::is_feedback(p)).cloned().collect() } else { vec![] };
        pieces.retain(|p| !notes.contains(p));
        let (mut tasks, mut asks) = sorted(self.bare, pieces.clone(), mode);
        let fixes = if own::on(&self.app.store) { std::mem::take(&mut notes) } else { vec![] };
        if !(tasks.is_empty() && fixes.is_empty()) && reply::nobody(self.app) {
            // 맡을 AI 가 없으면 일로 세워도 바로 멈춘다. 말째로 받아 두었다가 AI 가 붙으면 그때 가른다
            (tasks, asks) = (vec![], vec![[pieces, fixes].concat().join("\n")]);
        } else {
            tasks.extend(fixes.iter().map(|p| format!("{}{}", own::TAG, rules::feedback_text(p))));
        }
        self.deliver(mode, mine, notes, tasks, asks)
    }

    fn deliver(&self, mode: Mode, mine: Vec<String>, notes: Vec<String>, tasks: Vec<String>, asks: Vec<String>) -> Got {
        let (s, att) = (&self.app.store, &self.line.att);
        let tag = if self.tag.is_empty() { String::new() } else { format!("\n{}", self.tag) };
        let (mut out, mut entry) = (json!({"parts": []}), None);
        if !tasks.is_empty() {
            let alone = mine.is_empty() && notes.is_empty() && asks.is_empty();
            let text = if alone { self.text.to_string() } else { format!("{}{tag}", tasks.join("\n").replace(own::TAG, "")) };
            let from = self.from(&text);
            let new = tasks::add(self.app, &from, &tasks);
            (out["parts"], entry) = (json!(new.parts), Some(new.entry));
        }
        let mut told = vec![];
        for p in &mine {
            told.push(hand::keep(self.app, p));
        }
        if !notes.is_empty() {
            let items: Vec<Value> = notes
                .iter()
                .enumerate()
                .map(|(i, p)| {
                    let mut text = rules::feedback_text(p).to_string();
                    if tasks.is_empty() && asks.is_empty() && i + 1 == notes.len() {
                        text.push_str(att); // 의견에만 붙은 첨부(화면 사진 등)는 의견에 함께 적는다
                    }
                    json!({"id": s.add_feedback(&text, &self.line.src), "text": text})
                })
                .collect();
            out["feedback"] = json!(items);
            told.push(hand::FEEDBACK.into());
        }
        if !told.is_empty() {
            out["talk"] = self::told(s, &[mine, notes].concat().join("\n"), &told.join("\n"));
        }
        if asks.is_empty() {
            return Got { out, open: false, entry };
        }
        let open = mode == Mode::Auto && asks.iter().all(|p| rules::kind(p) == Kind::Unsure);
        out["talk"] = self.to_talk(&format!("{}{tag}", asks.join("\n")), mode == Mode::Ask, open);
        Got { out, open, entry }
    }
}

/// 내 말과 바로 할 답을 대화에 적는다 → 화면에 줄 번호.
fn told(s: &Store, text: &str, say: &str) -> Value {
    let me = s.add_talk("me", text, true, json!({}));
    json!({"id": me, "reply_id": s.add_talk("hub", say, true, json!({"reply_to": me}))})
}

/// (일, 물음). 일이 하나라도 있으면 애매한 조각도 일로 보고, 하나도 없으면 한 덩어리 물음으로 본다.
fn sorted(whole: &str, pieces: Vec<String>, mode: Mode) -> (Vec<String>, Vec<String>) {
    let mut kinds: Vec<Kind> = match mode {
        Mode::Ask => vec![Kind::Ask; pieces.len()],
        Mode::Task => vec![Kind::Task; pieces.len()],
        Mode::Auto => pieces.iter().map(|p| rules::kind(p)).collect(),
    };
    let any = |kinds: &[Kind], k: Kind| kinds.contains(&k);
    if any(&kinds, Kind::Task) || (pieces.len() > 1 && !any(&kinds, Kind::Ask)) {
        for (k, p) in kinds.iter_mut().zip(&pieces) {
            // 시키는 말과 한 글에 온 "…도 같이 알려 줘"는 그 일의 보고 부탁이다
            if *k == Kind::Unsure || (mode == Mode::Auto && rules::report_ask(p)) {
                *k = Kind::Task;
            }
        }
    }
    if pieces.len() > 1 && !any(&kinds, Kind::Task) {
        return (vec![], vec![whole.to_string()]);
    }
    let of = |task: bool| pieces.iter().zip(&kinds).filter(|(_, k)| (**k == Kind::Task) == task).map(|(p, _)| p.clone()).collect();
    (of(true), of(false))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(l: &[&str]) -> Vec<String> {
        l.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn unsure_pieces_follow_the_rest() {
        let t = |p: &[&str], m| sorted("온 글", list(p), m);
        assert_eq!(t(&["표지 만들어 줘", "오늘 날씨 어때?"], Mode::Auto), (list(&["표지 만들어 줘"]), list(&["오늘 날씨 어때?"])));
        assert_eq!(t(&["오늘 날씨 어때?", "내일은 어때?"], Mode::Auto), (vec![], list(&["온 글"])));
        assert_eq!(t(&["오늘 날씨 어때?"], Mode::Task), (list(&["오늘 날씨 어때?"]), vec![]));
        assert_eq!(t(&["표지 만들어 줘"], Mode::Ask), (vec![], list(&["표지 만들어 줘"])));
    }
}
