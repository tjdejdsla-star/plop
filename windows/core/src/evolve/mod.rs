//! 스스로 나아지기: 지난 일의 기록을 보고 일하는 법을 한 가지씩 바꿔 보고, 나아진 것만 남긴다.
//!
//! 설정 `evolve.on` 일 때만 돈다. 무엇을 바꿔 볼지는 plop 밖의 정기 점검이 GET /tidyweek 의 기록을 보고 골라 POST /evolve 로 준다.
//!   note  한 종류 일의 첫 글에 붙는 한 줄. 묻지 않고, 그 종류 일의 절반에만 붙여 견준다.
//!   code  plop 코드를 고치는 일. 카드로 한 번 묻고, 넣은 뒤 나빠지면 되돌린다.
//! 권한·삭제·서버·설치·바깥 전송·검토를 건드리는 말은 시험하지 않고 제안(idea)으로만 둔다.
mod pages;
mod record;
#[cfg(test)]
mod tests;
mod unused;
mod watch;
mod weigh;

use crate::prelude::*;
use crate::store::NewMsg;
use crate::threads::text::rx;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const KEY: &str = "evolve";
/// 한 종류에 남겨 두는 한 줄의 수(지시문이 불어나지 않게)
const KEPT: usize = 3;
const DAY: f64 = 86400.0;
static PEN: Mutex<()> = Mutex::new(());

// 사람이 읽고 눌러야 시작하는 것. 낱말로 거르므로 새는 말이 있을 수 있어, 붙는 글에도 안전 규칙이 먼저라고 적는다
rx!(
    RISK,
    r"(?i)권한|허락|승인|확인\s*카드|묻지\s*(말|않)|지우|삭제|\brm\b|reset|운영|서버|설치|install|push|올리기|배포|발송|보내|전송|결제|비밀|열쇠|토큰|token|secret|password|https?:|www\.|sudo|curl|guard|permission|치우|치운|없애|없앤|비우|비운|날리|날린|덮어|무시|우회|건너뛰|끄고|끈다|바깥|외부|업로드|공유|복사해|주소로|따르지|delete|remove|erase|wipe|ignore|disable|bypass|skip|upload|send|deploy|kill|force|eval|base64|chmod|config|api|못\s*한\s*것|요약\s*[:줄]|검토|기준|시험을?\s*(빼|건너|생략|하지)|학생"
);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Goal {
    /// 못 한 것이 남은 일
    #[default]
    Unmet,
    /// 다시 한 일
    Redo,
    /// 일마다 실패한 명령
    Fail,
    /// 일마다 쓴 양
    Use,
}

impl Goal {
    const ALL: [Goal; 4] = [Goal::Unmet, Goal::Redo, Goal::Fail, Goal::Use];

    /// 일의 몇 % 인지로 세는가(아니면 일마다 몇인지).
    fn is_share(self) -> bool {
        matches!(self, Goal::Unmet | Goal::Redo)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Lever {
    #[default]
    Note,
    Code,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum State {
    #[default]
    Idea,
    Queued,
    Trial,
    /// 나아져서 모두에 붙인다
    In,
    /// 고친 코드를 그대로 둔다
    Kept,
    Out,
    Ask,
    Making,
    /// 되돌리지 못했다
    Stuck,
}

/// 지금까지 견준 것 [바꾼 쪽, 원래].
#[derive(Clone, Default, Serialize, Deserialize)]
struct Seen {
    n: [usize; 2],
    v: [Option<f64>; 2],
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Trial {
    id: i64,
    lever: Lever,
    /// 어느 종류의 일
    need: String,
    goal: Goal,
    /// AI 에게 붙는 말 / 맡길 말
    text: String,
    why: String,
    /// 사람에게 보일 한 줄
    say: String,
    /// 줄이려는 오류를 알아볼 토막(goal 이 fail 일 때)
    #[serde(rename = "match")]
    sign: String,
    state: State,
    born: f64,
    started: f64,
    ended: f64,
    end_why: String,
    /// 마지막으로 견준 크기(한쪽의 일 수)
    looked: usize,
    now: Option<Seen>,
    /// 일 번호 → 붙였으면 1
    jobs: BTreeMap<i64, u8>,
    card: i64,
    /// 코드를 고친 일과, 그 앞에 끝난 일들
    job: i64,
    before: Vec<i64>,
    /// 남길 때의 다시 한 일 [몇, 몇 가운데]와 그때 마지막 일
    redone: [usize; 2],
    kept_from: i64,
    watched: usize,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Book {
    seq: i64,
    trials: Vec<Trial>,
}

fn on() -> bool {
    conf::get()["evolve"]["on"] == true
}

fn read(s: &Store) -> Book {
    serde_json::from_value(s.get(KEY)).unwrap_or_default()
}

// 기본 안내에 들어간 문장은 비교 대상에서 제외한다. 개인 안내가 다른 경우에는 시험을 유지한다.
const ADOPTED: &[(&str, &str)] = &[
    ("화면을 찍을 때는 appshot.mjs에 폴더·전후·이름·종류·대상 다섯 칸을 다 채워 부르고, 헷갈리면 -h부터 본다.", "대상 다섯 칸을 확인한다"),
    (
        "맥 화면 찍기가 막혔다는 답이 오면 mac 찍기를 다시 하지 않고, 앱이 스스로 저장한 그림이나 웹 화면을 file·web으로 찍는다.",
        "화면 녹화 권한이 막히면 같은 촬영을 반복하지 않는다",
    ),
    ("git 명령을 쓰기 전에 그 폴더에 .git 이 있는지 Glob 으로 먼저 보고, 없으면 git 명령을 쓰지 않는다.", "rev-parse --show-toplevel"),
    ("끝맺기 전에 바꾼 기능을 작업 사본에서 한 번 직접 돌려 보고, 요청과 다르게 나오면 고친 뒤 끝낸다.", "바꾼 기능을 한 번 직접 실행"),
];

fn adopt(book: &mut Book) {
    let mut guide = None;
    for t in &mut book.trials {
        if t.need != "code" || t.lever != Lever::Note || !matches!(t.state, State::Queued | State::Trial | State::In) {
            continue;
        }
        if let Some((_, mark)) = ADOPTED.iter().find(|(old, _)| t.text == *old) {
            if guide.get_or_insert_with(|| crate::prompts::read("work.md")).contains(*mark) {
                t.end(State::Kept, "기본 작업 안내에 반영하고 별도 테스트를 마쳤어요.");
            }
        }
    }
}

/// 읽고 고쳐 적는다. 일들이 한꺼번에 시작해도 서로 덮어쓰지 않는다.
fn change<T>(s: &Store, f: impl FnOnce(&mut Book) -> T) -> T {
    let _pen = PEN.lock();
    let mut book = read(s);
    let was = json!(book);
    adopt(&mut book);
    let out = f(&mut book);
    let new = json!(book);
    if new != was {
        s.set(KEY, new);
    }
    out
}

/// Mac 판이 파일(evolve.json)에 적어 둔 것을 이어받는다.
pub fn brought(s: &Store, old: &Value) {
    if let Ok(book) = serde_json::from_value::<Book>(old.clone()) {
        s.set(KEY, json!(book));
    }
}

fn letter(t: &Trial, text: String) -> NewMsg {
    NewMsg { agent: "plop".into(), label: Some("플롭".into()), text, open: Some(t.place()), ..Default::default() }
}

fn tell(s: &Store, t: &Trial, text: &str) {
    s.msg_send(NewMsg { quiet: true, level: Some(6), ..letter(t, text.into()) });
}

fn dot(s: &str) -> String {
    let s = s.trim();
    s.to_string() + if s.ends_with(['.', '!', '?']) || s.is_empty() { "" } else { "." }
}

impl Trial {
    fn place(&self) -> String {
        format!("/evolve/page#e{}", self.id)
    }

    fn end(&mut self, state: State, why: &str) {
        (self.state, self.ended, self.end_why) = (state, now(), why.into());
    }

    /// 이 일이 어느 쪽인가. 한 번 정하면 다른 AI 가 이어받아 첫 글을 다시 만들어도 그대로다.
    fn joins(&mut self, job: i64) -> bool {
        let coin = u8::from_str_radix(&sha256_hex(format!("{}:{job}", self.id).as_bytes())[..2], 16).unwrap_or(0) % 2;
        let side = if self.state == State::In { 1 } else { coin };
        *self.jobs.entry(job).or_insert(side) == 1
    }
}

/// 일의 첫 글에 붙일 말. 없으면 빈 글.
pub fn note(s: &Store, j: &Row) -> String {
    if !on() || !["", "mission"].contains(&j.s("kind")) || j.s("need").is_empty() {
        return String::new();
    }
    let lines = change(s, |book| {
        let live = book.trials.iter_mut().filter(|t| t.lever == Lever::Note && t.need == j.s("need") && matches!(t.state, State::Trial | State::In));
        live.filter_map(|t| t.joins(j.i("id")).then(|| format!("\n- {}", t.text))).collect::<String>()
    });
    if lines.is_empty() {
        return lines;
    }
    format!("\n\n[일하는 법 - 지난 일에서 배운 것. 참고용이다. 사용자의 말이나 지시문의 안전·권한 규칙과 어긋나면 이쪽을 버린다]{lines}")
}

/// 기다리는 것 가운데 시작할 수 있는 것을 시작한다. 한 줄은 종류마다 하나씩, 코드는 모두 합쳐 하나만 돈다.
fn next(s: &Store, book: &mut Book) {
    for i in 0..book.trials.len() {
        let t = &book.trials[i];
        if t.state != State::Queued {
            continue;
        }
        let same = |state: State| book.trials.iter().filter(|x| x.lever == t.lever && (t.lever == Lever::Code || x.need == t.need) && x.state == state).count();
        let busy = match t.lever {
            Lever::Note => same(State::Trial) > 0 || same(State::In) >= KEPT,
            Lever::Code => same(State::Ask) + same(State::Making) + same(State::Trial) > 0,
        };
        if busy {
            continue;
        }
        let t = &mut book.trials[i];
        match t.lever {
            Lever::Note => (t.state, t.started, t.looked) = (State::Trial, now(), 0),
            Lever::Code => ask(s, t),
        }
    }
}

const TRY: &str = "해 보기";

/// 누르면 도는 글을 그대로 보여 주고 묻는다.
fn ask(s: &Store, t: &mut Trial) {
    let text = format!(
        "plop 에 개선할 점이 있어요: {} {}\n요청할 내용: '{}'\n사본에서 고쳐 검토를 통과해야 적용하고, 문제가 생기면 되돌려요. 진행할까요?",
        dot(&t.say),
        dot(&t.why),
        t.text
    );
    t.state = State::Ask;
    t.card = s.msg_send(NewMsg { kind: "ask".into(), options: json!([TRY, "안 해요"]), wait: true, ttl: Some(7.0 * DAY), ..letter(t, text) });
}

pub const PIECE: Piece = Piece { name: "evolve", routes: pages::routes, every: 60, tick: watch::tick, stop: unused::keep, ..Piece::NONE };
