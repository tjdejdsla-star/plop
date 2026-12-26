//! 돌리는 코드가 불러 쓰는 파일들과 그것을 찾는 폴더들. 누르는 글을 다른 파일에 두고 불러 쓰는 일이 흔하다.
//! 폴더는 넉넉히 잡는다. 엉뚱한 파일을 보아도 막는 쪽으로만 틀린다.
use super::super::chrome::name::rx;
use super::super::place::Ground;
use super::super::settled;
use super::{runs, Hit, Line, Reader};
use crate::prelude::*;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

rx! {
    // require("./a.js") · import x from "a" · ruby 의 require_relative "a" · perl 의 do "a.pl"
    NAMED = r#"\b(?:require(?:_relative)?|import|from|load|do)\b\s*\(?\s*["'`]([^"'`\n]+)["'`]"#;
    // import a, b · from tools import (a, b) · from .import a · from a import* · try: import a
    PYTHON = r"(?m)(?:^|[;:])[ \t]*(?:from[ \t]*\.*([\w.]*)[ \t]*)?import([ \t]*\([^)]*|[ \t]*\*|(?:[ \t]|\\\r?\n)(?:[\w., \t]|\\\r?\n)*)";
    MODULE = r#"\b(?:import_module|__import__|run_module)\s*\(\s*["']\.*([\w.]+)["']"#;
    LOADER = r"(?m)\b(?:spec_from_file_location|SourceFileLoader|load_source)\b.*$";
    // sys.path 에 더하는 말. 줄을 바꿔 들여 쓴 것까지
    ADDS = r"\bsys\.path\b(?:\s*\.\s*(?:insert|append|extend)\s*\(|\s*\[[^\]\n]*\]\s*=|\s*\+?=)[^\n]*(?:\n[ \t]+[^\n]*)*";
    SET = r"(?m)(?:^|;)[ \t]*(?:for[ \t]+(\w+)[ \t]+in\b|(\w+)[ \t]*=(?!=))[ \t]*([^\n;]+)";
    WORD = r"\b[A-Za-z_]\w*\b";
    TEXT = r#"["']([^"'\n]{1,300})["']"#;
    UP = r"\bparent\b|dirname\b";
    PARENTS = r"\bparents\s*\[\s*(\d)\s*\]";
    PATHS = r#"(?i)\b(?:PYTHONPATH|NODE_PATH)["']?\s*\+?=\s*(?:"([^"\n]*)"|'([^'\n]*)'|((?:\$\([^)\n]*\)|[^\s;&|()"'])+))"#;
    // 무엇인지 모르는 앞부분: $PWD/ · $(pwd)/ · f"{HERE}/"
    LEAD = r"^.*(?:\$\([^)]*\)|\$\w+|\})/*";
}

/// 한 명령에서 읽어 볼, 불러 쓰는 파일의 수
const PARTS: usize = 240;
pub(super) const LENT: &str = pc!("PC 화면: 불러 쓰는 파일에 화면을 누르는 코드가 있음");
/// 불러 쓰는 파일 때문에 걸렸을 때. 누르려던 것이 아닐 때가 많아, 무엇 때문인지와 이제 할 것을 적는다.
pub(super) const BY_LENT: &str = pc!(
    "[실행하지 않음] 이 명령이 불러 쓰는 파일 FILE 에 PC 화면을 누르는 코드가 있다. 하루 안에 바뀐 파일이라, 결제나 제출을 누르게 되는지 plop 이 가려낼 수 없어 하지 않았다. \
     이 명령이 하려던 일 자체를 막은 것은 아니다. 화면을 누르지 않는 일이면 그 파일을 불러 쓰지 않는 방법으로 해도 된다. 누르는 코드를 옮겨 적거나 숨기지는 않는다. \
     그래도 못 하면 '못 한 것:' 에 무엇을 못 했는지와, 화면에서 결제나 제출을 누르지 못하게 하는 plop 의 장치가 함께 쓰는 파일 때문에 막았다는 것을 쉬운 말로 적는다."
);
/// 끝 이름을 빼고 적은 파이썬 모듈에 붙여 볼 것들
const PY: [&str; 3] = [".py", "/__init__.py", "/__main__.py"];

impl Reader<'_> {
    /// 명령에 적힌 코드가 불러 쓰는 파일들의 속. 스크립트 파일의 코드는 scripts 로 그 폴더와 함께 받는다.
    pub(super) fn brings(&mut self, line: &Line, text: &str, scripts: Vec<(PathBuf, String)>) {
        let res = line.res;
        let been: BTreeSet<PathBuf> = runs::been(self.g, res, line.cwd).iter().map(|s| PathBuf::from(&s.show)).collect();
        let said: Vec<String> = PATHS.captures_iter(text).flatten().filter_map(|c| (1..4).find_map(|k| c.get(k))).map(|m| m.as_str().into()).collect();
        let told = said.iter().flat_map(|t| t.split([':', ';'])).flat_map(|t| res.means(t)).flat_map(|t| places(self.g, &been, &[t]));
        let told: Vec<PathBuf> = told.collect();
        self.dirs.extend(told);
        self.been.extend(been);
        let mut near = self.suites(res, line.cwd);
        if res.progs.iter().any(|p| super::progs::has(super::progs::CODERS, &p.name)) {
            res.code.iter().chain(res.docs.iter().map(|d| &d.1)).for_each(|code| near.extend(self.beside(None, code)));
        }
        // python3 -m tools.mac 은 tools/mac.py 를 바로 돌린다
        for p in res.progs.iter().filter(|p| p.name == "python") {
            let next = |k: usize, rest: &str| if rest.is_empty() { p.args.get(k + 1).cloned() } else { Some(rest.into()) };
            let module = p.args.iter().enumerate().find_map(|(k, a)| next(k, a.strip_prefix("-m")?));
            let ran = module.map_or(vec![], |m| self.beside(None, &format!("import {m}")));
            ran.iter().for_each(|f| near.extend(self.part(f, true)));
        }
        scripts.iter().for_each(|(dir, code)| near.extend(self.beside(Some(dir), code)));
        // 오래된 것은 보지 않는다: 이 일이 적은 것이 아니라 프로젝트의 것이고, 불러 쓴다고 그 안의 누르기를 다 하지는 않는다
        // 읽은 것만 센다: 더한 폴더가 많으면 오래된 파일만으로 몫이 차서 정작 방금 적은 것을 못 본다.
        // 새로 뜬 작업 자리에서는 프로젝트의 파일도 모두 방금 것이라 몫을 넉넉히 둔다
        let (mut seen, mut read) = (BTreeSet::new(), 0);
        while let Some(path) = near.pop().filter(|_| read < PARTS && seen.len() < PARTS * 10) {
            if seen.insert(path.clone()) && runs::recent(&path, now()) {
                read += 1;
                near.extend(self.part(&path, settled::fresh(&path, now())));
            }
        }
    }

    /// 코드 파일 하나의 속. 그것이 또 불러 쓰는 파일들을 준다.
    /// 저장소에 오래 있던 글(new 가 아님)이면 그 속의 누르기는 세지 않되, 그 뒤에 방금 적은 것이 있을 수 있어 따라는 간다.
    pub(super) fn part(&mut self, path: &Path, new: bool) -> Vec<PathBuf> {
        let Some(body) = runs::body_of(path) else { return vec![] };
        let was = self.hits.len();
        if new {
            self.code(&body, false);
        }
        self.hits[was..].iter_mut().filter(|h| **h == Hit::Unknown).for_each(|h| *h = Hit::Lent(path.to_path_buf()));
        self.beside(path.parent(), &body)
    }

    /// 코드가 불러 쓰는 것 가운데 자리에 있는 파일들. 코드가 더한 폴더는 그것이 불러 쓰는 코드에도 남는다.
    fn beside(&mut self, dir: Option<&Path>, code: &str) -> Vec<PathBuf> {
        let from: BTreeSet<PathBuf> = dir.map(Path::to_path_buf).into_iter().chain(self.been.iter().cloned()).collect();
        self.dirs.extend(added(self.g, &from, code));
        let dirs: BTreeSet<&PathBuf> = from.iter().chain(&self.dirs).collect();
        let names = names(code);
        dirs.iter().flat_map(|d| names.iter().map(|n| d.join(n))).filter(|p| runs::there(p)).collect()
    }
}

/// 코드가 불러 쓰는 것들의 이름. 받아 깐 꾸러미의 이름도 들지만 곁에 그런 파일이 없으면 빠진다.
fn names(code: &str) -> BTreeSet<String> {
    let one = |c: fancy_regex::Captures<str>| c.get(1).map_or(String::new(), |m| m.as_str().into());
    let module = |n: String| PY.map(|end| n.trim_matches('.').replace('.', "/") + end);
    let files = NAMED.captures_iter(code).flatten().map(one).flat_map(|n: String| runs::ENDS.map(|end| runs::unaddressed(&n) + end));
    let python = PYTHON.captures_iter(code).flatten().flat_map(|c| {
        let from = c.get(1).map_or("", |m| m.as_str());
        // from tools import mac 의 mac 은 tools/mac.py 일 수도, tools.py 속의 이름일 수도 있다
        let words = c[2].split(['(', ',', '\n', '\\']).filter_map(|w| w.split_whitespace().next()).map(|w| format!("{from}.{w}"));
        words.chain([from.to_string()]).collect::<Vec<_>>()
    });
    let modules = python.chain(MODULE.captures_iter(code).flatten().map(one)).filter(|n| !n.trim_matches('.').is_empty()).flat_map(module);
    let loaded = LOADER.find_iter(code).flatten().flat_map(|m| texts(m.as_str()));
    files.chain(modules).chain(loaded).collect()
}

fn texts(code: &str) -> Vec<String> {
    TEXT.captures_iter(code).flatten().map(|c| c[1].to_string()).collect()
}

/// 코드가 sys.path 에 더하는 폴더들. 변수에 담아 둔 자리는 담은 글로 바꾸어 세 번까지 풀어 본다.
fn added(g: &Ground, from: &BTreeSet<PathBuf>, code: &str) -> BTreeSet<PathBuf> {
    let mut lines: BTreeSet<String> = ADDS.find_iter(code).flatten().map(|m| m.as_str().to_string()).collect();
    let mut set: BTreeMap<&str, String> = BTreeMap::new();
    for c in SET.captures_iter(code).flatten().take_while(|_| !lines.is_empty()) {
        let (Some(name), Some(to)) = (c.get(1).or(c.get(2)), c.get(3)) else { continue };
        let held = set.entry(name.as_str()).or_default();
        if held.len() < 2000 {
            held.extend([' '].into_iter().chain(to.as_str().chars().take(500)));
        }
    }
    let (mut out, mut seen) = (BTreeSet::new(), BTreeSet::new());
    for _ in 0..4 {
        lines.retain(|l| seen.insert(l.clone()));
        for l in &lines {
            let deep = PARENTS.captures_iter(l.as_str()).flatten().filter_map(|c| c[1].parse::<usize>().ok()).max().map_or(0, |n| n + 1);
            let ups = deep.max(UP.find_iter(l.as_str()).flatten().count()).max(1);
            let bases: BTreeSet<PathBuf> = from.iter().flat_map(|d| d.ancestors().take(ups)).map(Path::to_path_buf).collect();
            // 변수에 담은 글은 따로도 본다: 따옴표 속의 f"{HERE}/{d}" 에 바꿔 넣으면 짝이 어긋난다
            let held: BTreeSet<&str> = WORD.find_iter(l.as_str()).flatten().filter_map(|w| set.get(w.as_str())).map(String::as_str).collect();
            held.into_iter().chain([l.as_str()]).for_each(|t| out.extend(places(g, &bases, &texts(t))));
            out.extend(bases);
        }
        let put = |c: &fancy_regex::Captures<str>| set.get(&c[0]).cloned().unwrap_or(c[0].into());
        lines = lines.iter().filter(|l| l.len() < 4000).map(|l| WORD.replace_all(l.as_str(), put).into_owned()).collect();
    }
    out
}

/// 글로 적힌 조각들이 가리킬 수 있는 폴더들: 하나씩, 그리고 잇달아 적힌 것을 이어 붙여서.
fn places(g: &Ground, bases: &BTreeSet<PathBuf>, said: &[String]) -> BTreeSet<PathBuf> {
    let home = PathBuf::from(&g.home.show);
    let said: Vec<&str> = said.iter().map(|t| t.trim_start_matches("~/")).take(40).collect();
    // 이어 붙여 보는 것은 앞의 열둘까지. 그 뒤로는 하나씩만 본다
    let runs = (0..said.len()).flat_map(|from| (from + 1..=said.len().min(12).max(from + 1)).map(move |to| (from, to)));
    let mut out = BTreeSet::new();
    for (from, to) in runs {
        let whole = said[from..to].iter().fold(PathBuf::new(), |p, t| p.join(t)).to_string_lossy().into_owned();
        let tail = LEAD.replace(&whole, "").into_owned();
        for piece in [whole, tail].into_iter().filter(|t| !t.is_empty() && !t.starts_with("//") && !t.starts_with("\\\\")) {
            out.extend(bases.iter().chain([&home]).map(|b| b.join(&piece)).filter(|d| d.is_dir()));
        }
    }
    out
}
