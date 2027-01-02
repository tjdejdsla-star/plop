//! 한 번의 요청을 통과시키거나, 거절하거나, 카드로 묻는다. 어느 쪽이든 asks 에 한 줄 남는다.
mod wait;
use super::card::{self, Face};
use super::classify::{classify, shell_of};
use super::command::Desk;
use super::kinds::{Found, Kind, Mode};
use super::levels::{self, Facts, Level, Policy};
use super::look::Close;
use super::outbox::Seen;
use super::place::{Ground, Spot, Style};
use super::{again, caged, doing, kept, look, memory, outbox, overview, plain, pressgate, review, strong, Call, Verdict};
use crate::store::{NewAsk, Row};
use crate::util::{cut, now, st, truthy};
use crate::{app::A, conf, lastask};
use serde_json::{json, Map, Value};
use std::collections::HashMap;
pub use wait::{poll, tick, wait};

pub const BLOCKED: &str = "설정에서 금지";
const DIM: &str = "plop이 명령 내용을 모두 확인하지 못해서, 실행해도 되는지 물어요.";
const STOPPED: &str = "모두 맡기기: 안전선";
const RULED: &str = "내 기능의 규칙";
const TRYING: &str = "검토 중에는 하지 않음";
/// 답을 기다리는 동안 이만큼마다 일이 멈췄는지 본다.
const STEP: f64 = 25.0;

pub const EXPIRED: &str = "기다리는 시간 안에 답이 없어 이번에는 하지 않기로 했습니다. 이 동작 없이 할 수 있는 데까지 끝내고, 이 동작이 꼭 있어야 하는 부분만 요약에 \"확인이 필요해 하지 못한 것\"으로 한 줄 적으세요. 사용자가 할 일로 넘기지는 마세요.";
pub const REFUSED: &str = "사용자가 plop 에서 거절했습니다. 이 동작은 하지 말고, 할 수 있는 다른 방법으로 이어가거나 못 한 부분을 요약에 적으세요.";

pub struct Decision {
    pub id: i64,
    pub verdict: Verdict,
    /// Super 라서 지나간 것인가
    pub strong: bool,
}

/// 이 PC 의 자리들. 설정이 바뀌면 달라지므로 물을 때마다 새로 짓는다.
pub fn ground(app: &A, c: &Value) -> Ground {
    let env: HashMap<String, String> = std::env::vars().map(|(k, v)| (k.to_ascii_uppercase(), v)).collect();
    let blank = super::place::Spot { show: String::new(), key: String::new() };
    let mut g = Ground {
        style: Style::HERE,
        home: blank.clone(),
        work: blank.clone(),
        shop: blank,
        data: vec![],
        code: vec![],
        lent: vec![],
        open: vec![],
        blocked: c["blocked_dirs"].as_array().into_iter().flatten().filter_map(Value::as_str).filter(|s| !s.trim().is_empty()).map(str::to_string).collect(),
        hosts: ["127.0.0.1", "localhost", "0.0.0.0"].iter().map(|h| format!("{h}:{}", app.port())).collect(),
        env,
        guard: c["lifeline_guard"] != false,
        disk: true,
        procs: crate::os::processes,
    };
    let at = |g: &Ground, p: &std::path::Path| {
        let s = p.to_string_lossy();
        g.spot(None, &s).unwrap_or_else(|| g.make(s.replace('\\', "/")))
    };
    g.home = at(&g, &conf::home());
    g.work = at(&g, &conf::work_dir());
    g.shop = at(&g, &conf::workshop_dir());
    g.data = vec![at(&g, &conf::data())];
    // 프로그램 파일을 바꾸면 허용을 정하는 것 자체가 바뀐다
    if let Some(dir) = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_path_buf())) {
        let dir = at(&g, &dir);
        if !g.inside(&g.work, &dir) {
            g.data.push(dir);
        }
    }
    g.lent = vec![at(&g, &crate::extend::bundle())];
    g.open = crate::toolkit::web_dir().map(|d| at(&g, &d)).into_iter().collect();
    g.code = c["plop_src"].as_str().filter(|s| !s.trim().is_empty()).and_then(|s| g.spot(None, s)).into_iter().collect();
    g
}

/// 옛 스위치(자료 폴더의 auto-allow.txt)가 off 이거나 설정 파일이 깨졌으면 모두 묻는다.
fn all_asked() -> bool {
    conf::broken() || std::fs::read_to_string(conf::data().join("auto-allow.txt")).is_ok_and(|s| s.trim().eq_ignore_ascii_case("off"))
}

/// 금지로 둔 종류일 때 AI 에게 돌려주는 말. 지우기는 옮길 자리를 이 PC 의 길로 알려 준다.
fn blocked(g: &Ground, c: &Value, kind: Kind) -> String {
    let trash = format!("{}/{}/", g.work.show, c["trash"].as_str().unwrap_or("_정리대기"));
    card::blocked(kind, &if g.style == Style::Windows { trash.replace('/', "\\") } else { trash })
}

/// 카드를 기다리는 사이 그 종류가 금지로 바뀌었을 때의 말.
pub fn blocked_note(app: &A, ask: &Row) -> Option<String> {
    let kind = Kind::from(ask.s("cat")).filter(|_| ask.s("status") == "denied" && ask.s("note") == BLOCKED)?;
    let c = conf::get();
    Some(blocked(&ground(app, &c), &c, kind))
}

/// 한 번의 요청을 정하는 동안 쥐고 있는 것들.
struct Case<'a> {
    app: &'a A,
    call: &'a Call<'a>,
    c: std::sync::Arc<Value>,
    g: Ground,
    job: Option<Row>,
    policy: Policy,
    kind: Kind,
    how: Mode,
    sigs: Vec<String>,
    face: Face,
    raw: String,
    /// 누가 묻는가(일의 제목)
    from: String,
    /// 일이 도는 폴더
    cwd: String,
    /// 중요한 작업이라 Super 에서도 직접 확인하는 까닭
    grave: Option<String>,
    /// 위험한 것이 보인 것은 아니고 속을 다 읽지 못했나
    dim: bool,
}

pub fn decide(app: &A, call: &Call<'_>, cwd: Option<&str>) -> Decision {
    let c = conf::get();
    let g = ground(app, &c);
    decide_on(app, call, cwd, c, g)
}

/// 무엇을 하려는 것인지만 본다. 카드도 기록도 남기지 않는다.
pub fn kind_of(app: &A, call: &Call<'_>) -> Kind {
    look_at(app, call, None)
}

/// 위와 같되, 이름만이 아니라 정말 있는 파일인지와 돌리는 글의 속까지 본다.
pub fn kind_near(app: &A, call: &Call<'_>) -> Kind {
    look_at(app, call, Some(Close { store: &app.store, job: call.job, deep: 0, args: &[] }))
}

fn look_at(app: &A, call: &Call<'_>, close: Option<Close<'_>>) -> Kind {
    let c = conf::get();
    let g = ground(app, &c);
    let policy = Policy::new(&c, Level::Read);
    let cwd = call.input["cwd"].as_str().and_then(|d| g.spot(Some(&g.work), d)).unwrap_or_else(|| g.work.clone());
    classify(&Desk { g: &g, cwd: &cwd, mode: &|k| policy.mode(k), close }, call.tool, call.input).kind
}

/// 이 설정과 이 PC 에서라면 어떻게 할지.
pub fn decide_on(app: &A, call: &Call<'_>, cwd: Option<&str>, c: std::sync::Arc<Value>, g: Ground) -> Decision {
    let job = call.job.and_then(|j| app.store.job(j));
    let facts = levels::facts(&app.store, job.as_ref());
    let (case, denied) = look_into(app, call, cwd, c, g, job, &facts);
    match denied {
        Some(why) => case.record("denied", RULED, Some(why)),
        None => case.settle(),
    }
}

/// 고르거나 답해야 하는 물음. 허용할 일이 아니라서 그 AI 의 화면에서 답한다.
const THEIRS: &[&str] = &["AskUserQuestion", "ExitPlanMode", "EnterPlanMode"];

/// plop 밖에서 도는 AI 세션이 제 물음 창을 띄우기 전에 묻는 것. 설정대로 바로 허용하거나 안전선에서 거절할 것만 정하고, 나머지는 카드 없이 그 창에 맡긴다(None).
pub fn elsewhere(app: &A, call: &Call<'_>, from: String, engine: &str, cwd: &str, c: std::sync::Arc<Value>, g: Ground) -> Option<Decision> {
    let facts = Facts { engine: engine.into(), ..Facts::default() };
    let (mut case, denied) = look_into(app, call, Some(cwd), c, g, None, &facts);
    case.from = from;
    let left = match case.kind {
        _ if case.c["outside_asks"] == false => Some("설정에서 꺼 둠"),
        _ if THEIRS.contains(&call.tool) => Some("선택하거나 답해야 하는 질문"),
        Kind::Lifeline => Some("Claude·plop·원격 연결 끄기"),
        Kind::Hub => Some("plop 자신을 건드림"),
        _ if pressgate::outside(app, &case.g, call, &case.cwd) => Some("앱 화면 누르기"),
        _ => None,
    };
    if let Some(why) = left {
        case.record("passed", &format!("{}: {why}", pc!("PC 에서 직접 묻기")), None);
        return None;
    }
    if denied.is_some() {
        return Some(case.record("denied", RULED, denied));
    }
    let level = case.policy.level;
    if case.how != Mode::Allow || level < Level::Auto {
        return None;
    }
    if let Some(m) = case.stop() {
        return Some(case.record("denied", STOPPED, Some(m)));
    }
    let sure = case.kind != Kind::Unclear && (level == Level::Super || !review::wants(&case.c, case.kind));
    sure.then(|| case.record("allowed", "자동 허용", None))
}

/// 무엇을 하려는지, 설정대로면 어떻게 할지까지 읽는다. 내 기능의 규칙이 막으면 그 까닭도.
fn look_into<'a>(
    app: &'a A,
    call: &'a Call<'a>,
    cwd: Option<&str>,
    c: std::sync::Arc<Value>,
    g: Ground,
    job: Option<Row>,
    facts: &Facts,
) -> (Case<'a>, Option<String>) {
    let (level, _) = levels::effective(&c, &app.store, facts);
    let policy = Policy::new(&c, level);
    let cwd = cwd.and_then(|d| g.spot(Some(&g.work), d)).unwrap_or_else(|| g.work.clone());
    let mode = |k: Kind| policy.mode(k);
    let close = (level == Level::Super).then_some(Close { store: &app.store, job: call.job, deep: 0, args: &[] });
    let Found { mut kind, mut sigs } = classify(&Desk { g: &g, cwd: &cwd, mode: &mode, close }, call.tool, call.input);
    let told = if matches!(kind, Kind::Lifeline | Kind::Keybox | Kind::Delete | Kind::Secret) { Seen::Nothing } else { tells(app, call, &g, &cwd) };
    if told == Seen::Sends {
        (kind, sigs) = (Kind::Outbox, vec![]);
    }
    let mut how = policy.mode(kind);
    if all_asked() && matches!(how, Mode::Allow | Mode::Remember) {
        (how, sigs) = (Mode::Ask, vec![]);
    }
    let mut grave = ((level == Level::Super || told == Seen::Sends) && how != Mode::Block).then(|| strong::confirm(kind, call.tool, call.input)).flatten();
    let dim = told == Seen::Dark && how != Mode::Block && grave.is_none();
    if dim {
        grave = Some(DIM.into());
    }
    let ruled = crate::addons::rule(&app.store, call.tool, call.input);
    if let Some(r) = ruled.as_ref().filter(|r| !r.deny && how != Mode::Block) {
        grave = Some(r.why.clone());
    }
    if grave.is_some() {
        (how, sigs) = (Mode::Ask, vec![]);
    }
    let face = card::face(&g, kind, call.tool, call.input);
    let raw = call.input.to_string();
    let from = job.as_ref().map_or("plop", |j| j.s("title")).to_string();
    let case = Case { app, call, c, g, job, policy, kind, how, sigs, face, raw, from, cwd: cwd.show, grave, dim };
    (case, ruled.filter(|r| r.deny).map(|r| r.why))
}

/// 메일이나 메신저 앱을 시켜 남에게 보내는 명령인가.
fn tells(app: &A, call: &Call, g: &Ground, cwd: &Spot) -> Seen {
    let (Some(sh), Some(cmd)) = (shell_of(call.tool, call.input), call.input["command"].as_str()) else { return Seen::Nothing };
    outbox::Look { g, cwd, job: call.job, touched: &app.of::<outbox::Touched>(), front: &super::mac::front }.read(sh, cmd)
}

impl Case<'_> {
    /// 대상이 확인된 한 동작만 그 자리에서 묻는다.
    fn ask_at_the_door(mut self, by_hand: &str) -> Decision {
        if let Some(m) = self.stop().filter(|_| self.how == Mode::Allow) {
            return self.record("denied", STOPPED, Some(m));
        }
        (self.how, self.grave) = (Mode::Ask, Some(format!("{by_hand}. 결제나 제출처럼 되돌리기 어려운 일일 수 있어서 물어요.")));
        self.sigs.clear();
        if self.call.job.is_some_and(|j| caged::holds(self.app, j)) {
            return self.in_the_cage();
        }
        self.put_card()
    }

    /// 안전선에 걸리면 AI 에게 줄 말.
    fn stop(&self) -> Option<String> {
        let reads = self.call.tool != "Bash" && super::classify::READS.contains(&self.call.tool);
        levels::stop_line(&self.c, self.policy.level, self.kind, reads)
    }

    fn settle(mut self) -> Decision {
        let level = self.policy.level;
        let no = if self.how == Mode::Block { None } else { pressgate::door(self.app, &self.g, self.call, &self.cwd, level) };
        if let Some(no) = no {
            if !no.by_hand.is_empty() && !self.job.as_ref().is_some_and(|j| j.s("kind") == "review") {
                // 맡긴 일은 멈추지 않는다. 누르지 않고 사용자 몫으로 적어 둔 채 나머지를 끝까지 한다
                if let Some(j) = self.super_job().filter(|j| !caged::holds(self.app, j.i("id"))) {
                    lastask::by_hand(&self.app.store, j, &no.by_hand);
                    return self.record("denied", no.note, Some(no.say));
                }
                if level == Level::Super && no.personal {
                    if let Some(j) = self.job.as_ref().filter(|j| !caged::holds(self.app, j.i("id"))) {
                        let say = crate::choice::personal(&self.app.store, j, &no.by_hand);
                        return self.record("denied", no.note, Some(say));
                    }
                }
                return self.ask_at_the_door(&no.by_hand);
            }
            return self.record("denied", no.note, Some(no.say));
        }
        if self.how == Mode::Allow {
            if let Some(m) = self.stop() {
                return self.record("denied", STOPPED, Some(m));
            }
        }
        if self.how == Mode::Block {
            let m = blocked(&self.g, &self.c, self.kind);
            return self.record("denied", BLOCKED, Some(m));
        }
        if level >= Level::Auto && self.call.job.is_some_and(|j| caged::holds(self.app, j)) {
            return self.in_the_cage();
        }
        // 수퍼에서도 앱 전송은 일반 자동 허용·기억한 허용·다시 하기보다 먼저 검토한다.
        // 차단과 격리는 유지하고, 마지막 카드에서 받은 일회 허락만 쓴다.
        if let Some(j) = self.job.as_ref().filter(|j| j.s("kind") != "quick") {
            if let Some(dest) = super::apple_upload(self.call.tool, self.call.input, &self.cwd) {
                if dest != crate::ship::review::Destination::Unverified && lastask::take(&self.app.store, j, self.call.tool, self.call.input, &self.cwd) {
                    return self.record("allowed", "마지막 확인에서 이번만 허용", None);
                }
                return self.for_the_end(j, Some(dest));
            }
            // 함께 실행한 동작에 따라 분류가 달라져도 전체 명령이 같은 설치는 한 번만 한다.
            if super::installation_in(self.call.tool, self.call.input).is_some() {
                // 결과 카드에서 승인한 Mac 설치는 일반 명령으로 분류돼도 중복 판정 전에 허락을 쓴다.
                let local_mac = super::local_mac_install(self.call.tool, self.call.input).is_some();
                let eligible = local_mac || matches!(self.kind, Kind::Send | Kind::System) || self.super_job().is_some();
                if eligible && lastask::take(&self.app.store, j, self.call.tool, self.call.input, &self.cwd) {
                    return self.record("allowed", "마지막 확인에서 이번만 허락", None);
                }
                if lastask::install_sent(&self.app.store, j, self.call.tool, self.call.input, &self.cwd) {
                    return self.record("denied", "이미 확인한 설치", Some("설치를 반복하지 말고 앞선 실행 결과를 확인하세요.".into()));
                }
                if let Some(why) = lastask::install_mismatch(&self.app.store, j, self.call.tool, self.call.input, &self.cwd) {
                    return self.record("denied", "허용한 설치와 요청이 달라요", Some(why));
                }
                // 원본을 갱신하는 설치는 보고 전에 바로 요청해도 같은 한 번의 허락을 거친다.
                if local_mac && self.super_job().is_some() {
                    return self.for_the_end(j, None);
                }
            }
        }
        if self.how == Mode::Allow {
            if level == Level::Super && self.beyond() {
                return self.record("allowed", kept::PASSED, None);
            }
            if level != Level::Auto || !review::wants(&self.c, self.kind) {
                return self.record("allowed", "자동 허용", None);
            }
            if let Some(d) = self.reviewed() {
                return d;
            }
            self.how = Mode::Ask; // 검토 AI 의 판단이 안 서면 사람에게
        }
        if self.super_job().is_some_and(|j| lastask::take(&self.app.store, j, self.call.tool, self.call.input, &self.cwd)) {
            return self.record("allowed", "마지막 확인에서 이번만 허용", None);
        }
        if let Some(d) = self.remembered() {
            return d;
        }
        // 답이 없어 건너뛴 바로 그 동작을 사람이 '다시 하기'로 허락했다
        if self.call.job.is_some_and(|j| again::take(&self.app.store, j, self.call.tool, self.call.input)) {
            return self.record("allowed", "사람이 '다시 하기'로 이번만 허용", None);
        }
        match self.super_job() {
            Some(j) => self.for_the_end(j, None),
            None => self.put_card(),
        }
    }

    fn super_job(&self) -> Option<&Row> {
        self.job.as_ref().filter(|j| lastask::fits(self.policy.level, j))
    }

    /// 묻는 대신 하지 않고 적어 둔다.
    fn for_the_end(&self, j: &Row, apple: Option<crate::ship::review::Destination>) -> Decision {
        let (title, more) = self.words();
        let more = Value::Object(more);
        let d = lastask::Deed {
            title: &title,
            ask: st(&more["plain"]["text"]),
            why: &plain::meant(st(&more["say"]), j),
            line: st(&more["plain"]["line"]),
            detail: if truthy(&more["detail"]) { st(&more["detail"]) } else { &self.face.what },
            apple,
            out: self.kind == Kind::Outbox || more["plain"]["out"] == true || apple.is_some(),
            grave: self.kind == Kind::Delete,
            dim: self.dim,
            blind: lastask::blind(j),
            ..lastask::Deed::new(self.call.tool, self.call.input, &self.cwd)
        };
        let (say, kept) = lastask::defer(self.app, j, &d);
        self.record("denied", if kept { lastask::NOTE } else { "지금은 하지 않음" }, Some(say))
    }

    /// 가둔 채 돌려 보는 검토(caged)의 동작.
    fn in_the_cage(self) -> Decision {
        let sure = self.how == Mode::Allow && (self.policy.level == Level::Super || !review::wants(&self.c, self.kind));
        if self.grave.is_none() && (sure || caged::free(self.kind)) {
            return self.record("allowed", "자동 허용", None);
        }
        self.record("denied", TRYING, Some(caged::NOT_NOW.into()))
    }

    /// Super 라서 지나가는 것인가: Auto 였으면 묻거나 막았거나, 지금 있는 것을 지운다. 그렇다면 고치거나 지울 것의 사본부터 남긴다.
    fn beyond(&mut self) -> bool {
        let Some(job) = self.call.job else { return false };
        let auto = Policy::new(&self.c, Level::Auto);
        let cwd = self.g.make(self.cwd.clone());
        let d = Desk { g: &self.g, cwd: &cwd, mode: &|k| auto.mode(k), close: None };
        let kind = classify(&d, self.call.tool, self.call.input).kind;
        let reads = super::classify::READS.contains(&self.call.tool);
        let held = auto.mode(kind) != Mode::Allow || levels::stop_line(&self.c, Level::Auto, kind, reads).is_some();
        let (spots, rubs) = look::at_stake(&d, self.call.tool, self.call.input);
        if !held && !rubs {
            return false;
        }
        kept::keep(job, &spots);
        self.kind = if rubs { Kind::Delete } else { kind };
        true
    }

    /// Auto: 조심할 일은 검토 AI 가 먼저 본다.
    fn reviewed(&self) -> Option<Decision> {
        if memory::pass_take(&self.app.store, self.call.tool, &self.raw) {
            return Some(self.record("allowed", "사람이 이번만 허용(검토 AI 가 막았던 동작)", None));
        }
        let said = review::judge(self.app, &self.c, self.job.as_ref(), self.kind, self.call.tool, self.call.input)?;
        Some(match said {
            Ok(why) => self.record("allowed", &format!("검토 AI: {}", cut(&why, 80)), None),
            Err(why) => {
                let m = format!("검토 AI 가 위험하다고 봐서 하지 않았어요: {}. 다른 길로 이어 가고, 꼭 필요하면 결과 글에 한 줄 적어 두세요.", cut(&why, 200));
                self.record("denied", &format!("검토 AI: {}", cut(&why, 80)), Some(m))
            }
        })
    }

    /// 전에 허용해 둔 것이면 지나간다.
    fn remembered(&mut self) -> Option<Decision> {
        let store = &self.app.store;
        if self.how == Mode::Remember && !self.sigs.is_empty() {
            if self.call.job.is_some_and(|j| memory::granted(store, j, &self.sigs)) {
                return Some(self.record("allowed", "이 일 동안 허용", None));
            }
            if memory::known_all(store, &self.sigs) {
                memory::touch(store, &self.sigs);
                return Some(self.record("allowed", "기억한 허락", None));
            }
            let new = memory::missing(store, &self.sigs);
            self.face.what = self.face.what.chars().take(330).collect::<String>() + &card::hint(&new);
        } else {
            self.sigs.clear();
        }
        // 늘 묻는 종류를 "이 일 동안" 허용해 둔 일
        let whole = [format!("cat:{}", self.kind.public().id())];
        let free = self.grave.is_none() && self.sigs.is_empty() && self.kind != Kind::Unclear;
        (free && self.call.job.is_some_and(|j| memory::granted(store, j, &whole))).then(|| self.record("allowed", "이 일 동안 허용", None))
    }

    /// 이 동작을 풀어 쓴 (물음 한 문장, 카드에 실을 것).
    fn words(&self) -> (String, Map<String, Value>) {
        let mut more = card::explain(&self.g, self.kind, self.call.tool, self.call.input);
        let say = more.get("say").and_then(Value::as_str).unwrap_or("").to_string();
        let doing = plain::doing(self.job.as_ref());
        let at = plain::Scene { app: Some(self.app), g: &self.g, kind: self.kind, cwd: &self.cwd, say: &say, doing: &doing };
        let Some(p) = plain::make(&at, self.call.tool, self.call.input) else { return (self.face.title.clone(), more) };
        more.insert("plain".into(), p.json());
        (p.text, more)
    }

    fn put_card(self) -> Decision {
        let (title, mut more) = self.words();
        let mut kind = self.face.kind.clone();
        if self.grave.is_some() {
            kind = strong::IMPORTANT.into();
            more.insert("yes_label".into(), json!("이번만 허용"));
            more.insert("no_label".into(), json!("거절"));
            more.insert("once".into(), json!(true));
        }
        let why = self.grave.clone().unwrap_or_else(|| card::why(self.kind, self.how, &self.sigs));
        let id = self.app.store.add_ask(NewAsk {
            kind,
            title,
            what: self.face.what.clone(),
            from: self.from.clone(),
            job: self.call.job,
            tool: Some(self.call.tool.into()),
            input: self.call.input.clone(),
            timeout: Some(self.wait() as f64 * 60.0),
            sig: self.sig(),
            cat: Some(self.kind.public().id().into()),
            why: Some(why),
            more: Value::Object(more),
            ..NewAsk::default()
        });
        Decision { id, verdict: Verdict::Ask(id), strong: false }
    }

    fn wait(&self) -> i64 {
        overview::wait_for(self.app, &self.c, self.job.as_ref())
    }

    fn sig(&self) -> Option<String> {
        (!self.sigs.is_empty()).then(|| self.sigs.join("\n"))
    }

    /// 묻지 않고 정한 것도 기록에 한 줄 남긴다.
    fn record(&self, status: &str, note: &str, deny: Option<String>) -> Decision {
        let t = now();
        // 묻지 않은 동작은 일의 기록과 허용 내역에 같은 이름을 쓴다. 세부 내용은 원래 입력에 남긴다.
        let what = doing::service_step(self.call.tool, self.call.input).unwrap_or(&self.face.what);
        let id = self.app.store.ins(
            "INSERT INTO asks(job_id,kind,title,what,frm,mac,status,tool_name,tool_input,note,blocking,created,decided,sig,cat) VALUES(?,?,?,?,?,0,?,?,?,?,1,?,?,?,?)",
            rusqlite::params![self.call.job, self.face.kind, self.face.title, what, self.from, status, self.call.tool, self.raw, note, t, t, self.sig(), self.kind.public().id()],
        );
        // 마지막 카드에 적어 둔 것은 거기서 쉬운 말로 남겼다
        if let Some(j) = self.call.job.filter(|_| note != lastask::NOTE) {
            self.app.store.note_quiet(j, &card::noted(note, &doing::of(&self.g, self.call.tool, self.call.input, what)));
        }
        let strong = self.policy.level == Level::Super && status == "allowed";
        Decision { id, verdict: deny.map_or(Verdict::Allow, Verdict::Deny), strong }
    }
}
