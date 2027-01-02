//! 다 한 뒤: 여쭐 것을 카드 한 장에 모은다. 여쭐 것이 없으면 카드도 없다.
use super::read::dot;
use super::words::{self, Line, LOGIN};
use super::{alone, apply, defer, go_key, going, ok_key, Rec, Seat, Sent, KIND};
use crate::agents::left;
use crate::prelude::*;
use crate::result::lines;
use crate::ship::review::{self, Destination};
use crate::site::{self, git::git, rec};
use crate::store::NewAsk;
use crate::turn::card::HOLD;
use crate::work::{finish, trial};
use std::collections::BTreeMap;

const FILES: usize = 60;
const TIP: &str = "아직 실행하지 않은 작업이에요.";

/// 떠 있는 마지막 카드.
pub(super) fn pending(s: &Store, root: i64) -> Option<Row> {
    s.ask(Rec::load(s, root).card).filter(|a| a.s("status") == "pending" && a.s("kind") == KIND)
}

/// 별도 작업에서 같은 가지를 원본에 이미 넣었다면 오래된 단일 확인만 만료한다.
/// 사용자의 답을 만들지 않고 파일도 건드리지 않는다. 함께 물은 동작이 있으면 그대로 둔다.
pub(crate) fn already_in(app: &A, root: i64) -> bool {
    let store = &app.store;
    let kept = Rec::load(store, root);
    let [seat] = kept.sites.as_slice() else { return false };
    if kept.card <= 0
        || seat.job != root
        || seat.n == 0
        || seat.tip.is_empty()
        || seat.base.is_empty()
        || !seat.needs.is_empty()
        || !kept.items.is_empty()
        || !kept.holds.is_empty()
        || !kept.own.is_empty()
        || !kept.chose.is_empty()
        || !kept.books.is_empty()
        || kept.ship.is_some()
        || kept.back.is_some()
        || !kept.dim.is_empty()
        || kept.told
    {
        return false;
    }
    let Some(a) = pending(store, root) else { return false };
    let more = a.json("more");
    if a.i("id") != kept.card
        || a.i("job_id") != root
        || ["out", "self", "chose"].iter().any(|k| truthy(&more[*k]))
        || !matches!(more["last"].as_array().map(Vec::as_slice), Some([line]) if line["id"] == seat.id())
    {
        return false;
    }
    // 저장소를 대조하는 동안 다른 카드의 답을 막지 않는다. 참조 이름과 기록한 끝을 모두 확인한다.
    let repo = git(&seat.origin).at_home();
    let target = format!("refs/heads/{}", seat.base);
    let branch = format!("refs/heads/{}", seat.branch);
    if repo.word(&["rev-parse", "--verify", "--quiet", &branch]).as_ref() != Some(&seat.tip) || !repo.ok(&["merge-base", "--is-ancestor", &seat.tip, &target]) {
        return false;
    }
    let _one = alone();
    if store.job(root).is_none_or(|j| j.s("status") != "done")
        || pending(store, root).is_none_or(|a| a.i("id") != kept.card)
        || json!(Rec::load(store, root)) != json!(kept)
        || going(store, root).is_some()
        || !super::leaves(store, root).is_empty()
    {
        return false;
    }
    let mut done = false;
    site::each(app, root, |s| {
        if s.state != rec::State::Held
            || s.code.as_deref() != Some(site::LAST.0)
            || s.on_hub()
            || s.origin != seat.origin
            || s.branch != seat.branch
            || s.dir != seat.dir
            || s.name != seat.name
            || s.base_branch.as_ref() != Some(&seat.base)
            || s.joining.is_some()
            || s.took.is_some()
            || !s.standing()
            || !s.stuck.is_empty()
        {
            return;
        }
        let work = git(&s.dir).at_home();
        if work.word(&["symbolic-ref", "--quiet", "HEAD"]).as_ref() != Some(&branch)
            || work.word(&["rev-parse", "HEAD"]).as_ref() != Some(&seat.tip)
            || work.text(&["--no-optional-locks", "status", "--porcelain", "--untracked-files=normal"]).as_deref() != Some("")
            || !repo.ok(&["merge-base", "--is-ancestor", &seat.tip, &target])
        {
            return;
        }
        s.settled(rec::State::Merged);
        s.merged_at = Some(now());
        s.merged_elsewhere = true;
        done = true;
    });
    if !done || !rec::load(root).sites.iter().any(|s| s.origin == seat.origin && s.branch == seat.branch && s.merged_elsewhere) {
        return false;
    }
    if !store.close_last(kept.card, "expired", "같은 수정이 이미 원본에 들어가 있어요.") {
        return false;
    }
    Rec { seq: kept.seq, booked: kept.booked, ..Rec::default() }.save(store, root);
    true
}

/// 일이 끝났을 때 부른다. 여쭐 것이 있으면 카드 한 장을 낸다. 이미 떠 있으면 그대로 둔다.
pub fn settle(app: &A, root: i64) {
    let (s, _one) = (&app.store, alone());
    let Some(j) = s.job(root).filter(|j| j.s("status") == "done") else { return };
    // 맡긴 하위 일이 돌아오면 이어서 한다. 그것까지 다 한 뒤에 한 번만 여쭌다
    if pending(s, root).is_some() || left::waits(s, root) {
        return;
    }
    let go = going(s, root);
    s.del(&go_key(root));
    s.del(&ok_key(root)); // 허락받은 차례가 끝났다. 쓰지 않은 허락도 거둔다
    if let Some(go) = go {
        apply::finish(app, root, go); // 자리에서 먼저 할 동작이 끝났다: 이어서 원본에 넣는다
        return;
    }
    let mut rec = Rec::load(s, root);
    defer::drop_spare(s, &mut rec, &j);
    // 보류했다가 되살린 목록에도 다른 차례에서 이미 허락을 쓴 설치가 있을 수 있다.
    if !rec.items.is_empty() {
        let used = Sent::used(s, root);
        if !used.installs.is_empty() || !used.fp.is_empty() {
            rec.items.retain(|x| !used.seen(&x.fp, x.install().as_ref()));
        }
    }
    // 등록·로그인 등 미충족 조건은 사용자가 같은 허락을 반복해도 달라지지 않는다.
    let latest = (!rec.items.is_empty() || rec.ship.is_some()).then(|| crate::ship::tail(j.s("result_text"))).unwrap_or_default();
    rec.items.retain(|x| {
        let Some(d) = defer::destination(x) else { return true };
        !crate::ship::prerequisite::unmet(&latest, d.label())
    });
    if rec.ship.as_ref().is_some_and(|x| crate::ship::prerequisite::unmet(&latest, &x.what)) {
        rec.ship = None;
    }
    rec.sites = seats(app, root, &rec.was);
    (rec.was, rec.back, rec.sent) = Default::default();
    rec.withdrawn.clear();
    rec.dim.clear();
    let lines = words::lines(&rec);
    if lines.is_empty() {
        Rec { booked: rec.booked, ..Rec::default() }.save(s, root);
        return;
    }
    if ask(s, &j, &rec, &lines) > 0 {
        s.note_quiet(root, "작업을 마치고 마지막 확인을 요청했어요.");
    }
}

/// 시안을 고르는 동안 미뤄도 되는 것은 같은 일의 원본 반영만 묻는 카드뿐이다.
pub(crate) fn merge_only(a: &Row) -> bool {
    if a.s("kind") != KIND || a.b("blocking") {
        return false;
    }
    let more = a.json("more");
    let prefix = format!("m:{}:", a.i("job_id"));
    !["out", "self", "chose", "release"].iter().any(|k| truthy(&more[*k]))
        && more["last"].as_array().is_some_and(|v| !v.is_empty() && v.iter().all(|x| st(&x["id"]).starts_with(&prefix)))
}

/// 전체 질문 목록과 알림에서도 대화와 같은 순서를 지킨다. 대기 기록은 남긴다.
pub(crate) fn waiting_for_pick(s: &Store, a: &Row) -> bool {
    if !merge_only(a) {
        return false;
    }
    let job = a.i("job_id");
    let drafts = s.get(&format!("drafts:{job}"));
    drafts["state"] == "open"
        && crate::threads::of(s, "job", job).is_some()
        && s.job(job).is_some_and(|j| !crate::turn::close::Closed::read(s).has(&format!("job:{job}"), j.f("finished")))
        && !crate::drafts::picks(job, &drafts).is_empty()
}

fn app_review(s: &Store, j: &Row, rec: &Rec, single: bool, c: &mut words::Card) -> (Value, String) {
    let mut targets = rec.items.iter().filter_map(|x| defer::destination(x).map(|d| (x.id.clone(), d))).collect::<Vec<_>>();
    if let Some(d) = rec.ship.as_ref().and_then(|v| Destination::named(&v.what).or_else(|| Destination::named(&v.how))) {
        targets.push(("ship".into(), d));
    }
    let (mut review, mut lead) = (Value::Null, String::new());
    if let Some((_, dest)) = targets.first() {
        review = review::preview(s, j);
        let single = single && *dest != Destination::Multiple;
        // 전송 명령이 정해지지 않으면 뒤에 올 임의의 명령까지 허락하지 않는다.
        let vague = targets.iter().any(|(id, _)| id == "ship");
        let unknown = targets.iter().any(|(_, dest)| *dest == Destination::Unverified);
        if vague || unknown {
            review["ready"] = json!(false);
        }
        let details = if unknown {
            "앱을 파일로 저장할지 애플에 보낼지 확인할 수 없어요. 내보내기 설정을 확인해 달라고 해 주세요."
        } else if vague {
            review::NO_COMMAND
        } else if review["ready"] == true {
            st(&review["line"])
        } else {
            review::MISSING
        };
        if single {
            c.ask = if review["ready"] == true { dest.question() } else { "올리기 전에 확인할 내용이 남았어요".into() };
            c.yes = "올리기".into();
            c.no = "그만두기";
            c.line = details.to_string();
            c.full = true;
        } else {
            let dests = targets.iter().map(|(_, d)| d.label()).collect::<Vec<_>>().join(" · ");
            lead = format!("{details}\n{dests}");
            c.line = format!("{lead}\n{}", c.line);
            c.full = false;
        }
        review["ids"] = json!(targets.iter().map(|(id, _)| id).collect::<Vec<_>>());
    } else if let [x] = rec.items.as_slice() {
        if let Some(to) = crate::permissions::installation(&x.tool, &x.input).filter(|_| single) {
            c.ask = if to == "아이폰에 설치하기" { "아이폰에 앱을 설치할까요?" } else { "앱을 설치할까요?" }.into();
            c.yes = "설치하기".into();
            let preview = review::preview(s, j);
            if preview["ready"] == true {
                c.line = format!("{}\n{}", st(&preview["line"]), c.line);
                review = preview;
                review["ids"] = json!([x.id]);
            }
        }
    }
    (review, lead)
}

pub(super) fn ask(s: &Store, j: &Row, rec: &Rec, lines: &[Line]) -> i64 {
    let chose: Vec<String> = rec.chose.iter().map(|c| format!("{} '{} 골랐어요.", c.q, tie(&c.pick, "'을", "'를"))).collect();
    let mut hand = rec.own.clone();
    for line in lines::all(j.s("result_text"), "로그인") {
        if let Some(site) = super::site(&line).filter(|site| !hand.iter().any(|h| h.contains(site))) {
            hand.push(site + LOGIN);
        }
    }
    let mut c = words::card(rec, lines, &chose, &hand);
    let (review, lead) = app_review(s, j, rec, lines.len() == 1 && hand.is_empty(), &mut c);
    let from = head(if j.b("title") { j.s("title") } else { "맡긴 일" }, 40);
    let approval = if rec.sites.is_empty() { Value::Null } else { site::preview::saved(s, j.i("id")) };
    let card = NewAsk {
        kind: KIND.into(),
        title: c.ask,
        what: c.detail,
        from: from.clone(),
        job: Some(j.i("id")),
        blocking: false,
        timeout: None,
        quiet: true,
        why: Some(TIP.into()),
        more: json!({
            "approval":approval["stamp"], "impact":approval["impact"],
            "say": c.say, "line": c.line, "lead": lead, "whole": c.full, "last": lines, "chose": chose, "self": hand,
            "out": rec.ship.is_some() || rec.items.iter().any(|x| x.out),
            "yes_label": c.yes, "no_label": c.no, "only": c.only, "fold": c.label, "stay": true,
            "parts": if review.is_null() { c.parts } else { vec![] }, "release": review,
        }),
        ..NewAsk::default()
    };
    // 카드가 먼저 보이면 그사이 고른 작업 위치를 뒤에 저장할 묶음이 덮을 수 있다.
    // 둘 중 하나라도 저장하지 못하면 허락 단추도, 알림도 남기지 않는다.
    let id = {
        let root = j.i("id");
        let conn = s.lock();
        let Ok(tx) = conn.unchecked_transaction() else { return 0 };
        let id = s.add_ask(card);
        if id <= 0 {
            return 0;
        }
        let mut linked = rec.clone();
        linked.card = id;
        linked.save(s, root);
        if s.get(&super::key(root))["card"] != id || tx.commit().is_err() {
            return 0;
        }
        id
    };
    // 알림에는 메일 글이나 명령을 싣지 않는다
    if let Some(a) = s.ask(id) {
        if waiting_for_pick(s, &a) {
            return id;
        }
        s.notify("ask", a.s("title"), &format!("'{from}' 일에서 · {}", st(&a.json("more")["say"])), s.ask_extra(&a));
    }
    id
}

/// 이어 고치던 것을 그만둔 자리는 열린 채로 남는다. 고치던 것까지 담아 다시 넣기를 기다리게 한다.
fn rehold(app: &A, root: i64) {
    site::each(app, root, |s| {
        if s.state == rec::State::Open && s.code.as_deref() == Some(site::LAST.0) && s.standing() {
            let _ = site::commit(s, root, "그만둔 고침");
            s.hold(site::LAST.0, site::LAST.1, vec![]);
        }
    });
}

/// 단계가 끝날 때: 자리에서 고친 것을 그 일의 가지에 저장한다. 완주는 제 판을 스스로 담아 두고 거기서 이어 한다.
pub fn save_point(app: &A, j: &Row, title: &str) {
    if finish::on(j) || !super::on(&app.store, j) {
        return;
    }
    let id = j.i("id");
    site::each(app, id, |s| {
        let g = git(&s.dir);
        let busy = |file: &str| g.word(&["rev-parse", "--git-path", file]).is_some_and(|p| s.dir.join(p).exists());
        // 합치는 중이거나 AI 가 git 을 쓰는 중이면 다음 단계에서
        if s.state == rec::State::Open && s.standing() && !["MERGE_HEAD", "index.lock"].iter().any(|f| busy(f)) {
            let _ = site::commit(s, id, &format!("중간 저장: {}", head(title, 60)));
        }
    });
}

fn tip(s: &rec::Site) -> String {
    git(&s.origin).word(&["rev-parse", "--verify", "--quiet", &format!("refs/heads/{}", s.branch)]).unwrap_or_default()
}

/// 원본에 합치기를 기다리는 자리들. was 는 그만둔 고침 앞의 가지 끝.
fn seats(app: &A, root: i64, was: &BTreeMap<String, String>) -> Vec<Seat> {
    rehold(app, root);
    let waits = rec::load(root).sites.into_iter().filter(|s| s.state == rec::State::Held && s.code.as_deref() == Some(site::LAST.0));
    waits
        .map(|s| {
            let base = s.base_branch.clone().unwrap_or_else(|| if s.base.is_empty() { "HEAD".into() } else { s.base.clone() });
            let mut files = git(&s.origin).names(&["diff", "--name-only", "-z", &format!("{base}...{}", s.branch)]);
            let (n, tip) = (files.len(), tip(&s));
            files.truncate(FILES);
            let missed = trial::missed(&app.store, root)
                .map(|m| format!("검토를 통과하지 못했어요: {m}"))
                .or_else(|| trial::blocker(&app.store, root).map(|(_, line)| line));
            let mixed = was.get(&s.branch).is_some_and(|t| *t != tip).then(|| "중단한 작업의 변경 내용도 포함돼 있어요".to_string());
            let bad = missed.into_iter().chain(mixed).map(|b| dot(&b)).collect::<Vec<_>>().join(" ");
            Seat {
                job: root,
                name: s.name,
                origin: s.origin,
                dir: s.dir,
                branch: s.branch,
                base: s.base_branch.unwrap_or_default(),
                tip,
                files,
                n,
                bad,
                needs: vec![],
            }
        })
        .collect()
}

impl Seat {
    pub(super) fn id(&self) -> String {
        format!("m:{}:{}", self.job, self.name)
    }

    /// 카드에 보인 뒤에 달라졌나.
    pub(super) fn changed(&self) -> bool {
        let now = tip(&rec::Site { origin: self.origin.clone(), branch: self.branch.clone(), ..Default::default() });
        now != self.tip || self.dir.is_dir() && git(&self.dir).text(&["status", "--porcelain"]).is_some_and(|t| !t.trim().is_empty())
    }
}

/// 카드 맨 위에 둘 글. 여럿이 펼쳐져 있으면 아래 목록이 저마다 말하니 되풀이하지 않는다. 직접 할 것은 따로 그린다.
fn top(m: &Value, label: &str, open: bool, many: bool) -> Value {
    let (lead, line) = (m["lead"].as_str(), st(&m["line"])); // lead 는 이 칸이 생기기 전에 낸 카드에는 없다
    let own: Vec<String> = m["self"].as_array().into_iter().flatten().filter(|_| lead.is_some()).map(|v| st(v).to_string()).collect();
    let hand = words::yours(&own);
    // 이미 펼쳐 보이면 열어 보라는 말은 군말이다
    let see = (open && !line.contains('…')).then(|| format!("{label} {}", words::SEE));
    let text = match lead.filter(|_| many) {
        Some(lead) => lead.trim().to_string(),
        None => line.lines().filter(|r| see.as_deref() != Some(*r) && !hand.iter().any(|h| h == r)).collect::<Vec<_>>().join("\n"),
    };
    if text.is_empty() {
        Value::Null
    } else {
        json!(text)
    }
}

/// 내 차례 카드(turn/card 와 같은 꼴에 items·chose 를 더함).
pub fn need_of(a: &Row) -> Value {
    let (id, m) = (a.i("id"), a.json("more"));
    let call = |body: Value| json!({"path": format!("/ask/{id}"), "body": body});
    let mut yes = json!({"allow": true, "seen": true});
    if m["out"] == true {
        yes["after"] = json!(HOLD as i64);
    }
    let mut acts = vec![
        json!({"id": "apply", "label": m["yes_label"], "call": call(yes)}),
        json!({"id": "fix", "label": "고칠 곳 말하기", "write": true, "call": call(json!({"text": ""}))}),
    ];
    if m["release"].is_object() && m["release"]["ready"] != true {
        acts.retain(|a| a["id"] != "apply");
    }
    if truthy(&m["only"]) {
        acts.push(json!({"id": "only", "label": "합치기만 하기", "place": "more", "call": call(json!({"allow": true, "seen": true, "only": true}))}));
    }
    acts.push(json!({"id": "drop", "label": m["no_label"], "place": "more", "call": call(json!({"allow": false}))}));
    let label = if truthy(&m["fold"]) { st(&m["fold"]) } else { "명령" };
    let mut items = if m["last"].is_array() { m["last"].clone() } else { json!([]) };
    let many = items.as_array().is_some_and(|l| l.len() > 1);
    // 여럿이면 저마다 나눠 보인다. 하나뿐이면 조각이 다 말하지 못한 것만 펼친다
    let told = truthy(&m["parts"]) && truthy(&items[0]["label"]) && items[0]["open"] != true && !st(&m["line"]).contains('…');
    let open = many || m["whole"] != true && !told;
    let line = top(&m, label, open, many);
    // 하나뿐이면 펼친 자리에는 명령만 둔다. 위에 적은 말을 되풀이하지 않는다
    if let Some([one]) = items.as_array_mut().map(Vec::as_mut_slice) {
        if st(&one["line"]).lines().all(|r| st(&line).lines().any(|l| l == r)) {
            one["line"] = json!("");
        }
    }
    let list = |k: &str| if m[k].is_array() { m[k].clone() } else { json!([]) };
    let hand = if m["lead"].is_string() { list("self") } else { json!([]) };
    let mut out = json!({
        "kind": "ask", "form": "last", "text": a.s("title"), "note": line, "line": line, "detail": a.s("what"),
        "detail_label": label,"impact":m["impact"],
        "step": KIND, "items": items, "chose": list("chose"), "self": hand, "ref": format!("ask:{id}"), "job": a.v("job_id"), "acts": acts,
        "write": {"path": format!("/ask/{id}"), "body": {}, "key": "text", "hint": "고칠 곳 말하기"},
    });
    if truthy(&m["parts"]) {
        out["parts"] = m["parts"].clone();
    }
    if m["release"].is_object() {
        out["release_review"] = json!(true);
        out["show"] = m["release"]["show"].clone();
    }
    if open {
        out["open"] = json!(true);
    }
    if m["last"].as_array().into_iter().flatten().any(|r| r["grave"] == true) {
        out["grave"] = json!(true);
    }
    out
}
