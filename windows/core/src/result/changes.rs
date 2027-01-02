//! 일이 git 폴더에서 바꾼 파일. 결과 창의 '변경'이 읽는다(server/expert.py 의 diff, server/diffx.py 의 decorate).
//! 일이 끝날 때 한 번 세어 자료 폴더 changes/ 에 적어 둔다. 나중에 세면 뒤에 한 다른 일의 것까지 섞인다.
//! 따로 난 자리에서 한 일은 그 자리가 갈라진 커밋과, 그 밖의 일은 시작하기 앞의 마지막 커밋과 견주고 도는 동안 손댄 파일만 센다.
//! git 폴더가 아니거나 git 이 없으면 빈 목록이다(Mac 판과 같다).
use super::files::{self, Found};
use super::plain::{has, rx};
use crate::app::A;
use crate::conf;
use crate::os::proc;
use crate::site::{self, View};
use crate::store::{scrub, Row, Store};
use crate::util::*;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

const LIMIT: Duration = Duration::from_secs(30);
/// 화면에 줄 글의 길이와, 글까지 보여 줄 파일 수
const PATCH_MAX: usize = 200_000;
const PATCH_FILES: usize = 200;
const FILES_MAX: usize = 1000;
const NEW_BYTES: u64 = 200_000;
const BIG_LINES: i64 = 3000;
/// 끝난 카드에 보일 수를 적어 두는 칸
const SUM: &str = "x:";
/// 커밋이 하나도 없을 때 견줄 빈 자리(git 이 정해 둔 이름)
const EMPTY_TREE: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";

rx!(IMAGE, r"(?i)\.(png|jpe?g|gif|webp|svg|bmp|ico|avif)$");
rx!(TABLE, r"(?i)\.(csv|tsv|xlsx?|ods)$");
rx!(BINARY, r"(?i)\.(pdf|zip|gz|7z|msi|mp[34]|mov|wav|m4a|woff2?|ttf|otf|db|sqlite|bin|exe|so|dll|lib|a|o|obj|jar|hwpx?|docx|pptx)$");
rx!(
    CODE,
    r"(?i)\.(py|[mc]?js|tsx?|jsx|swift|go|rs|java|kt|c|h|cc|cpp|hpp|mm?|rb|php|sh|ps1|bat|cmd|css|scss|html?|vue|svelte|json|ya?ml|toml|sql|lua|dart|cs|csproj|xaml|xml|gradle)$"
);

rx!(TEST, r"(?i)(^|/)(tests?|__tests__|specs?)/|(^|/)test_[^/]+$|_test\.[a-z]+$|\.(test|spec)\.[a-z]+$|Tests?\.swift$");
rx!(
    MADE,
    r"(^|/)(package-lock\.json|yarn\.lock|pnpm-lock\.yaml|Cargo\.lock|poetry\.lock|Podfile\.lock|Package\.resolved|composer\.lock|Gemfile\.lock|go\.sum)$|(^|/)(dist|build|generated|__generated__|\.next|out)/|\.min\.(js|css)$|_pb2\.py$|\.pb\.go$|\.g\.dart$"
);

/// 바뀐 것 한 벌: {files: [{site, path, add, del, binary, kind, hard?, say?}], sites: [{name, branch, base, range, patch, cut}]}
pub fn of(app: &A, j: &Row) -> Value {
    let kept = || fs::read_to_string(place(j)).ok().map(|s| parse(&s)).filter(Value::is_object);
    let live = || count(app, j);
    let views = site::views(j);
    // 합치기 앞의 자리는 아직 바뀔 수 있어 그때그때 센다
    let got = if views.iter().any(|v| v.tip.is_none()) {
        live().or_else(kept)
    } else {
        kept().or_else(|| (!views.is_empty() || j.s("status") == "running").then(live).flatten())
    };
    let mut v = got.unwrap_or_else(|| json!({"files": [], "sites": []}));
    // 이 PC 의 어느 자리인지는 화면이 쓰지 않는다
    for site in v["sites"].as_array_mut().into_iter().flatten().filter_map(Value::as_object_mut) {
        site.shift_remove("root");
        site.shift_remove("tip");
    }
    let out = site::taken(site::rec::owner(j));
    if !out.is_empty() {
        v["taken"] = json!(out);
    }
    v
}

/// 끝난 카드에 보일 수: {files, add, del}. 바꾼 것이 없으면 없다.
pub fn sums(s: &Store, ids: &[i64]) -> HashMap<i64, Value> {
    let keys = ids.iter().map(|id| format!("'{SUM}{id}'")).collect::<Vec<_>>().join(",");
    let rows = s.q(&format!("SELECT k, v FROM kv WHERE k IN ({keys})"), []);
    rows.iter().filter_map(|r| Some((r.s("k").strip_prefix(SUM)?.parse().ok()?, r.json("v")))).filter(|(_, v)| truthy(&v["files"])).collect()
}

fn sum(v: &Value) -> Value {
    let of = |k: &str| v["files"].as_array().into_iter().flatten().map(|f| int(&f[k])).sum::<i64>();
    json!({"files": v["files"].as_array().map_or(0, Vec::len), "add": of("add"), "del": of("del")})
}

/// 일이 끝났다. 지금까지 바뀐 것을 적어 둔다. 셈이 길어져도 끝남 알림이 늦지 않게 뒤에서 한다.
pub fn finished(app: &A, j: &Row) {
    if ["quick", "review"].contains(&j.s("kind")) {
        return;
    }
    let (app, id) = (app.clone(), j.i("id"));
    crate::app::App::thread("바뀐 것 세기", move || {
        let Some(j) = app.store.job(id) else { return };
        if let Some(v) = count(&app, &j).filter(|v| truthy(&v["files"])) {
            keep(&app, &j, &v);
            app.store.changed();
        }
    });
}

fn keep(app: &A, j: &Row, v: &Value) {
    let to = place(j);
    let made = to.parent().map(fs::create_dir_all).transpose().and_then(|_| fs::write(&to, v.to_string()));
    if let Err(e) = made {
        crate::note!("변경 내용을 저장하지 못했어요: {e}");
    }
    app.store.set(&format!("{SUM}{}", j.i("id")), sum(v));
}

/// 옮겨 온 코드 일은 바뀐 것을 센 적이 없다. 자리의 기록으로 켤 때 한 번 세어 두어야 지난 결과에서도 바뀐 것이 열린다.
pub fn start(app: &A) {
    let app = app.clone();
    crate::app::App::thread("지난 일의 바뀐 것 세기", move || {
        let new = |j: &Row| j.s("status") == "done" && app.store.get(&format!("{SUM}{}", j.i("id"))).is_null() && !site::views(j).is_empty();
        for j in site::rec::jobs().into_iter().filter_map(|id| app.store.job(id)).filter(new) {
            keep(&app, &j, &count(&app, &j).unwrap_or(Value::Null));
        }
        app.store.changed();
    });
}

fn place(j: &Row) -> PathBuf {
    conf::data().join("changes").join(format!("{}.json", j.i("id")))
}

fn count(app: &A, j: &Row) -> Option<Value> {
    let views = site::views(j);
    if !views.is_empty() {
        let mut all = json!({"files": [], "sites": []});
        for one in views.iter().filter_map(|v| compare(v, |_| true)) {
            for k in ["files", "sites"] {
                all[k].as_array_mut()?.extend(one[k].as_array().cloned().unwrap_or_default());
            }
        }
        return Some(all);
    }
    let (since, until) = (j.f("started"), if j.f("finished") > 0.0 { j.f("finished") } else { now() });
    (since > 0.0).then(|| look(&crate::work::folder_of(app, j), since, until)).flatten()
}

/// 고친 그림의 앞·뒤. 바뀐 것으로 센 그림만 준다. 없으면 까닭.
pub fn picture(j: &Row, path: &str, before: bool) -> Result<Found, &'static str> {
    let gone = "이 일이 바꾼 파일 가운데 그 그림이 없어요.";
    let v = fs::read_to_string(place(j)).map(|s| parse(&s)).unwrap_or_default();
    let at = v["files"].as_array().and_then(|a| a.iter().position(|f| f["path"] == path && f["kind"] == "image")).ok_or(gone)?;
    let name = &v["files"][at]["site"];
    let site = v["sites"].as_array().and_then(|a| a.iter().find(|s| s["name"] == *name)).ok_or(gone)?;
    let root = PathBuf::from(st(&site["root"]));
    let (kind, ctype) = files::kind_of(Path::new(path)).ok_or(gone)?;
    let file = match site["tip"].as_str().filter(|_| !before).or(before.then(|| st(&site["base"]))) {
        Some(commit) => old_picture(j, at, &root, commit, path),
        None => Some(root.join(path)).filter(|p| p.is_file()),
    };
    let none = if before {
        "고치기 전 쪽에는 그 그림이 없어요(새로 만들었거나 지운 파일)."
    } else {
        "고친 뒤 쪽에는 그 그림이 없어요(새로 만들었거나 지운 파일)."
    };
    file.map(|path| Found { path, kind, ctype }).ok_or(none)
}

/// 그 커밋의 그림을 꺼내 자료 폴더에 둔다.
fn old_picture(j: &Row, at: usize, root: &Path, base: &str, path: &str) -> Option<PathBuf> {
    let to = place(j).with_file_name(format!("{}-{at}-{}.{}", j.i("id"), head(base, 8), ext(path)));
    if to.is_file() {
        return Some(to);
    }
    let mut p =
        proc::spawn(git(root).args(["cat-file", "blob", &format!("{base}:{path}")]).stdout(fs::File::create(&to).ok()?).stderr(std::process::Stdio::null()))
            .ok()?;
    if p.wait(LIMIT) == Some(0) {
        return Some(to);
    }
    let _ = fs::remove_file(&to);
    None
}

/// 개발 도구가 없는 Mac 의 git 은 부를 때마다 설치 창을 띄우는 껍데기다. 그때는 없는 것을 불러 조용히 안 되게 한다.
fn program() -> PathBuf {
    if cfg!(target_os = "macos") {
        proc::find("git", &[]).unwrap_or_else(|| "/nowhere/git".into())
    } else {
        "git".into()
    }
}

fn git(dir: &Path) -> Command {
    let mut c = Command::new(program());
    // 한글 이름을 그대로 받고, 사용자의 보기 설정에 휘둘리지 않는다
    c.arg("-C").arg(dir).args(["-c", "core.quotepath=false", "-c", "color.ui=false", "-c", "core.fsmonitor=false"]).env("GIT_OPTIONAL_LOCKS", "0");
    c
}

fn run(dir: &Path, args: &[&str]) -> Option<String> {
    proc::output(git(dir).args(args), None, LIMIT).ok().filter(proc::Output::ok).map(|o| o.out)
}

struct Changed {
    path: String,
    add: i64,
    del: i64,
    binary: bool,
    /// git 이 아직 모르는 새 파일의 바뀐 글
    fresh: Option<String>,
}

fn look(dir: &Path, since: f64, until: f64) -> Option<Value> {
    let root = PathBuf::from(run(dir, &["rev-parse", "--show-toplevel"])?.trim());
    let base = run(&root, &["rev-list", "-1", &format!("--min-age={}", since as i64), "HEAD"]).map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    let name = root.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let branch = run(&root, &["rev-parse", "--abbrev-ref", "HEAD"]).unwrap_or_default().trim().to_string();
    // 도는 동안 손댄 파일만. 지운 파일은 때를 알 수 없어 함께 센다
    let touched = |p: &str| match fs::symlink_metadata(root.join(p)).and_then(|m| m.modified()) {
        Ok(t) => t.duration_since(std::time::UNIX_EPOCH).is_ok_and(|t| (since - 2.0..=until + 2.0).contains(&t.as_secs_f64())),
        Err(_) => true,
    };
    compare(&View { name, branch, base: base.unwrap_or_else(|| EMPTY_TREE.into()), tip: None, root: root.clone() }, touched)
}

/// 두 자리를 견준 한 벌. touched 가 고른 파일만 센다.
fn compare(v: &View, touched: impl Fn(&str) -> bool) -> Option<Value> {
    let list = changed(v, touched)?;
    let (patch, cut) = patch(v, &list);
    let files: Vec<Value> = list.iter().map(|c| row(c, &v.name)).collect();
    let short = |s: &str| if s.len() == 40 { head(s, 12) } else { s.to_string() };
    let range = v.tip.iter().fold(short(&v.base), |r, tip| format!("{r}..{}", short(tip)));
    let site = json!({"name": v.name, "root": v.root, "branch": v.branch, "base": v.base, "tip": v.tip, "range": range, "patch": patch, "cut": cut});
    Some(json!({"files": files, "sites": [site]}))
}

fn changed(v: &View, touched: impl Fn(&str) -> bool) -> Option<Vec<Changed>> {
    let root = v.root.as_path();
    let mut out = vec![];
    let mut args = vec!["diff", "--no-ext-diff", "--no-textconv", "--no-renames", "--numstat", "-z", &v.base];
    args.extend(v.tip.as_deref());
    for line in run(root, &args)?.split('\0') {
        let mut c = line.splitn(3, '\t');
        let (Some(add), Some(del), Some(path)) = (c.next(), c.next(), c.next()) else { continue };
        if touched(path) {
            out.push(Changed { path: path.into(), add: add.parse().unwrap_or(0), del: del.parse().unwrap_or(0), binary: add == "-", fresh: None });
        }
    }
    let new = if v.tip.is_some() { String::new() } else { run(root, &["ls-files", "-z", "--others", "--exclude-standard"])? };
    for path in new.split('\0').filter(|p| !p.is_empty()) {
        if out.len() < FILES_MAX && touched(path) {
            out.push(fresh(root, path));
        }
    }
    out.truncate(FILES_MAX);
    out.sort_by(|a, b| a.path.cmp(&b.path));
    Some(out)
}

/// 새로 만든 파일. git 에 물으면 아무것도 나오지 않아 바뀐 글을 손수 적는다.
fn fresh(root: &Path, path: &str) -> Changed {
    let p = root.join(path);
    let small = fs::metadata(&p).is_ok_and(|m| m.len() <= NEW_BYTES);
    let text = small.then(|| fs::read(&p).ok()).flatten().and_then(|b| String::from_utf8(b).ok()).filter(|t| !t.contains('\0'));
    let Some(text) = text else { return Changed { path: path.into(), add: 0, del: 0, binary: true, fresh: None } };
    let n = text.lines().count() as i64;
    let body: String = text.lines().map(|l| format!("+{l}\n")).collect();
    let made = format!("diff --git a/{path} b/{path}\nnew file mode 100644\n--- /dev/null\n+++ b/{path}\n@@ -0,0 +1,{n} @@\n{body}");
    Changed { path: path.into(), add: n, del: 0, binary: false, fresh: Some(made) }
}

/// 바뀐 글. 길면 자르고 잘랐다고 알린다. 비밀번호와 열쇠로 보이는 것은 가린다.
fn patch(v: &View, list: &[Changed]) -> (String, bool) {
    let old: Vec<&str> = list.iter().filter(|c| c.fresh.is_none() && !c.binary).map(|c| c.path.as_str()).take(PATCH_FILES).collect();
    let mut args = vec!["diff", "--no-ext-diff", "--no-textconv", "--no-renames", &v.base];
    args.extend(v.tip.as_deref());
    args.push("--");
    args.extend(&old);
    let mut all = if old.is_empty() { String::new() } else { run(&v.root, &args).unwrap_or_default() };
    all.extend(list.iter().filter_map(|c| c.fresh.as_deref()));
    let cut = all.chars().count() > PATCH_MAX || list.len() > PATCH_FILES;
    (head(&scrub(&all, 0), PATCH_MAX), cut)
}

fn row(c: &Changed, site: &str) -> Value {
    let kind = kind_of(&c.path, c.binary);
    let mut v = json!({"site": site, "path": c.path, "add": c.add, "del": c.del, "binary": c.binary, "kind": kind});
    for (mark, _) in [("test", &*TEST), ("gen", &*MADE)].iter().filter(|(_, rule)| has(rule, &c.path)) {
        v[*mark] = json!(true);
    }
    let why = match () {
        _ if c.binary && kind != "image" || kind == "binary" => "보기 어려운 파일이에요(글이 아닌 파일)",
        _ if c.add + c.del > BIG_LINES => "보기 어려운 파일이에요(바뀐 줄이 너무 많아요)",
        _ => return v,
    };
    v["hard"] = json!(true);
    v["say"] = json!(why);
    v
}

fn kind_of(path: &str, binary: bool) -> &'static str {
    match () {
        _ if has(&IMAGE, path) => "image",
        _ if has(&TABLE, path) => "table",
        _ if binary || has(&BINARY, path) => "binary",
        _ if has(&CODE, path) => "code",
        _ => "text",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_files_touched_by_the_job_are_counted() {
        let room = super::files::tests::room();
        let d = room.as_path();
        let git = |args: &[&str]| assert!(run(d, args).is_some(), "{args:?}");
        let commit = |at: i64| {
            let day = format!("{at} +0000");
            let mut c = super::git(d);
            c.args(["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-qam", "x"]).env("GIT_COMMITTER_DATE", &day).env("GIT_AUTHOR_DATE", &day);
            assert!(proc::output(&mut c, None, LIMIT).unwrap().ok());
        };
        let start = now();
        git(&["init", "-q"]);
        fs::write(d.join("글.md"), "하나\n둘\n").unwrap();
        fs::write(d.join("앞서.txt"), "처음\n").unwrap();
        git(&["add", "-A"]);
        commit(start as i64 - 100);
        // 일을 시작하기 앞에 사람이 고쳐 둔 것은 세지 않는다
        fs::write(d.join("앞서.txt"), "사람이 고침\n").unwrap();
        let old = std::time::SystemTime::now() - Duration::from_secs(60);
        fs::File::options().write(true).open(d.join("앞서.txt")).unwrap().set_modified(old).unwrap();
        // 일이 커밋까지 해도, 새 파일이어도 센다
        fs::write(d.join("글.md"), "하나\n셋\n").unwrap();
        git(&["add", "글.md"]);
        fs::write(d.join("새 것.py"), "print(1)\n").unwrap();
        let v = look(d, start - 5.0, now()).unwrap();
        let got: Vec<_> = v["files"].as_array().unwrap().iter().map(|f| (st(&f["path"]), int(&f["add"]), int(&f["del"]), st(&f["kind"]))).collect();
        assert_eq!(got, [("글.md", 1, 1, "text"), ("새 것.py", 1, 0, "code")]);
        let p = st(&v["sites"][0]["patch"]);
        assert!(p.contains("+++ b/글.md\n") && p.contains("-둘\n+셋") && p.contains("diff --git a/새 것.py b/새 것.py") && !p.contains("사람이"), "{p}");
        assert!(look(&std::env::temp_dir().join("없는 폴더"), start, now()).is_none());
    }

    #[test]
    fn a_job_without_changes_has_empty_lists() {
        let app = super::files::tests::room().app();
        let id = app.store.add_job(crate::store::NewJob { title: "조사".into(), status: "running".into(), ..Default::default() });
        assert_eq!(of(&app, &app.store.job(id).unwrap()), json!({"files": [], "sites": []}));
    }
}
