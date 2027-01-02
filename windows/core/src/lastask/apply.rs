//! 마지막 카드에서 고른 대로 한다: 원본에 넣고, 올리기와 허락한 동작을 같은 대화에 이어서 시킨다.
use super::print::Act;
use super::words::{self, Line};
use super::{alone, answer::No, clear, defer, go_key, settle, Book, Go, Hold, Item, Rec, Seat, MARK};
use crate::permissions::{levels, real};
use crate::prelude::*;
use crate::site;
use crate::{schedule, ship, threads, work};
use std::path::Path;

const LONG: usize = 8000;
const RUNNING: &str = "이 일을 지금 하고 있어요. 끝난 뒤에 다시 눌러 주세요.";

/// 어떻게 눌렀나.
#[derive(Default)]
pub(super) struct Press {
    pub skip: Vec<String>,
    /// 목록을 그리지 않는 화면에서 왔다(skip 칸이 없다)
    pub old: bool,
    /// '합치기만 하기'. 뺄 것은 카드를 낼 때 정해 둔 것이라 함께 온 skip 은 보지 않는다
    pub only: bool,
}

/// 다시 시킬 때 AI 에게 보일 그대로의 명령.
fn command(x: &Item) -> String {
    match Act::new(&x.tool, &x.input, &x.cwd).line() {
        _ if !x.redo.is_empty() => x.redo.clone(),
        Some((_, cmd)) => cmd.into(),
        None => x.input.to_string(),
    }
}

/// 넣고 나면 치워질 자리에서 하는 동작인가.
fn stands(x: &Item, sites: &[Seat]) -> bool {
    let (words, dirs) = (format!("{}\n{}", command(x), x.cwd), Act::new(&x.tool, &x.input, &x.cwd).dirs());
    sites.iter().filter(|s| !s.dir.as_os_str().is_empty()).any(|s| {
        let dir = s.dir.to_string_lossy();
        let own = real(&dir);
        words.contains(&*dir) || dirs.iter().any(|d| d.starts_with(Path::new(&own)))
    })
}

/// 카드의 줄 가운데 뺄 것과, 그 가운데 다음 카드로 미룰 것.
fn leave(rec: &Rec, more: &Value, ids: &[String], p: Press) -> Result<(Vec<String>, Vec<String>), No> {
    let no = |why: &str| Err(No::Stay(why.into()));
    if p.only {
        let only: Vec<String> = more["only"].as_array().into_iter().flatten().map(|v| st(v).to_string()).collect();
        return if only.is_empty() { no("합칠 변경 내용이 없어요. 카드를 다시 열어 주세요.") } else { Ok((only, vec![])) };
    }
    if p.old && more["whole"] != true {
        // 한 줄에 동작이 다 적히지 않았으면 원본에 합치기만 하고 나머지는 새 카드로 다시 여쭌다
        let later: Vec<String> = ids.iter().filter(|id| !id.starts_with("m:")).cloned().collect();
        if later.len() == ids.len() || rec.items.iter().any(|x| stands(x, &rec.sites)) {
            return no("이 화면에서는 내용을 다 볼 수 없어요. 웹의 plop 에서 카드를 펼쳐 보고 눌러 주세요.");
        }
        return Ok((later.clone(), later));
    }
    if p.skip.iter().any(|id| !ids.contains(id)) {
        return no("카드에 없는 항목이에요. 카드를 다시 열어 주세요.");
    }
    Ok((p.skip, vec![]))
}

/// 카드에서 고른 것.
struct Chosen {
    rec: Rec,
    lines: Vec<Line>,
    skip: Vec<String>,
    later: Vec<String>,
    yes: String,
    changed: bool,
}

/// 이대로 적용할 수 있나. 몇 초 뒤에 하는 허락은 기다리기 앞에 이것부터 본다.
fn chosen(app: &A, a: &Row, p: Press) -> Result<Chosen, No> {
    let (s, id, root) = (&app.store, a.i("id"), a.i("job_id"));
    let rec = Rec::load(s, root);
    if s.ask(id).is_none_or(|a| a.s("status") != "pending") || rec.card != id {
        return Err(No::Closed("이미 답한 확인이에요.".into()));
    }
    if s.job(root).is_none_or(|j| j.s("status") != "done") {
        return Err(No::Stay(RUNNING.into()));
    }
    let (more, lines) = (a.json("more"), words::lines(&rec));
    if json!(lines) != more["last"] {
        // 카드가 뜬 뒤에 적힌 것은 본 적이 없다: 새 카드로 다시 여쭌다
        s.close_last(id, "expired", "내용이 바뀌어서 카드를 새로 보냈어요");
        settle(app, root);
        return Err(No::Closed("그사이 내용이 바뀌어서 카드를 새로 보냈어요. 다시 확인해 주세요.".into()));
    }
    let ids: Vec<String> = lines.iter().map(|l| l.id.clone()).collect();
    let (mut skip, later) = leave(&rec, &more, &ids, p)?;
    skip.extend(lines.iter().filter(|l| l.needs.iter().any(|n| skip.contains(n))).map(|l| l.id.clone()).collect::<Vec<_>>());
    if ids.iter().all(|id| skip.contains(id)) {
        return Err(No::Stay("적용할 항목을 하나 이상 남겨 주세요.".into()));
    }
    let selected = |x: &&Seat| !skip.contains(&x.id());
    let changed = rec.sites.iter().any(|x| selected(&x))
        && (!site::preview::matches(s, root, st(&more["approval"])) || rec.sites.iter().filter(selected).any(|x| x.changed()));
    let snapshot = &more["release"];
    if snapshot["ids"].as_array().into_iter().flatten().any(|x| !skip.iter().any(|id| id == x)) {
        let Some(j) = s.job(root) else { return Err(No::Stay(RUNNING.into())) };
        if let Err(why) = ship::review::check(s, &j, snapshot) {
            if why == ship::review::MISSING {
                return Err(No::Stay(why.into()));
            }
            s.close_last(id, "expired", why);
            settle(app, root);
            return Err(No::Closed(why.into()));
        }
    }
    Ok(Chosen { rec, lines, skip, later, changed, yes: st(&more["yes_label"]).into() })
}

pub(super) fn refuse(app: &A, a: &Row, p: Press) -> Option<No> {
    let _one = alone();
    chosen(app, a, p).err()
}

/// 적용하기. 화면에 보일 답을 준다.
pub(super) fn apply(app: &A, a: &Row, p: Press) -> Result<String, No> {
    let (s, _one, id, root) = (&app.store, alone(), a.i("id"), a.i("job_id"));
    let Chosen { rec, lines, skip, later, yes, changed } = chosen(app, a, p)?;
    if changed {
        if !s.close_last(id, "expired", "내용이 바뀌어서 카드를 새로 보냈어요") {
            return Err(No::Closed("이미 답한 확인이에요.".into()));
        }
        site::preview::refresh(app, root);
        // 원본과 같은 줄이 달라진 경우에는 작업 사본에서만 겹침을 풀고
        // 다시 확인한다. 원본 반영, 예약, 외부 동작에는 이번 허락을 쓰지 않는다.
        if rec.sites.len() == 1 && !site::overlapping(root).is_empty() && site::resolve_copy(app, root).is_ok() {
            return Ok("충돌을 해결하고 있어요".into());
        }
        settle(app, root);
        return Err(No::Closed("그사이 내용이 바뀌어서 카드를 새로 보냈어요. 다시 확인해 주세요.".into()));
    }
    let kept: Vec<&str> = lines.iter().map(|l| l.id.as_str()).filter(|id| !skip.iter().any(|s| s == id)).collect();
    let n = lines.len() - kept.len();
    if !s.close_last(id, "allowed", &if n > 0 { format!("{yes} · {n}개 제외") } else { yes.clone() }) {
        return Err(No::Closed("이미 답한 확인이에요.".into()));
    }
    let has = |id: &str| kept.contains(&id);
    let mut go = Go {
        aid: id,
        yes: yes.clone(),
        sites: rec.sites.iter().filter(|x| has(&x.id())).cloned().collect(),
        ship: rec.ship.clone().filter(|_| has("ship")),
        items: rec.items.iter().filter(|x| has(&x.id)).cloned().collect(),
        holds: rec.holds.iter().filter(|x| has(&x.id)).cloned().collect(),
        skipped: lines.iter().filter(|l| skip.contains(&l.id) && !later.contains(&l.id)).map(|l| l.text.clone()).collect(),
    };
    let out: Vec<&str> = rec.sites.iter().filter(|x| !has(&x.id())).map(|x| x.name.as_str()).collect();
    site::recode(app, root, site::LEFT_OUT, |s| out.contains(&s.name.as_str()));
    let books: Vec<Book> = rec.books.iter().filter(|b| has(&b.id)).cloned().collect();
    // 번호는 이어 간다. 뒤에 적힌 것과 겹치지 않게
    let next =
        if later.is_empty() { Rec { seq: rec.seq, booked: [rec.booked, rec.books].concat(), ..Rec::default() } } else { Rec { sites: vec![], card: 0, ..rec } };
    next.save(s, root);
    let made = make(app, root, &books);
    if !books.is_empty() && kept.len() == books.len() {
        s.changed();
        return Ok(made);
    }
    let (first, rest): (Vec<Item>, Vec<Item>) = std::mem::take(&mut go.items).into_iter().partition(|x| stands(x, &go.sites));
    go.items = rest;
    if !first.is_empty() {
        let text = told(&first, &[], &go.skipped);
        s.set(&go_key(root), json!(go));
        defer::grant(s, root, &first);
        follow(app, root, &text, &yes);
        return Ok("시작했어요".into());
    }
    let said = finish(app, root, go);
    if !later.is_empty() {
        settle(app, root);
    }
    Ok(said)
}

/// 허락한 예약을 만든다. AI 에게 다시 시키지 않는다. 화면에 보일 답을 준다.
fn make(app: &A, root: i64, books: &[Book]) -> String {
    let (s, mut said) = (&app.store, String::from("예약을 만들었어요"));
    let capped = levels::facts(s, s.job(root).as_ref()).capped;
    for b in books {
        match schedule::by_card(app, &b.text, &b.when, threads::of(s, "job", root), capped) {
            Ok(v) => s.note(root, st(&v["say"])),
            Err(e) => {
                said = format!("예약을 만들지 못했어요: {}", e.msg);
                s.note(root, &said);
            }
        }
    }
    said
}

fn left_out(skipped: &[String]) -> String {
    if skipped.is_empty() {
        String::new()
    } else {
        format!("사용자가 뺀 것(하지 않는다): {}", skipped.join(", "))
    }
}

/// 허락한 것을 시키는 말.
fn told(items: &[Item], holds: &[Hold], skipped: &[String]) -> String {
    let lead = format!("{MARK} 사용자가 마지막 카드에서 아래를 허락했다. 적힌 것만 한 번씩 하고, 다른 것은 바꾸지 않는다.");
    let item = |(n, x): (usize, &Item)| {
        let cmd = head(&command(x), LONG);
        format!("{}. {}. 글자 하나 바꾸지 말고 그대로 한 번 한다(이미 됐으면 하지 않는다). 도구: {}\n{cmd}", n + 1, x.title, x.tool)
    };
    let hold = |h: &Hold| format!("- 남겨 둔 단계 '{}' 는 '{}'(으)로 한다. {}", h.q, h.pick, h.does);
    let end = "끝나면 무엇이 됐는지 확인하고, 앞의 결과까지 합쳐 같은 형식(요약: / 파일:)으로 끝맺는다.".to_string();
    let rows = std::iter::once(lead).chain(items.iter().enumerate().map(item)).chain(holds.iter().map(hold)).chain([left_out(skipped), end]);
    rows.filter(|r| !r.is_empty()).collect::<Vec<_>>().join("\n")
}

fn follow(app: &A, root: i64, text: &str, label: &str) {
    if let Some(j) = app.store.job(root) {
        work::carry_on(app, &j, text, label);
    }
}

/// 못 넣었으니 올리기와 남은 동작은 다음 카드로 되돌려 놓는다.
fn again(s: &Store, root: i64, go: Go) {
    let mut rec = Rec::load(s, root);
    rec.items.extend(go.items);
    rec.holds.extend(go.holds);
    rec.ship = go.ship.or(rec.ship);
    rec.save(s, root);
}

/// 원본에 넣고, 올리기와 허락한 동작을 이어서 시킨다. 화면에 보일 답을 준다.
pub(super) fn finish(app: &A, root: i64, go: Go) -> String {
    let s = &app.store;
    let moved: Vec<&str> = go.sites.iter().filter(|x| x.changed()).map(|x| x.name.as_str()).collect();
    let outdated = !go.sites.is_empty() && s.ask(go.aid).is_some_and(|a| !site::preview::matches(s, root, st(&a.json("more")["approval"])));
    if !moved.is_empty() || outdated {
        let name = if moved.is_empty() { go.sites.iter().map(|x| x.name.as_str()).collect::<Vec<_>>().join(", ") } else { moved.join(", ") };
        s.note(root, &format!("{}: 카드를 낸 뒤에 내용이 바뀌어서 합치지 않았어요. 바뀐 내용으로 다시 확인할게요.", name));
        // 저장 안 한 바뀜까지 담아 다시 보여 준다
        site::preview::refresh(app, root);
        again(s, root, go);
        settle(app, root);
        return "내용이 바뀌어서 다시 확인할게요".into();
    }
    if !go.sites.is_empty() {
        let names: Vec<String> = go.sites.iter().map(|x| x.name.clone()).collect();
        let why = match s.job(root).map(|j| site::put(app, &j, Some(&names))) {
            Some(Ok(true)) => None,
            Some(Ok(false)) => Some("충돌을 해결하고 있어요".to_string()),
            Some(Err(e)) => Some(e.msg),
            None => return String::new(),
        };
        if let Some(why) = why {
            again(s, root, go);
            s.note(root, &format!("원본에 합치지 못했어요: {why}"));
            // 합칠 수 없는 자리는 site 가 까닭과 단추를 보여 준다. 남은 동작이 있으면 카드를 다시 낸다
            settle(app, root);
            return why;
        }
    }
    if go.ship.is_none() && go.items.is_empty() && go.holds.is_empty() {
        s.changed();
        return "적용했어요".into();
    }
    defer::grant(s, root, &go.items);
    let mut text = if go.items.is_empty() && go.holds.is_empty() { left_out(&go.skipped) } else { told(&go.items, &go.holds, &go.skipped) };
    if let Some(ship) = &go.ship {
        text = format!("{}\n\n{text}", ship::allow(s, root, &ship.what, &ship.how)).trim_end().into();
    }
    follow(app, root, &text, if go.yes.is_empty() { "진행하기" } else { &go.yes });
    "시작했어요".into()
}

/// 버리기. 원본은 그대로 두고 적어 둔 것을 모두 거둔다. 고친 가지는 남아 결과 카드에서 되살릴 수 있다.
pub(super) fn discard(app: &A, a: &Row) -> Result<String, No> {
    let (s, _one, root) = (&app.store, alone(), a.i("job_id"));
    if !s.close_last(a.i("id"), "denied", "버리기") {
        return Err(No::Closed("이미 답한 확인이에요.".into()));
    }
    if !Rec::load(s, root).sites.is_empty() {
        site::recode(app, root, "kept", |_| true);
        site::leave(app, root);
    }
    clear(s, root);
    s.note_quiet(root, "버렸어요. 원본은 그대로이고, 나머지 작업도 하지 않았어요.");
    s.changed();
    Ok("버렸어요. 원본은 그대로예요".into())
}
