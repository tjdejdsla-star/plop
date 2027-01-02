//! 바로 답하기(server/worker.py _talk, _talk_one). 대화 AI 하나가 읽고 답하거나 일로 넘긴다. 못 하면 다음 AI 로 넘어간다.
use super::doing::{self, Doing};
use super::draw;
use super::heard::{self, Seen};
use super::marks;
use super::pick::Pick;
use super::session::{self, Desk, Session};
use super::watch::Watch;
use super::{about, answered, drop, held, offer, plan, route_line, shown, split, status, Talks, Turn, ATT_MARK};
use crate::connectors::{self, Link};
use crate::engines::{self, Fail, Outcome, Req, Role, Tools, E};
use crate::prelude::*;
use crate::reading::{self, film, link, net::Web, real};
use crate::route::cards::Ai;
use crate::route::words::{fixed, ga, neun_apart};
use crate::{choice, memo, memory, prompts, route, rules, workfolders};
use std::collections::VecDeque;
use std::sync::Arc;
use std::time::Duration;

const FORCED: &str = "(이번 말은 사용자가 '물어보기'로 정해서 보냈다. `[일로 넘김]` 을 쓰지 말고 답한다.)";
/// talk_light.md 에서 가벼운 모델만 받는 뒷부분의 제목
const MORE: &str = "[더 찾아보기]";
const FILES: &str = "(이번 말에는 붙인 파일이 있다. [첨부]에 적힌 경로의 파일부터 곧바로 Read 로 열어 직접 보고 답한다. 다른 파일이나 인터넷은 꼭 필요할 때만 찾는다. Read 로 바로 열 수 없는 형식은 그 줄 아래의 뽑은 글·푼 자리·미리보기 그림을 본다. 파일을 바꾸거나 고치거나 새로 만들어야 하면, 또는 여기서 더 들여다볼 수 없으면 일로 넘긴다. 열지 못했으면 무엇이 막혔는지 짧게 말한다.)";
/// 찾거나 볼 수 있는 AI 를 잇지 않았을 때. 지어내지 않게 한다.
const UNABLE: &str = "(지금 너는 {}은 할 수 없다. 그래야만 아는 것을 물었으면 짐작해 말하지 말고 지금은 할 수 없다고 한 문장으로 말한다. 그러지 않아도 되는 말이면 그대로 답한다.)";
const LOOK_AGAIN: &str =
    "(찾아 달라는 말인데 방금은 찾지 않고 답했다. 사용자는 그 답을 보지 못했다. 앞 대화의 조건을 모두 담아 지금 인터넷에서 찾고, 찾은 것으로 처음부터 답한다.)";
const MEANS: &str = "(앞 대화까지 읽으면 '{}'라는 말이다. 위에 적힌 대로 답할 수 있으면 넘기지 말고 바로 답한다.)";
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
        offer::after(&a, &t);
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
            format!("{} 한도에 도달해 답하지 못했어요.", neun_apart(&e.label()))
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
        s.ai.ready(app, &blank(app, &s, ""));
    }
}

/// 답할 AI 의 차례. 사람이 고른 AI 와 하던 대화는 그 AI 가 잇는다.
fn order_of(app: &A, t: &Turn) -> Vec<Seat> {
    order_by(app, t, drop::look(&t.text).map(|d| d.uses()).unwrap_or_default())
}

fn order_by(app: &A, t: &Turn, uses: String) -> Vec<Seat> {
    let said = t.text.split(ATT_MARK).next().unwrap_or("");
    let desk = Desk::load(&app.store, &session::key(&t.here));
    let kept = desk.chosen().filter(|_| t.want.is_none()).map(String::from);
    let want = route::Want {
        cat: rules::cat(said),
        text: t.text.clone(),
        how: if kept.is_some() { "resume".into() } else { String::new() },
        engine: t.want.clone().or(kept),
        effort: [&t.here["effort"], &conf::get()["talk_effort"]]
            .into_iter()
            .map(st)
            .find(|e| !e.is_empty())
            .map(|e| if e == route::FINISH { "high" } else { e }.into()), // 답 한 번에는 완주할 것이 없다
        uses,
        stay: desk.lately().into(),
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
    let t = &Turn { asked: choice::asked(&app.store, &t.here).iter().map(|a| a.i("id")).collect(), ..t.clone() };
    let mut left: VecDeque<Seat> = list.into();
    let mut tired: Option<E> = None;
    let mut last: Option<(E, Miss)> = None;
    while let Some(mut seat) = left.pop_front() {
        if let Some((e, m)) = last.as_ref().filter(|(e, _)| e.name() != seat.ai.name()) {
            seat.why = fixed("handoff", &seat.ai.label(), &fell(e, m.fail));
        }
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

/// 앞 AI 가 답하지 못한 까닭: 이어받은 AI 옆에 적는 한 줄의 앞부분.
fn fell(e: &E, fail: Fail) -> String {
    match fail {
        Fail::Limit => format!("{} 한도에 도달해", e.label()),
        Fail::Login => format!("{} 로그인이 풀려", e.label()),
        _ => format!("{} 답하지 못해", ga(&e.label())),
    }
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
    // 답인지 읽어야 할 말은 낱말로 가르지 않고 받아 둔다
    if !unlinked && !t.forced && t.asked.is_empty() && shown.is_empty() && split::by_rules(app, t) {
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
    let doing = Doing::start(app, t);
    let req = order(app, t, seat, &mut ses, resume.clone());
    s.set_talk_engine(t.reply, e.name(), Some(seat.why.as_str()).filter(|w| !w.is_empty()));
    let started = now();
    let mut watch = Watch::new(app, t, e, more, doing);
    talks.runs.lock().insert(t.reply, watch.stop.clone());
    let stop = watch.stop.clone();
    let out = e.run(app, &req, &mut |ev| watch.on(ev, e.name()), &stop);
    watch.end();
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
    let whole = real::fix(&Web::default(), if out.text.trim().is_empty() { watch.text.trim() } else { out.text.trim() });
    // 기다리는 질문이 없을 때의 "[답]"은 표시가 아니라 답의 글이다
    let whole = if t.asked.is_empty() { whole.replace(marks::ANSWER, "답:") } else { whole };
    let (ans, mut cuts) = marks::cut(&whole);
    if watch.handing && cuts.is_empty() {
        cuts = marks::cut(&watch.text).1; // 도구를 쓴 답은 마지막 말만 결과로 오기도 한다
    }
    if let Some(sid) = out.session.clone().or(watch.sid.clone()).filter(|_| !side) {
        ses.said(&t.text, &ans);
        ses.end(sid, &out.usage, watch.tools.count + 1, t.reply);
        Desk::put(s, &key, ses, chosen);
    }
    if route_line::moved(app, t.reply) {
        return Ok(()); // 기다리지 않고 이미 다른 쪽으로 옮긴 말
    }
    if watch.tools.only_web() {
        let known = memory::for_talk(app, &t.text, about::project(s, &t.here, &t.text).as_deref()).text + &status::text(app);
        app.of::<Seen>().add(&heard::names(s, &t.text, &whole, &known));
    }
    let (heard, cuts) = answered::take(s, t, cuts);
    if !t.asked.is_empty() && heard.is_empty() && !t.judged {
        s.set_talk(t.reply, "", false, false, None);
        return one(app, &Turn { judged: true, ..t.clone() }, seat, more, true);
    }
    let (ans, cuts) = split::only_asked(t, watch.tools.count > 0, ans, cuts);
    if cuts.is_empty() && watch.tools.count == 0 && marks::shows(&whole).is_empty() && should_look(t, seat) {
        s.set_talk(t.reply, "", false, false, None);
        return one(app, &Turn { look: true, ..t.clone() }, seat, more, true);
    }
    if let Some((means, link)) = in_place(app, t, seat, &ans, &cuts) {
        s.set_talk(t.reply, "", false, false, None);
        let t = Turn { means: Some(means), ..t.clone() };
        answer(app, &t, linked(candidates(app, &t), Some(link)));
        return Ok(());
    }
    let (ans, extra) = learn(app, t, &whole, ans, !cuts.is_empty());
    let (ans, goes_on) = answered::settle(app, t, heard, ans, &cuts);
    if !cuts.is_empty() && (!t.forced || ans.is_empty()) {
        split::run(app, t, &ans, cuts, watch.opened, extra);
    } else if let Some(job) = goes_on {
        split::goes_on(app, t, &ans, job, extra);
    } else {
        let extra = (!extra.is_empty()).then_some(Value::Object(extra));
        route_line::put(app, t.reply, if ans.is_empty() { split::EMPTY } else { &ans }, true, false, extra);
    }
    Ok(())
}

/// 찾아 달라는 말이라 찾지 않은 답은 받지 않나. 한 번만 다시 시킨다.
fn should_look(t: &Turn, seat: &Seat) -> bool {
    let plain = !t.look && seat.link.is_none() && !t.text.contains(ATT_MARK) && drop::look(&t.text).is_none();
    plain && route::told_to_look(&seat.ai, &seat.model, &t.text)
}

/// 일로 넘기려던 말이 연결을 보기만 하면 되는 것이면 (풀어 쓴 뜻, 그 연결).
fn in_place(app: &A, t: &Turn, seat: &Seat, ans: &str, cuts: &[marks::Cut]) -> Option<(String, Link)> {
    let plain = seat.link.is_none() && t.means.is_none() && !t.text.contains(ATT_MARK) && drop::look(&t.text).is_none();
    let only = !cuts.is_empty() && cuts.iter().all(|c| c.mark == marks::TASK && !c.body.is_empty()) && (ans.is_empty() || marks::is_ack(ans));
    if !plain || !only {
        return None;
    }
    let means = cuts.iter().map(|c| c.body.as_str()).collect::<Vec<_>>().join(" ");
    connectors::on_second_look(app, &t.text, &means).map(|link| (means, link))
}

/// 답에 적힌 표시를 읽어 링크는 메모에, 알게 된 것은 기억에 담는다 → 화면에 보일 글과 곁칸.
/// handing: 일로 넘기는 말이 있다.
fn learn(app: &A, t: &Turn, whole: &str, ans: String, handing: bool) -> (String, Map<String, Value>) {
    let s = &app.store;
    let said = t.text.split(ATT_MARK).next().unwrap_or("");
    if let Some((what, say)) = shown::seeks(whole) {
        doing::tell(app, t.reply, what, say);
    }
    let pick = Pick { app, reply: t.reply, said: &t.text, answer: &ans.clone() };
    let (mut ans, mut extra) = shown::dress(s, &Web::default(), &app.of::<Seen>(), &|g| pick.choose(g), said, whole, ans);
    if let Some(wish) = marks::shows(whole).iter().find_map(|l| draw::read(l)) {
        ans = draw::run(app, t, &wish, ans, &mut extra);
    }
    // 일로 넘긴 말의 링크는 그 일의 재료다. 담아 두라고도 했을 때만 메모에 남긴다
    if let Some(card) = (!handing || memo::wants_keep(said)).then(|| memo::learn(app, said, &ans, whole, Some(t.reply))).flatten() {
        if ans.is_empty() && !handing {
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

/// 가벼운 모델에게는 답하기 전에 챙길 것을 더 일러 준다. 가운데 모델은 스스로 넉넉히 찾아서, 더 찾으라고 하면 답만 늦어진다.
pub fn aid(ai: &E, model: &str) -> String {
    let light = prompts::read("talk_light.md");
    match Ai::of(ai).help(model) {
        0 => String::new(),
        1 => light.split(MORE).next().unwrap_or("").into(),
        _ => light,
    }
}

/// 누구에게나 같은 주문서. 미리 켜 두는 자리와 켜는 모양이 같아야 해서 한곳에서 만든다.
fn blank(app: &A, seat: &Seat, text: &str) -> Req {
    Req {
        system: (prompts::read("talk.md") + &draw::aid(app) + &aid(&seat.ai, &seat.model)).replace("{status}", session::STATUS_AT),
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
    note.push_str(&status::threads_asked(s, t.text.split(ATT_MARK).next().unwrap_or(""), t.here["thread"].as_i64()).unwrap_or_default());
    if (resume.is_none() || ses.last.is_some()) && t.here["thread"].is_null() {
        note.push_str(&session::recent(s, t.me, ses.last.filter(|_| resume.is_some())));
    }
    let before = Desk::load(s, &session::key(&t.here)).last();
    note.push_str(&before.and_then(|id| shown::beneath(s, id)).unwrap_or_default());
    let thrown = drop::look(&t.text);
    let guide = match &thrown {
        Some(d) => Some(d.guide(|url| ahead(app, seat, url))),
        None => {
            let (web, said) = (Web::default(), t.text.split(ATT_MARK).next().unwrap_or(""));
            Some(reading::beside(&web, said) + &film::asked(&web, said)).filter(|b| !b.is_empty())
        }
    };
    let link = seat.link.as_deref();
    let means = t.means.as_ref().map(|m| MEANS.replace("{}", m));
    let asked = answered::guide(s, t);
    let unable = route::unable(&seat.ai, &seat.model, &t.text).map(|what| UNABLE.replace("{}", &what));
    let now = [
        t.forced.then_some(FORCED),
        t.look.then_some(LOOK_AGAIN),
        t.text.contains(ATT_MARK).then_some(FILES),
        guide.as_deref(),
        unable.as_deref(),
        link.map(|l| l.note(seat.ai.name())),
        means.as_deref(),
        asked.as_deref(),
    ];
    let now: Vec<&str> = now.into_iter().flatten().collect();
    if !now.is_empty() {
        note.push_str(&format!("[이번 말에 덧붙는 지시]\n{}\n\n", now.join("\n\n")));
    }
    let c = conf::get();
    let all = blank(app, seat, &format!("{note}[받은 말]\n{}", t.text));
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
