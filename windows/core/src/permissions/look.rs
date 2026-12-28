//! Super 에서 한 번 더 보는 눈. 글에 낱말이 보이기만 하는지, 정말 지우고 열어 보고 바꾸는지 가린다.
//! 가려낼 수 없으면 늘 "그렇다" 쪽이다(묻는다).
use super::classify::{path_of, shell_of, WRITES};
use super::code;
use super::command::Desk;
use super::flow::{self, Gets};
use super::place::{Ground, Spot, Style};
use super::shell::progs::{self, git_args, has, plain, Names};
use super::shell::{scan, Prog, Scan, Shell, Take};
use super::touch::{touches, Walk};
use super::words::{filled, secret, vault, KEYBOX, SECRET_FILE, VEIL};
use crate::store::Store;
use crate::util::parse;
use regex::Regex;
use serde_json::Value;
use std::path::Path;
use std::sync::LazyLock;

/// 가까이 볼 때 알아야 하는 것.
#[derive(Clone, Copy)]
pub struct Close<'a> {
    pub store: &'a Store,
    pub job: Option<i64>,
    /// 스크립트 속의 스크립트로 몇 겹째인가
    pub deep: u8,
    /// 그 스크립트가 받은 인자
    pub args: &'a [String],
}

fn re(s: &str) -> Regex {
    Regex::new(s).unwrap()
}

/// 임시 자리 안의 이름. 그 폴더를 통째로(/tmp/*) 가리키면 아니다.
static TEMP: LazyLock<Regex> = LazyLock::new(|| re(r"^(?:/private)?/(?:tmp|var/tmp|var/folders/[^/]+/[^/]+/[A-Z])/[^/*?\[]"));
/// 다시 만들어지는 찌꺼기
static BUILT: LazyLock<Regex> = LazyLock::new(|| {
    re(r"^(.*/(?:__pycache__|\.(?:pytest|mypy|ruff)_cache|\.(?:swiftpm|parcel)-cache|\.next|\.turbo|\.build|DerivedData|node_modules))(?:/|$)")
});
const RUBS: Names = Names(&["rm rmdir unlink shred srm del erase rd remove-item"]);
/// 글 속의 첫 변수와 그 뒤에 이어지는 길
static VAR: LazyLock<Regex> = LazyLock::new(|| re(r"\$(?:\w+|\{\w+\})(.*)$"));
const WILD: [char; 4] = ['*', '?', '[', '{'];

impl Close<'_> {
    /// 이 일이 시작된 때(모르면 아무것도 새것으로 보지 않는다).
    pub fn since(&self) -> f64 {
        self.job.and_then(|j| self.store.job(j)).map(|j| j.f("started")).filter(|t| *t > 0.0).unwrap_or(f64::MAX)
    }

    /// 지워도 되는 자리인가: 지금 없는 것, 임시 자리, 이 일이 작업실에 새로 만든 것, 찌꺼기.
    fn spare(&self, g: &Ground, s: &Spot) -> bool {
        let wild = s.show.contains(WILD);
        if g.disk && !wild && gone(&s.show) || temp(g, s) {
            return true;
        }
        let rest = s.show.get(g.shop.show.len()..).filter(|r| g.in_shop(s) && r.len() > 1).unwrap_or("");
        let mine = self.job.is_some_and(|j| rest.split(|c: char| !c.is_ascii_digit()).any(|n| n == j.to_string()));
        if mine || !wild && rest.matches('/').count() > 1 && born(&s.show) >= self.since() {
            return true;
        }
        built(s)
    }

    /// 다른 데서 옮겨 온 원본들의 지금 자리. 임시 자리로 옮긴 뒤 지우면 원본을 지우는 것이다.
    fn moved(&self, d: &Desk, res: &Scan) -> Vec<Spot> {
        let mut out: Vec<Spot> = moves(d, res).into_iter().filter(|(a, _)| !self.spare(d.g, a)).map(|(_, b)| b).collect();
        let Some(job) = self.job else { return out };
        let since = self.since();
        for r in self.store.q("SELECT tool_input FROM asks WHERE job_id=? AND status='allowed' AND tool_input LIKE '%mv %' ORDER BY id DESC LIMIT 200", [job]) {
            let cmd = parse(r.s("tool_input"))["command"].as_str().unwrap_or("").to_string();
            let past = scan(Shell::Bash, &cmd).map(|res| moves(d, &res)).unwrap_or_default();
            out.extend(past.into_iter().map(|(_, b)| b).filter(|b| !gone(&b.show) && born(&b.show) < since));
        }
        out
    }

    /// 지우는 것들이 모두 지워도 되는 자리만 지우는가.
    pub fn clears(&self, d: &Desk, res: &Scan) -> bool {
        let mut walk = Walk::new(d.g, res, d.cwd);
        let mut all: Vec<Spot> = vec![];
        for p in &res.progs {
            walk.go(p);
            let Some(words) = rubs(p, res) else { continue };
            let spots: Option<Vec<Vec<Spot>>> = words.iter().map(|w| walk.spots(w, p.deep)).collect();
            match spots.filter(|s| !s.is_empty()) {
                Some(s) => all.extend(s.into_iter().flatten()),
                None => return false,
            }
        }
        if !all.iter().all(|s| self.spare(d.g, s)) {
            return false;
        }
        let kept = self.moved(d, res);
        !all.iter().any(|s| kept.iter().any(|k| d.g.inside(k, s) || d.g.inside(s, k)))
    }

    /// 코드 글 속의 지우기가 모두 지워도 되는 자리인가.
    pub fn code_clears(&self, d: &Desk, code: &str) -> bool {
        let spot = |p: &str| d.g.spot(Some(d.cwd), p);
        code::clears(code, |p| spot(p).is_some_and(|s| self.spare(d.g, &s)), |p| p.starts_with('/') && spot(p).is_some_and(|s| temp(d.g, &s)))
    }
}

/// 다 읽지 못한 글에, 읽어 낸 것보다 많은 지우기가 적혀 있는가. 다른 프로그램에 넘긴 글 속의 rm 이 여기에 걸린다.
pub fn veiled(res: Option<&Scan>, text: &str) -> bool {
    let seen = res.map_or(0, |r| r.progs.iter().filter(|p| has(RUBS, &p.name)).count());
    text.lines().filter(|l| !l.trim_start().starts_with('#')).map(|l| VEIL.find_iter(l).count()).sum::<usize>() > seen
}

fn gone(path: &str) -> bool {
    use std::io::ErrorKind::{NotADirectory, NotFound};
    std::fs::symlink_metadata(path).is_err_and(|e| matches!(e.kind(), NotFound | NotADirectory))
}

fn born(path: &str) -> f64 {
    let at = std::fs::symlink_metadata(path).and_then(|m| m.created()).ok();
    at.and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0.0, |d| d.as_secs_f64())
}

fn built(s: &Spot) -> bool {
    BUILT.captures(&s.show).is_some_and(|c| [".git", ".hg", ".svn"].iter().all(|m| gone(&format!("{}/{m}", &c[1]))))
}

fn temp(g: &Ground, s: &Spot) -> bool {
    TEMP.is_match(&s.show) && !g.inside(s, &g.home) || in_temp(g, s)
}

/// 이 동작이 고치거나 지우는 것 가운데 지금 있는 것(임시 자리와 다시 만들어지는 것은 뺀다)과, 그 가운데 지우는 것이 있는가.
pub fn at_stake(d: &Desk, tool: &str, input: &Value) -> (Vec<Spot>, bool) {
    let real = |s: &Spot| !gone(&s.show) && !temp(d.g, s) && !built(s);
    if WRITES.contains(&tool) {
        return (d.g.spot(Some(d.cwd), path_of(input)).filter(real).into_iter().collect(), false);
    }
    let Some(res) = shell_of(tool, input).and_then(|sh| scan(sh, input["command"].as_str().unwrap_or(""))) else { return (vec![], false) };
    let mut walk = Walk::new(d.g, &res, d.cwd);
    let mut out = vec![];
    for p in &res.progs {
        walk.go(p);
        let args = plain(&p.args).into_iter().filter(|_| has(RUBS, &p.name));
        out.extend(args.filter_map(|a| walk.spots(a, p.deep)).flatten().filter(real));
    }
    let rubs = !out.is_empty();
    out.extend(touches(d.g, &res, d.cwd).paths.into_iter().filter(real));
    (out, rubs)
}

/// 이 컴퓨터가 정해 둔 임시 폴더 안인가(윈도우). 집을 통째로 품은 폴더를 가리키면 믿지 않는다.
fn in_temp(g: &Ground, s: &Spot) -> bool {
    let root = g.env.get("TEMP").filter(|t| t.len() > 3).map(|t| g.make(t.replace('\\', "/")));
    root.is_some_and(|r| r.key != s.key && !g.inside(&g.home, &r) && g.inside(s, &r) && !s.show[r.show.len()..].starts_with("/*"))
}

/// mv 가 옮기는 것과 옮긴 뒤의 자리.
fn moves(d: &Desk, res: &Scan) -> Vec<(Spot, Spot)> {
    let mut walk = Walk::new(d.g, res, d.cwd);
    let mut out = vec![];
    for p in &res.progs {
        walk.go(p);
        let Some((to, from)) = (p.name == "mv").then(|| plain(&p.args)).as_ref().and_then(|a| a.split_last().map(|(t, f)| (t.to_string(), f.to_vec()))) else {
            continue;
        };
        for a in from.iter().filter_map(|a| walk.spots(a, p.deep)).flatten() {
            let name = a.show.rsplit('/').next().unwrap_or("");
            for b in walk.spots(&to, p.deep).into_iter().flatten() {
                let b = if Path::new(&b.show).is_dir() { d.g.make(format!("{}/{name}", b.show)) } else { b };
                out.push((a.clone(), b));
            }
        }
    }
    out
}

/// find 가 찾기 시작하는 자리들.
fn roots(p: &Prog) -> Vec<String> {
    let at = p.args.iter().position(|a| a.starts_with(['-', '(', '!', '\\'])).unwrap_or(p.args.len());
    if at == 0 {
        vec![".".into()]
    } else {
        p.args[..at].to_vec()
    }
}

/// 이 프로그램이 되돌릴 수 없게 지우는 것들. 지우지 않으면 None, 무엇인지 모르면 빈 목록.
fn rubs(p: &Prog, res: &Scan) -> Option<Vec<String>> {
    if !super::command::deletes(p) && !super::command::drops(p) {
        return None;
    }
    let words: Vec<String> = plain(&p.args).into_iter().map(str::to_string).collect();
    Some(match p.name.as_str() {
        "rm" | "rmdir" | "unlink" | "shred" | "srm" if words.is_empty() || words.iter().any(|w| w.contains("{}")) => {
            // xargs rm, find -exec rm {} 처럼 앞에서 찾은 것을 받는다
            let known = |q: &Prog| matches!(q.name.as_str(), "find" | "xargs" | "sort" | "head" | "tail" | "rm" | "rmdir") || has(progs::QUIET, &q.name);
            if !res.progs.iter().all(known) {
                return Some(vec![]);
            }
            res.progs.iter().filter(|q| q.name == "find").flat_map(roots).collect()
        }
        "rm" | "rmdir" | "unlink" | "shred" | "srm" | "del" | "erase" | "rd" | "remove-item" => words,
        "find" => roots(p),
        "rsync" => {
            let words: Vec<String> = words.iter().flat_map(|w| res.means(w)).collect();
            let (to, from) = words.split_last()?;
            let app = |w: &String| w.trim_end_matches('/').ends_with(".app");
            if p.args.iter().any(|a| a == "--remove-source-files") {
                from.iter().chain([to]).cloned().collect()
            } else if app(to) && from.iter().all(app) {
                return None; // 앱을 새 판으로 바꿔 넣는 것은 설치다
            } else {
                vec![to.clone()]
            }
        }
        "git" => {
            let at = p.args.iter().position(|a| a == "-C").and_then(|k| p.args.get(k + 1));
            let sub = git_args(&p.args);
            if sub.first().is_some_and(|s| s == "branch" || s == "stash" || s == "reflog") {
                return Some(vec![]); // 가지와 접어 둔 것은 저장소 모두의 것이다
            }
            vec![at.cloned().unwrap_or(".".into())]
        }
        _ => vec![],
    })
}

/// 이름만 보는 프로그램들
const SEES: Names = Names(&["ls stat du df find mkdir wc md5 md5sum shasum sha256sum basename dirname realpath readlink tree file which type command"]);
const GIT_SEES: &[&str] = &["status", "ls-files", "check-ignore", "branch", "remote", "worktree", "rev-parse", "describe", "tag"];
/// 이름만으로 열쇠를 꺼내 주는 바깥 서비스의 프로그램들. 파일이 없어도 비밀로 본다
const CLOUD: Names = Names(&["gcloud aws az gh vault op kubectl heroku vercel wrangler doctl fly flyctl supabase firebase docker stripe pass bw"]);
/// 찾은 이름을 넘겨받아 열어 보는 글
static FEEDS: LazyLock<Regex> = LazyLock::new(|| re(r"\bxargs\b|-exec(?:dir)?\b|\bread\b"));
static LOOPS: LazyLock<Regex> = LazyLock::new(|| re(r"\bfor\b"));
/// 비밀 낱말이 보이지만 비밀이 아닌 것: 코드 속 환경값, 보기 파일, 표시, 누구나 보는 인증서
static FINE: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"\b(?:process|import\.meta|Deno|Bun)\.env\b|\.env\.(?:example|sample|template|dist)\b|(?:^|\s)--?[A-Za-z][\w-]*|/etc/ssl/cert\.pem\b|\bcacert\.pem\b|\bca-(?:bundle|certificates)\.(?:pem|crt)\b|/\.gemini/(?:antigravity[^/]*/(?:brain|builtin|bin|scratch)|skills)(?:/|$)",
    )
});
static SOURCE: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"(?i)\.(?:sh|swift|py|js|mjs|cjs|jsx|ts|tsx|css|scss|html?|md|svg|png|jpe?g|webp|gif|c|cc|cpp|h|m|mm|kt|java|rs|go|rb|pl|php|xib|storyboard|xcstrings|vue|svelte)$",
    )
});
static VAULT: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)\.ssh\b|\.aws\b|\.gnupg|\.cloudflared|\.gemini\b|keychain|/\.?secrets?(?:/|$)"));
/// 코드의 변수 이름으로도 흔한 말
static COMMON: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)secrets?|credentials?|tokens?|passw(?:or)?ds?|oauth"));

/// 비밀이 든 파일을 가리키는 낱말인가. 이름에 비밀 낱말이 든 코드 파일이나, 파일이 아닌 그냥 낱말은 아니다.
pub fn hides(g: &Ground, word: &str, spots: Option<&[Spot]>) -> bool {
    let shown = || spots.into_iter().flatten().map(|s| s.show.as_str());
    let one = |w: &str| {
        let w = &*FINE.replace_all(w, " ");
        let dir = w.rsplit_once('/').map_or("", |x| x.0);
        secret(w) && !(SOURCE.is_match(w) && !VAULT.is_match(dir))
    };
    if !one(word) && !shown().any(one) {
        return false;
    }
    // 흔한 말 하나 때문에 걸렸으면 정말 그 파일이 있을 때만
    let soft = |w: &str| !w.split('/').any(|x| x.starts_with('.') && secret(x)) && !secret(&COMMON.replace_all(w, "x"));
    let there = !g.disk || word.contains(WILD) || spots.is_none_or(|v| v.iter().any(|s| !gone(&s.show)));
    let bare = !word.contains(['/', '.', '\\', '~', '$', '%']);
    !(soft(word) && shown().all(soft)) || if bare { spots.is_some_and(|v| g.disk && v.iter().any(|s| !gone(&s.show))) } else { there }
}

/// 읽어 내지 못한 글에 비밀 파일의 이름이 적혀 있는가. 빈칸으로 떼고, 따옴표와 괄호에서도 떼어 본다.
pub fn names_secret(d: &Desk, text: &str) -> bool {
    let quote = |c: Option<char>| c.is_some_and(|c| "\"'`".contains(c));
    let hit = |w: &str| !w.is_empty() && hides(d.g, w, d.g.spot(Some(d.cwd), w).as_slice().into());
    let there = |w: &str| d.g.spot(Some(d.cwd), w).is_some_and(|s| !gone(&s.show));
    let cuts = text.char_indices().filter(|(_, c)| c.is_whitespace() || "\"'`()<>;|&,=".contains(*c)).map(|(i, c)| (i, i + c.len_utf8()));
    let mut from = 0;
    let mut pieces = cuts.chain([(text.len(), text.len())]).map(|(end, next)| (std::mem::replace(&mut from, next), end));
    // 코드의 m.key 는 파일이 아니다. 자리가 적혔거나 통째로 따옴표에 든 것, 정말 있는 것만 이름으로 센다
    let named = |a: usize, b: usize| {
        let w = &text[a..b];
        w.starts_with('.') || w.contains(['/', '\\', '~', '$']) || quote(text[..a].chars().last()) && quote(text[b..].chars().next()) || there(w)
    };
    text.split_whitespace().any(hit) || pieces.any(|(a, b)| hit(&text[a..b]) && named(a, b))
}

/// $( ) 에서 찍은 이름을 받아 여는 것이 있는가. 이름만 보거나 찍는 것은 열지 않고, 변수에 담은 이름은 그 변수를 받은 것이 연다.
pub fn taken(res: &Scan) -> bool {
    static NAMED: LazyLock<Regex> = LazyLock::new(|| re(r"\$\{?(\w+)"));
    let got = |w: &String| w.contains("$()") || NAMED.captures_iter(w).any(|c| res.tainted.contains(&c[1]));
    let opens = |p: &Prog| !has(SEES, &p.name) && !has(progs::QUIET, &p.name) && p.args.iter().any(got);
    res.progs.iter().any(opens) || res.takes.iter().any(|t| got(&t.path)) || res.input && res.words.iter().any(got)
}

/// 이 줄이 비밀 파일을 여는가.
pub fn opens_secret(d: &Desk, res: &Scan, text: &str) -> bool {
    let words = |p: &Prog| super::command::words_of(p, res);
    let (feeds, loops, taken) = (FEEDS.is_match(text), LOOPS.is_match(text), taken(res));
    let kept = res.shifty || res.fed || res.input || res.writes.iter().any(|w| !super::place::sink(&w.path));
    let mut walk = Walk::new(d.g, res, d.cwd);
    // 브라우저와 메신저의 자료 폴더 속인가. 아직 없는 파일을 새로 적는 것도 그 폴더를 바꾸는 것이다
    let within = |walk: &Walk, w: &str, deep: bool| {
        // D="…/Application Support/Google"; cp a "$D/Chrome/x": 빈칸이 든 값은 셸 읽기가 풀지 않아 여기서 이어 본다
        let held = || VAR.captures(w).is_some_and(|c| res.said.iter().any(|v| vault(&format!("{v}{}", &c[1]))));
        vault(w) || held() || w.len() < 1000 && !w.contains('\n') && walk.spots(w, deep).is_some_and(|v| v.iter().any(|s| vault(&s.show)))
    };
    let inside = |walk: &Walk, w: &str, deep: bool| within(walk, w, deep) || w.contains(['$', '%']) && filled(text, w).iter().any(|f| within(walk, f, deep));
    let check = |walk: &Walk, w: &str, deep: bool| {
        let w = FINE.replace_all(w, " ");
        let w = w.trim();
        // 아직 없는 파일을 새로 적는 것도 그 폴더를 바꾸는 것이다
        if !w.contains(|c: char| c.is_whitespace() || "()[]{};".contains(c)) {
            return !w.is_empty() && w.len() < 1000 && hides(d.g, w, walk.spots(w, deep).as_deref());
        }
        // 코드나 SQL 같은 덩어리는 그 속의 길들을 하나씩
        SECRET_FILE.is_match(w)
            && w.split(|c: char| c.is_whitespace() || "()[]{};,='\"`|&<>".contains(c))
                .any(|t| !t.is_empty() && SECRET_FILE.is_match(t) && hides(d.g, t, walk.spots(t, deep).as_deref()))
    };
    // 변수에 든 것까지 풀어 본다
    let shows = |walk: &Walk, w: &str, last: &str, deep: bool| flow::meant(res, w, last).iter().any(|w| inside(walk, w, deep) || check(walk, w, deep));
    // < 로 넣어 준 파일도 연 것이다. 세기만 하는 것은 그 속을 보이지 않는다
    let taken_in = |walk: &Walk, k: usize, last: &str| {
        let counts = |t: &Take| !res.shifty && flow::counts(&t.to, res.progs.get(k));
        res.takes.iter().any(|t| t.at.min(res.progs.len()) == k && !counts(t) && shows(walk, &t.path, last, t.deep))
    };
    // 이 글을 받은 것들이 그 속의 비밀 파일을 여는가
    let passed = |walk: &Walk, to: &[&Prog], said: &str, last: &str, deep: bool| {
        let said = said.replace("\\0", " ").replace("\\n", "\n");
        let names = || said.lines().any(|l| shows(walk, l.trim(), last, deep));
        flow::gets(to, &said).iter().any(|g| match g {
            Gets::Names => names(),
            // 명령으로 돌리는 글은 명령으로 읽는다. 읽지 못하면 이름만 본다
            Gets::Runs if said.len() < text.len() => scan(Shell::Bash, &said).map_or_else(names, |r| opens_secret(d, &r, &said)),
            Gets::Runs => names(),
            Gets::Reads => flow::opened(&said).any(|f| check(walk, f, deep)),
        })
    };
    let mut last = String::new();
    // 보기만 하는 것과 찾는 것, 남기는 글이 받은 낱말. 나머지는 < 로 받거나 for 로 돌거나 변수에 담은 길일 수 있다
    let (mut told, mut acts) = (vec![], false);
    for (k, p) in res.progs.iter().enumerate() {
        if taken_in(&walk, k, &last) {
            return true;
        }
        walk.go(p);
        let before = std::mem::replace(&mut last, p.args.last().unwrap_or(&p.head).clone());
        // cmd 와 PowerShell 의 type 은 파일을 여는 말이다. bash 의 type 은 이름만 본다
        let sees = has(SEES, &p.name) && !(p.name == "type" && d.g.style == Style::Windows);
        let only = sees && !flow::lists(p) || p.name == "git" && git_args(&p.args).first().is_some_and(|a| GIT_SEES.contains(&a.as_str()));
        let only = only && !(p.name == "git" && flow::lists(p));
        // 화면에만 보인 이름은 for 가 있어도 넘겨받는 것이 없다
        let feeds = feeds || loops && (p.handed || p.deep || kept || !flow::flows(res, k).is_empty());
        let quiet = has(progs::QUIET, &p.name) || only && !feeds && !(p.handed && taken);
        let notes = p.name == "git" && git_args(&p.args).first().is_some_and(|a| a == "commit" || a == "tag");
        if quiet || notes || has(progs::FINDERS, &p.name) {
            told.extend(&p.args);
        } else {
            acts = true;
        }
        if quiet {
            // 찍은 이름을 받아 여는 것이 뒤에 있으면 그 이름은 여는 길이다
            let to = flow::flows(res, k);
            if p.args.iter().any(|w| p.handed && taken && shows(&walk, w, &before, p.deep) || passed(&walk, &to, w, &before, p.deep)) {
                return true;
            }
            continue;
        }
        if names_only(p) && keeps_diary(res) {
            told.extend(&p.args);
            continue;
        }
        // 남기는 글(커밋)에 적은 길은 여는 것이 아니다
        if words(p).iter().any(|w| has(CLOUD, &p.name) && !w.starts_with('-') && secret(w) || !notes && inside(&walk, w, p.deep) || check(&walk, w, p.deep))
            || !notes && words(p).iter().any(|w| w.contains(['$', '{']) && shows(&walk, w, &before, p.deep))
            || flow::scripted(p).iter().any(|w| check(&walk, w, p.deep))
        {
            return true;
        }
    }
    if taken_in(&walk, res.progs.len(), &last) {
        return true;
    }
    // 이어 적은 글은 그것을 받는 프로그램과, 그 프로그램이 내놓은 것을 받는 것들이 쓴다
    let fed = |at: usize| flow::owners(res, at).chain(flow::flows(res, at)).collect::<Vec<_>>();
    if res.docs.iter().any(|(at, t)| passed(&walk, &fed(*at), t, &last, false)) {
        return true;
    }
    let codes = res.docs.iter().filter(|(at, _)| fed(*at).iter().any(|p| has(progs::CODERS, &p.name))).map(|d| &d.1);
    codes.chain(&res.code).any(|t| vault(t) || flow::opened(t).any(|f| check(&walk, f, false)))
        || acts && res.words.iter().any(|w| !told.contains(&w) && inside(&walk, w, false))
        || res.writes.iter().any(|w| inside(&walk, &w.path, w.deep) || check(&walk, &w.path, w.deep))
}

/// sqlite3 가 보기만 하는가.
fn only_asks(p: &Prog) -> bool {
    static SEE: LazyLock<Regex> = LazyLock::new(|| {
        re(r"(?i)^\s*(?:select|explain|values|with|pragma\s+[\w.]+\s*(?:\(|$)|\.(?:headers?|mode|tables?|schema|indexes|width|separator|dump|databases)\b)")
    });
    static CHANGE: LazyLock<Regex> = LazyLock::new(|| {
        re(
            r"(?i)\b(?:insert|update|delete|drop|alter|create|replace\s+into|attach|vacuum|reindex|load_extension|writefile)\b|\.(?:import|restore|output|once|backup|clone|shell|system|read|save|open)\b",
        )
    });
    let said = plain(&p.args);
    said.len() > 1 && said[1..].iter().all(|q| SEE.is_match(q) && !CHANGE.is_match(q))
}

/// 보이는 모양만 바꾸는 sqlite3 의 말
const FLAGS: Names = Names(&["-readonly -header -noheader -column -line -list -csv -json -table -box -markdown"]);

/// plop 의 기록 파일을 보기만 하는 sqlite3 인가.
fn diary(p: &Prog) -> bool {
    let said = plain(&p.args);
    let named = said.first().is_some_and(|f| DIARY.is_match(f)) && !said[1..].iter().any(|q| secret(q) || OPENS.is_match(q));
    // -cmd, -init 처럼 다른 물음을 함께 읽히는 것이 있으면 무엇을 하는지 다 보지 못한 것이다
    let known = p.args.iter().filter(|a| a.starts_with('-')).all(|a| has(FLAGS, a)) && p.args.iter().any(|a| a == "-readonly");
    ["sqlite3", "/usr/bin/sqlite3"].contains(&p.head.as_str()) && named && known && only_asks(p)
}
/// 물음 속에서 다른 파일을 여는 말
static OPENS: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)\b(?:readfile|fsdir|edit|load_extension)\s*\("));
static DIARY: LazyLock<Regex> = LazyLock::new(|| re(r"^[^$`:]*/plop\.db$"));

/// 이 줄이 통째로 plop 의 기록을 보기만 하는가: 환경을 바꾸지 않고, 적거나 넘기지 않고, 함께 도는 것도 이름이나 받은 글만 보인다.
/// sqlite3 하나만 보면 보기여도, 그 줄이 sqlite3 를 다른 것으로 바꿔 두었거나 나온 글을 돌리면 다른 일이 된다.
pub fn keeps_diary(res: &Scan) -> bool {
    const NAMES: Names = Names(&["cd pwd echo true ls stat du df"]);
    const TAKES: Names = Names(&["head tail wc"]);
    let takes = |p: &Prog| has(TAKES, &p.name) && p.args.iter().all(|a| a.starts_with('-') && !a.contains('=') || a.bytes().all(|c| c.is_ascii_digit()));
    let bare = !(res.shifty || res.fed || res.input || res.pours) && res.code.is_empty() && res.known.is_empty() && res.tainted.is_empty();
    // ./head 처럼 자리를 적은 것은 이름만 같은 다른 프로그램일 수 있다
    let real = |p: &Prog| ["", "/bin/", "/usr/bin/"].iter().any(|d| p.head.strip_prefix(d) == Some(&*p.name));
    let calm = |p: &Prog| !p.deep && (diary(p) || real(p) && (!p.args.iter().any(|a| secret(a)) && has(NAMES, &p.name) || takes(p)));
    bare && res.writes.iter().all(|w| w.path == "/dev/null") && res.progs.iter().any(diary) && res.progs.iter().all(calm)
}

/// plop 의 기록에 어떤 표와 칸이 있는지만 보는가. 이름뿐이라 적힌 글은 한 줄도 나오지 않는다.
/// 정해진 꼴 그대로일 때만 그렇다고 본다: 함수, 괄호, 묶음 물음, 다른 표가 하나라도 있으면 아니다.
fn names_only(p: &Prog) -> bool {
    static NAMES: LazyLock<Regex> = LazyLock::new(|| {
        re(concat!(
            r"(?i)^\s*(?:\.(?:tables|schema|indexes)(?:[ \t]+\w+)?",
            r"|select\s+(?:count\(\*\)|\*|(?:name|sql|type|tbl_name)(?:\s*,\s*(?:name|sql|type|tbl_name))*)\s+from\s+sqlite_(?:master|schema)",
            r"(?:\s+where\s+(?:name|type|tbl_name)\s*(?:=|like)\s*'[\w%]*'(?:\s+and\s+(?:name|type|tbl_name)\s*(?:=|like)\s*'[\w%]*')*)?(?:\s+order\s+by\s+(?:name|type|tbl_name))?",
            r"|pragma\s+table_info\(\s*'?\w+'?\s*\))\s*;?\s*$"
        ))
    });
    let said = plain(&p.args);
    diary(p) && said.len() > 1 && said[1..].iter().all(|q| NAMES.is_match(q))
}

/// 이 프로그램이 읽어 가기만 하는 인자들을 뺀 나머지: 베끼는 것은 마지막 자리만 바꾼다.
pub fn changed_args(p: &Prog) -> Vec<&String> {
    let named: Vec<&String> = p.args.iter().filter(|a| !a.starts_with('-') && a.len() < 300).collect();
    match p.name.as_str() {
        "cp" | "rsync" | "ditto" | "tar" | "zip" => named.last().copied().into_iter().collect(),
        "sqlite3" if only_asks(p) => vec![],
        _ => named,
    }
}

/// 보기만 하거나 plop 이 맡긴 일의 자리라, 시스템을 바꾸는 것이 아닌 곳. arg 는 쓰는 자리가 아니라 프로그램에 준 이름일 때.
pub fn calm(s: &Spot, arg: bool) -> bool {
    static NOTES: LazyLock<Regex> =
        LazyLock::new(|| re(r"/\.claude/(?:projects|worktrees)/|/\.gemini/(?:antigravity[^/]*/(?:brain|builtin|bin|scratch)|skills)(?:/|$)"));
    static READ: LazyLock<Regex> =
        LazyLock::new(|| re(r"/\.claude/(?:skills|plugins)/|^/(?:system|library|private/etc|etc)(?:/|$)|^/dev/(?:std(?:in|out|err)|fd/\d+|null)$"));
    let k = s.key.to_lowercase();
    NOTES.is_match(&k) || arg && (READ.is_match(&k) || Path::new(&s.show).is_dir() && s.show.rsplit('/').next().is_some_and(|n| n.starts_with('.')))
}

/// 키 보관소의 이름만 보는가: 목록, 서명 확인, 저장소 기록, 글 찾기. 돌리거나 다른 것에 넘기면 아니다.
pub fn sees_box(res: &Scan, text: &str) -> bool {
    const LOOKS: Names = Names(&["git codesign spctl"]);
    let looks = |p: &Prog| {
        has(SEES, &p.name) || has(progs::QUIET, &p.name) || has(progs::FINDERS, &p.name) || has(LOOKS, &p.name) && (p.name == "git" || progs::reads(p))
    };
    !res.fed
        && !FEEDS.is_match(text)
        && !res.writes.iter().any(|w| KEYBOX.is_match(&w.path))
        && res.progs.iter().all(|p| !KEYBOX.is_match(&format!("{} {}", p.head, p.args.join(" "))) || looks(p) && !KEYBOX.is_match(&p.head))
}

/// 맡긴 일이 아닌 다른 것에게 시켜 plop 을 부르는가. plop 은 맡긴 일이 보낸 바꾸기는 스스로 거절하지만, 이렇게 온 것은 사람이 보낸 것으로 보인다.
pub fn by_others(res: &Scan) -> bool {
    const OTHERS: Names = Names(&["launchctl osascript at batch crontab shortcuts automator schtasks register-scheduledtask"]);
    res.progs.iter().any(|p| has(OTHERS, &p.name))
}
