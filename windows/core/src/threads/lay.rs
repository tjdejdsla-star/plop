//! 대화를 한 줄로(cards=3): 내 말과 그 아래 결과 카드 하나. 화면은 온 차례대로 그리기만 한다.
//!   talk 내 말(한 번만)과 plop 의 답      answer 내가 고른 것(허용·거절은 과정이라 뺀다)      step 지금 하는 것
//!   result 결과 카드(finish)              moved 다른 스레드로 옮긴 것
use super::finish::{bare, early, Desk};
use super::flow::{now_full, now_of};
use super::page::select;
use super::rewind::set_apart;
use super::rounds::{History, Round};
use super::telling;
use super::text::rx;
use super::view::born_of;
use crate::choice;
use crate::permissions::START;
use crate::ship::KIND as SHIP;
use crate::store::Row;
use crate::util::*;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

rx!(ACK, r"^[^\n]{1,480}게요[.!]?$");
rx!(
    TOLD,
    r"^\s*(일로 맡겼어요|끝났어요|내 할 일에 적었어요|할 일에 적었어요|시작했어요|시작할게요|이어서 할게요|[^·\n]{1,30}에 이었어요|[^·\n]{1,30}에서 시작할게요)\s*(·|$)"
);
pub(super) const WAITING: &str = "답을 기다리고 있어요";
const GOING_ON: &str = "이어서 하고 있어요";

/// 일을 맡으며 한 대답 하나.
struct Ack {
    jobs: Vec<i64>,
    /// AI 가 쓴 말이 아니라 늘 같은 말
    plain: bool,
    /// 질문의 답이나 시안에서 누른 단추에 한 대꾸
    stays: bool,
}

struct Lay<'a> {
    desk: &'a Desk<'a>,
    history: &'a History,
    /// 일을 맡으며 한 plop 의 짧은 대답
    acks: HashMap<i64, Ack>,
    /// 남겨 둘 고른 것(ref) → 그 일
    picked: HashMap<String, i64>,
    /// 답을 기다리느라 멈춰 있는 일
    waits: Option<i64>,
    doing: HashSet<i64>,
    /// 이번 차례에 대꾸를 한 일
    answered: HashSet<i64>,
    /// 하는 중인 일이 이어 한 말(때, 글)
    tells: Vec<(f64, String)>,
    race_tells: HashSet<(String, String)>,
    /// 일 → 마지막으로 끝난 때
    ended: HashMap<i64, f64>,
    /// 일 → 대화에 남은 고른 시안의 때
    chosen: HashMap<i64, f64>,
    out: Vec<Value>,
}

fn is_me(it: &Value) -> bool {
    it["who"] == "me"
}

fn is(it: &Value, kinds: &[&str]) -> bool {
    kinds.contains(&st(&it["kind"]))
}

/// steps=3&cards=2 의 줄들을 내 말, 하는 중, 결과로 다시 놓는다.
pub fn lay(desk: &Desk<'_>, thread: i64, history: &History, mut items: Vec<Value>) -> Vec<Value> {
    let told = memo_reply_first(desk, thread, &mut items);
    let mut l = Lay::new(desk, history, &items);
    l.answered = told.into_iter().filter(|job| !l.ended.contains_key(job)).collect();
    for it in items {
        l.add(it);
    }
    let items = telling::weave(l.out, l.tells);
    back(thread, quit(desk, thread, below(last_only(items), &l.picked)))
}

/// 꺼낸 메모의 내 부탁은 job에서 그린다. 저장 순서와 무관하게 그 바로 뒤, 과정·결과 앞에 답을 둔다.
/// 옛 메모에는 reply가 없으므로 같은 스레드에서 같은 메모에 연결된 첫 일만 짝짓는다. → 이미 답한 일
fn memo_reply_first(desk: &Desk<'_>, thread: i64, items: &mut [Value]) -> Vec<i64> {
    let s = &desk.app.store;
    let accepted = |it: &&Value| is(it, &["talk"]) && !is_me(it) && it["text"] == crate::memo::acts::ACCEPTED;
    let links = items
        .iter()
        .filter(accepted)
        .filter_map(|it| {
            let reply = it["id"].as_i64()?;
            let memo = s.talk_extra(reply)["memo"]["id"].as_i64()?;
            let applied = s.one("SELECT applied FROM memos WHERE id=? AND out_thread=?", (memo, thread))?.json("applied");
            if !applied["reply"].is_null() && applied["reply"] != reply {
                return None;
            }
            Some((reply, applied["jobs"][0].as_i64()?))
        })
        .collect::<Vec<_>>();
    for (reply, job) in links.iter().copied() {
        let Some(r) = items.iter().position(|it| is(it, &["talk"]) && it["id"] == reply) else { continue };
        let Some(j) = items.iter().position(|it| is(it, &["job"]) && it["id"] == job) else { continue };
        if r < j {
            items[r..=j].rotate_left(1);
        } else if r > j + 1 {
            items[j + 1..=r].rotate_right(1);
        }
    }
    links.into_iter().map(|(_, job)| job).collect()
}

/// 그만둔 일만 남은 스레드가 내 말에서 끊겨 보이지 않게: 그만뒀다는 한 줄과 '다시 하기'. 다른 일에 합쳐진 것(error 에 적힘)은 뺀다.
fn quit(desk: &Desk<'_>, thread: i64, mut items: Vec<Value>) -> Vec<Value> {
    let last = desk.page.raw(thread).iter().max_by_key(|j| j.i("id"));
    let Some(j) = last.filter(|j| j.s("status") == "canceled" && !j.b("error") && !j.b("parent")) else { return items };
    if items.last().is_some_and(|it| is_me(it) && num(&it["at"]) <= j.f("finished")) {
        items.push(json!({
            "kind": "result", "job": j.i("id"), "round": 1, "at": j.f("finished"), "latest": true, "failed": true, "t": j.s("title"), "head": "그만뒀어요.",
            "next": [{"id": "retry", "label": "다시 하기", "do": "retry"}],
        }));
    }
    items
}

/// 뒤에 다른 차례가 더 있는 결과의 … 안에 '여기로 되돌리기'.
fn back(thread: i64, mut items: Vec<Value>) -> Vec<Value> {
    let mut later: HashSet<i64> = HashSet::new();
    for it in items.iter_mut().rev() {
        let job = int(&it["job"]);
        if is(it, &["result"]) && later.iter().any(|j| *j != job) {
            let button = json!({
                "id": "rewind", "label": "여기로 되돌리기", "do": "post", "url": format!("/threads/{thread}/rewind"), "body": {"job": job},
                "ask": "이 뒤의 대화는 보관하고, 변경 내용도 되돌려요",
            });
            match it["more"].as_array_mut() {
                Some(more) => more.push(button),
                None => it["more"] = json!([button]),
            }
        }
        if is(it, &["result", "step"]) {
            later.insert(job);
        } else if truthy(&it["from_job"]) {
            later.insert(int(&it["from_job"]));
        }
    }
    items
}

impl<'a> Lay<'a> {
    fn new(desk: &'a Desk<'a>, history: &'a History, items: &[Value]) -> Lay<'a> {
        let s = &desk.app.store;
        let mut l = Lay {
            desk,
            history,
            acks: acks(desk, items),
            picked: picked(desk, items),
            waits: desk.need.strip_prefix("ask:").and_then(|n| s.ask(n.parse().ok()?)).and_then(|a| s.job(a.i("job_id"))).map(|j| top(&j)),
            doing: HashSet::new(),
            answered: HashSet::new(),
            tells: vec![],
            race_tells: HashSet::new(),
            ended: HashMap::new(),
            chosen: HashMap::new(),
            out: vec![],
        };
        for it in items {
            let job = int(&it["job"]);
            if is(it, &["result"]) {
                l.ended.insert(job, num(&it["at"]));
            } else if let Some(job) = st(&it["ref"]).strip_prefix("job:").and_then(|j| j.parse().ok()).filter(|_| is(it, &["answer"])) {
                l.chosen.insert(job, num(&it["at"]));
            } else if is(it, &["step"]) && it["s"] != "d" {
                l.doing.insert(job);
            }
        }
        l
    }

    fn add(&mut self, it: Value) {
        match st(&it["kind"]) {
            "job" if truthy(&it["ask"]) && !self.told(&it) => {
                let mut mine = json!({"kind": "talk", "who": "me", "text": it["ask"], "at": it["at"], "done": true, "from_job": it["id"]});
                if truthy(&it["ask_parts"]) {
                    mine["parts"] = it["ask_parts"].clone();
                }
                self.out.push(mine);
            }
            "talk" => self.talk(it),
            "answer" => self.answer(it),
            "step" => self.step(it),
            "result" => {
                self.handed(&it);
                self.out.push(self.desk.result(&it));
            }
            "moved" => self.out.push(it),
            _ => {}
        }
    }

    /// 이 일을 맡긴 말이 이미 있나. 한 말로 여러 AI 에게 맡겼으면 앞 일의 결과가 그 사이에 낀다.
    fn told(&self, it: &Value) -> bool {
        self.out.iter().any(|m| is_me(m) && m["text"] == it["ask"] && (num(&it["at"]) - num(&m["at"])).abs() < 5.0)
    }

    /// 이번 차례를 맡으며 하는 말. 이미 대꾸한 일이면 보탠 말에 하는 대꾸.
    fn reply(&self, job: i64) -> Option<String> {
        let j = self.desk.page.job(job)?;
        if self.answered.contains(&job) {
            return Some(telling::added(j));
        }
        self.round(j).and_then(|r| telling::hearing(&self.desk.app.store, j, &r))
    }

    fn round(&self, j: &Row) -> Option<Round> {
        self.history.rounds(j).pop()
    }

    /// 하는 중인 일: 아직 대꾸가 없었으면 대꾸부터, 그 뒤에 이어 한 말을 모은다.
    fn tell(&mut self, j: &Row, it: &mut Value) {
        let Some(r) = self.round(j) else { return };
        let (s, id) = (&self.desk.app.store, j.i("id"));
        if !self.answered.contains(&id) {
            if let Some(text) = telling::hearing(s, j, &r) {
                self.out.push(telling::word(text, r.start));
                self.answered.insert(id);
            }
        }
        let asks = self.waits == Some(id);
        if let Some(preview) = crate::result::preview::during(s, j, r.start) {
            self.out.push(preview);
        }
        let mut more = telling::along(s, j, r.start, asks);
        if !asks {
            if let Some(why) = self.desk.page.why(id).and_then(|why| telling::queued(j, why)) {
                let last = self.out.last().map_or(r.start, |x| num(&x["at"]).max(r.start));
                let at = more.last().map_or(last, |x| x.0.max(last));
                more.push((at, why));
                it["told_wait"] = json!(true);
            } else if crate::work::hold::why(j).is_some_and(|why| more.iter().any(|(_, text)| *text == why)) {
                it["told_wait"] = json!(true);
            }
        }
        if it["told_wait"] == true {
            it["now"] = json!("기다리는 중");
        } else if !asks && !more.is_empty() && telling::just_said(j) {
            if let Some(step) = telling::current(j) {
                it["now"] = json!(step); // 방금 한 말은 바로 위 대화에 있다
            }
        }
        // 견주기는 같은 요청에 대한 같은 소식만 묶는다. 각 AI의 다른 발견은 남긴다.
        if let Some(group) = s.get(&format!("race_of:{id}")).as_str() {
            more.retain(|(_, text)| self.race_tells.insert((group.to_owned(), text.clone())));
        }
        self.tells.extend(more);
    }

    fn talk(&mut self, mut it: Value) {
        if is_me(&it) {
            if !self.out.last().is_some_and(|l| is_me(l) && l["text"] == it["text"]) {
                self.out.push(it);
            }
            return;
        }
        // 간 곳은 바로 뒤의 moved 가 말한다. 앞 일을 기다리는 동안에는 그 까닭도 남긴다
        let waits = it["relocated"]["waits"] == true;
        if it["relay"] == true && !waits || TOLD.is_match(st(&it["text"])) {
            return;
        }
        if let Some(Ack { jobs, plain, stays }) = self.acks.get(&int(&it["id"])) {
            let fresh = |j: &&i64| self.doing.contains(j) && num(&it["at"]) > self.ended.get(j).copied().unwrap_or(0.0);
            let Some(job) = jobs.iter().find(fresh) else {
                // 끝난 일의 "~할게요"는 결과가 그 자리를 갖는다. 답이나 누른 단추에 한 대꾸는 나눈 대화라 남는다
                if *stays {
                    self.out.push(it);
                }
                return;
            };
            if *plain && it["relocated"].is_null() {
                let Some(text) = self.reply(*job) else { return };
                it = telling::word(text, num(&it["at"]));
            }
            self.answered.extend(jobs.iter().filter(|_| !*plain).chain([job]));
        }
        self.out.push(it);
    }

    /// 하는 동안 고른 것은 그 결과보다 앞에 놓는다. 결과는 고른 대로 나온 것이다.
    fn answer(&mut self, mut it: Value) {
        let Some(job) = self.picked.get(st(&it["ref"])) else { return };
        let pick = st(&it["pick"]);
        if pick.is_empty() {
            return; // 답이 없어 추천대로 둔 것은 내가 고른 것이 아니다
        }
        it["pick"] = json!(pick.strip_suffix(" 선택").unwrap_or(pick));
        let after = |x: &Value| is(x, &["result"]) && x["job"] == *job && num(&x["at"]) > num(&it["at"]);
        let mut at = self.out.iter().position(after).unwrap_or(self.out.len());
        // 말로 답했으면 그 말 바로 뒤에 놓는다. 대꾸는 받은 답을 보고 한 말이다
        let told = |x: &Value| self.acks.get(&int(&x["id"])).is_some_and(|a| a.stays && a.jobs.contains(job));
        if at > 0 && told(&self.out[at - 1]) && self.desk.app.store.ask(ask_of(&it)).is_some_and(|a| a.json("more")["by"] == choice::TALK) {
            at -= 1;
        }
        self.out.insert(at, it);
    }

    /// 결과의 단추나 결과 화면에서 이어 맡긴 차례의 말. 대화에는 적히지 않으므로 그 차례 앞에 내 말로 놓는다.
    fn handed(&mut self, it: &Value) {
        let round = int(&it["round"]);
        if round < 2 {
            return;
        }
        let before = self.out.iter().rev().find(|x| is_me(x) || is(x, &["answer"]) || (is(x, &["result", "step"]) && x["job"] == it["job"]));
        if before.is_some_and(|x| is_me(x) || is(x, &["answer"])) {
            return;
        }
        let rounds = self.desk.page.job(int(&it["job"])).map(|j| self.history.rounds(j)).unwrap_or_default();
        let Some(r) = rounds.iter().find(|r| r.i as i64 == round && r.mine) else { return };
        if self.chosen.get(&int(&it["job"])).is_some_and(|at| (at - r.start).abs() < 5.0) {
            return; // 무엇을 골랐는지 이미 한 줄로 보인다
        }
        let text = r.text.split("\n\n[").next().unwrap_or("").trim();
        if !text.is_empty() && !set_apart(&self.desk.app.store, text, r.start) {
            // 단추를 누르자마자 한 plop 의 대답은 누른 말 뒤에 온다
            let answered = self.out.iter().rev().take_while(|x| is(x, &["talk"]) && !is_me(x) && (0.0..5.0).contains(&(num(&x["at"]) - r.start))).count();
            let at = self.out.len() - answered;
            self.out.insert(at, json!({"kind": "talk", "who": "me", "text": text, "at": r.start, "done": true}));
        }
    }

    fn step(&mut self, mut it: Value) {
        self.handed(&it);
        let Some(j) = self.desk.page.job(int(&it["job"])) else { return };
        if it["s"] == "d" {
            if it["failed"] == true && j.s("status") == "failed" {
                // 까닭과 '다시 하기'를 내 차례 카드가 말하는 동안에는 그것 하나만
                if self.desk.need != format!("job:{}", j.i("id")) {
                    self.out.push(self.desk.failed(j, &it));
                }
            } else if truthy(&it["sum"]) || j.b("summary") {
                self.out.push(self.desk.old(j, &it));
            }
            return;
        }
        if early(j).is_some() {
            self.out.push(self.desk.first(j, &it));
            return;
        }
        if st(&it["t"]).starts_with('[') {
            it["t"] = json!(j.s("title")); // plop 이 스스로 이어 하는 차례의 지시문
        }
        self.tell(j, &mut it);
        if !truthy(&it["now"]) {
            it["now"] = json!(now_of(self.desk.page, j));
        }
        let now = if truthy(&it["now"]) { st(&it["now"]) } else { st(&it["t"]) };
        if self.waits == Some(j.i("id")) {
            it["now"] = json!(WAITING);
            it["waits"] = json!(true);
        } else if int(&it["round"]) > 1 && bare(now) == bare(st(&it["t"])) {
            it["now"] = json!(GOING_ON);
        } else if it["told_wait"] != true {
            if let Some(full) = now_full(self.desk.page, j, now) {
                it["now_full"] = json!(full);
            }
        }
        let (fin, line) = self.desk.held(j);
        if let Some(line) = line {
            it["lines"] = json!([line]);
        }
        if let Some(acts) = fin.map(|f| f["acts"].clone()).filter(truthy) {
            it["acts"] = acts;
        }
        if !truthy(&it["now"]) {
            it.as_object_mut().map(|x| x.shift_remove("now"));
        }
        self.out.push(it);
    }
}

/// 답한 줄의 질문.
fn ask_of(it: &Value) -> i64 {
    st(&it["ref"]).strip_prefix("ask:").and_then(|n| n.parse().ok()).unwrap_or(0)
}

/// 질문의 답이나 시안에서 누른 단추에 한 대꾸면 그 일.
fn answers(extra: &Value) -> Option<i64> {
    let pressed = ["again", "pick"].contains(&st(&extra["trace"]["act"]));
    extra["answers"]["job"].as_i64().or_else(|| extra["trace"]["job"].as_i64().filter(|_| pressed))
}

/// 미션이면 나누기 앞의 일.
fn top(j: &Row) -> i64 {
    j.oi("parent").filter(|p| *p > 0).unwrap_or(j.i("id"))
}

fn acks(desk: &Desk<'_>, items: &[Value]) -> HashMap<i64, Ack> {
    let replies: HashMap<i64, bool> =
        items.iter().filter(|it| is(it, &["talk"]) && !is_me(it)).map(|it| (int(&it["id"]), ACK.is_match(st(&it["text"]).trim()))).collect();
    let ids: Vec<i64> = replies.keys().copied().collect();
    let rows = select(&desk.app.store, "SELECT id, extra FROM talk WHERE id IN ({ids})", &ids);
    let ack = |r: &Row| {
        let extra = r.json("extra");
        let stays = answers(&extra);
        (r.i("id"), Ack { jobs: stays.map_or_else(|| born_of(&extra), |j| vec![j]), plain: extra["ack"]["by"] == "default", stays: stays.is_some() })
    };
    let is_ack = |extra: Value| extra["ack"].is_object() || answers(&extra).is_some();
    rows.iter().filter(|r| replies[&r.i("id")] || is_ack(r.json("extra"))).map(ack).filter(|(_, a)| !a.jobs.is_empty()).collect()
}

/// 대화의 한 마디로 남는 고른 것: 고르기, 올리기, 시작 전, 시안.
fn picked(desk: &Desk<'_>, items: &[Value]) -> HashMap<String, i64> {
    let refs: Vec<&str> = items.iter().filter(|it| is(it, &["answer"])).map(|it| st(&it["ref"])).collect();
    let of = |head: &str| refs.iter().filter_map(|r| r.strip_prefix(head)?.parse::<i64>().ok()).collect::<Vec<_>>();
    let mut out: HashMap<String, i64> = of("job:").into_iter().map(|j| (format!("job:{j}"), j)).collect();
    let s = &desk.app.store;
    for a in select(s, "SELECT id, kind, job_id, more FROM asks WHERE id IN ({ids})", &of("ask:")) {
        if [choice::KIND, SHIP, START].contains(&a.s("kind")) || crate::turn::card::is_ship(&a) {
            out.insert(format!("ask:{}", a.i("id")), s.job(a.i("job_id")).map_or(0, |j| top(&j)));
        }
    }
    out
}

/// 내 말 하나에 결과 카드 하나. plop 이 스스로 이어 한 차례는 앞 결과를 덮는다.
/// 뒤 차례가 같은 파일을 고쳤으면 그림과 파일은 마지막 카드에만 둔다(앞 카드에 두어도 지금 파일이 열린다).
fn last_only(items: Vec<Value>) -> Vec<Value> {
    let mut out: Vec<Value> = vec![];
    let mut seen: HashMap<i64, bool> = HashMap::new(); // 일 → 확인하는 중에 먼저 나온 결과가 뒤에 있나
    let mut shown: HashSet<String> = HashSet::new();
    for mut it in items.into_iter().rev() {
        if is(&it, &["result"]) {
            let job = int(&it["job"]);
            if seen.get(&job).is_some_and(|checking| *checking || it["latest"] != true) {
                continue;
            }
            seen.insert(job, !it["checking"].is_null());
            trim(&mut it, &mut shown);
        } else if is_me(&it) || is(&it, &["answer"]) {
            seen.clear();
        }
        out.push(it);
    }
    out.reverse();
    out
}

fn trim(it: &mut Value, shown: &mut HashSet<String>) {
    let Some(card) = it.as_object_mut() else { return };
    if card.get("t").is_some_and(|t| st(t).starts_with('[')) {
        card.shift_remove("t");
    }
    let mut mine = vec![];
    for k in ["show", "files"] {
        let Some(Value::Array(list)) = card.shift_remove(k) else { continue };
        let left: Vec<Value> = list.into_iter().filter(|x| !shown.contains(st(&x["url"]))).collect();
        mine.extend(left.iter().map(|x| st(&x["url"]).to_string()).filter(|u| !u.is_empty()));
        if !left.is_empty() {
            card.insert(k.into(), json!(left));
        }
    }
    shown.extend(mine);
}

/// 결과를 보고 고른 것(올리기) 뒤에 그 일이 더 낸 것이 없으면 결과를 그 말 아래로 옮긴다.
/// '올려 주세요'의 답은 카드의 '원본에 합쳤어요'다.
fn below(mut items: Vec<Value>, picked: &HashMap<String, i64>) -> Vec<Value> {
    for n in (0..items.len().saturating_sub(1)).rev() {
        if !is(&items[n], &["result"]) {
            continue;
        }
        let job = items[n]["job"].clone();
        let chosen = items[n + 1..].iter().take_while(|x| is(x, &["answer"]) && picked.get(st(&x["ref"])).is_some_and(|j| job == *j)).count();
        let end = n + 1 + chosen;
        if chosen > 0 && !items[end..].iter().any(|x| is(x, &["result", "step"]) && x["job"] == job) {
            items[n..end].rotate_left(1);
        }
    }
    items
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_result_with_something_after_it_can_be_gone_back_to() {
        let items = back(
            3,
            vec![json!({"kind": "result", "job": 1, "more": [{"id": "redo"}]}), json!({"kind": "result", "job": 2}), json!({"kind": "talk", "from_job": 2})],
        );
        assert_eq!(
            (&items[0]["more"][0]["id"], &items[0]["more"][1]["url"], &items[0]["more"][1]["body"]),
            (&json!("redo"), &json!("/threads/3/rewind"), &json!({"job": 1}))
        );
        assert!(items[1]["more"].is_null() && items[2]["more"].is_null());
    }
}
