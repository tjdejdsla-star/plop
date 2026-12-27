//! 다 한 뒤: 여쭐 것을 카드 한 장에 모은다. 여쭐 것이 없으면 카드도 없다.
use super::read::dot;
use super::words::{self, Line, LOGIN};
use super::{alone, apply, defer, go_key, going, ok_key, Rec, Seat, KIND};
use crate::prelude::*;
use crate::site::{self, git::git, rec};
use crate::store::NewAsk;
use crate::threads::text::rx;
use crate::turn::card::HOLD;
use crate::work::{finish, trial};
use std::collections::BTreeMap;

const FILES: usize = 60;
const TIP: &str = "여기 적힌 것은 아직 하지 않았어요.";

// AI 가 결과 끝에 적는 줄(work.md)
rx!(LOGIN_LINE, r"(?m)^\s*로그인\s*:\s*([^|\n]+)");

/// 떠 있는 마지막 카드.
pub(super) fn pending(s: &Store, root: i64) -> Option<Row> {
    s.ask(Rec::load(s, root).card).filter(|a| a.s("status") == "pending" && a.s("kind") == KIND)
}

/// 일이 끝났을 때 부른다. 여쭐 것이 있으면 카드 한 장을 낸다. 이미 떠 있으면 그대로 둔다.
pub fn settle(app: &A, root: i64) {
    let (s, _one) = (&app.store, alone());
    let Some(j) = s.job(root).filter(|j| j.s("status") == "done") else { return };
    if pending(s, root).is_some() {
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
    rec.sites = seats(app, root, &rec.was);
    (rec.was, rec.back, rec.sent) = Default::default();
    rec.withdrawn.clear();
    rec.dim.clear();
    let lines = words::lines(&rec);
    if lines.is_empty() {
        Rec::default().save(s, root);
        return;
    }
    rec.card = ask(s, &j, &rec, &lines);
    rec.save(s, root);
    s.note_quiet(root, "다 하고 마지막 확인을 여쭤봤어요.");
}

pub(super) fn ask(s: &Store, j: &Row, rec: &Rec, lines: &[Line]) -> i64 {
    let chose: Vec<String> = rec.chose.iter().map(|c| format!("{} '{}' 쪽으로 정했어요.", c.q, c.pick)).collect();
    let mut hand = rec.own.clone();
    for site in LOGIN_LINE.captures_iter(j.s("result_text")).map(|m| head(m[1].trim(), 160) + LOGIN) {
        if !hand.contains(&site) {
            hand.push(site);
        }
    }
    let c = words::card(rec, lines, &chose, &hand);
    let from = head(if j.b("title") { j.s("title") } else { "맡긴 일" }, 40);
    let id = s.add_ask(NewAsk {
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
            "say": c.say, "line": c.line, "whole": c.full, "last": lines, "chose": chose, "self": hand,
            "out": rec.ship.is_some() || rec.items.iter().any(|x| x.out),
            "yes_label": c.yes, "no_label": c.no, "only": c.only, "fold": c.label, "stay": true,
        }),
        ..NewAsk::default()
    });
    // 알림에는 메일 글이나 명령을 싣지 않는다
    if let Some(a) = s.ask(id) {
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

/// 원본에 넣기를 기다리는 자리들. was 는 그만둔 고침 앞의 가지 끝.
fn seats(app: &A, root: i64, was: &BTreeMap<String, String>) -> Vec<Seat> {
    rehold(app, root);
    let waits = rec::load(root).sites.into_iter().filter(|s| s.state == rec::State::Held && s.code.as_deref() == Some(site::LAST.0));
    waits
        .map(|s| {
            let base = s.base_branch.clone().unwrap_or_else(|| if s.base.is_empty() { "HEAD".into() } else { s.base.clone() });
            let mut files = git(&s.origin).names(&["diff", "--name-only", "-z", &format!("{base}...{}", s.branch)]);
            let (n, tip) = (files.len(), tip(&s));
            files.truncate(FILES);
            let missed = trial::missed(&app.store, root).map(|m| format!("검토에서 안 된 것: {m}"));
            let mixed = was.get(&s.branch).is_some_and(|t| *t != tip).then(|| "그만두신 고침이 섞여 있어요".to_string());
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
    if truthy(&m["only"]) {
        acts.push(json!({"id": "only", "label": "원본에만 넣기", "place": "more", "call": call(json!({"allow": true, "seen": true, "only": true}))}));
    }
    acts.push(json!({"id": "drop", "label": m["no_label"], "place": "more", "call": call(json!({"allow": false}))}));
    let open = m["whole"] != true; // 한 줄에 다 적지 못했으면 처음부터 펼친다
    let label = if truthy(&m["fold"]) { st(&m["fold"]) } else { "명령" };
    let mut line = m["line"].clone();
    // 다 적었고 이미 펼쳐 보이면 열어 보라는 말은 군말이다
    if let Some(l) = m["line"].as_str().filter(|l| open && !l.contains('…')) {
        let see = format!("{label} {}", words::SEE);
        line = json!(l.lines().filter(|r| *r != see).collect::<Vec<_>>().join("\n"));
    }
    let line = if truthy(&line) { line } else { Value::Null };
    let mut items = if m["last"].is_array() { m["last"].clone() } else { json!([]) };
    // 하나뿐이면 펼친 자리에는 명령만 둔다. 위에 적은 말을 되풀이하지 않는다
    if let Some([one]) = items.as_array_mut().map(Vec::as_mut_slice) {
        if st(&one["line"]).lines().all(|r| st(&line).lines().any(|l| l == r)) {
            one["line"] = json!("");
        }
    }
    let list = |k: &str| if m[k].is_array() { m[k].clone() } else { json!([]) };
    let mut out = json!({
        "kind": "ask", "form": "last", "text": a.s("title"), "note": line, "line": line, "detail": a.s("what"),
        "detail_label": label,
        "step": KIND, "items": items, "chose": list("chose"), "self": [], "ref": format!("ask:{id}"), "job": a.v("job_id"), "acts": acts,
        "write": {"path": format!("/ask/{id}"), "body": {}, "key": "text", "hint": "고칠 곳 말하기"},
    });
    if open {
        out["open"] = json!(true);
    }
    if m["last"].as_array().into_iter().flatten().any(|r| r["grave"] == true) {
        out["grave"] = json!(true);
    }
    out
}
