//! 바로 답하기(server/worker.py _talk, _talk_one). 대화 AI 하나가 읽고 답하거나 일로 넘긴다. 못 하면 다음 AI 로 넘어간다.
use super::marks;
use super::session::{self, Desk, Session};
use super::{about, doing, drop, held, offer, plan, route_line, shown, split, status, Talks, Turn, ATT_MARK};
use crate::connectors::{self, Link};
use crate::engines::{self, Event, Fail, Outcome, Req, Role, Stop, Tools, E};
use crate::prelude::*;
use crate::reading::{self, film, link, net::Web};
use crate::route::cards::Ai;
use crate::route::words::neun_apart;
use crate::{memo, memory, prompts, route, rules, usage, workfolders};
use parking_lot::Mutex;
use std::collections::VecDeque;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::time::Duration;

/// 화면에 이보다 자주 보내지 않는다(초).
const PUSH: f64 = 0.2;
/// 이만큼(초) 한 글자도 없으면 인터넷이 끊겼는지 본다.
const LOOK: f64 = if cfg!(test) { 0.3 } else { 10.0 };
const FORCED: &str = "(이번 말은 사용자가 '물어보기'로 정해서 보냈다. `[일로 넘김]` 을 쓰지 말고 답한다.)";
const FILES: &str = "(이번 말에는 붙인 파일이 있다. [첨부]에 적힌 경로의 파일부터 곧바로 Read 로 열어 직접 보고 답한다. 다른 파일이나 인터넷은 꼭 필요할 때만 찾는다. 열지 못했으면 무엇이 막혔는지 짧게 말한다.)";
/// 찾거나 볼 수 있는 AI 를 잇지 않았을 때. 지어내지 않게 한다.
const UNABLE: &str = "(지금 너는 {}은 할 수 없다. 그래야만 아는 것을 물었으면 짐작해 말하지 말고 지금은 할 수 없다고 한 문장으로 말한다. 그러지 않아도 되는 말이면 그대로 답한다.)";
const BROKEN: &str = "답하다가 문제가 생겼어요. 다시 물어봐 주세요.";

/// 답할 차례에 세운다.
pub(super) fn ask(app: &A, t: Turn) {
    let most = int(&conf::get()["talk_parallel"]).clamp(1, 4) as usize;
    let a = app.clone();
    app.of::<Talks>().talk.push("대화", most, move || {
        if route_line::moved(&a, t.reply) {
            return; // 차례를 기다리는 사이에 사람이 멈췄거나 거뒀다
        }
        let _end = Closed { app: &a, reply: t.reply };
        about::touch(&a.store);
        if !t.forced {
            let b = a.clone();
            App::thread("나누기 켜 두기", move || plan::ready(&b)); // 이 말에서 넘길 일이 나올 수 있다
        }
        // 모두 쉬어도 한 번은 물어본다. 한도가 일찍 풀렸을 수 있고, 아니면 곧바로 받아 둔다
        let list = Some(candidates(&a, &t)).filter(|l| !l.is_empty()).unwrap_or_else(|| order_of(&a, &t));
        let said = t.text.split(ATT_MARK).next().unwrap_or("");
        let link = if drop::look(&t.text).is_none() { connectors::for_talk(&a, said, t.forced) } else { None };
        answer(&a, &t, linked(list, link));
    });
}

/// 여러 AI 에게 같이 물을 때의 한 자리. 그 AI 가 못 하면 다른 AI 로 넘기지 않고 까닭을 적는다. most: 함께 답할 AI 의 수.
pub(super) fn ask_one(app: &A, t: Turn, seat: Seat, most: usize) {
    let a = app.clone();
    app.of::<Talks>().talk.push("같이 묻기", most, move || {
        if route_line::moved(&a, t.reply) {
            return;
        }
        let _end = Closed { app: &a, reply: t.reply };
        let Err(miss) = one(&a, &t, &seat, false, true) else { return };
        let e = &seat.ai;
        let text = if miss.fail == Fail::Limit {
            engines::limited(&a, e.as_ref(), &seat.model, &miss.out);
            format!("{} 한도에 닿아 답하지 못했어요.", neun_apart(&e.label()))
        } else {
            why(&a, e, &miss, miss.shown.trim())
        };
        route_line::put(&a, t.reply, &text, true, miss.fail != Fail::Stopped, None);
    });
}

/// 답하다 잘못되어도 "생각하는 중" 말풍선이 남지 않게 한다.
struct Closed<'a> {
    app: &'a A,
    reply: i64,
}

impl Drop for Closed<'_> {
    fn drop(&mut self) {
        let open = self.app.store.one("SELECT done FROM talk WHERE id=?", [self.reply]).is_some_and(|r| !r.b("done"));
        if open && !self.app.closing() {
            route_line::put(self.app, self.reply, BROKEN, true, true, None);
        }
    }
}

/// 답할 AI 하나.
#[derive(Clone)]
pub(super) struct Seat {
    pub ai: E,
    pub model: String,
    pub effort: String,
    /// 왜 이 AI 인지 한 줄
    pub why: String,
    /// 캘린더·메일·드라이브를 봐야 하는 말
    pub link: Option<Arc<Link>>,
}

/// 연결을 봐야 하는 말이면 그 연결을 가진 AI 부터 묻는다.
pub(super) fn linked(mut list: Vec<Seat>, link: Option<Link>) -> Vec<Seat> {
    let Some(link) = link.map(Arc::new) else { return list };
    list.iter_mut().for_each(|s| s.link = Some(link.clone()));
    list.sort_by_key(|s| !link.opens(s.ai.name()));
    list
}

/// 지금 답할 수 있는 AI. 한도로 쉬는 것은 뺀다.
pub(super) fn candidates(app: &A, t: &Turn) -> Vec<Seat> {
    let mut list = order_of(app, t);
    list.retain(|s| engines::resting(app, s.ai.name()).is_none());
    list
}

/// 다음 말이 AI 가 켜지기를 기다리지 않게 미리 켜 둔다: 보통의 말을 맡을 AI 와, 자리가 넉넉하면 인터넷에서 찾아 답할 AI 도.
pub(super) fn ready(app: &A) {
    let seat = |uses: &str| order_by(app, &Turn::default(), uses.into()).into_iter().find(|s| engines::resting(app, s.ai.name()).is_none());
    let looks = if engines::warm_seats() > 2 { seat("web") } else { None };
    for s in [seat(""), looks].into_iter().flatten() {
        s.ai.ready(app, &blank(&s, ""));
    }
}

/// 답할 AI 의 차례. 사람이 고른 AI 와 하던 대화는 그 AI 가 잇는다.
fn order_of(app: &A, t: &Turn) -> Vec<Seat> {
    order_by(app, t, drop::look(&t.text).map(|d| d.uses()).unwrap_or_default())
}

fn order_by(app: &A, t: &Turn, uses: String) -> Vec<Seat> {
    let said = t.text.split(ATT_MARK).next().unwrap_or("");
    let kept = Desk::load(&app.store, &session::key(&t.here)).chosen().filter(|_| t.want.is_none()).map(String::from);
    let want = route::Want {
        cat: rules::cat(said),
        text: t.text.clone(),
        how: if kept.is_some() { "resume".into() } else { String::new() },
        engine: t.want.clone().or(kept),
        effort: [&t.here["effort"], &conf::get()["talk_effort"]].into_iter().map(st).find(|e| !e.is_empty()).map(String::from),
        uses,
        ..Default::default()
    };
    let seat = |p: route::Pick| Some(Seat { ai: engines::get(&p.engine)?, model: p.model, effort: p.effort, why: p.why, link: None });
    route::order(app, Role::Talk, &want).into_iter().filter_map(seat).collect()
}

/// 답하지 못한 까닭.
struct Miss {
    fail: Fail,
    out: Box<Outcome>,
    /// 화면에 보이던 글
    shown: String,
}

/// 차례대로 물어본다. 한도·로그인·꺼짐이면 다음 AI 로 넘어간다.
pub(super) fn answer(app: &A, t: &Turn, list: Vec<Seat>) {
    let mut left: VecDeque<Seat> = list.into();
    let mut tired: Option<E> = None;
    let mut last: Option<(E, Miss)> = None;
    while let Some(seat) = left.pop_front() {
        let Err(miss) = one(app, t, &seat, !left.is_empty(), true) else { return };
        let Seat { ai: e, model, .. } = seat;
        let mut same = false;
        if miss.fail == Fail::Limit {
            engines::limited(app, e.as_ref(), &model, &miss.out);
            same = engines::resting(app, e.name()).is_none(); // 그 모델만의 한도면 같은 AI 의 다른 모델은 된다
            tired = tired.or(Some(e.clone()));
        }
        let go = matches!(miss.fail, Fail::Limit | Fail::Login | Fail::Down);
        left.retain(|o| o.ai.name() != e.name() || (same && o.model != model));
        if miss.out.is_cut() {
            left.retain(|o| !o.ai.cut_off()); // 이 PC 에서 도는 AI 는 답할 수 있다
        }
        last = Some((e, miss));
        if !go {
            break;
        }
        if !left.is_empty() {
            app.store.set_talk(t.reply, "", false, false, None);
        }
    }
    give_up(app, t, tired, last);
}

/// 아무도 답하지 못했다. 한도면 맡기는 말은 풀릴 때 시작하게 일로 세우고 나머지는 받아 둔다.
/// 연결된 AI 가 없거나 로그인이 풀렸으면 모두 받아 두고, 그 밖에는 까닭을 말한다.
fn give_up(app: &A, t: &Turn, tired: Option<E>, last: Option<(E, Miss)>) {
    if route_line::moved(app, t.reply) {
        return;
    }
    let tired = tired.or_else(|| resting(app));
    let shown = last.as_ref().map(|(_, m)| m.shown.trim().to_string()).unwrap_or_default();
    let unlinked = tired.is_none() && last.as_ref().is_none_or(|(_, m)| m.fail == Fail::Login);
    if !unlinked && !t.forced && shown.is_empty() && split::by_rules(app, t) {
        return;
    }
    let wait = match (tired, last) {
        (Some(e), _) => held::Why::Limit { ai: e.label(), until: engines::resting(app, e.name()) },
        (None, None) => held::Why::NoAi,
        // 받아 둔 말을 다시 묻다 또 이러면 되풀이하지 않게 못 한 것으로 적는다
        (None, Some((e, m))) if m.fail == Fail::Login && !held::asking(&app.store, t.reply) => held::Why::Login(engines::login_text(app, e.as_ref())),
        // 사람이 멈춘 것은 못 한 것이 아니다
        (None, Some((e, m))) => return route_line::put(app, t.reply, &why(app, &e, &m, &shown), true, m.fail != Fail::Stopped, None),
    };
    held::hold(app, t, &wait);
}

/// 일을 맡을 AI 가 하나도 없다(연결한 적이 없거나 모두 로그인이 풀렸다). 한도로 쉬는 AI 가 있으면 풀릴 때 맡을 수 있다.
pub(super) fn nobody(app: &A) -> bool {
    let work = engines::chain(app, Role::Work, None);
    work.iter().all(|(e, _)| engines::signed_out(app, e.name())) && engines::waits(app).is_empty()
}

/// 한도로 쉬고 있는 대화 AI.
fn resting(app: &A) -> Option<E> {
    let roles = conf::get()["roles"]["talk"].clone();
    let names: Vec<String> = roles.as_array().into_iter().flatten().map(|r| st(&r["engine"]).to_string()).collect();
    names.iter().filter(|n| engines::resting(app, n).is_some()).find_map(|n| engines::get(n))
}

fn why(app: &A, e: &E, m: &Miss, shown: &str) -> String {
    let before = if shown.is_empty() { String::new() } else { format!("{shown}\n\n") };
    match m.fail {
        Fail::Login => engines::login_text(app, e.as_ref()),
        Fail::Down => engines::down_text(e.as_ref(), &m.out),
        Fail::Timeout => format!("{before}답이 너무 오래 걸려 멈췄어요."),
        Fail::Stopped => format!("{before}멈췄어요."),
        _ => "답하지 못했어요. 잠시 뒤 다시 물어봐 주세요.".into(),
    }
}

// ---------------------------------------------------------------- AI 하나에게 묻기
/// again: 이어 갈 대화가 사라졌으면 새 대화로 한 번 더 물어도 되나.
fn one(app: &A, t: &Turn, seat: &Seat, more: bool, again: bool) -> Result<(), Miss> {
    let (s, talks, e) = (&app.store, app.of::<Talks>(), &seat.ai);
    let key = session::key(&t.here);
    let desk = Desk::load(s, &key);
    let chosen = t.want.as_deref().map(|w| w.split(':').next().unwrap_or(w)).or(desk.chosen()).map(String::from);
    let kept = desk.resume(e.name()).filter(|(ses, _)| memory::still(app, &ses.me));
    // 같은 대화를 다른 차례가 쓰는 중이거나 다른 폴더를 골라 물었으면 곁다리 새 대화로 답하고, 하던 대화는 그대로 둔다
    let elsewhere = workfolders::chosen(&t.here["folder"]).is_some();
    let side = elsewhere || kept.as_ref().is_some_and(|(_, sid)| !talks.busy.lock().insert(sid.clone()));
    let (mut ses, resume) = kept.filter(|_| !side).map_or_else(|| (Session::new(e.name()), None), |(ses, sid)| (ses, Some(sid)));
    let req = order(app, t, seat, &mut ses, resume.clone());
    s.set_talk_engine(t.reply, e.name(), Some(seat.why.as_str()).filter(|w| !w.is_empty()));
    let started = now();
    let mut watch = Watch::new(app, t, e, more);
    talks.runs.lock().insert(t.reply, watch.stop.clone());
    let stop = watch.stop.clone();
    let out = e.run(app, &req, &mut |ev| watch.on(ev, e.name()), &stop);
    talks.runs.lock().remove(&t.reply);
    if let Some(sid) = &resume {
        talks.busy.lock().remove(sid);
    }
    let late = watch.wait.late();
    let out = match () {
        _ if watch.wait.cut() => Outcome::cut(),
        _ if watch.seen || late => out,
        _ => out.check(e.as_ref()),
    };
    let fail = if late { Some(Fail::Down) } else { out.fail };
    if resume.is_some() && again && !watch.seen && !late && !out.offline() && matches!(fail, Some(Fail::Other | Fail::Down)) {
        Desk::drop(s, &key, e.name(), chosen);
        return one(app, t, seat, more, false);
    }
    s.add_run(None, "talk", started, &out.spent(started), Some(e.name()), out.model.as_deref().or(Some(&seat.model)).filter(|m| !m.is_empty()));
    if let Some(fail) = fail {
        return Err(Miss { fail, out: Box::new(out), shown: marks::hide(&watch.text) });
    }
    engines::answered(app, e.name());
    let whole = if out.text.trim().is_empty() { watch.text.trim() } else { out.text.trim() };
    let (ans, mut cuts) = marks::cut(whole);
    if watch.handing && cuts.is_empty() {
        cuts = marks::cut(&watch.text).1; // 도구를 쓴 답은 마지막 말만 결과로 오기도 한다
    }
    if let Some(sid) = out.session.clone().or(watch.sid.clone()).filter(|_| !side) {
        ses.said(&t.text, &ans);
        ses.end(sid, &out.usage, watch.used + 1, t.reply);
        Desk::put(s, &key, ses, chosen);
    }
    if route_line::moved(app, t.reply) {
        return Ok(()); // 기다리지 않고 이미 다른 쪽으로 옮긴 말
    }
    let (ans, cuts) = split::only_asked(t, watch.used > 0, ans, cuts);
    let (ans, extra) = learn(app, t, whole, ans, !cuts.is_empty());
    if !cuts.is_empty() && (!t.forced || ans.is_empty()) {
        split::run(app, t, &ans, cuts, watch.opened, extra);
    } else {
        let bare = extra.is_empty() && !ans.is_empty();
        route_line::put(app, t.reply, if ans.is_empty() { split::EMPTY } else { &ans }, true, false, (!extra.is_empty()).then_some(Value::Object(extra)));
        if bare {
            offer::after(app, t, &ans);
        }
    }
    Ok(())
}

/// 답에 적힌 표시를 읽어 링크는 메모에, 알게 된 것은 기억에 담는다 → 화면에 보일 글과 곁칸.
/// handing: 일로 넘기는 말이 있다.
fn learn(app: &A, t: &Turn, whole: &str, ans: String, handing: bool) -> (String, Map<String, Value>) {
    let s = &app.store;
    let said = t.text.split(ATT_MARK).next().unwrap_or("");
    let (mut ans, mut extra) = shown::dress(s, &Web::default(), said, whole, ans);
    // 일로 넘기기만 한 말의 링크는 그 일이 읽는다
    if let Some(card) = (!handing || !ans.is_empty()).then(|| memo::learn(app, said, &ans, whole, Some(t.reply))).flatten() {
        if ans.is_empty() {
            ans = memo::noted(st(&card["title"])); // 담아 두기만 한 답
        }
        extra.insert("link_memo".into(), card);
    }
    let learned = memory::learn(app, &marks::remembers(whole), said, about::project(s, &t.here, &t.text).as_deref());
    if !learned.is_empty() {
        ans = format!("{ans}\n\n{}", learned.join("\n")).trim().to_string();
    }
    (ans, extra)
}

/// 누구에게나 같은 주문서. 미리 켜 두는 자리와 켜는 모양이 같아야 해서 한곳에서 만든다.
fn blank(seat: &Seat, text: &str) -> Req {
    Req {
        system: prompts::read("talk.md").replace("{status}", session::STATUS_AT),
        model: seat.model.clone(),
        effort: if seat.effort.is_empty() { "medium".into() } else { seat.effort.clone() },
        tools: Tools::Read,
        cwd: conf::work_dir(),
        stream: true,
        ..Req::new(Role::Talk, text)
    }
}

/// 대화 한 차례의 주문서. 지시문은 늘 같은 글이고, 현황과 앞 대화는 받은 말 앞에 붙인다.
fn order(app: &A, t: &Turn, seat: &Seat, ses: &mut Session, resume: Option<String>) -> Req {
    let s = &app.store;
    let habit = if t.forced { String::new() } else { route_line::context(s) };
    let kept = memory::for_talk(app, &t.text, about::project(s, &t.here, &t.text).as_deref());
    ses.me.extend(kept.ids.iter().filter(|id| !ses.me.contains(id)).copied().collect::<Vec<_>>());
    let known = ses.unsent(&format!("{}\n\n{}\n\n{habit}", kept.text, about::context(s, &t.here, &[t.me, t.reply])));
    let mut note = if known.is_empty() { known } else { format!("{known}\n\n") };
    note.push_str(&ses.status(&status::text(app)));
    if (resume.is_none() || ses.last.is_some()) && t.here["thread"].is_null() {
        note.push_str(&session::recent(s, t.me, ses.last.filter(|_| resume.is_some())));
    }
    let thrown = drop::look(&t.text);
    let guide = match &thrown {
        Some(d) => Some(d.guide(|url| ahead(app, seat, url))),
        None => Some(reading::beside(&Web::default(), t.text.split(ATT_MARK).next().unwrap_or(""))).filter(|b| !b.is_empty()),
    };
    let link = seat.link.as_deref();
    let unable = route::unable(&seat.ai, &seat.model, &t.text).map(|what| UNABLE.replace("{}", &what));
    let now =
        [t.forced.then_some(FORCED), t.text.contains(ATT_MARK).then_some(FILES), guide.as_deref(), unable.as_deref(), link.map(|l| l.note(seat.ai.name()))];
    let now: Vec<&str> = now.into_iter().flatten().collect();
    if !now.is_empty() {
        note.push_str(&format!("[이번 말에 덧붙는 지시]\n{}\n\n", now.join("\n\n")));
    }
    let c = conf::get();
    let all = blank(seat, &format!("{note}[받은 말]\n{}", t.text));
    Req {
        resume,
        allow: link.filter(|l| l.opens(seat.ai.name())).map(|l| l.tools.clone()).unwrap_or_default(),
        cwd: workfolders::chosen(&t.here["folder"]).unwrap_or(all.cwd),
        limit: Duration::from_secs((int(&c["timeouts"]["talk"]).max(20) as u64).max(thrown.map_or(0, |d| d.limit()))),
        ..all
    }
}

/// 던진 주소를 plop 이 먼저 읽는다. 영상은 답할 AI 가 직접 볼 수 있으면 None.
fn ahead(app: &A, seat: &Seat, url: &str) -> Option<String> {
    let web = Web::default();
    if link::video(url).is_some() {
        return film::told(app, &web, url, Ai::of(&seat.ai).card(&seat.model).hear == Some(true));
    }
    Some(reading::told(&web, url))
}

/// 늘어나는 답을 지켜보며 화면에 보낸다.
struct Watch<'a> {
    app: &'a A,
    t: &'a Turn,
    stop: Stop,
    wait: FirstWait,
    doing: doing::Doing,
    text: String,
    sid: Option<String>,
    last: f64,
    /// 글자든 도구든 무언가 왔다
    seen: bool,
    /// 말풍선에 글이 보였다
    opened: bool,
    /// 표시 줄로 시작했다: 일로 넘기는 중
    handing: bool,
    /// 쓴 도구 수
    used: i64,
}

impl<'a> Watch<'a> {
    fn new(app: &'a A, t: &'a Turn, ai: &E, more: bool) -> Watch<'a> {
        let stop = Stop::default();
        let wait = FirstWait::new(&stop, ai.clone(), more);
        let doing = doing::Doing::new(app, t.reply, &t.text);
        Watch { app, t, stop, wait, doing, text: String::new(), sid: None, last: 0.0, seen: false, opened: false, handing: false, used: 0 }
    }

    fn on(&mut self, ev: Event, engine: &str) {
        self.doing.on(&ev);
        match ev {
            Event::Session(id) => self.sid = Some(id),
            Event::Limit(v) => usage::heard(self.app, engine, &v),
            Event::Tool { .. } => {
                self.came();
                self.used += 1;
            }
            Event::Delta(d) => {
                self.came();
                self.text.push_str(&d);
                self.show();
            }
            Event::Gap if !self.text.is_empty() && !self.text.ends_with('\n') => self.text.push_str("\n\n"),
            _ => {}
        }
    }

    fn came(&mut self) {
        self.seen = true;
        self.wait.came();
    }

    /// 넘김 줄과, 넘기고 나서 받아 말하는 한 문장까지는 말풍선을 열지 않는다. 일로만 가는 말이면 물방울이 바로 일로 간다.
    fn show(&mut self) {
        if !self.handing && marks::starts_with_mark(&self.text) {
            self.handing = true;
            self.doing.hand(&self.text);
        }
        let shown = marks::hide(&self.text);
        if shown.is_empty() || marks::maybe_mark(&shown) || (self.handing && marks::acking(&shown)) {
            return;
        }
        if now() - self.last > PUSH {
            self.last = now();
            if !std::mem::replace(&mut self.opened, true) {
                self.doing.write();
            }
            route_line::put(self.app, self.t.reply, &shown, false, false, None);
        }
    }
}

/// 첫 글자를 오래 기다리지 않는다. 잠시 조용하면 인터넷이 끊겼는지 보고, 다음 AI 가 있는데 한 글자도 안 오면 멈추고 넘긴다.
struct FirstWait {
    tx: Option<Sender<()>>,
    end: Arc<Mutex<Option<Quiet>>>,
}

/// 첫 글자가 오기 전에 멈춘 까닭.
#[derive(Clone, Copy, PartialEq)]
enum Quiet {
    /// 인터넷이 끊겨 더 기다려도 소용없다
    Cut,
    Late,
}

impl FirstWait {
    fn new(stop: &Stop, ai: E, more: bool) -> FirstWait {
        let sec = match num(&conf::get()["talk_first_wait"]) {
            n if n > 0.0 => n,
            _ => 40.0,
        };
        let (tx, rx) = channel::<()>();
        let end = Arc::new(Mutex::new(None));
        let (stop, put) = (stop.clone(), end.clone());
        App::thread("첫 글자", move || {
            // 글자가 오거나 답이 끝나면 보내는 쪽이 사라져 여기도 끝난다
            let quiet = |sec: f64| rx.recv_timeout(Duration::from_secs_f64(sec)) == Err(RecvTimeoutError::Timeout);
            let why = match () {
                _ if !quiet(LOOK) => return,
                _ if ai.cut_off() => Quiet::Cut,
                _ if more && quiet((sec - LOOK).max(0.0)) => Quiet::Late,
                _ => return,
            };
            if quiet(0.0) {
                *put.lock() = Some(why);
                stop.now();
            }
        });
        FirstWait { tx: Some(tx), end }
    }

    fn came(&mut self) {
        self.tx = None;
    }

    fn late(&self) -> bool {
        *self.end.lock() == Some(Quiet::Late)
    }

    fn cut(&self) -> bool {
        *self.end.lock() == Some(Quiet::Cut)
    }
}
