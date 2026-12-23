//! 말만 보고 어느 폴더의 일인지 정한다. 하나로 확실할 때만 정하고, 아니면 후보를 AI 에 넘긴다. 사람에게 되묻지 않는다.
use super::known::{catalog, choices, Finds, Known, Spot, KEPT, LOOKED, RECENT, USED};
use super::look::{around, is_shelf, shelved, Looks};
use super::place::{called, name_of, Folder, Ground};
use super::words::{self, addressed, alias, asks_work, common, mentioned, norm, said, Said};
use crate::store::Store;
use fancy_regex::Regex;
use std::sync::LazyLock;

/// 글에 온전히 적은 자리. 조사가 붙어 있어도("~\work\app에서") 읽는다.
static PATH: LazyLock<Regex> = LazyLock::new(|| {
    // 따옴표 없이 적은 "/낱말" 은 자리가 아닐 때가 많다. Mac 에서는 사람의 폴더가 놓이는 곳만 읽는다
    let (quoted, bare) = match cfg!(target_os = "macos") {
        true => ("(?:~/|/)", "(?:~/|/Users/|/Volumes/)"),
        false => (r"(?:~|[a-zA-Z]:)[/\\]", r"(?:~|[a-zA-Z]:)[/\\]"),
    };
    Regex::new(&format!(r#""({quoted}[^"\n]+)"|'({quoted}[^'\n]+)'|(?<!\S)({bare}[^\s'"<>]+)"#)).unwrap()
});
/// 인터넷 주소와 메일 주소. 그 안의 낱말은 사람이 말한 이름이 아니다.
static ADDRESS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)(?:https?://|www\.)\S+|[\w-]+(?:\.[\w-]+)+/\S*|\S+@\S+").unwrap());

/// 정한 것. 하나로 확실하면 Sure, 여럿이면 Maybe, 이어 둔 폴더를 못 열면 Lost.
#[derive(Clone, Debug)]
pub enum Place {
    Nowhere,
    /// 폴더와 근거: path(말에 적힘), name(말에 나온 이름), room(이 프로젝트가 써 온 곳)
    Sure(Folder, &'static str),
    Maybe(Vec<Folder>, Vec<String>),
    Lost(String),
}

/// 정한 폴더와, 그 폴더를 부르는 이름.
#[derive(Clone, Debug)]
pub struct Pick {
    pub place: Place,
    pub alias: String,
}

pub struct Look<'a> {
    pub s: &'a Store,
    pub g: &'a Ground,
    pub looks: &'a Looks,
    pub again: bool,
}

/// 이름 하나로 찾은 폴더들과, 있어야 하는데 없는 자리.
struct Named {
    key: String,
    name: String,
    rows: Vec<Folder>,
    gone: Option<String>,
}

impl Look<'_> {
    pub fn auto(&self, text: &str, spot: &Spot) -> Pick {
        let project = &spot.project;
        let nowhere = |place| Pick { place, alias: project.clone() };
        let (rows, written) = self.written(text);
        if let ([one], 1) = (rows.as_slice(), written) {
            let alias = if project.is_empty() { one.name() } else { project.clone() };
            return Pick { place: Place::Sure(one.clone(), "path"), alias };
        }
        if !asks_work(text) {
            return nowhere(Place::Nowhere);
        }
        let body = ADDRESS.replace_all(text, " ").into_owned();
        let body = PATH.replace_all(&body, " ").into_owned();
        let here = alias(project);
        let known = catalog(self.s, spot);
        let names = names(&body, &here, &known);
        let (own, mut lost) = if project.is_empty() { (vec![], None) } else { self.own(project, &known) };
        let found = self.named(&names, &known);
        let mut hits: Vec<(String, Vec<Folder>)> = vec![];
        for n in &found {
            let rows: Vec<Folder> = n.rows.iter().filter(|r| !own.iter().any(|o| o.path == r.path)).cloned().collect();
            lost = lost.or_else(|| n.gone.clone());
            // "유리 정원"과 "정원"이 다 맞으면 긴 쪽이 말한 이름이다
            let longer = found.iter().any(|m| m.key != n.key && m.key.contains(&n.key) && !m.rows.is_empty());
            if !rows.is_empty() && !longer {
                hits.push((n.name.clone(), rows));
            }
        }
        let other = once(hits.iter().flat_map(|(_, rows)| rows.iter().cloned()));
        let called: Vec<String> = hits.into_iter().map(|(n, _)| n).collect();
        if !project.is_empty() && !other.is_empty() {
            // 프로젝트 안에서 다른 이름을 불렀다. 말없이 옮기지도, 이름을 흘려듣지도 않는다
            return nowhere(Place::Maybe(lately(own.into_iter().chain(other)), called));
        }
        if !own.is_empty() && names.iter().any(|n| !found.iter().any(|f| f.key == n.key) && addressed(&n.name, &body)) {
            return nowhere(Place::Maybe(lately(own.into_iter()), vec![project.clone()]));
        }
        let how = if own.is_empty() { "name" } else { "room" };
        let rows = if own.is_empty() { other } else { own };
        match rows.as_slice() {
            [one] => Pick { place: Place::Sure(one.clone(), how), alias: called.first().filter(|_| project.is_empty()).unwrap_or(project).clone() },
            // 고를 것이 없다: "타이머 앱 만들어 줘"는 폴더가 아니라 만들 것의 이름이다
            [] => nowhere(lost.map(Place::Lost).unwrap_or(Place::Nowhere)),
            _ => nowhere(Place::Maybe(lately(rows.into_iter()), if called.is_empty() { vec![project.clone()] } else { called })),
        }
    }

    /// 글에 적힌 폴더들과, 적힌 자리의 수. 없는 자리를 적었으면 둘이 다르다.
    fn written(&self, text: &str) -> (Vec<Folder>, usize) {
        let paths: Vec<String> = PATH
            .captures_iter(text)
            .flatten()
            .filter_map(|c| (1..=3).find_map(|i| c.get(i)).map(|m| m.as_str().trim_end_matches([',', '，', '.', '。', ')']).to_string()))
            .collect();
        let one = |p: &String| self.g.real(p).or_else(|| self.g.real(&words::unsuffixed(p))).and_then(|p| self.g.describe(&p, "직접 지정"));
        (once(paths.iter().take(8).filter_map(one)), paths.len())
    }

    /// 말을 보낸 프로젝트의 폴더.
    fn own(&self, project: &str, known: &[Known]) -> (Vec<Folder>, Option<String>) {
        let key = alias(project);
        if !known.iter().any(|k| k.rank == KEPT && alias(&k.name) == key) {
            let mut used = Finds::new(self.g);
            for k in known.iter().filter(|k| k.rank == USED) {
                used.add(&k.path, k.via, k.rank, |_| true);
            }
            if !used.rows.is_empty() || common(project) {
                return (used.rows, None);
            }
        }
        let one = [Said { key, name: project.into(), folder: false }];
        self.named_of(&one, known, false).pop().map(|n| (n.rows, n.gone)).unwrap_or_default()
    }

    fn named(&self, names: &[Said], known: &[Known]) -> Vec<Named> {
        self.named_of(names, known, true)
    }

    /// 이름마다 맞는 폴더. here 가 거짓이면 이 프로젝트에서 쓴 것은 빼고 본다(이미 본 것).
    fn named_of(&self, names: &[Said], known: &[Known], here: bool) -> Vec<Named> {
        let kept = choices(self.s);
        let (mut out, mut rest) = (vec![], vec![]);
        for n in names {
            let mine: Vec<&Known> = known.iter().filter(|k| k.rank == KEPT && alias(&k.name) == n.key).collect();
            let Some(first) = mine.first() else {
                rest.push(n);
                continue;
            };
            let mut finds = Finds::new(self.g);
            for k in &mine {
                if kept.get(&n.key).is_some_and(|rec| self.g.same(rec).is_some()) {
                    finds.add(&k.path, k.via, k.rank, |_| true);
                }
            }
            let gone = finds.rows.is_empty().then(|| first.path.clone());
            out.push(Named { key: n.key.clone(), name: n.name.clone(), rows: finds.rows, gone });
        }
        if rest.is_empty() {
            return out;
        }
        let around = around(self.looks, self.g, false, self.again);
        let shelved = shelved(self.g, &rest.iter().map(|n| n.name.clone()).collect::<Vec<_>>());
        for n in rest {
            let mut finds = Finds::new(self.g);
            for k in known.iter().filter(|k| k.rank < KEPT && (here || k.rank != USED) && (alias(&k.name) == n.key || alias(&last(&k.path)) == n.key)) {
                finds.add(&k.path, k.via, k.rank, |f| n.folder || f.is_project());
            }
            // 흔한 낱말도 어떤 폴더의 이름이다. 폴더라고 불렀거나 프로젝트로 보일 때만 일할 곳으로 친다
            let fits = |f: &Folder| n.folder || f.is_project() || f.path.parent().is_some_and(|p| is_shelf(self.g, p));
            for p in around.paths.iter().filter(|p| called(p, &n.key)) {
                finds.add(&p.to_string_lossy(), "이름 일치", RECENT, fits);
            }
            for p in shelved.paths.iter().filter(|p| called(p, &n.key)) {
                finds.add(&p.to_string_lossy(), "개발 폴더", RECENT, fits);
            }
            if !finds.rows.is_empty() {
                out.push(Named { key: n.key.clone(), name: n.name.clone(), rows: finds.places(), gone: None });
            }
        }
        out
    }
}

fn last(path: &str) -> String {
    name_of(std::path::Path::new(path))
}

/// 말에 나온 이름들. plop 이 아는 폴더의 이름은 부탁하는 낱말 앞이 아니어도 된다.
fn names(body: &str, here: &str, known: &[Known]) -> Vec<Said> {
    let mut out: Vec<Said> = said(body).into_iter().filter(|n| n.key != here).collect();
    let low = norm(body);
    for k in known {
        let key = alias(&k.name);
        if key.chars().count() < 2 || key == here || out.iter().any(|n| n.key == key) || !low.contains(&norm(&k.name)) || common(&k.name) {
            continue;
        }
        if let Some(folder) = mentioned(&k.name, body) {
            out.push(Said { key, name: k.name.clone(), folder });
        }
    }
    out
}

fn once(rows: impl Iterator<Item = Folder>) -> Vec<Folder> {
    let mut out: Vec<Folder> = vec![];
    for r in rows {
        if !out.iter().any(|o| o.path == r.path) {
            out.push(r);
        }
    }
    out
}

/// AI 가 고를 후보 여섯. 써 본 폴더가 먼저고, 그 안에서는 요즘 바뀐 것부터.
fn lately(rows: impl Iterator<Item = Folder>) -> Vec<Folder> {
    let mut rows: Vec<(bool, f64, Folder)> = rows.map(|f| (["이름 일치", "개발 폴더"].contains(&f.via), f.changed(), f)).collect();
    rows.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.total_cmp(&a.1)));
    rows.truncate(6);
    rows.into_iter().map(|r| r.2).collect()
}

/// 폴더를 고르는 창. 사람이 목록을 읽고 고르므로 이름의 일부만 맞아도 보인다.
pub struct Shelf {
    pub reason: &'static str,
    pub rows: Vec<Folder>,
    pub alias: String,
    pub denied: bool,
    pub kept: bool,
}

impl Look<'_> {
    pub fn browse(&self, query: &str, spot: &Spot) -> Shelf {
        let project = spot.project.clone();
        let plain = |reason, rows, alias, denied, kept| Shelf { reason, rows, alias, denied, kept };
        let typed = query.starts_with(['~', '/', '\\']) || query.get(1..3).is_some_and(|s| s == ":\\" || s == ":/");
        if typed {
            return match self.g.real(query).and_then(|p| self.g.describe(&p, "직접 지정")) {
                Some(f) => plain("직접 지정한 폴더예요.", vec![f.clone()], if project.is_empty() { f.name() } else { project }, false, false),
                None => plain("경로와 접근 권한을 확인해 주세요.", vec![], project, true, false),
            };
        }
        let (known, kept) = (catalog(self.s, spot), choices(self.s));
        let mut finds = Finds::new(self.g);
        if query.is_empty() {
            let focus = alias(&project);
            let record = kept.get(&focus).filter(|_| !focus.is_empty());
            let mut known: Vec<&Known> = known.iter().collect();
            known.sort_by_key(|k| (focus.is_empty() || alias(&k.name) != focus, std::cmp::Reverse(k.rank)));
            known.iter().for_each(|k| finds.add(&k.path, k.via, k.rank, |_| true));
            let reason = match record {
                Some(rec) if self.g.same(rec).is_none() => "기억한 폴더를 열 수 없어요. 새 위치를 선택하거나 연결을 지워 주세요.",
                Some(_) => "이 프로젝트에 기억한 원본이 있어요. 이번에만 다른 폴더를 선택할 수도 있어요.",
                None if finds.rows.is_empty() => pc!("PC의 폴더 이름이나 경로로 찾아보세요."),
                None => "최근 사용하거나 연결한 폴더예요.",
            };
            return plain(reason, finds.rows, project, false, record.is_some());
        }
        let seen = around(self.looks, self.g, true, self.again);
        let key = alias(query);
        let rows = |fits: &dyn Fn(&str, &str) -> bool, finds: &mut Finds, near: bool| {
            for k in known.iter().filter(|k| fits(&k.name, &last(&k.path))) {
                finds.add(&k.path, if near { "비슷한 이름" } else { k.via }, if near { LOOKED } else { k.rank }, |_| true);
            }
            for p in seen.paths.iter().filter(|p| fits(&name_of(p), "")) {
                finds.add(&p.to_string_lossy(), if near { "비슷한 이름" } else { "이름 일치" }, RECENT, |_| true);
            }
        };
        rows(&|a, b| alias(a) == key || alias(b) == key, &mut finds, false);
        rows(&|a, b| !key.is_empty() && alias(&format!("{a} {b}")).contains(&key), &mut finds, true);
        let record = kept.get(&alias(if project.is_empty() { query } else { &project }));
        let label = if project.is_empty() { record.map(|r| crate::util::st(&r["alias"]).to_string()).unwrap_or_default() } else { project };
        let reason = if finds.rows.is_empty() { pc!("다른 이름이나 PC의 경로로 찾아보세요.") } else { "작업할 폴더를 선택하세요." };
        plain(reason, finds.rows, label, seen.denied, record.is_some())
    }
}
