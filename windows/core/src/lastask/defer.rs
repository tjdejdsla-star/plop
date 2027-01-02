//! 하는 동안: 카드로 물었을 동작을 하지 않고 적어 두고, 마지막 카드에서 허락받은 동작은 한 번 지나가게 한다.
use super::print::Act;
use super::{alone, install, leaves, ok_key, Item, Rec, Sent, Ship, MARK, NOTE};
use crate::permissions::{self, plain};
use crate::prelude::*;
use crate::site::rec::{self, owner};
use crate::threads::text::rx;
use crate::{engines, ship, work};

const OK_FOR: f64 = 86400.0;
/// 카드에 다 보일 수 있는 만큼만 적는다. 넘으면 자르지 않고 적지 않는다
const MOST: usize = 30;
const LONG: usize = 4000;
const ALL_LONG: usize = 24000;
const DIM: usize = 40;

const SAID: &str = "이 동작은 지금 하지 않는다. plop 이 적어 두었고, 일이 다 끝난 뒤 사용자에게 다른 것과 함께 한 번에 여쭌다. 다른 명령이나 다른 길로 돌아가서 하지 않는다. 이 동작 바로 앞까지 준비해 두고 나머지 일을 끝까지 한다. 허락을 받으면 이 대화에 이어서 똑같은 동작을 다시 시킨다. 그때까지 이 동작이 여는 파일은 바꾸지 않는다.";
const FULL: &str = " 적어 둔 것이 너무 많아 이 동작은 적지 못했다. 결과의 '못 한 것:' 에 적는다.";
const FOLDER: &str = "어느 폴더에서 하는지 알 수 없어 적어 두지 못했다. 명령 맨 앞에 `cd /절대/경로 && ` 를 붙여(파일 자리를 전체 경로로 적었어도 붙인다) 같은 명령을 한 번 다시 시도하면, 실행하지 않고 적어 두었다가 일이 끝난 뒤 사용자에게 한 번에 여쭌다.";
const LITERAL: &str = "이 동작은 지금 하지 않는다. 파일 자리에 변수가 있어 무엇을 여는지 비교할 수 없어 적어 두지 못했다. 변수 대신 전체 경로를 글자 그대로 적어 한 번 다시 시도하면, 실행하지 않고 적어 두었다가 일이 끝난 뒤 사용자에게 한 번에 여쭌다. 그렇게 적을 수 없으면 결과의 '못 한 것:' 에 적는다.";
const TOO_LONG: &str = "이 동작은 지금 하지 않는다. 너무 길어서 사용자에게 다 보여 줄 수 없어 적어 두지도 못했다. 같은 일을 짧은 동작 여러 개로 나눠 하나씩 다시 시도한다. 나눌 수 없으면 결과의 '못 한 것:' 에 적는다.";
const SPLIT: &str = "이 동작은 지금 하지 않았다. 위험한 것이 보여서가 아니라 plop 이 이 명령 속을 다 읽지 못해서다. 명령을 하나씩 나누고 변수나 $( ) 대신 실제 값과 전체 경로를 적어 속이 보이게 다시 내면 똑같은 검사를 다시 받는다. 나눠도 막히는데 꼭 필요하면 같은 명령을 글자 그대로 한 번 더 낸다. 그러면 적어 두었다가 일이 끝난 뒤 사용자에게 여쭌다. 보내기, 지우기, 비밀 파일로 막힌 동작은 나눠서 다시 내지 않는다.";
const CHECKER: &str = "검토하는 중에는 하지 않는 동작이다. 하지 않은 것으로 보고 나머지를 검토한다.";

/// 올리는 명령을 적는 꼴. 결과 글의 '올리기:' 줄 아래에 온다
macro_rules! ship_how {
    () => {
        "올리기 명령: cd /절대/경로 && (실행할 명령 그대로, 줄임표나 빈칸 채우기 없이)\nplop 이 이 줄들을 마지막 카드에 보여 주고, 허락하면 글자 그대로 한 번씩 시킨다. 적힌 것과 한 글자라도 다른 명령은 다시 여쭤야 한다."
    };
}
pub const SHIP_NOTE: &str = concat!(
    "\n- 이 일은 [Super] 다. 올리는 명령을 이미 시도해서 plop 이 적어 두었으면 '올리기:' 줄을 쓰지 않는다. 아직 시도하지 않은 올리기가 있을 때만 '올리기:' 줄을 쓰고, 바로 아래에 명령을 순서대로 한 줄에 하나씩 적는다(실행하지 않는다).\n",
    ship_how!()
);

rx!(SHIP_CMD, r"(?m)^\s*(?:[-*]\s*)?올리기 명령\s*[:：]\s*(.+)$");
// 하지 않고도 다 끝나 여쭐 까닭이 없어진 것. 번호는 적어 둘 때 plop 이 준다
rx!(SPARE, r"(?m)^\s*(?:[-*]\s*)?(?:\*\*)?필요\s*없음(?:\*\*)?\s*[:：]\s*(.+)$");
rx!(ID, r"\ba\d+\b");
// 명령이 도는 폴더를 스스로 밝혔나
rx!(PLACED, r#"(?i)^\s*\(?\s*(?:cd|chdir|pushd|sl|set-location)\s+(?:/d\s+)?["']?(?:[/~\\]|[a-z]:)"#);

/// 하려던 동작 하나.
#[derive(Clone, Copy)]
pub struct Deed<'a> {
    pub tool: &'a str,
    pub input: &'a Value,
    pub cwd: &'a str,
    pub title: &'a str,
    /// plop 이 지은 물음(… 도 될까요?). 제목이 AI 의 글일 수 있으면 비워 둔다
    pub ask: &'a str,
    pub line: &'a str,
    /// AI 가 적은 까닭
    pub why: &'a str,
    pub detail: &'a str,
    /// 이 컴퓨터 밖으로 나가나
    pub out: bool,
    pub(crate) apple: Option<ship::review::Destination>,
    /// 잃는 것이 있나
    pub grave: bool,
    /// 위험한 것이 보인 것은 아니고 속을 다 읽지 못했나
    pub dim: bool,
    /// 명령이 실제로 도는 폴더를 모르나
    pub blind: bool,
    /// 도구 입력을 그대로 보여 줄 수 없을 때, AI 에게 어떻게 다시 하라고 할지
    pub redo: &'a str,
}

impl<'a> Deed<'a> {
    pub fn new(tool: &'a str, input: &'a Value, cwd: &'a str) -> Deed<'a> {
        Deed { tool, input, cwd, title: "", ask: "", line: "", why: "", detail: "", out: false, apple: None, grave: false, dim: false, blind: false, redo: "" }
    }

    /// 카드에 보일 전부. 풀이는 줄인 것일 수 있어 입력을 그대로 덧붙인다. 허락할 것을 다 볼 수 있어야 한다.
    fn shown(&self, act: &Act<'_>) -> String {
        let raw = match act.line() {
            _ if !self.redo.is_empty() => String::new(),
            Some((_, cmd)) => cmd.trim().to_string(),
            None => serde_json::to_string_pretty(self.input).unwrap_or_default(),
        };
        if self.detail.contains(&raw) {
            self.detail.into()
        } else {
            format!("{}\n{raw}", self.detail).trim().into()
        }
    }
}

/// 명령이 실제로 도는 폴더를 모르는 AI 인가. Claude 는 cd 로 옮긴 자리를 알려 주지 않는다.
pub fn blind(j: &Row) -> bool {
    engines::get(j.s("engine")).is_none_or(|e| e.kind() == "claude_code")
}

fn named(title: &str) -> String {
    head(plain::noun(title).trim_end_matches('?').trim(), 80)
}

/// 동작을 하지 않고 적어 둔다. AI 에게 줄 말과, 적어 두었는지를 준다.
pub fn defer(app: &A, j: &Row, d: &Deed<'_>) -> (String, bool) {
    let (s, id, act) = (&app.store, j.i("id"), Act::new(d.tool, d.input, d.cwd));
    let no = |say: &str| (say.to_string(), false);
    if j.s("kind") == "review" || permissions::trying(app, id) {
        return no(CHECKER);
    }
    if let Some((_, cmd)) = act.line() {
        if d.blind && !PLACED.is_match(cmd) && !act.anywhere() {
            return no(FOLDER);
        }
        if act.hidden() {
            return no(LITERAL);
        }
    }
    let (root, fp, shown) = (owner(j), act.mark(), d.shown(&act));
    let installation = install::key(d.tool, d.input, d.cwd);
    let apple = d.apple.or_else(|| permissions::apple_upload(d.tool, d.input, d.cwd));
    let title = if d.ask == SHIP_ASK { named(d.title) } else { apple.map_or_else(|| named(d.title), |a| a.label().to_owned()) };
    let told;
    {
        let _one = alone();
        let mut rec = Rec::load(s, root);
        if d.dim && !rec.dim.contains(&fp) {
            // 나눠서 보이게 다시 낼 기회를 한 번 준다. 똑같이 또 오면 적어 둔다
            rec.dim.push(fp);
            rec.dim.drain(..rec.dim.len().saturating_sub(DIM));
            rec.save(s, root);
            return no(SPLIT);
        }
        // 허락한 한 번을 다시 실행하거나 새 카드로 되살리지 않는다.
        if permissions::installation_in(d.tool, d.input).is_some() {
            if Sent::used(s, root).seen(&fp, installation.as_ref()) {
                return no("설치를 반복하지 말고 앞선 실행 결과를 확인하세요.");
            }
            if let Some(why) = install::explain(leaves(s, root).values(), d.tool, d.input, installation.as_ref()) {
                return no(&why);
            }
        }
        if rec.sent.fp.contains(&fp) && apple.is_some() {
            return no("방금 한 번 허락받은 전송이에요. 다시 전송하지 말고 앞선 실행 결과를 확인하세요. 막힌 이유는 '못 한 것:'에 적어 주세요.");
        }
        if let Some(x) = rec.items.iter().find(|x| x.fp == fp || installation.is_some() && x.install() == installation) {
            return (said(x), true);
        }
        if rec.items.len() >= MOST {
            return no(&format!("{SAID}{FULL}"));
        }
        let size = |t: &str| t.chars().count();
        if size(&shown) > LONG || rec.items.iter().map(|x| size(&x.detail)).sum::<usize>() + size(&shown) > ALL_LONG {
            return no(TOO_LONG);
        }
        let item = Item {
            id: rec.next('a'),
            fp,
            tool: d.tool.into(),
            input: d.input.clone(),
            cwd: d.cwd.into(),
            job: id,
            apple,
            out: d.out || apple.is_some(),
            redo: d.redo.into(),
            grave: d.grave,
            title: title.clone(),
            ask: d.ask.into(),
            line: head(&plain::stack(&d.line.lines().map(one_line).collect::<Vec<_>>()), 240),
            why: head(&one_line(d.why), 120),
            detail: shown,
            at: now(),
        };
        told = said(&item);
        rec.items.push(item);
        rec.save(s, root);
    }
    s.note_quiet(id, &format!("{NOTE}: {title}"));
    (told, true)
}

/// 적어 둔 뒤 AI 에게 줄 말. 보기만 하려던 것처럼 나가지도 잃지도 않는 것은, 없이도 일이 끝났으면 거둘 수 있다.
fn said(x: &Item) -> String {
    if x.apple.is_some() {
        return format!(
            "{SAID} 지금 만든 판의 변경 내용을 '바뀐 것:'에, 검토할 앱 화면을 '보여 줄 것:'에 적는다. 화면과 설명을 보고 결정할 수 있게 전송은 기다린다. 등록이나 로그인이 안 된 경우 '못 한 것:'에 적고 다시 시도하지 않는다."
        );
    }
    if x.spare() {
        format!(
            "{SAID} 이 동작을 하지 않고도 부탁받은 것을 다 끝냈으면 결과 끝에 '필요 없음: {}' 한 줄을 적는다. 그러면 plop 이 사용자에게 묻지 않고 거둔다.",
            x.id
        )
    } else {
        SAID.into()
    }
}

impl Item {
    /// 묻지 않고 거두어도 되는가. 밖으로 나가는 것과 잃는 것은 사용자가 정한다.
    fn spare(&self) -> bool {
        !self.out && !self.grave
    }
}

/// AI 가 결과에 '필요 없음:' 으로 적은 것을 거둔다.
pub(super) fn drop_spare(s: &Store, rec: &mut Rec, j: &Row) {
    if rec.items.is_empty() {
        return;
    }
    let names = |j: &Row, id: &str| SPARE.captures_iter(j.s("result_text")).any(|m| ID.find_iter(&m[1]).any(|x| x.as_str() == id));
    let kids = s.children(j.i("id"));
    // 번호는 차례마다 처음부터 다시 매겨질 수 있다. 앞 차례에 끝난 갈래가 적은 번호는 이번 물음이 아니다
    let dropped = |x: &Item| names(j, &x.id) || kids.iter().any(|k| k.f("finished") >= x.at && names(k, &x.id));
    rec.items.retain(|x| !(x.spare() && dropped(x)));
}

/// plop 이 이 일에 연 가지들.
fn own(root: i64) -> Vec<String> {
    rec::load(root).sites.into_iter().map(|s| s.branch).collect()
}

/// 마지막 카드에서 허락한 바로 그 동작인가. 맞으면 그 허락을 쓰고 없앤다.
pub fn take(s: &Store, j: &Row, tool: &str, input: &Value, cwd: &str) -> bool {
    let root = owner(j);
    let pending = leaves(s, root);
    if pending.is_empty() {
        return false;
    }
    let act = Act::new(tool, input, cwd);
    let fp = act.mark();
    // 이전 판에서 승인하고 아직 실행하지 않은 설치도 당시의 명령과 파일을 그대로 대조한다.
    let old = pending.get(&fp).is_none() && permissions::local_mac_install(tool, input).is_some();
    let key = if old { act.fingerprint(false) } else { fp.clone() };
    let Some(got) = pending.get(&key) else { return false };
    if got.until <= now() || (got.heads != act.heads(&own(root)) && !act.matches_old_install(got, old)) {
        return false;
    }
    let usage = install::usage(&got.x);
    // 대조하는 동안 다른 요청이 먼저 허용을 썼거나 차례가 끝났을 수 있다.
    let _one = alone();
    let mut all = leaves(s, root);
    if got.until <= now() || all.get(&key) != Some(got) {
        return false;
    }
    if let Some((to, keys)) = usage {
        if got.install.is_some() && keys.first() != got.install.as_ref() {
            return false;
        }
        if !install::remember(s, root, fp, to, keys) {
            return false;
        }
    }
    all.remove(&key);
    if all.is_empty() {
        s.del(&ok_key(root));
    } else {
        s.set(&ok_key(root), json!(all));
    }
    true
}

/// 고른 동작을 한 번씩만 허락한다. 적어 둔 뒤 파일이 바뀌었으면 옛 지문이라 통하지 않고, 다시 마지막 카드로 간다.
pub(super) fn grant(s: &Store, root: i64, items: &[Item]) {
    let (until, own) = (now() + OK_FOR, own(root));
    if items.is_empty() {
        s.del(&ok_key(root));
        return;
    }
    let mut rec = Rec::load(s, root);
    // 앞 판에서 이미 같은 설치를 여러 번 적어 뒀어도 한 명령에만 허락을 준다.
    let unique = items.iter().filter_map(|x| {
        let install = x.install();
        if let Some(key) = &install {
            if rec.sent.installs.contains(key) {
                return None;
            }
            rec.sent.installs.push(key.clone());
        }
        let heads = Act::new(&x.tool, &x.input, &x.cwd).heads(&own);
        Some((x.fp.clone(), json!({"until": until, "heads": heads, "install": install, "x": x})))
    });
    s.set(&ok_key(root), Value::Object(unique.collect()));
    rec.sent.fp.extend(items.iter().map(|x| x.fp.clone()));
    let to = items.iter().map(goes).filter(|to| *to != ship::KIND && !rec.sent.to.iter().any(|t| t == to)).map(String::from).collect::<Vec<_>>();
    rec.sent.to.extend(to);
    rec.save(s, root);
}

const SHIP_ASK: &str = "변경 내용을 올려도 될까요?";
/// 앞 판이 적어 둔 기록의 물음
const SHIP_WAS: &str = "고친 것을 올려도 될까요?";

impl Item {
    /// 결과 글의 '올리기:' 에서 온 것인가. 제목이 AI 의 글일 수 있다.
    pub(super) fn ships(&self) -> bool {
        [SHIP_ASK, SHIP_WAS].contains(&self.ask.as_str())
    }
}

/// 프로젝트의 전용 스크립트는 명령만으로 목적지를 알 수 없어 명시한 올릴 곳도 함께 본다.
pub(super) fn destination(x: &Item) -> Option<ship::review::Destination> {
    let found = x.apple.or_else(|| permissions::apple_upload(&x.tool, &x.input, &x.cwd));
    if x.out && x.ships() {
        let declared = ship::review::Destination::named(&x.title);
        if let (Some(a), Some(b)) = (found, declared) {
            use ship::review::Destination::*;
            if a == Unverified {
                return Some(Unverified);
            }
            if a == Connect && b == Flight {
                return Some(Flight);
            }
            if a != b {
                return Some(Multiple);
            }
        }
        return found.or(declared);
    }
    found
}

fn goes(x: &Item) -> &'static str {
    destination(x)
        .map(|d| d.label())
        .or_else(|| permissions::installation_in(&x.tool, &x.input))
        .unwrap_or_else(|| ship::where_to(&format!("{} {}", x.title, st(&x.input["command"]))))
}

pub(crate) fn has_command(text: &str) -> bool {
    SHIP_CMD.is_match(text)
}

/// 일반 올리기 카드와 실제 설치 때 각각 묻지 않도록 명령 하나가 확정됐을 때만 묶는다.
pub(crate) fn install_command(text: &str) -> bool {
    let mut cmds = SHIP_CMD.captures_iter(text);
    let Some(m) = cmds.next() else { return false };
    let cmd = m[1].trim().trim_matches('`');
    let input = json!({"command": cmd});
    cmds.next().is_none()
        && PLACED.is_match(cmd)
        && (permissions::local_mac_install(SHELL, &input).is_some()
            || permissions::installation(SHELL, &input).is_some()
            || install::key(SHELL, &input, "").is_some())
}

pub(crate) fn install_sent(s: &Store, j: &Row, tool: &str, input: &Value, cwd: &str) -> bool {
    let sent = Sent::used(s, owner(j));
    (!sent.fp.is_empty() || !sent.installs.is_empty()) && sent.seen(&Act::new(tool, input, cwd).mark(), install::key(tool, input, cwd).as_ref())
}

/// 명령이 있으면 모든 설치가 이미 적혀 있어야 한다. 명령 없는 안내에만 목적지를 쓴다.
pub(crate) fn installation_listed(s: &Store, j: &Row, to: &str, text: &str) -> bool {
    let commands = has_command(text);
    if !commands && !to.ends_with("설치하기") {
        return false;
    }
    let root = owner(j);
    let rec = Rec::load(s, root);
    let sent = rec.sent.with_used(s, root);
    if commands {
        return SHIP_CMD.captures_iter(text).all(|m| {
            let input = json!({"command": m[1].trim().trim_matches('`')});
            // 작업 폴더를 밝히지 않아도 앱의 전체 경로가 있으면 이미 적은 설치와 비교할 수 있다.
            if let Some(key) = install::key(SHELL, &input, "") {
                return sent.installs.contains(&key) || rec.items.iter().any(|x| x.install().as_ref() == Some(&key));
            }
            if permissions::installation_in(SHELL, &input).is_none() {
                return false;
            }
            let fp = Act::new(SHELL, &input, &conf::work_dir().to_string_lossy()).mark();
            sent.fp.contains(&fp) || rec.items.iter().any(|x| x.fp == fp)
        });
    }
    sent.to.iter().any(|t| t == to) || rec.items.iter().any(|x| permissions::installation_in(&x.tool, &x.input) == Some(to))
}

/// 앞서 붙잡은 실제 명령과 보고서의 '올리기' 한 줄로 같은 물음을 두 번 만들지 않는다.
pub(crate) fn apple_waits(s: &Store, j: &Row) -> bool {
    let rec = Rec::load(s, owner(j));
    rec.items.iter().any(|x| x.apple.is_some()) || rec.sent.to.iter().any(|to| ship::review::Destination::named(to).is_some())
}

/// '올릴까요' 카드 대신 마지막 카드에 넣는다. 올리는 명령까지 적혀 있으면 그 명령을 적어 허락한 그대로 한 번에 끝낸다.
/// 명령이 없으면 한 번만 적어 달라고 하고, 그래도 없으면 '올리기' 로만 적는다(그때는 올리는 동안 막힌 동작을 다시 여쭐 수 있다).
pub fn ship(app: &A, j: &Row, text: &str, what: &str, how: &str) {
    let (s, id, root) = (&app.store, j.i("id"), owner(j));
    let to = ship::where_to(&format!("{what} {how}"));
    let work = conf::work_dir().to_string_lossy().into_owned();
    let texts: Vec<String> = std::iter::once(text.to_string()).chain(s.children(root).iter().map(|k| k.s("result_text").to_string())).collect();
    let mut cmds: Vec<Value> = vec![];
    for m in texts.iter().flat_map(|t| SHIP_CMD.captures_iter(t)).map(|m| json!({"command": m[1].trim().trim_matches('`')})) {
        if !cmds.contains(&m) {
            cmds.push(m);
        }
    }
    let sent = Rec::load(s, root).sent.with_used(s, root);
    let had = cmds.len();
    cmds.retain(|c| !sent.seen(&Act::new(SHELL, c, &work).mark(), install::key(SHELL, c, &work).as_ref()));
    if had > 0 && cmds.is_empty() || had == 0 && sent.to.iter().any(|t| t == to) {
        s.note_quiet(id, &format!("이미 확인한 요청이에요: {what}"));
        return;
    }
    let title = if to == ship::KIND { what } else { to };
    let line = plain::rows(&[("올릴 내용", what)], how);
    // 하나가 안 적혀도 나머지는 적는다
    let told: Vec<bool> =
        cmds.iter().map(|c| defer(app, j, &Deed { title, ask: SHIP_ASK, line: &line, out: true, blind: true, ..Deed::new(SHELL, c, &work) }).1).collect();
    let all = told.iter().all(|t| *t);
    let ask = {
        let _one = alone();
        let mut rec = Rec::load(s, root);
        let same = to != ship::KIND && rec.items.iter().any(|x| goes(x) == to);
        // 운영 반영은 명령 말고도 '올리기 허락' 차례가 있어야 한다
        if !ship::live(&format!("{what} {how}")) && (same || !cmds.is_empty() && all) {
            rec.ship = None;
            rec.save(s, root);
            return;
        }
        rec.ship = Some(Ship { what: what.into(), how: how.into() });
        let ask = cmds.is_empty() && !std::mem::replace(&mut rec.told, true);
        rec.save(s, root);
        ask
    };
    if let Some(root) = s.job(root).filter(|r| ask && r.s("status") == "done") {
        let how = ship_how!();
        let text = format!(
            "{MARK} 아직 허락받은 것은 없다. 앞 결과에 '올리기: {what}' 라고 적었는데 어떤 명령으로 하는지가 없다. 아무것도 실행하거나 고치지 말고, 앞의 결과를 같은 형식으로 다시 적으면서 '올리기:' 줄 아래에 올리는 명령을 실행할 순서대로 한 줄에 하나씩 적는다.\n{how}"
        );
        work::carry_on(app, &root, &text, "올릴 명령 적기");
    }
}

/// 결과 글에 적힌 명령을 시킬 도구.
const SHELL: &str = if cfg!(windows) { "PowerShell" } else { "Bash" };
