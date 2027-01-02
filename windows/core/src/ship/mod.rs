//! 올리기까지 끝내기(server/shipgate.py). 고친 것은 실제로 쓰는 곳에 들어가야 끝이다.
//!
//! 일을 시작할 때 [올리기까지] 안내를 붙이고, 끝났는데 올리지 않은 것이 남았으면 "올릴까요" 카드를 띄운다.
//! 허락하면 같은 일에 이어서 올리게 하고, 미루면 결과 화면의 단추로만 둔다. 저절로 올리지는 않는다.
pub(crate) mod prerequisite;
pub(crate) mod review;
mod words;

use crate::prelude::*;
use crate::store::{Finish, NewAsk};
use crate::{lastask, site, work};
use words::Wish;

pub use words::live;

pub const KIND: &str = "올리기";
/// 허락받은 차례의 첫머리. 이것으로 사람이 이어 시킨 말과 가른다
const GRANT: &str = "[올리기 허락]";
const WAIT_SEC: f64 = 7.0 * 86400.0;
/// 결과 글의 끝에서 이만큼만 본다
const TAIL: usize = 6000;

/// 올리기가 어디까지 왔나.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Phase {
    /// 카드로 묻는 중
    Asked,
    /// 미뤘거나 이어서 고치는 중이라 단추로만 둔다
    Quiet,
    /// 허락받은 차례가 도는 중
    Going,
    /// 미션 하나가 남긴 것. 큰 일이 끝나면 한 번만 묻는다
    Want,
}

const PHASES: [(Phase, &str); 4] = [(Phase::Asked, "asked"), (Phase::Quiet, "quiet"), (Phase::Going, "going"), (Phase::Want, "want")];

/// 일 하나의 올리기(kv ship:<일>).
struct Left {
    phase: Phase,
    what: String,
    how: String,
}

fn key(job: i64) -> String {
    format!("ship:{job}")
}

impl Left {
    fn read(s: &Store, job: i64) -> Option<Left> {
        let v = s.get(&key(job));
        let phase = PHASES.iter().find(|(_, name)| v["phase"] == *name)?.0;
        Some(Left { phase, what: st(&v["what"]).into(), how: st(&v["how"]).into() })
    }

    fn save(&self, s: &Store, job: i64) {
        let name = PHASES.iter().find(|(p, _)| *p == self.phase).map_or("", |p| p.1);
        s.set(&key(job), json!({"phase": name, "what": self.what, "how": self.how, "at": now()}));
    }

    fn turn(self, phase: Phase) -> Left {
        Left { phase, ..self }
    }
}

/// 일을 시작할 때 지시문 끝에 붙이는 안내.
pub fn guide(s: &Store, j: &Row) -> String {
    let owner = conf::owner_name();
    let last = if lastask::on(s, j) { lastask::SHIP_NOTE } else { "" };
    let wish = match words::wish(j.s("raw")) {
        Some(Wish::Said) => format!("- {owner}이(가) 이 부탁에서 올려 달라고 했다. 실제로 쓰는 곳에 들어가 확인까지 되는 것이 이 일의 끝이다.\n"),
        Some(Wish::Live) => format!(
            "- 지금 실제로 쓰고 있는 서비스를 고치는 부탁이다. '올려'라고 쓰지 않았어도 {owner}이(가) 바라는 것은 그 서비스에서 고쳐진 것을 보는 것이다.\n"
        ),
        None => String::new(),
    };
    let c = conf::get();
    let live: Vec<&str> = c["live_services"].as_array().into_iter().flatten().filter_map(Value::as_str).filter(|s| !s.trim().is_empty()).collect();
    let live = if live.is_empty() { String::new() } else { format!("({})", live.join(", ")) };
    format!(
        "\n\n[올리기까지]\n{wish}\
         - 고친 것을 작업 폴더에만 두고 끝내지 않는다. 그 프로젝트 규칙대로 기록(커밋)하고 시험을 돌린다.\n\
         - 앱 설치와 TestFlight·App Store 배포는 사용자가 결과물(화면 사진·요약)을 먼저 확인하고 승인한 뒤에만 진행한다. 사용자가 처음부터 올려 달라고 해도 빌드·검증까지만 먼저 한다. 지금 만든 판의 변경사항을 '바뀐 것:'에 쉬운 말로, 실제 앱 화면을 '보여 줄 것:'에 적는다. TestFlight, App Store Connect 업로드, 심사 제출, 공개는 각각 구분하고 요청한 것만 아래 '올리기:' 줄에 적는다. 마지막 확인에서 이미 허락받은 정확한 동작은 한 번 실행하고 결과를 확인한다.\n\
         - 앱을 설치하거나 애플에 보낼 때는 권한 모드와 관계없이 실제 명령을 `올리기 명령: cd /작업/절대경로 && 실행할 명령`으로 함께 적는다. plop 이 이미 적어 둔 설치나 전송은 다시 적거나 실행하지 않는다. 등록이나 로그인이 남았으면 `다음: 시험판 올리기`처럼 이미 준비됐다고 가정한 제안을 하지 않는다.\n\
         - 그 밖의 일은 올려 달라는 말이 있으면 네가 할 수 있는 올리기(가지 올리기 등)를 끝까지 하고, 그 말이 없으면 바깥으로 올리지 않고 아래 '올리기:' 줄로 묻는다.\n\
         - 운영 중인 서버{live}에 넣는 것은 이 차례에서 하지 않는다. 대신 그 프로젝트의 운영 반영 절차(AGENTS.md 등)를 읽고 바로 올릴 수 있게 모두 준비한다(올릴 커밋, 지금 운영 판이 그 조상인지, 차례).\n\
         - 기기가 연결되지 않았거나 배포처에 앱 등록·로그인이 필요한 경우 같은 시도와 권한 질문을 반복하지 않는다. 이미 확인한 결과를 쓰고, 다른 배포처나 공개 링크로 바꾸지 않는다. 사용자가 바꿔야 하는 조건을 '못 한 것:'에 한 번만 적고 그 대상의 '올리기:' 줄은 쓰지 않는다.\n\
         - 그 밖에 아직 올리지 않은 것이 남으면 끝맺는 줄에 아래 한 줄을 꼭 넣는다. plop 이 이 줄을 보고 {owner}에게 '올릴까요' 카드를 띄우고, 허락하면 이 일에 이어서 너에게 올리기를 맡긴다. \"시키지 않아서 안 올렸다\"로만 끝내지 않고, 이 줄을 '내가 할 일'로 넘기지도 않는다.\n\
         올리기: (무엇을 어디에, 20자 안팎) | (어떻게 올리고 무엇으로 확인하는지, 되돌리는 법 한두 문장, 쉬운 말)\n\
         - 다 올렸거나 올릴 것이 없는 일(조사, 답하기, 문서)이면 이 줄을 쓰지 않는다.{last}"
    )
}

/// 허락받은 차례에 AI 에게 하는 말.
fn grant(job: i64, what: &str) -> String {
    let places = site::rec::load(job).sites.into_iter().filter(|s| s.state == site::rec::State::Merged);
    let at: String = places
        .map(|s| {
            format!(
                "- 고친 것은 원본 폴더 {} 의 {} 에 합쳐져 있다. 거기 있는 것을 올린다.\n",
                s.origin.display(),
                s.base_branch.as_deref().unwrap_or("지금 가지")
            )
        })
        .collect();
    let owner = conf::owner_name();
    format!(
        "{GRANT} {owner}이(가) {}에 plop 카드에서 '{what}' 올리기를 허락했다. 이 일에서 준비한 것을 지금 올린다.\n{at}\
         - 그 프로젝트의 운영 반영 절차(AGENTS.md 등)를 처음부터 끝까지 그대로 따른다. 지금 운영 판 확인, 자료 백업, 새 판 풀기, 바꾸기, 다시 켜기, 상태와 첫 화면 확인까지.\n\
         - 먼저 같은 저장소의 원본 가지와 다른 작업 폴더(git worktree list)에 이 일이 끝난 뒤 들어온 것이 있는지 본다. 있으면 그것을 살린 채 최신 위에 이 결과만 얹어 올리고, 강제로 덮어쓰지 않는다. 맞추기 어려우면 올리지 말고 '못 한 것:'에 적는다.\n\
         - 확인에서 문제가 보이면 바로 앞 판으로 되돌리고 그렇게 했다고 적는다.\n\
         - 이 차례에는 올리기 승인을 이미 받았다. 결과에는 '올리기:'를 다시 쓰지 않는다. 막히면 확인한 원인과 필요한 조치를 '못 한 것:'에 적는다. 일시적인 오류이고 중복 실행 위험 없이 재시도할 수 있을 때만 '다음: 다시 시도하기 | 앞선 실행 결과를 확인하고 남은 작업만 다시 시도해 줘'를 적는다.",
        hm(now())
    )
}

/// 카드에서 받은 올리기 허락으로 도는 차례인가.
pub fn granted(said: &str) -> bool {
    said.trim_start().starts_with(GRANT)
}

/// 차례가 시작됐다. 사람이 이어서 시킨 것이면 떠 있던 카드를 거두고 그 말을 먼저 한다.
pub fn began(app: &A, j: &Row) {
    let (s, said) = (&app.store, j.s("followup").trim_start());
    if said.is_empty() || granted(said) || lastask::granted(said) {
        return;
    }
    for id in [Some(j.i("id")), j.oi("parent").filter(|p| *p > 0)].into_iter().flatten() {
        let Some(left) = Left::read(s, id).filter(|l| l.phase != Phase::Going) else { continue };
        withdraw(app, id);
        if words::said(said) {
            s.set(&key(id), Value::Null); // 올리라고 했으니 이번에 못 올리면 다시 묻는다
        } else {
            left.turn(Phase::Quiet).save(s, id);
        }
    }
}

/// 갈 곳을 생략한 결과도 원래 맡긴 곳을 기준으로 판단한다.
fn blocked(j: &Row, text: &str, what: &str, how: &str) -> bool {
    if words::unnamed(what) {
        let asked = j.os("followup").filter(|f| !f.trim().is_empty()).unwrap_or(j.s("raw"));
        prerequisite::unmet(text, &format!("{asked} {how}"))
    } else {
        prerequisite::unmet(text, what)
    }
}

fn finished(app: &A, j: &Row, fin: &Finish) {
    let (s, id) = (&app.store, j.i("id"));
    let text = tail(fin.text.as_deref().unwrap_or(j.s("result_text")));
    let left = Left::read(s, id);
    if left.as_ref().is_some_and(|l| l.phase == Phase::Going) {
        let outcome = if words::failed(&text) { "blocked" } else { "done" };
        s.set(&key(id), Value::Null);
        // 멈춘 까닭을 보이는 곳(threads/stopped)이 끝난 때로 이번 차례의 것인지 가린다
        let at = s.job(id).map_or(0.0, |j| j.f("finished"));
        s.set(&format!("ship_done:{id}"), json!({"at": now(), "finished": at, "outcome": outcome}));
        return;
    }
    if ["quick", "review"].contains(&j.s("kind")) {
        return;
    }
    let wish = words::wish(j.s("raw"));
    let wanted = left.filter(|l| l.phase == Phase::Want).map(|l| (l.what, l.how));
    let Some((what, how)) = words::line(&text).or(wanted).or_else(|| words::left(wish, &text)) else {
        if let Some((what, to)) =
            waiting(j, &text).filter(|(_, to)| Left::read(s, id).is_none() && !lastask::apple_waits(s, j) && !lastask::installation_listed(s, j, to, &text))
        {
            leave(s, id, &what, &to);
        }
        return;
    };
    if blocked(j, &text, &what, &how) {
        // 조건이 바뀌었다는 새 지시 전에는 승인만으로 할 수 없는 일을 다시 권하지 않는다.
        return;
    }
    let apple = review::Destination::named(&what).or_else(|| review::Destination::named(&how)).is_some();
    if (apple || words::unnamed(&what)) && lastask::apple_waits(s, j) {
        return;
    }
    let install = !apple && lastask::install_command(&text);
    if !apple && lastask::installation_listed(s, j, where_to(&what), &text) {
        return;
    }
    match j.oi("parent").filter(|p| *p > 0) {
        Some(whole) => Left { phase: Phase::Want, what, how }.save(s, whole),
        None if lastask::on(s, j)
            || install
            || apple && (lastask::has_command(&text) || review::preview(s, &s.job(id).unwrap_or_else(|| j.clone()))["ready"] == true) =>
        {
            s.set(&key(id), Value::Null);
            lastask::ship(app, j, &text, &what, &how);
        }
        None => ask(app, j, Left { phase: Phase::Asked, what, how }, wish == Some(Wish::Said)),
    }
}

/// "올릴까요" 카드를 띄운다. 이어서 고치는 동안에는 다시 묻지 않고 단추로만 둔다.
fn ask(app: &A, j: &Row, left: Left, said: bool) {
    let (s, id, what) = (&app.store, j.i("id"), left.what.clone());
    let quiet = Left::read(s, id).is_some_and(|l| l.phase == Phase::Quiet) && !said;
    // 원본에 합치지 못한 것은 아직 올릴 수 없다. 그 물음이 먼저다
    if quiet || site::mark(app, id).held {
        left.turn(Phase::Quiet).save(s, id);
        s.note_quiet(id, &format!("올릴 것이 남았어요: {what}. 결과 화면의 '올리기'로 올릴 수 있어요."));
        return;
    }
    withdraw(app, id);
    let live = words::live(&format!("{what} {}", left.how));
    let title = head(j.s("title"), 40);
    let then = if live {
        "이어서 운영 서버에 반영하고 정상 작동하는지 확인해요. 문제가 있으면 이전 버전으로 되돌려요."
    } else {
        "이 일에 이어서 바로 올리고 잘 됐는지 확인해요."
    };
    let why = if live {
        "결과물을 먼저 확인한 뒤 반영해 주세요. 변경 내용이 아직 운영 서버에 반영되지 않았어요.".to_string()
    } else {
        format!("결과물과 화면을 먼저 확인한 뒤 올려 주세요. 변경 내용은 작업 폴더에 저장돼 있고, 아직 '{what}'만 하지 않았어요. 나중에 해도 사라지지 않아요.")
    };
    let asked = if said { "올려 달라고 하셨던 일이에요. " } else { "" };
    let how = if left.how.is_empty() { String::new() } else { format!(" · {}", left.how) };
    let mut release = Value::Null;
    if let Some(dest) = review::Destination::named(&what).or_else(|| review::Destination::named(&left.how)) {
        release = review::preview(s, &s.job(id).unwrap_or_else(|| j.clone()));
        release["question"] = json!(dest.question());
    }
    let left = left.turn(Phase::Asked);
    left.save(s, id); // 카드가 뜨자마자 답할 수도 있다
    s.add_ask(NewAsk {
        kind: KIND.into(),
        title: format!("'{title}' 올릴까요"),
        what: format!("{asked}{what}{how}"),
        from: title,
        job: Some(id),
        blocking: false,
        timeout: Some(WAIT_SEC),
        cat: Some("servers".into()),
        why: Some(why),
        more: json!({
            "say": if left.how.is_empty() { "AI 가 올릴 준비를 마쳤어요." } else { &left.how },
            "does": [what],
            "if_yes": then,
            "if_no": "변경 내용은 그대로 남아 있어요. 결과 화면의 '올리기'를 누르거나 '올려'라고 하면 그때 올려요.",
            "later": true, "ship": true, "stay": true, "yes_label": "올리기", "no_label": "나중에",
            "release": release, "once":release.is_object(),
        }),
        ..Default::default()
    });
    s.note_quiet(id, &format!("올려도 되는지 확인을 요청했어요: {what}"));
}

/// 올리기 단추의 이름: 갈 곳을 알면 그것으로.
pub fn where_to(what: &str) -> &'static str {
    words::label(what).unwrap_or(KIND)
}

/// 올릴지 묻는 카드에서 올리기를 고른 뒤 말풍선에 남는 말.
pub fn please(what: &str) -> String {
    words::please(where_to(what))
}

/// 옛 plop 에서 끝난 일에 올릴 것이 남아 있었다. 다시 묻지 않고 단추로만 둔다.
pub fn leave(s: &Store, job: i64, what: &str, how: &str) {
    Left { phase: Phase::Quiet, what: what.into(), how: how.into() }.save(s, job);
}

/// 끝난 일의 결과가 아직 올리지 않았다고 하는 것(무엇, 어떻게).
pub fn told(j: &Row) -> Option<(String, String)> {
    let text = tail(j.s("result_text"));
    words::line(&text).or_else(|| words::left(words::wish(j.s("raw")), &text)).or_else(|| waiting(j, &text)).filter(|(what, how)| !blocked(j, &text, what, how))
}

/// 고치기만 하고 올리지는 않은 일인가. 미션은 큰 일이 끝날 때 보고, plop 을 고친 일은 스스로 들어간다.
fn waiting(j: &Row, text: &str) -> Option<(String, String)> {
    let whole = j.i("parent") <= 0 && !crate::own::marked(j);
    whole.then(|| words::waiting(&format!("{} {}", j.s("title"), j.s("raw")), text)).flatten().filter(|(what, to)| !blocked(j, text, what, to))
}

pub(crate) fn tail(text: &str) -> String {
    let text = words::without_review(text);
    text.chars().skip(text.chars().count().saturating_sub(TAIL)).collect()
}

fn withdraw(app: &A, job: i64) {
    for a in app.store.q("SELECT id FROM asks WHERE status='pending' AND kind=? AND job_id=?", (KIND, job)) {
        app.store.expire_ask(a.i("id"));
    }
}

/// 기다리기 전과 실제 처리 시점에 같은 작업의 같은 결과인지 확인한다.
pub(crate) fn check_review(s: &Store, a: &Row, d: &Value) -> Result<(), &'static str> {
    if a.s("kind") != KIND || d["allow"] != true {
        return Ok(());
    }
    let more = a.json("more");
    if !more["release"].is_object() {
        return Ok(());
    }
    if d["seen"] != true {
        return Err("먼저 변경 내용과 화면을 확인해 주세요.");
    }
    let j = s.job(a.i("job_id")).filter(|j| j.s("status") == "done").ok_or(review::STALE)?;
    review::check(s, &j, &more["release"])
}

/// 카드에 답하면 그 카드의 알림을 지우라는 말이 온다.
fn answered(app: &A, kind: &str, _: &str, _: &str, extra: &Value) {
    if kind != "clear" {
        return;
    }
    let ids = extra["nids"].as_array().into_iter().flatten().filter_map(|n| st(n).strip_prefix("ask-")?.parse::<i64>().ok());
    for a in ids.filter_map(|id| app.store.ask(id)).filter(|a| a.s("kind") == KIND) {
        let (s, job) = (&app.store, a.i("job_id"));
        let Some(left) = Left::read(s, job).filter(|l| l.phase == Phase::Asked) else { continue };
        match a.s("status") {
            "allowed" if check_review(s, &a, &json!({"allow":true,"seen":true})).is_err() => {
                left.turn(Phase::Quiet).save(s, job);
                s.note_quiet(job, review::STALE);
            }
            "allowed" => go(app, job, left),
            "denied" => {
                left.turn(Phase::Quiet).save(s, job);
                s.note_quiet(job, "올리기는 미뤘어요. 변경 내용은 작업 폴더에 그대로 있어요.");
            }
            "expired" => left.turn(Phase::Quiet).save(s, job),
            _ => {}
        }
        s.changed();
    }
}

/// 마지막 카드(lastask)에서 허락받았다. 이어서 시킬 말을 준다.
pub fn allow(s: &Store, job: i64, what: &str, how: &str) -> String {
    Left { phase: Phase::Going, what: what.into(), how: how.into() }.save(s, job);
    grant(job, what)
}

/// 허락받은 것을 같은 일에 이어서 올리게 한다.
fn go(app: &A, job: i64, left: Left) {
    let text = grant(job, &left.what);
    let left = left.turn(Phase::Going);
    left.save(&app.store, job);
    match work::say(app, job, &text) {
        Ok(()) => app.store.note_quiet(job, "올리기를 허용해서 이어서 올려요."),
        Err(why) => {
            left.turn(Phase::Quiet).save(&app.store, job);
            app.store.note_quiet(job, &format!("올리기를 시작하지 못했어요: {why}"));
        }
    }
}

/// 올릴 것이 남은 결과에는 맨 앞에 "올리기" 단추를 둔다.
pub fn button(s: &Store, job: i64, next: &mut Vec<Value>) {
    let Some(left) = Left::read(s, job).filter(|l| matches!(l.phase, Phase::Asked | Phase::Quiet)) else { return };
    // 일한 AI 가 어디에 올릴지까지 적은 단추를 이미 냈다. 같은 일을 하는 단추를 둘 두지 않는다
    if next.iter().any(|b| words::uploads(st(&b["label"]))) {
        return;
    }
    next.iter_mut().for_each(|b| b["primary"] = json!(false));
    let text = format!("올려 줘. 이 일에서 준비해 둔 것({})을 올리고 잘 됐는지 확인까지 해 줘.", left.what);
    let label = words::label(&left.what).or_else(|| words::label(&left.how)).unwrap_or(KIND);
    next.insert(0, json!({"id": "ship", "label": label, "do": "follow", "place": "dock", "primary": true, "text": text}));
}

pub fn decorate(app: &A, job: i64, d: &mut Value) {
    if let Some(next) = d["next"].as_array_mut() {
        button(&app.store, job, next);
    }
}

/// 카드의 "반영하지 않고 끝내기": 거두고, 결과 화면에도 단추를 두지 않는다.
fn skip(app: &A, rq: &Rq) -> Res {
    let (d, s) = (rq.json()?, &app.store);
    let asked = st(&d["ref"]).strip_prefix("ask:").and_then(|n| s.ask(n.parse().ok()?)).filter(crate::turn::card::is_ship);
    let Some(a) = asked else { return bad(404, "그 카드를 찾지 못했어요.") };
    if a.s("status") != "pending" {
        return bad(409, "이미 답한 카드예요.");
    }
    let job = a.i("job_id");
    s.set(&key(job), Value::Null);
    withdraw(app, job);
    s.note(job, "반영하지 않고 끝냈어요. 변경 내용은 작업 폴더에 그대로 있어요.");
    s.changed();
    ok()
}

fn state(app: &A, out: &mut Map<String, Value>) {
    for d in out.get_mut("done").and_then(Value::as_array_mut).into_iter().flatten().filter(|d| d["closed"].is_null()) {
        if let Some(job) = d["id"].as_i64() {
            decorate(app, job, d);
        }
    }
}

pub const PIECE: Piece = Piece { name: "shipgate", routes: |r| r.post("/guard/skip", skip), state, finished, notify: answered, ..Piece::NONE };
