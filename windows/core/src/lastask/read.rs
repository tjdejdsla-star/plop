//! 적어 둔 동작 하나를 읽어 쉬운 말로 푼다. 정해진 꼴로 다 읽어 낸 명령만 풀어 쓰고, 조금이라도 모르는 것이 있으면 짐작하지 않는다.
use super::{split, Item};
use crate::conf;
use crate::permissions::plain::{self, reason, shall, slug, stem};
use crate::permissions::services::{self, Level};
use crate::permissions::{real, shell_of, Shell};
use crate::prelude::*;
use crate::project::rules::bound_to;
use crate::site::git::git;
use crate::site::rec;
use crate::threads::text::rx;
use crate::turn::card::MAIL;
use std::path::{Path, PathBuf};

pub const GONE: &str = "지우면 되돌릴 수 없어요.";
const FORCE: [&str; 3] = ["-f", "--force", "--force-with-lease"];
const RUNNERS: [&str; 6] = ["sh", "bash", "zsh", "python3", "python", "node"];

// 큰따옴표 속의 \ 는 다음 글자가 \ 나 줄바꿈일 때만 달리 읽힌다. 아니면 적힌 그대로라 "C:\Users" 도 읽는다
rx!(CD, r#"(?s)^\s*cd\s+(?:'([^'$`]*)'|"((?:[^"$`\\]|\\[^"$`\\\n])*)"|((?:~/)?[^\s;&|'"$`\\<>(){}*?\[\]#!~-][^\s;&|'"$`\\<>(){}*?\[\]#!~]*))\s*&&\s*(\S.*)$"#);
rx!(CD_PC, r#"(?is)^\s*(?:cd(?:\s+/d)?|chdir|sl|set-location)\s+(?:'([^'$`]*)'|"([^"$`%]*)"|([a-z]:[^\s;&|'"$`<>(){}*?\[\]#!~%^]*))\s*(?:&&|;)\s*(\S.*)$"#);
// 이 글자가 있으면 껍질이 다르게 읽을 수 있다: 풀어 쓰지 않는다
rx!(ODD, r"[$`|;<>(){}*?\[\]\\\n#!~]");
rx!(ODD_PC, r"[$`|;<>(){}*?\[\]\n#!~^%,@]");
rx!(QUIET, r"\s+2>&1\s*$");
rx!(REF, r"^\+?[\w./-]+(?::[\w./-]+)?$");
rx!(RUB, r"^-[rRfv]+$");
rx!(COMMA, r"\s*,\s*");

/// 저장소에 올리는 것 하나.
#[derive(Clone, Debug, PartialEq)]
pub struct Push {
    pub site: String,
    pub repo: String,
    /// (이쪽 가지, 저쪽 가지)
    pub refs: Vec<(String, String)>,
    pub force: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    Push(Push),
    Remove(Vec<String>),
    Run(String, Vec<String>),
}

/// 적어 둔 동작 하나에 대해 아는 것.
#[derive(Clone, Debug, Default)]
pub struct Fact {
    /// 갈래이자 단추 이름: 올리기, 지우기, 보내기, 실행하기 …
    pub kind: String,
    pub text: String,
    pub says: Vec<String>,
    /// 한 줄만 읽고도 무엇을 하는지 다 알 수 있나
    pub full: bool,
    pub grave: bool,
    pub mail: bool,
    /// 명령이 아닌 도구라 이름밖에 모르는 것
    pub other: bool,
    /// 다 읽어 내지 못한 명령
    pub blind: bool,
    /// plop 이 지은 물음: '파일을 지울까요?'. 카드에 이것 하나뿐이면 제목이 된다
    pub ask: String,
    /// 결과 글에 적힌 올리기라 text 가 AI 의 글일 수 있다
    pub ships: bool,
    /// 못 푼 명령의 이름: "명령에 '파일 지우기'가 포함돼 있어요."
    pub named: Option<String>,
    /// 못 풀었어도 덧붙일 말
    pub inside: Vec<String>,
    /// 왜 하려 했는지. AI 의 말이라 plop 이 읽은 것과 따로 둔다
    pub why: Option<String>,
    pub push: Vec<Push>,
    pub gone: Vec<String>,
    pub cwd: PathBuf,
    /// 누구나 보는 저장소
    pub open: bool,
    /// 화면이 나눠 그릴 조각. 무엇이 어느 칸인지 아는 것(메일)만 담는다
    pub parts: Vec<Value>,
    /// 다 읽어 낸 명령의 조각: 지울 항목과 스크립트
    pub tiles: Vec<Value>,
}

/// 폴더 → 프로젝트 이름, 없으면 폴더 이름.
pub fn place(dir: &Path) -> String {
    bound_to(dir).or_else(|| dir.file_name().map(|n| n.to_string_lossy().into_owned())).unwrap_or_else(|| "/".into())
}

pub fn short(path: &str) -> String {
    let home = conf::home();
    path.strip_prefix(&*home.to_string_lossy()).map_or(path.to_string(), |rest| format!("~{rest}"))
}

pub fn dot(s: &str) -> String {
    s.trim_end_matches(['.', ' ']).to_string() + "."
}

/// 지우는 것들 → '파일 2개' '폴더 1개' '파일과 폴더 3개'
pub fn counted(gone: &[PathBuf]) -> String {
    let n = gone.iter().filter(|p| p.is_dir()).count();
    let what = if n == gone.len() {
        "폴더"
    } else if n > 0 {
        "파일과 폴더"
    } else {
        "파일"
    };
    format!("{what} {}개", gone.len())
}

/// 명령에 적힌 길. 윈도우의 Git Bash 는 C:\ 를 /c/ 로도 적는다.
pub fn spot(path: &str) -> PathBuf {
    if cfg!(windows) { drive(path) } else { None }.unwrap_or_else(|| path.into())
}

fn drive(path: &str) -> Option<PathBuf> {
    let (letter, rest) = path.strip_prefix('/')?.split_at_checked(1)?;
    let is = letter.starts_with(|c: char| c.is_ascii_alphabetic()) && (rest.is_empty() || rest.starts_with('/'));
    is.then(|| format!("{}:/{}", letter.to_uppercase(), rest.trim_start_matches('/')).into())
}

/// 이름들과, 다 적었는지.
fn names(all: &[String], most: usize) -> (String, bool) {
    if all.len() <= most {
        return (all.join(", "), true);
    }
    (format!("{} 외 {}개", all[..most].join(", "), all.len() - most), false)
}

/// 지울 것들의 보일 이름과, 모두 도는 폴더 안의 것인지. 전체 경로는 안의 것이면 그 폴더부터, 밖의 것이면 집부터 적는다.
fn seen(gone: &[String], cwd: &Path) -> (Vec<String>, bool) {
    let mut here = true;
    let names = gone.iter().map(|g| {
        let p = Path::new(g);
        let inside = p.strip_prefix(cwd).ok().filter(|r| !r.as_os_str().is_empty());
        here &= inside.is_some() || p.is_relative();
        inside.map_or_else(|| short(g), |r| r.to_string_lossy().into_owned())
    });
    (names.collect(), here)
}

impl Item {
    pub fn shell(&self) -> Option<Shell> {
        shell_of(&self.tool, &self.input).filter(|_| self.redo.is_empty())
    }

    /// 도는 폴더와, 옮겨 가는 cd 를 뺀 명령.
    pub fn split(&self) -> (PathBuf, String) {
        let (cmd, cwd) = (st(&self.input["command"]).trim(), Path::new(&self.cwd));
        let form = if self.shell() == Some(Shell::Bash) { &CD } else { &CD_PC };
        let Some(m) = form.captures(cmd) else { return (cwd.into(), cmd.into()) };
        let to = m.get(1).or(m.get(2)).map(|q| q.as_str().into()).unwrap_or_else(|| conf::expand(&m[3]).to_string_lossy().into_owned());
        (cwd.join(spot(&to)), m[4].trim().into())
    }

    /// 적어 둔 명령의 걸음들. 하나라도 모르면 None.
    pub fn read(&self) -> Option<Vec<Step>> {
        let sh = self.shell()?;
        let (cwd, cmd) = self.split();
        let cmd = QUIET.replace(&cmd, "");
        let odd = if sh == Shell::Bash { &ODD } else { &ODD_PC };
        if odd.is_match(&cmd) || cmd.replace("&&", "").contains('&') || !cwd.is_dir() {
            return None;
        }
        // 따옴표 속의 && 에서 나뉘면 따옴표가 안 맞아 모르는 명령이 된다
        cmd.split("&&").map(|part| step(&split::words(part, sh, "")?, &cwd)).collect()
    }

    pub fn fact(&self) -> Fact {
        use crate::ship::review::Destination::*;
        if let Some(dest @ (Connect | Flight | Store)) = self.apple {
            let line = match dest {
                Connect => "앱 빌드를 애플에 전송해요. 심사 제출과 공개는 하지 않아요.",
                Flight => "TestFlight용 빌드를 애플에 전송해요.",
                _ => "App Store로 전송할 내용은 아래 명령에서 확인할 수 있어요.",
            };
            let says = vec![line.to_string()];
            return Fact {
                kind: "올리기".into(),
                text: dest.label().into(),
                ask: dest.question(),
                inside: says.clone(),
                says,
                why: self.reason().filter(|_| !self.why.is_empty()),
                grave: self.grave,
                ..Fact::default()
            };
        }
        if let Some(steps) = self.read() {
            return Fact { why: self.reason().filter(|_| !self.why.is_empty()), ..self.told(&steps) };
        }
        if let Some(mail) = mail(self) {
            return mail;
        }
        let (title, grave, ask) = (&self.title, self.grave, stem(&self.ask).map(|s| shall(&s)).unwrap_or_default());
        let (inside, why) = (self.rows(), self.reason());
        let last = title.rsplit(' ').next().filter(|k| super::words::does(k).is_some()).unwrap_or("실행하기");
        let kind = if self.ships() { "올리기" } else { last }.to_string();
        if self.shell().is_none() {
            let named = format!("'{} 해요.", tie(title, "'을", "'를"));
            let says = std::iter::once(named.clone()).chain(inside.clone()).collect();
            return Fact { kind, text: title.clone(), ask, named: Some(named), says, inside, why, grave, other: true, ..Fact::default() };
        }
        let known = !["명령", "스크립트", "코드 실행"].iter().any(|w| title.contains(w));
        let named = known.then(|| format!("명령에 '{} 포함돼 있어요.", tie(title, "'이", "'가")));
        // 공개 저장소라는 말 같은 알림은 못 풀어도 남긴다
        if ask.is_empty() {
            let says = std::iter::once("명령 1개를 실행해요.".to_string()).chain(named.clone()).chain(inside.clone()).collect();
            return Fact { kind: "실행하기".into(), text: "명령 실행하기".into(), named, says, inside, why, grave, blind: true, ..Fact::default() };
        }
        Fact { kind, text: title.clone(), ask, ships: self.ships(), named, says: inside.clone(), inside, why, grave, blind: true, ..Fact::default() }
    }

    /// plop 이 읽은 줄들. 예전 기록에는 AI 의 말이 맨 앞에 붙어 있어 뗀다. plop 의 말 속에 같은 글이 있어도 그것은 plop 의 말이다.
    fn rows(&self) -> Vec<String> {
        let why = self.why.trim_end_matches(['.', ' ']);
        let line = self.line.strip_prefix(why).filter(|l| l.is_empty() || l.starts_with('.')).map_or(&*self.line, |l| l.trim_start_matches('.'));
        let line = line.lines().map(str::trim).filter(|l| !l.is_empty());
        line.map(|l| if l.contains(": ") { l.to_string() } else { dot(l) }).collect()
    }

    /// 왜 하려 했는지 한 줄.
    fn reason(&self) -> Option<String> {
        match reason(&self.why, None).as_str() {
            "" if self.ask.is_empty() || self.ships() => None, // 까닭을 적지 않던 때의 것이거나 결과 글에 적힌 올리기
            "" => Some("AI가 이유를 적지 않았어요.".into()),
            w => Some(format!("이유: {w}")),
        }
    }

    /// 다 읽어 낸 명령.
    fn told(&self, steps: &[Step]) -> Fact {
        let cwd = self.split().0;
        let (at, sure) = (place(&cwd), known(&cwd, self.job));
        let main = steps.iter().position(|s| !matches!(s, Step::Run(..)));
        let mut f =
            Fact { full: true, grave: self.grave, cwd: cwd.clone(), kind: "실행하기".into(), text: "코드 실행하기".into(), ..Fact::default() };
        for (k, s) in steps.iter().enumerate() {
            match s {
                Step::Push(p) => {
                    f.grave |= p.force;
                    f.push.push(p.clone());
                }
                Step::Remove(gone) => {
                    let (seen, here) = seen(gone, &cwd);
                    let (names, all) = names(&seen, 4);
                    (f.full, f.grave) = (f.full && all && (sure || !here), true);
                    let from = if here { format!("{at} 폴더에서 ") } else { String::new() };
                    f.says.push(format!("{from}{} 지워요.", tie(&names, "을", "를")));
                    let room = if here { at.as_str() } else { "" };
                    f.tiles.extend(plain::parts(&plain::rows(&[("폴더", room), ("지울 항목", &names)], "")));
                    f.gone.extend(gone.iter().cloned());
                }
                Step::Run(name, args) => {
                    // 스크립트 속은 펼친 글에도 없다. 폴더와 이름을 여기 다 적고, 내용은 지문이 붙든다
                    f.full &= sure;
                    let when = match main.map(|m| (m > k, &steps[m])) {
                        None => "",
                        Some((false, _)) => "그다음 ",
                        Some((true, Step::Push(_))) => "올리기 전에 ",
                        Some(_) => "지우기 전에 ",
                    };
                    let with = if args.is_empty() { String::new() } else { format!("(옵션: {})", args.join(" ")) };
                    let line = format!("{when}{at} 폴더의 코드 파일 {name}를 실행해요{with}.");
                    f.tiles.push(json!({"as": "note", "text": one_line(&line)})); // 폴더 이름이 이름표처럼 읽히지 않게 바로 한마디로 둔다
                    f.says.push(line);
                }
            }
        }
        if !f.gone.is_empty() {
            f.says.push(GONE.into());
        }
        if let Some(Step::Push(p)) = main.map(|m| &steps[m]) {
            (f.kind, f.text) = ("올리기".into(), format!("{}에 올리기", p.site));
        } else if main.is_some() {
            (f.kind, f.text) = ("지우기".into(), format!("{} 지우기", counted(&f.gone.iter().map(|p| cwd.join(spot(p))).collect::<Vec<_>>())));
        }
        f.open = self.line.contains("공개 저장소라") && !self.line.contains("비공개");
        f
    }
}

/// 이름만 적어도 어디인지 알 수 있는 폴더: 프로젝트이거나 plop 이 이 일에 연 자리와 그 원본.
fn known(cwd: &Path, job: i64) -> bool {
    let is = |d: &Path| !d.as_os_str().is_empty() && real(&d.to_string_lossy()) == real(&cwd.to_string_lossy());
    bound_to(cwd).is_some() || rec::load(job).sites.iter().any(|s| is(&s.origin) || is(&s.dir))
}

fn step(words: &[String], cwd: &Path) -> Option<Step> {
    let (name, rest) = words.split_first()?;
    match name.as_str() {
        "git" if rest.first().is_some_and(|w| w == "push") => push(&rest[1..], cwd).map(Step::Push),
        "rm" => {
            let (flags, gone): (Vec<_>, Vec<_>) = rest.iter().cloned().partition(|w| w.starts_with('-'));
            (!gone.is_empty() && flags.iter().all(|w| RUB.is_match(w))).then_some(Step::Remove(gone))
        }
        n if RUNNERS.contains(&n) => rest.split_first().filter(|(f, _)| !f.starts_with('-')).map(|(f, args)| Step::Run(f.clone(), args.to_vec())),
        n => n.strip_prefix("./").filter(|n| !n.is_empty()).map(|n| Step::Run(n.into(), rest.to_vec())),
    }
}

fn push(rest: &[String], cwd: &Path) -> Option<Push> {
    let (opts, plain): (Vec<&String>, Vec<&String>) = rest.iter().partition(|w| w.starts_with('-'));
    let forced = opts.iter().any(|o| FORCE.contains(&o.as_str()));
    let calm = |o: &&&String| ["-u", "--set-upstream", "-q", "--quiet"].contains(&o.as_str()) || FORCE.contains(&o.as_str());
    if plain.len() < 2 || !opts.iter().all(|o| calm(&o)) || !plain.iter().all(|w| REF.is_match(w)) || plain[1..].iter().any(|w| *w == "HEAD") {
        return None;
    }
    // 받아 오는 곳과 올리는 곳이 다를 수 있고, 올리는 곳이 둘일 수도 있다
    let to = git(cwd).word(&["remote", "get-url", "--push", "--all", plain[0]]).filter(|u| u.lines().count() == 1)?;
    let (site, repo) = if Path::new(&to).is_absolute() { (!to.starts_with("/Volumes/")).then(|| (pc!("이 PC").to_string(), short(&to)))? } else { slug(&to)? };
    if remapped(plain[0], cwd) {
        return None;
    }
    let bare = |s: &str| s.replacen("refs/heads/", "", 1);
    let refs = plain[1..].iter().map(|w| {
        let (a, b) = w.trim_start_matches('+').split_once(':').unwrap_or((w.trim_start_matches('+'), ""));
        (bare(a), bare(if b.is_empty() { a } else { b }))
    });
    Some(Push { site, repo, refs: refs.collect(), force: forced || plain[1..].iter().any(|w| w.starts_with('+')) })
}

/// git 설정이 적힌 것과 다른 가지로 올리거나 다른 것까지 함께 올리게 되어 있나.
fn remapped(remote: &str, cwd: &Path) -> bool {
    let rows = git(cwd).text(&["config", "--get-regexp", r"^(push\.|remote\..*\.(push|mirror)$)"]).unwrap_or_default();
    rows.lines().map(|r| r.split_once(' ').unwrap_or((r, ""))).any(|(key, val)| match key {
        k if k.starts_with("remote.") => k.starts_with(&format!("remote.{remote}.")),
        "push.default" => !["simple", "current", "nothing", "matching"].contains(&val),
        "push.autosetupremote" => !["true", "false"].contains(&val),
        "push.followtags" => val != "false",
        "push.negotiate" | "push.gpgsign" => false, // 가는 곳과 나가는 것은 그대로다
        _ => true,
    })
}

// ---------------------------------------------------------------- 메일
/// 사람들이 든 칸 → 주소들. 하나라도 알 수 없으면 빈 글이 섞인다.
fn people(v: &Value) -> Vec<String> {
    match v {
        Value::Array(l) => {
            l.iter().map(|p| if p.is_object() { st(if truthy(&p["email"]) { &p["email"] } else { &p["name"] }).into() } else { st(p).into() }).collect()
        }
        v => COMMA.split(st(v)).map(String::from).collect(),
    }
}

fn mail(x: &Item) -> Option<Fact> {
    let (to, subject, files) = if x.tool == MAIL {
        let what = st(&x.input["what"]);
        let head = what.split("\n\n").next().unwrap_or("");
        let row = |name: &str| head.lines().filter_map(|r| r.split_once("  ")).find(|(k, _)| *k == name).map_or("", |r| r.1.trim());
        (people(&json!(row("받는 사람"))), row("제목").to_string(), row("첨부").to_string())
    } else {
        if services::of(&x.tool, &x.input) != Some(("메일", Level::Out)) {
            return None;
        }
        let to = ["to", "cc", "bcc"].iter().filter(|k| truthy(&x.input[**k])).flat_map(|k| people(&x.input[*k])).collect();
        (to, st(&x.input["subject"]).to_string(), plain::attached(&x.input))
    };
    if to.is_empty() || to.iter().any(String::is_empty) {
        return None;
    }
    let (who, subject) = (names(&to, 5).0, one_line(&subject));
    let mut says = vec![if subject.is_empty() {
        format!("{who}에게 제목 없는 메일을 보내요.")
    } else {
        format!("{who}에게 '{subject}' 메일을 보내요.")
    }];
    if !files.is_empty() {
        says.push(format!("첨부: {files}."));
    } else if x.input.as_object().into_iter().flatten().any(|(k, v)| k.to_lowercase().contains("attach") && truthy(v)) {
        says.push("첨부 파일이 있어요.".into());
    }
    let why = x.reason();
    let parts = pieces(x, why.as_deref().unwrap_or(""));
    // 본문은 펼쳐야 보인다
    Some(Fact { kind: "보내기".into(), text: "메일 보내기".into(), says, mail: true, why, parts, ..Fact::default() })
}

/// 메일을 카드의 조각으로. 보내기 전에 다 읽을 수 있게 글을 줄이지 않고, 이름을 모르는 칸은 적힌 그대로 끝에 붙인다.
/// 글이 어느 칸인지 모르면 빈 목록이고, 그때는 원문을 그대로 편다.
fn pieces(x: &Item, why: &str) -> Vec<Value> {
    let (mut rows, mut rest): (Vec<(&str, String)>, Vec<String>) = (vec![], vec![]);
    let own = st(&x.input["what"]).split_once("\n\n").filter(|_| x.tool == MAIL);
    if let Some((head, _)) = own {
        for row in head.lines() {
            match row.split_once("  ").filter(|(k, _)| plain::role(k).is_some()) {
                Some((k, v)) => rows.push((k, v.into())),
                None => rest.push(row.into()),
            }
        }
    } else {
        rows.extend(letter_headers(&x.input));
        rest.extend(extra(&x.input));
    }
    let content = own.map_or_else(|| mail_body(&x.input), |o| o.1.to_owned());
    let body = content.trim();
    if x.tool == MAIL && own.is_none() {
        return vec![];
    }
    let mut out = plain::parts(why);
    // 제목은 한 줄로만 정리한다. 긴 제목도 본문과 함께 끝까지 읽을 수 있어야 한다.
    for (k, v) in rows {
        if k == "제목" && !v.trim().is_empty() {
            out.push(json!({"as": "head", "label": k, "text": one_line(&v)}));
        } else {
            out.extend(plain::parts(&plain::rows(&[(k, &v)], "")));
        }
    }
    if !out.iter().any(|p| p["as"] == "head" && p["label"] == "제목") {
        out.push(json!({"as": "head", "label": "제목", "text": "제목 없음"}));
    }
    // 본문을 알 수 없는 형식은 제목과 주소만 나누고, 별도의 원문 보기를 유지한다.
    if body.is_empty() {
        return out;
    }
    out.push(json!({"as": "text", "label": "내용", "text": body, "whole": true}));
    if !rest.is_empty() {
        out.push(json!({"as": "raw", "label": "기타 항목", "text": rest.join("\n")}));
    }
    out
}

const PARTS: [(&str, &str); 6] = [("to", "받는 사람"), ("cc", "참조"), ("bcc", "숨은 참조"), ("subject", "제목"), ("attachments", "첨부"), ("body", "본문")];
/// 본문 앞에 적는 칸의 수
const HEADS: usize = PARTS.len() - 1;

/// 이름을 아는 칸의 글. 주소나 파일이 묶음으로 적혀 있으면 그 이름만.
fn called(v: &Value) -> String {
    let named = |p: &Value| ["email", "filename", "name", "path"].iter().map(|k| st(&p[*k])).find(|t| !t.is_empty()).map(String::from);
    match v {
        Value::Array(l) => l.iter().map(|p| named(p).unwrap_or_else(|| raw(p))).collect::<Vec<_>>().join(", "),
        Value::Null => String::new(),
        v => named(v).unwrap_or_else(|| raw(v)),
    }
}

fn raw(v: &Value) -> String {
    v.as_str().map_or_else(|| plain::detail::fields("", v, &[]).join("\n"), String::from)
}

fn extra(input: &Value) -> impl Iterator<Item = String> {
    let mut skip = PARTS.to_vec();
    if !truthy(&input["body"]) {
        skip.extend(HTML.map(|key| (key, "본문")));
    }
    plain::detail::fields("", input, &skip).into_iter()
}

const HTML: [&str; 4] = ["html", "htmlBody", "html_body", "bodyHtml"];

fn mail_body(input: &Value) -> String {
    if truthy(&input["body"]) {
        return raw(&input["body"]);
    }
    let html = HTML.iter().map(|k| st(&input[*k])).find(|v| !v.is_empty()).unwrap_or("");
    crate::reading::html::mail_text(html)
}

/// 일반 권한 카드도 마지막 확인과 같은 전송 항목을 쓴다. 본문은 여기서 읽지 않는다.
pub(crate) fn letter_headers(input: &Value) -> impl Iterator<Item = (&str, String)> + '_ {
    PARTS[..HEADS].iter().filter(|(k, _)| truthy(&input[*k])).map(|(k, name)| (*name, called(&input[*k])))
}

/// 주소·제목·본문은 그대로 두고 나머지 칸에는 쉬운 이름을 붙인다.
pub fn letter(input: &Value) -> String {
    let known = letter_headers(input).map(|(name, value)| format!("{name}: {value}"));
    let text = mail_body(input);
    let body = (!text.is_empty()).then(|| format!("본문:\n{text}"));
    known.chain(extra(input)).chain(body).collect::<Vec<_>>().join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_written_the_windows_way_is_understood() {
        let to = |cmd: &str| {
            let it = Item { tool: "Bash".into(), input: json!({"command": cmd}), ..Item::default() };
            let (cwd, left) = it.split();
            (cwd.to_string_lossy().into_owned(), left)
        };
        assert_eq!(to(r#"cd "C:\Users\홍 길동" && rm -rf old"#), (r"C:\Users\홍 길동".into(), "rm -rf old".into()));
        for odd in [r#"cd "C:\\Users" && rm -rf old"#, r#"cd C:\Users && rm -rf old"#, r#"cd "$HOME\old" && rm -rf old"#] {
            assert_eq!(to(odd).1, odd, "껍질이 달리 읽는 것은 짐작하지 않는다");
        }
        assert_eq!(drive("/c/Users/홍 길동"), Some("C:/Users/홍 길동".into()));
        assert_eq!((drive("/d"), drive("/tmp/x"), drive("old"), drive("/")), (Some("D:/".into()), None, None, None));
    }
}
