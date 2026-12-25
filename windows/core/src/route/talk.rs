//! 대화에 답할 AI 의 차례. 점수가 아니라 cards.json 의 차례표(talk)로 세운다(server/route.py 의 _talk_rank).
//! 표에서 연결되어 있고 지금 쓸 수 있는 AI 만 남기면 그대로 차례가 되니, 어떤 AI 를 이었든 한 AI 가 쉬든 따로 정할 것이 없다.
use super::alloc;
use super::cards::{self, Ai, Rules};
use super::need::Need;
use super::rank::{needed, Ranked};
use super::words::{ga, why};
use crate::engines::Auth;

/// 이 말이 차례표의 어느 갈래인가. 꼭 필요한 것(소리, 긴 글, 그림, 찾아보기)이 글의 종류보다 앞선다.
fn branch(r: &Need) -> &str {
    match () {
        _ if r.hear => "hear",
        _ if r.long => "long",
        _ if r.see => "see",
        _ if r.web => "look",
        _ if r.kind.is_empty() => "plain",
        _ => &r.kind,
    }
}

struct Row<'a> {
    i: usize,
    ai: &'a Ai,
    model: &'a str,
    /// 꼭 필요한데 못 하는 것
    miss: Vec<&'static str>,
    /// 표의 몇 번째인가. 하던 이야기를 잇는 AI 는 0
    at: usize,
    /// 한도를 거의 다 쓴 구독 AI
    full: bool,
}

/// 차례를 세운다. 꼭 필요한 것을 못 하는 AI 는 뒤로 물리고, 한도를 거의 다 쓴 구독 AI 는 다른 구독 AI 가 있으면 그 뒤에 세운다.
pub fn rank(ais: &[(&Ai, String)], r: &Need, rules: &Rules) -> Ranked {
    let kind = branch(r);
    let line = cards::talk_line(kind, &rules.talk_order);
    let row = |(i, (ai, model)): (usize, &'_ (&'_ Ai, String))| -> (usize, Vec<&'static str>, usize, bool) {
        let c = ai.card(model);
        let miss = [("web", r.web, c.web), ("see", r.see, c.see), ("hear", r.hear, c.hear)];
        let miss = miss.into_iter().filter(|(_, want, has)| *want && *has == Some(false)).map(|x| x.0).collect();
        let stays = ai.name == r.stay && ai.auth != Auth::Local;
        let at = if stays { 0 } else { 1 + line.iter().position(|who| *who == ai.name || who == ai.family()).unwrap_or(line.len()) };
        let full = ai.auth == Auth::Subscription && r.pace.get(&ai.name).is_some_and(|p| alloc::pace_penalty(p, true, false) > 0.0);
        (i, miss, at, full)
    };
    let mut rows: Vec<Row> = ais.iter().enumerate().map(row).map(|(i, miss, at, full)| Row { i, ai: ais[i].0, model: &ais[i].1, miss, at, full }).collect();
    let spare = rows.iter().filter(|x| x.ai.auth == Auth::Subscription && !x.full).map(|x| x.at).max();
    let Some(best) = rows.iter().min_by_key(|x| (x.miss.len(), x.at, x.i)).map(|x| x.i) else {
        return Ranked::default();
    };
    // 거의 다 쓴 AI 는 남은 구독 AI 가운데 맨 뒤의 바로 다음
    let place = |x: &Row| if x.full { (spare.unwrap_or(0).max(x.at), 1) } else { (x.at, 0) };
    rows.sort_by_key(|x| (x.miss.len(), place(x), x.i));
    let (why, by) = reason(&rows[0], best, ais, kind, r);
    Ranked { order: rows.iter().map(|x| (x.i, x.model.to_string())).collect(), why, by: by.into() }
}

fn reason(win: &Row, best: usize, ais: &[(&Ai, String)], kind: &str, r: &Need) -> (String, &'static str) {
    let to = format!("{}에게 맡겼어요.", win.ai.label);
    if let Some(m) = win.miss.first() {
        return (format!("{} AI 가 없어서, 그 가운데 가장 맞는 {to}", needed(m).1), "none");
    }
    let first = ais[best].0;
    if win.i != best {
        let used = r.pace.get(&first.name).map(alloc::pace_text).unwrap_or_default();
        return (format!("{} {used}, {to}", ga(&first.label)), "save");
    }
    if win.at == 0 {
        return (format!("하던 이야기를 이어서 {to}"), "fast");
    }
    let said = match kind {
        "look" => Some(needed("web").0),
        "see" | "hear" => Some(needed(kind).0),
        "long" => why("longread"),
        _ => None,
    };
    match said {
        Some(w) => (format!("{w} {to}"), "rule"),
        None => (format!("바로 답하려고 빠른 {} 받았어요.", ga(&win.ai.label)), "fast"),
    }
}
