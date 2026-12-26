//! 앱 화면을 누르는 명령 앞의 문. 결제, 제출, 보내기, 지우기처럼 남는 일을 가려낸다(Chrome 의 문은 chrome).
//!
//!   name    이 앱의 이 단추를 눌러도 되나
//!   refs    agent-desktop 이 화면을 읽을 때 스스로 적어 둔 이름표
//!   tool    누르는 프로그램에 준 인자
//!   script  AppleScript 와 JXA 의 글
//!   code    그 밖의 코드와 글
//!   feed    명령이 돌리는 글을 다른 파일이나 다른 명령에서 받을 때 그것을 찾기
//!   linked  바깥 도구(MCP)가 받은 것 읽기
//!   pc      윈도우의 SendKeys 와 UI 자동화
//!
//! 무엇을 누르는지는 AI 가 적은 말이 아니라 그 표와 스크립트에 적힌 이름으로 본다. 이름을 확실히 알 때만 지나가고,
//! 좌표, Enter, 읽을 수 없는 스크립트는 이름으로 찾아 누르라고 돌려준다. 사용자가 화면 보기로 직접 누르는 것은 이 길을 지나지 않는다.
//! 미리 지어 둔 프로그램이 속에서 누르는 것과, 앱이 이름을 엉뚱하게 붙인 단추는 가려내지 못한다. 돌릴 파일이 아직 없어 못 읽은 것은 outbox 가 묻는다.
mod code;
mod feed;
mod linked;
mod name;
mod pc;
mod refs;
mod script;
mod tool;

use super::chrome::{self, No};
use super::classify::shell_of;
use super::levels::Level;
use super::place::{sink, Ground, Spot};
use super::runs;
use super::shell::progs::{self, git_args, git_twisted, plain};
use super::shell::{scan_with, Prog, Scan, Shell, LIST};
use super::Call;
use crate::prelude::*;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// 스크립트 속의 스크립트를 이만큼까지 따라간다
const DEEP: u8 = 3;
/// 한 명령에서 속을 볼 스크립트 수
const MANY: usize = 60;
const HOW: &str = pc!("PC 화면: 무엇을 누르는지 알 수 없음");
const MINE: &str = pc!("PC 화면: 사용자가 직접 누를 것");
const UNSURE: &str = "무엇을 누르는지 plop 이 이름으로 알 수 없어요";
#[cfg(not(windows))]
const BY_NAME: &str = "[실행하지 않음] 무엇을 누르는지 plop 이 알 수 없어 하지 않았다. 이름으로 찾아서 눌러 주세요: `agent-desktop snapshot --app \"앱\" -i --compact` 로 단추를 읽고, 그 결과의 ref 를 변수에 담지 말고 그대로 적어 `agent-desktop click @…:e5` 로 누른다. 좌표와 Enter 로는 누르지 않는다. 웹 페이지는 Chrome 도구로 누른다. 이름이 없는 단추면 '내가 할 일:' 에 어느 앱에서 무엇을 누르면 되는지 적는다. 글자 넣기는 다른 명령과 묶지 말고 따로 부른다. 이 명령이 방금 만들거나 내려받은 것을 바로 돌리는 것이면, 만드는 것과 돌리는 것을 따로 부른다.";
#[cfg(windows)]
const BY_NAME: &str = "[실행하지 않음] 무엇을 누르는지 plop 이 알 수 없어 하지 않았다. 좌표와 Enter 로는 누르지 않는다. UI 자동화의 NameProperty 에 창 이름과 단추 이름을 하나씩 글자 그대로 적어 찾아 누르거나, 앱이 주는 명령으로 한다. 웹 페이지는 Chrome 도구로 누른다. 이름이 없는 단추면 '내가 할 일:' 에 어느 앱에서 무엇을 누르면 되는지 적는다. 글자 넣기는 다른 명령과 묶지 말고 따로 부른다. 이 명령이 방금 만들거나 내려받은 것을 바로 돌리는 것이면, 만드는 것과 돌리는 것을 따로 부른다.";
const BY_SELF: &str =
    "[실행하지 않음] plop 과 Claude 의 창은 사용자가 정하는 곳이라 AI 가 누르지 않는다. 다른 길로 돌아가지 않는다. 꼭 필요하면 사용자가 할 일로 남긴다.";

/// 걸린 누르기 하나.
#[derive(Debug, Clone, PartialEq)]
enum Hit {
    /// 무엇을 누르는지 알 수 없다
    Unknown,
    /// plop 과 Claude 의 창
    Own,
    /// 사용자가 직접 누를 단추. line 은 카드에 적을 한 줄
    Mine { name: String, line: String },
}

/// 지금 단계에서 하지 않거나 물어야 하면 그 까닭. Chrome 의 문을 먼저 본다. Super 는 사용자 몫으로 남기고(by_hand), 그 아래는 by_hand 를 적어 카드로 묻는다.
/// Auto 는 이름으로 다시 찾으면 되는 것을 묻지 않고 돌려준다.
pub fn door(app: &A, g: &Ground, call: &Call<'_>, cwd: &str, level: Level) -> Option<No> {
    if let Some(no) = chrome::door(app, call, level) {
        return Some(no);
    }
    let no = stop(g, call.tool, call.input, &g.make(cwd.into()))?;
    let asks = level < Level::Auto && no.by_hand.is_empty() && no.note != chrome::OWN;
    Some(if asks { No { by_hand: UNSURE.into(), ..no } } else { no })
}

/// plop 밖의 세션이 하려는 것이 화면을 누르는 일인가. 그 창에서 사람이 본다.
pub fn outside(app: &A, g: &Ground, call: &Call<'_>, cwd: &str) -> bool {
    chrome::outside(app, call) || stop(g, call.tool, call.input, &g.make(cwd.into())).is_some()
}

/// 이 도구 부르기에 걸리는 누르기가 있나. 여럿이면 모르는 것이 하나라도 있을 때는 모르는 것, 아니면 모두 적는다.
pub fn stop(g: &Ground, tool: &str, input: &Value, cwd: &Spot) -> Option<No> {
    let hits = Reader { g, at: cwd.clone(), deep: 0, hits: vec![], seen: BTreeMap::new() }.all(tool, input);
    let no = |note, say: &str, by_hand| Some(No { note, say: say.into(), by_hand });
    if hits.contains(&Hit::Own) {
        return no(chrome::OWN, BY_SELF, String::new());
    }
    if hits.contains(&Hit::Unknown) {
        return no(HOW, BY_NAME, String::new());
    }
    let mut lines: Vec<&str> = vec![];
    let mut first = None;
    for h in &hits {
        let Hit::Mine { name, line } = h else { continue };
        first.get_or_insert(name);
        if !lines.contains(&line.as_str()) {
            lines.push(line);
        }
    }
    let say = format!(
        "[실행하지 않음] '{}' 은(는) 누르지 않는다. 결제, 주문 확정, 제출, 보내기, 올리기, 공유, 지우기처럼 남는 일은 사용자가 직접 누른다. \
         다른 길(좌표, 스크립트, Enter)로 돌아가서 하지 않는다. 나머지를 끝까지 하고, '내가 할 일:' 에 어디서 무엇을 누르면 되는지 적는다.",
        first?
    );
    no(MINE, &say, lines.join(", "))
}

struct Reader<'a> {
    g: &'a Ground,
    /// 도구를 부른 폴더와, 스크립트 속의 스크립트를 따라간 만큼
    at: Spot,
    deep: u8,
    hits: Vec<Hit>,
    /// 속을 본 스크립트와 그때의 deep. 서로 부르는 스크립트를 되풀이해서 읽지 않는다.
    seen: BTreeMap<(PathBuf, Vec<String>), u8>,
}

/// 명령 한 줄과 그것을 읽은 것.
struct Line<'a> {
    res: &'a Scan,
    cwd: &'a Spot,
    /// 글로만 있어야 할 것(커밋 글, 찾을 말, 적어 둔 파일)이 이 명령에서 돌 수 있는가
    loose: bool,
}

impl Reader<'_> {
    fn all(mut self, tool: &str, input: &Value) -> Vec<Hit> {
        let cwd = &self.at.clone();
        let low = tool.to_lowercase();
        let linked = low.starts_with("mcp__");
        let puts = |t: &str| ["write", "edit", "move", "copy", "create"].iter().any(|w| t.contains(w));
        if (matches!(tool, "Write" | "Edit" | "MultiEdit" | "NotebookEdit") || linked && puts(&low)) && self.table(input, cwd) || blind(&low) {
            return vec![Hit::Unknown];
        }
        if let (Some(sh), Some(cmd)) = (shell_of(tool, input), input["command"].as_str()) {
            self.shell(sh, cmd, cwd, &[], 0);
        } else if linked || tool == "Monitor" {
            self.linked(&low, "", input, false);
        }
        self.hits
    }

    /// 누를 것의 이름이 적힌 표에 쓰려는가.
    fn table(&self, input: &Value, cwd: &Spot) -> bool {
        let names = |k: &str| ["path", "dest", "source"].iter().any(|w| k.contains(w)) || k.starts_with("file");
        let at = self.g.make(refs::at().to_string_lossy().into_owned()).key.to_lowercase();
        let mut said = input.as_object().into_iter().flatten().filter(|(k, _)| names(&k.to_lowercase())).filter_map(|(_, v)| v.as_str());
        said.any(|p| {
            let spot = self.g.spot(Some(cwd), p).map_or(p.to_lowercase(), |s| s.key.to_lowercase());
            spot.contains("/.agent-desktop") || spot.starts_with(&at)
        })
    }

    fn code(&mut self, text: &str, apple: bool) {
        self.hits.extend(code::read(text, apple));
        self.hits.extend(pc::read(text));
        self.asides(text);
    }

    fn apple(&mut self, text: &str) {
        self.hits.extend(code::apple(text));
        self.asides(text);
    }

    /// AppleScript 가 껍질에 시키는 것.
    fn asides(&mut self, text: &str) {
        let (said, lost) = script::shells(text);
        self.hits.extend(lost.then_some(Hit::Unknown));
        for t in said {
            self.shell(Shell::Bash, &t, &self.at.clone(), &[], self.deep + 1);
        }
    }

    fn unknown(&mut self) {
        self.hits.push(Hit::Unknown);
    }

    fn shell(&mut self, sh: Shell, text: &str, cwd: &Spot, args: &[String], deep: u8) {
        let was = std::mem::replace(&mut self.deep, deep);
        self.command(sh, text, cwd, args, deep);
        self.deep = was;
    }

    fn command(&mut self, sh: Shell, text: &str, cwd: &Spot, args: &[String], deep: u8) {
        let Some(res) = scan_with(sh, text, args).filter(|_| deep < DEEP) else {
            // 읽어 내지 못한 글에 화면을 만지는 이름이 보이면 모르는 것이다
            self.hits.extend((code::mentions(text) || feed::pulls(text)).then_some(Hit::Unknown));
            self.hits.extend(pc::read(text));
            let files = if deep < DEEP { feed::guess(self.g, cwd, text) } else { vec![] };
            return files.iter().for_each(|f| self.look(f, cwd, text.contains("osascript")));
        };
        if !matches!(sh, Shell::Bash) {
            self.hits.extend(pc::read(text));
        }
        let line = Line { res: &res, cwd, loose: loose(&res) };
        if res.progs.iter().any(|p| p.name == "agent-desktop" && !tool::looks(&p.args)) && moved(text) || writes_table(&res) {
            self.unknown(); // 다른 자리의 표를 보게 되거나, 표를 고친다
        }
        if veiled(&res, text) {
            self.unknown();
        }
        for k in 0..res.progs.len() {
            self.prog(&line, k);
        }
        if line.loose {
            let late = res.docs.iter().filter(|d| d.0 >= res.progs.len()).map(|d| &d.1);
            late.chain(&res.said).for_each(|t| self.either(t, cwd));
            if res.input {
                self.code(&res.words.join(" "), false);
            }
        }
        self.files(&line, text, deep);
    }

    /// 프로그램 하나.
    fn prog(&mut self, line: &Line, k: usize) {
        let p = &line.res.progs[k];
        let docs = || line.res.docs.iter().filter(|d| d.0 == k).map(|d| d.1.as_str());
        match p.name.as_str() {
            "agent-desktop" => self.hits.extend(tool::agent(&p.args)),
            "cliclick" => self.hits.extend(tool::cliclick(&p.args)),
            "osascript" | "osacompile" => self.script(line, k),
            "xargs" | "parallel" => self.hits.extend(hands_over(&p.args).then_some(Hit::Unknown)),
            _ if calm(p) && !line.loose => {}
            n => {
                self.code(&[&[p.head.clone()][..], &p.args].concat().join(" "), false);
                self.onward(p, line.cwd);
                docs().for_each(|t| if progs::has(progs::CODERS, n) { self.code(t, false) } else { self.either(t, line.cwd) });
            }
        }
    }

    /// 프로그램에 준 인자 가운데 그것이 돌릴지도 모르는 것: tmux new -d 'sh a.sh', script -q /dev/null sh a.sh
    fn onward(&mut self, p: &Prog, cwd: &Spot) {
        if let Some(text) = feed::echoed(p) {
            return self.either(&text, cwd);
        }
        if feed::runner(p) {
            return;
        }
        // vim -c '!sh a.sh', awk 'BEGIN{system("sh a.sh")}'
        let inner = |a: &String| a.split('"').skip(1).step_by(2).map(str::to_string).collect::<Vec<_>>();
        let long = |a: &String| a.contains(char::is_whitespace);
        for a in p.args.iter().filter(|a| long(a)) {
            self.either(a.trim_start_matches([':', '!']), cwd);
            inner(a).iter().filter(|t| long(t)).for_each(|t| self.either(t, cwd));
        }
        let at = p.args.iter().position(|a| progs::has(progs::SHELLS, &super::shell::base(a)));
        if let Some(k) = at.filter(|_| !progs::has(progs::WRAPPERS, &p.name)) {
            self.either(&linked::line(&p.args[k..]), cwd);
        }
    }

    /// 껍질이 돌릴 글인지 다른 코드인지 모르는 글.
    fn either(&mut self, text: &str, cwd: &Spot) {
        let touches = |p: &Prog| matches!(p.name.as_str(), "agent-desktop" | "cliclick" | "osascript");
        let shell = |a: &String| progs::has(progs::SHELLS, &super::shell::base(a));
        let runs = |p: &Prog| feed::runner(p) || p.head.contains('/') || p.args.iter().any(shell);
        let progs = scan_with(Shell::Bash, text, &[]).map_or(vec![], |r| r.progs);
        if progs.iter().any(|p| touches(p) || runs(p)) {
            self.shell(Shell::Bash, text, cwd, &[], self.deep + 1);
        }
        if !progs.iter().any(touches) {
            self.code(text, false);
        }
    }

    /// 아직 보지 않았거나, 더 깊은 데서만 본 스크립트인가.
    fn fresh(&mut self, path: &Path, args: &[String]) -> bool {
        self.seen.len() < MANY && self.seen.insert((path.to_path_buf(), args.to_vec()), self.deep).is_none_or(|d| d > self.deep)
    }

    /// 돌아갈 파일 하나의 속.
    fn look(&mut self, path: &Path, cwd: &Spot, apple: bool) {
        if !self.fresh(path, &[]) {
            return;
        }
        let Some(body) = runs::body_of(path) else { return };
        match runs::shell_of(path, &body) {
            Some(sh) => self.shell(sh, &body, cwd, &[], self.deep + 1),
            None if apple => self.code(&body, true),
            None => self.either(&body, cwd),
        }
    }

    /// osascript 와 osacompile 이 받는 글.
    fn script(&mut self, line: &Line, k: usize) {
        let (res, p) = (line.res, &line.res.progs[k]);
        let compiles = p.name == "osacompile";
        let (said, files) = tool::scripts(&p.args, compiles);
        if files.first().is_some_and(|f| said.is_empty() && f.starts_with("/dev/fd/")) {
            return self.poured(line, k);
        }
        if !said.is_empty() {
            // 값을 모르는 변수가 들면 거기에 담은 글도 본다
            res.said.iter().filter(|_| said.iter().any(|t| tool::open(t))).for_each(|t| self.apple(t));
            self.apple(&said.join("\n"));
        }
        if compiles {
            for f in files {
                match self.g.spot(Some(line.cwd), f).and_then(|s| runs::body_of(Path::new(&s.show))) {
                    Some(body) => self.apple(&body),
                    None => self.unknown(),
                }
            }
        } else if said.is_empty() && files.first().is_none_or(|f| *f == "-") {
            self.fed(line, k);
        }
    }

    /// osascript <(printf …) 의 속.
    fn poured(&mut self, line: &Line, k: usize) {
        for p in line.res.progs.iter().enumerate().filter(|(j, _)| *j != k).map(|(_, p)| p) {
            match feed::echoed(p) {
                Some(text) => self.apple(&text),
                None => self.unknown(),
            }
        }
    }

    /// osascript 가 표준 입력으로 받는 글.
    fn fed(&mut self, line: &Line, k: usize) {
        let res = line.res;
        let doc = |k: usize| res.docs.iter().filter(|d| d.0 == k).map(|d| d.1.clone()).collect::<Vec<_>>();
        let mut texts = doc(k);
        if texts.is_empty() && res.input {
            texts = res.code.clone();
        } else if texts.is_empty() {
            let from = feed::before(res, k);
            for j in &from {
                let (p, docs) = (&res.progs[*j], doc(*j));
                match p.name.as_str() {
                    "echo" | "printf" => texts.extend(feed::echoed(p)),
                    "cat" if !docs.is_empty() || !plain(&p.args).is_empty() => texts.extend(docs),
                    n if from.len() > 1 && progs::has(progs::QUIET, n) => {}
                    _ => return self.unknown(),
                }
            }
            if from.is_empty() {
                return self.unknown();
            }
        }
        texts.iter().for_each(|t| self.apple(t));
    }

    /// 명령이 돌리는 스크립트들의 속.
    fn files(&mut self, line: &Line, text: &str, deep: u8) {
        let (g, res, cwd) = (self.g, line.res, line.cwd);
        if runs::sealed(g, res, cwd) || code::mentions(text) && runs::unread(g, res, cwd, text) {
            self.unknown();
        }
        let apple = res.progs.iter().any(|p| p.name == "osascript");
        let coders = res.progs.iter().any(|p| progs::has(progs::CODERS, &p.name));
        let dirs = runs::folders(g, res, cwd);
        let beside = |code: &str| dirs.iter().flat_map(|d| runs::beside(d, code)).collect::<Vec<_>>();
        let codes = res.code.iter().chain(res.docs.iter().map(|d| &d.1)).filter(|_| coders);
        let mut near: Vec<_> = codes.flat_map(|c| beside(c)).collect();
        // python3 -m tools.mac 은 tools/mac.py 를 돌린다
        for p in res.progs.iter().filter(|p| p.name == "python") {
            let next = |k: usize, rest: &str| if rest.is_empty() { p.args.get(k + 1).cloned() } else { Some(rest.into()) };
            let named = p.args.iter().enumerate().find_map(|(k, a)| next(k, a.strip_prefix("-m")?));
            near.extend(named.into_iter().flat_map(|m| beside(&format!("import {m}"))).flat_map(|f| self.part(&f)));
        }
        for s in runs::opened(g, res, cwd, text) {
            if !s.laid && !self.fresh(&s.path, &s.args) {
                continue;
            }
            match runs::shell_of(&s.path, &s.body) {
                Some(sh) => self.shell(sh, &s.body, s.here.as_ref().unwrap_or(cwd), &s.args, deep + 1),
                // 다른 글자 모음으로 적은 스크립트는 읽을 수 없다
                None if apple && s.body.contains('\u{fffd}') => self.unknown(),
                None => {
                    self.code(&s.body, apple);
                    near.extend(s.path.parent().into_iter().flat_map(|dir| runs::beside(dir, &s.body)));
                }
            }
        }
        self.imports(near);
        // 방금 적어 osascript 로 돌리는 글: echo … | tee a.applescript
        for (k, _) in res.progs.iter().enumerate().filter(|(_, p)| apple && p.name == "tee") {
            let docs = res.docs.iter().filter(|d| d.0 == k).map(|d| d.1.clone());
            let said: Vec<String> = feed::before(res, k).into_iter().filter_map(|j| feed::echoed(&res.progs[j])).chain(docs).collect();
            said.iter().for_each(|t| self.code(t, true));
        }
        let fed = feed::feed(g, res, cwd, text);
        self.hits.extend(fed.dark.then_some(Hit::Unknown));
        fed.files.iter().for_each(|f| self.look(f, cwd, apple));
    }

    /// 코드 파일 하나의 속. 그것이 또 불러 쓰는 곁의 파일들을 준다.
    fn part(&mut self, path: &Path) -> Vec<PathBuf> {
        let Some(body) = runs::body_of(path) else { return vec![] };
        self.code(&body, false);
        path.parent().map_or(vec![], |dir| runs::beside(dir, &body))
    }

    /// 코드가 불러 쓰는 곁의 파일들의 속. 누르는 글을 다른 파일에 두고 불러 쓰는 일이 흔하다.
    /// 오래된 것은 보지 않는다: 이 일이 적은 것이 아니라 프로젝트의 것이고, 불러 쓴다고 그 안의 누르기를 다 하지는 않는다.
    fn imports(&mut self, mut near: Vec<PathBuf>) {
        let mut seen = BTreeSet::new();
        while let Some(path) = near.pop().filter(|_| seen.len() < MANY) {
            if seen.insert(path.clone()) && runs::recent(&path, now()) {
                near.extend(self.part(&path));
            }
        }
    }
}

/// 좌표나 코드 한 덩이로만 누르는 화면 도구인가.
fn blind(tool: &str) -> bool {
    if chrome::scripted(tool) {
        return true;
    }
    let act = ["computer-use__", "computer_use__", "__computer_"].iter().find_map(|t| tool.strip_prefix("mcp__")?.split_once(t));
    act.is_some_and(|(_, act)| ["menu", "click", "key", "type", "drag", "batch", "mouse_down", "mouse_up"].iter().any(|w| act.contains(w)))
}

/// 표를 읽을 집 폴더나 agent-desktop 의 설정을 바꾸는 말이 있는가.
fn moved(text: &str) -> bool {
    let named = |w: &str| text.match_indices(w).any(|(i, _)| !text[..i].ends_with(|c: char| c.is_alphanumeric() || matches!(c, '$' | '{' | '_' | '-')));
    let home = |(i, w): (usize, &str)| {
        let before = text[..i].chars().next_back();
        !before.is_some_and(|c| c.is_alphanumeric() || matches!(c, '$' | '{' | '_'))
            && !text[i + w.len()..].starts_with(|c: char| c.is_alphanumeric() || c == '_')
    };
    text.match_indices("HOME").any(home) || named("AGENT_DESKTOP_")
}

/// 표가 있는 폴더를 가리키면서 읽기만 하지는 않는가.
fn writes_table(res: &Scan) -> bool {
    let here = |p: &Prog| code::table(&format!(" {} {}", p.head, p.args.join(" ")));
    let puts = res.writes.iter().any(|w| code::table(&w.path));
    puts || res.progs.iter().any(here)
        && (res.pours || res.writes.iter().any(|w| !sink(&w.path)) || !res.progs.iter().all(|p| progs::reads(p) || p.name == "agent-desktop"))
}

/// 무엇을 돌리는지 가려진 채 누르는 것이 보이는가: "$@", /opt/homebrew/bin/cli* c:1,2. 껍질이 켜질 때마다 읽는 파일에 적는 것도 그렇다.
fn veiled(res: &Scan, text: &str) -> bool {
    const START: &[&str] = &[".zshrc", ".zshenv", ".zprofile", ".zlogin", ".bashrc", ".bash_profile", ".bash_login", ".profile"];
    let starts = |p: &str| START.contains(&super::shell::base(p).as_str());
    // 넘겨받은 말이나 배열로 부르기: bash -c '"$@"' _ agent-desktop …, a=(agent-desktop …); "${a[@]}"
    let touches = |w: &str| matches!(super::shell::base(w).as_str(), "agent-desktop" | "cliclick" | "osascript");
    let owned = |w: &String| res.progs.iter().any(|p| p.head == *w || p.args.contains(w));
    let listed = |w: &String| w.contains(LIST) && w.split(LIST).any(touches);
    if res.words.iter().any(|w| listed(w) || touches(w) && !owned(w)) || text.contains("/dev/tcp/") && !code::read(text, false).is_empty() {
        return true;
    }
    res.progs.iter().any(|p| p.head.contains(['*', '?', '[']) && code::acts(&p.args.join(" ")))
        || (res.progs.iter().any(|p| tool::open(&p.head)) || res.writes.iter().any(|w| starts(&w.path))) && code::mentions(text)
}

/// 받은 낱말을 붙여 누르는 프로그램을 돌리는가: echo c:1,2 | xargs cliclick
fn hands_over(args: &[String]) -> bool {
    // xargs -n 1 grep -l cliclick. 표시의 값인지 프로그램인지 헷갈리지 않는 것만 본다
    let values = |k: usize| k > 0 && matches!(args[k - 1].as_str(), "-n" | "-P" | "-L" | "-s");
    let first = (0..args.len()).find(|k| !args[*k].starts_with('-') && !values(*k));
    let finds =
        |k: usize| matches!(args[k].as_str(), "grep" | "egrep" | "fgrep") && (k == 0 || !matches!(args[k - 1].as_str(), "-I" | "-J" | "-E" | "-d" | "-R"));
    if first.is_some_and(finds) {
        return false;
    }
    let at = args.iter().position(|a| code::mentions(a));
    at.is_some_and(|k| !(super::shell::base(&args[k]) == "agent-desktop" && tool::looks(&args[k + 1..])))
}

/// 받은 글을 돌리지 않는 프로그램인가: 읽고 보이기만 하거나, 커밋처럼 적어 두기만 한다.
fn calm(p: &Prog) -> bool {
    const KEEPS: &[&str] = &["add", "commit", "tag", "push", "fetch", "pull", "stash", "notes", "merge", "restore", "checkout", "switch", "mv"];
    if p.name == "git" {
        let args = git_args(&p.args);
        return !git_twisted(p) && (progs::reads(p) || plain(&args).first().is_some_and(|s| KEEPS.contains(s)));
    }
    progs::reads(p) || p.name == "chmod"
}

/// 적기만 한 글이 이 명령에서 다시 돌 수 있는가: 다른 프로그램에 이어 주거나, 변수로 넘기거나, 적은 파일을 다른 것이 쓴다.
fn loose(res: &Scan) -> bool {
    let touches = |p: &Prog| matches!(p.name.as_str(), "agent-desktop" | "cliclick");
    let mut busy = res.progs.iter().filter(|p| !calm(p) && !touches(p));
    let put: Vec<&str> = res.writes.iter().filter(|w| !sink(&w.path)).map(|w| w.path.rsplit('/').next().unwrap_or(&w.path)).collect();
    // 받은 글을 파일로 적는 sort -o 와 uniq
    let keeps = |p: &Prog| matches!(p.name.as_str(), "sort" | "uniq") && !progs::reads(p);
    res.shifty
        || res.pours
        || res.progs.iter().any(keeps)
        || busy.any(|p| {
            let mut words = std::iter::once(&p.head).chain(&p.args);
            words.any(|w| tool::open(w) || w.contains("/dev/fd/") || put.iter().any(|f| w.contains(f)) || !put.is_empty() && w.contains('*'))
                || !put.is_empty() && (p.name == "make" || p.args.iter().any(|a| matches!(a.as_str(), "run" | "build" | "test")))
        })
}

#[cfg(test)]
pub(super) mod tests;
