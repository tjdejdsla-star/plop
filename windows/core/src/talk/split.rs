//! 대화 AI 가 답 끝에 적은 표시 줄대로 보낸다(server/worker.py _talk_split, talkreply.py).
//! 답은 대화에 남기고, 맡길 것은 일로, 사람이 할 것은 확인할 것으로, 때가 정해진 것은 예약으로.
use super::marks::{self, Cut};
use super::{about, hand, plan, route_line, tasks, Turn, ATT_MARK};
use crate::prelude::*;
use crate::{choice, own, rules, schedule, workfolders};

const ONLY_FILES: &str = "붙인 것을 보고 알아서 처리해 줘";
pub(super) const EMPTY: &str = "(빈 답)";
pub(super) const START: &str = "바로 시작할게요.";
pub(super) const GO_ON: &str = "앞 결과에 이어서 할게요.";

/// extra 는 답에 딸려 보일 것(shown::dress).
pub(super) fn run(app: &A, t: &Turn, ans: &str, cuts: Vec<Cut>, opened: bool, extra: Map<String, Value>) {
    let (body, files) = match t.text.split_once(ATT_MARK) {
        Some((b, f)) => (b, format!("{ATT_MARK}{f}")),
        None => (t.text.as_str(), String::new()),
    };
    let said = Some(rules::strip_tag(body.trim_end()).0.trim()).filter(|b| !b.is_empty()).unwrap_or(ONLY_FILES);
    let (mut pieces, mut told, mut notes) = (vec![], vec![], false);
    let cuts = whole(cuts, said);
    let alone = cuts.len() == 1;
    for c in cuts {
        // 여러 가지를 한 말이면 예약 한 줄을 받은 말 전체에서 다시 찾지 않는다
        let of_this = if alone || c.mark != marks::WHEN { said } else { "" };
        let slip = hand::Slip { line: &c.body, said: of_this, att: &files, src: &t.src, want: t.want.as_deref(), here: &t.here };
        match c.mark {
            marks::TASK => pieces.push(c.body),
            marks::FEEDBACK if own::on(&app.store) => pieces.push(format!("{}{}", own::TAG, c.body)),
            marks::FEEDBACK => {
                app.store.add_feedback(&c.body, &t.src);
                notes = true;
            }
            mark => match hand::give(app, mark, &slip) {
                Some(say) => {
                    // 한 예약의 때와 할 일을 두 줄로 나눠 바꿨으면 마지막 모습만 알린다
                    told.retain(|d: &String| changed(d).is_none() || changed(d) != changed(&say));
                    told.push(say);
                }
                None if mark == marks::WHEN => pieces.push(format!("정한 때에 하도록 예약하기: {}", c.body.replace('|', "·"))),
                None => pieces.push(c.body),
            },
        }
    }
    // "내일 알려 드릴게요."는 적은 것을 알리는 줄과 같은 말이다
    let mut ans = if !told.is_empty() && marks::is_ack(ans) { String::new() } else { ans.to_string() };
    if notes {
        ans = [ans.as_str(), hand::FEEDBACK].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join("\n\n");
    }
    let mut lines = vec![];
    for l in std::iter::once(ans).chain(told).filter(|l| !l.is_empty()) {
        if !lines.contains(&l) {
            lines.push(l);
        }
    }
    let ans = lines.join("\n");
    if pieces.is_empty() {
        return close(app, t, ans, &[], opened, extra);
    }
    let (parts, plans) = hand_over(app, t, &pieces, said);
    choice::said_in_thread(&app.store, &t.here, &parts);
    close(app, t, ans, &parts, opened, extra);
    for (entry, here) in plans {
        plan::queue(app, entry, here);
    }
}

/// "예약을 바꿨어요. 3번. …"의 번호.
fn changed(say: &str) -> Option<&str> {
    say.strip_prefix("예약을 바꿨어요. ")?.split_once("번.").map(|(n, _)| n)
}

/// 남이 쓴 글(웹, 링크, 첨부)을 읽은 차례에는 사용자가 때를 말했을 때만 예약한다. 그 글이 시킨 대로 사람 없이 도는 예약이 생기지 않게.
pub(super) fn only_asked(t: &Turn, read: bool, ans: String, mut cuts: Vec<Cut>) -> (String, Vec<Cut>) {
    let body = t.text.split(ATT_MARK).next().unwrap_or("");
    let read = read || t.text.contains(ATT_MARK) || body.contains("://");
    if !read || schedule::asks_time(body) || !cuts.iter().any(|c| c.mark == marks::WHEN) {
        return (ans, cuts);
    }
    cuts.retain(|c| c.mark != marks::WHEN);
    (if ans.is_empty() { "언제 할지 함께 적어 주면 예약할게요.".into() } else { ans }, cuts)
}

/// 맡길 줄들을 올린다: 이 자리의 끝난 일을 바꾸는 말은 그 일에 잇고, 나머지는 새 일로 → (조각들, 나눌 글과 그 자리).
/// 대상이 다른 일([따로])은 이 스레드에 묶지 않고 나누는 AI 가 자리를 고르게 둔다.
fn hand_over(app: &A, t: &Turn, pieces: &[String], said: &str) -> (Vec<Value>, Vec<(i64, Value)>) {
    let (mut near, mut far): (Vec<String>, Vec<String>) = (vec![], vec![]);
    let target = about::nearby(&app.store, &t.here);
    let (fixing, other) = target.as_ref().map_or((false, false), |j| (own::marked(j), !own::marked(j)));
    for p in pieces {
        // plop 을 고쳐 달라는 말은 다른 것을 하던 일에 잇지 않는다
        let own = p.starts_with(own::TAG);
        let (apart, line) = about::apart(if fixing { p.strip_prefix(own::TAG).unwrap_or(p) } else { p });
        let line = if line.is_empty() { said } else { line };
        if apart || own && other { &mut far } else { &mut near }.push(line.to_string());
    }
    let (mut parts, mut plans) = (vec![], vec![]);
    let from = |here, handed| tasks::From { text: t.text.clone(), src: &t.src, want: t.want.as_deref(), here, handed };
    if let Some(part) = target.filter(|_| !near.is_empty()).and_then(|j| about::follow(app, &j, &near.join("\n"), &from(&t.here, true))) {
        parts.push(part);
        near.clear();
    }
    // 이 스레드를 떠나는 일은 스레드에 맞춰 찾은 폴더를 따라가지 않는다. 사람이 고른 폴더만 가져간다
    let away = json!({"perm": t.here["perm"], "effort": t.here["effort"], "capped": t.here["capped"], "folder": workfolders::chosen(&t.here["folder"]).map(|_| &t.here["folder"])});
    for (lines, here) in [(near, &t.here), (far, &away)] {
        if !lines.is_empty() {
            let handed = lines != [said];
            let new = tasks::add(app, &from(here, handed), &lines);
            parts.extend(new.parts);
            plans.push((new.entry, here.clone()));
        }
    }
    (parts, plans)
}

/// 표시만 있는 줄은 받은 말 그대로 맡긴다. 같은 표시에 풀어 쓴 줄이 있으면 빈 줄은 버린다.
fn whole(cuts: Vec<Cut>, said: &str) -> Vec<Cut> {
    let full: Vec<&str> = cuts.iter().filter(|c| !c.body.is_empty()).map(|c| c.mark).collect();
    let mut out: Vec<Cut> = vec![];
    for c in &cuts {
        if c.body.is_empty() && full.contains(&c.mark) {
            continue;
        }
        let c = Cut { mark: c.mark, body: if c.body.is_empty() { said.into() } else { c.body.clone() } };
        if !out.contains(&c) {
            out.push(c);
        }
    }
    out
}

/// 답 자리를 맺는다. 답할 것 없이 맡기기만 한 말이면 받아 말하는 한 줄만 남긴다.
fn close(app: &A, t: &Turn, ans: String, parts: &[Value], opened: bool, mut extra: Map<String, Value>) {
    let s = &app.store;
    let ids: Vec<i64> = parts.iter().map(|p| int(&p["id"])).collect();
    if !parts.is_empty() && extra.is_empty() && (ans.is_empty() || (!opened && marks::is_ack(&ans))) {
        let first = if parts.iter().any(|p| p["followup"] == true) { GO_ON } else { START };
        let (text, by) = if ans.is_empty() { (first, "default") } else { (ans.as_str(), "talk") };
        let extra = json!({"moved": {"to": "task", "jobs": ids}, "ack": {"text": text, "by": by, "v": 1}});
        route_line::wait_for(s, ids.iter().copied(), t.reply);
        route_line::put(app, t.reply, text, true, false, Some(extra));
        for p in parts.iter().filter(|p| p["followup"] == true) {
            // 이어 시킨 말은 바로 그 일의 스레드에서 보인다
            if let Some(th) = crate::threads::of(s, "job", int(&p["id"])) {
                plan::attach_talk(s, int(&p["id"]), th);
            }
        }
    } else {
        if !ids.is_empty() {
            extra.insert("then".into(), json!({"jobs": ids.iter().map(|i| json!({"id": i})).collect::<Vec<_>>()}));
        }
        let text = if ans.is_empty() { EMPTY } else { &ans };
        route_line::put(app, t.reply, text, true, false, (!extra.is_empty()).then_some(Value::Object(extra)));
        if let Some(line) = (!parts.is_empty()).then(|| route_line::trace(s, parts, None)).flatten() {
            if let Some(th) = t.here["thread"].as_i64() {
                crate::threads::attach(s, "talk", line, th);
            }
        }
    }
    schedule::replied(app, t.reply);
    s.changed();
}

/// 답할 AI 가 모두 쉬고 있을 때: 낱말 규칙으로 보아 모두 맡기는 말이면 일로 세워 둔다. 물음이 섞였으면 false.
pub(super) fn by_rules(app: &A, t: &Turn) -> bool {
    let body = t.text.split(ATT_MARK).next().unwrap_or("");
    let body = rules::strip_tag(body.trim_end()).0.trim();
    let pieces = rules::split(body);
    let files = t.text.contains(ATT_MARK);
    let mark = |p: &String| match () {
        _ if rules::is_mine(p) => Some(if files { marks::TASK } else { marks::KEEP }),
        _ if rules::is_feedback(p) => Some(marks::FEEDBACK),
        _ if !files && schedule::reads(&app.store, p, &t.src) => Some(marks::WHEN),
        _ => (rules::kind(p) == rules::Kind::Task).then_some(marks::TASK),
    };
    let cuts: Option<Vec<Cut>> = pieces.iter().take(8).map(|p| mark(p).map(|m| Cut { mark: m, body: p.clone() })).collect();
    match cuts.filter(|c| !c.is_empty()) {
        Some(cuts) => {
            run(app, t, "", cuts, false, Map::new());
            true
        }
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_mark_means_the_words_as_said() {
        let c = |m, b: &str| Cut { mark: m, body: b.into() };
        assert_eq!(whole(vec![c(marks::TASK, "")], "표지 다시"), [c(marks::TASK, "표지 다시")]);
        assert_eq!(whole(vec![c(marks::TASK, "표지 다시 만들기"), c(marks::TASK, "")], "표지 다시"), [c(marks::TASK, "표지 다시 만들기")]);
        assert_eq!(whole(vec![c(marks::KEEP, "우유"), c(marks::KEEP, "우유")], "우유"), [c(marks::KEEP, "우유")]);
    }
}
