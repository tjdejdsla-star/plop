//! 일이 고친 가지를 올리고 PR 을 만든다(server/gitpr.py 의 make_pr·_pr_one).
use super::remote::{self, Remote};
use super::{gh, places, refuse, tip};
use crate::os::proc::Output;
use crate::prelude::*;
use crate::site::git::git;
use crate::site::rec::Site;
use crate::store::scrub;
use regex::Regex;
use std::sync::LazyLock;

static MADE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"https://github\.com/\S+/pull/(\d+)").unwrap());
const NOWHERE: &str = "이 작업에는 올릴 작업 폴더가 없어요.";
const NOT_HUB: &str = "GitHub 저장소가 아니라 PR 을 만들 수 없어요.";
const NOT_SENT: &str = pc!("브랜치를 GitHub에 올리지 못했어요. PC 의 git 로그인을 확인해 주세요.");
/// 요약과 바뀐 파일을 이만큼만 적는다
const SUMMARY: usize = 3000;
const FILES: usize = 30;

/// 한 자리의 결과. 화면에는 `row` 의 모양으로 간다.
enum Out {
    /// 만들었다(이미 있던 것이면 그것)
    Made {
        url: String,
        number: i64,
        repo: String,
        /// 전에 만든 PR 에 더 고친 것만 올렸다
        again: bool,
    },
    /// 가지만 올리고, 마저 만드는 주소
    Open(String),
    /// 포크라서 어디에 낼지 골라야 한다(원본 "나/앱")
    Fork(String),
    Failed {
        why: String,
        said: String,
    },
}

pub fn make(app: &A, rq: &Rq) -> Res {
    let (job, d) = (rq.n(0), rq.json()?);
    super::confirmed(&d, "PR 만들기")?;
    crate::site::still(app, job)?;
    let (sites, asked) = (places(app, job), Asked::new(app, job, &d));
    if sites.is_empty() {
        return refuse(json!({"error": NOWHERE}));
    }
    let made: Vec<(Site, Out)> = sites.into_iter().map(|s| (s.clone(), one(app, &s, &asked))).collect();
    if let Some(parent) = made.iter().find_map(|(_, o)| if let Out::Fork(p) = o { Some(p) } else { None }) {
        return refuse(json!({
            "ask": "원본 저장소로 낼까요?", "fork": true, "parent": parent, "error": "포크 저장소예요. 어디에 낼지 골라 주세요.",
            "choices": [{"to": "parent", "label": "원본에 내기"}, {"to": "fork", "label": "내 포크에 내기"}],
        }));
    }
    for (s, o) in &made {
        keep(app, job, s, o);
    }
    let prs: Vec<Value> = made.iter().map(|(s, o)| row(s, o)).collect();
    match prs.iter().find(|p| p["ok"] == true) {
        Some(p) => Ok(json!({"ok": true, "url": p["url"], "made": p["made"], "number": p["number"], "say": p["say"], "prs": prs}).into()),
        None => refuse(json!({"error": prs[0]["error"], "prs": prs})),
    }
}

/// 만든 것을 자리에 적고 일의 기록에 남긴다.
fn keep(app: &A, job: i64, s: &Site, o: &Out) {
    match o {
        Out::Made { url, number, repo, again } => {
            super::write(app, job, s, |s| {
                (s.pr, s.pr_number, s.pr_repo) = (Some(url.clone()), Some(*number), Some(repo.clone()));
                s.pr_tip = tip(s);
                if s.pr_last["checks"] == "fail" {
                    s.pr_last["checks"] = json!("running"); // 새로 올린 것은 검사도 새로 돈다
                }
            });
            app.store.note_quiet(job, &if *again { format!("PR #{number}에 변경 내용을 올렸어요") } else { format!("PR 을 만들었어요: {url}") });
        }
        Out::Open(url) => app.store.note_quiet(job, &format!("PR 을 만들 주소를 열었어요: {url}")),
        Out::Failed { why, .. } => app.store.note_quiet(job, why),
        Out::Fork(_) => {}
    }
    app.store.changed();
}

fn row(s: &Site, o: &Out) -> Value {
    let mut v = match o {
        Out::Made { url, number, repo, again } => {
            let say = if *again { "변경 내용을 올렸어요".into() } else { format!("PR #{number} 을 만들었어요.") };
            json!({"ok": true, "made": !again, "url": url, "number": number, "repo": repo, "say": say})
        }
        Out::Open(url) => json!({"ok": true, "made": false, "url": url, "say": "브랜치를 올렸어요. 열린 화면에서 PR 만들기를 마쳐 주세요."}),
        Out::Failed { why, said } => json!({"ok": false, "error": why, "said": said}),
        Out::Fork(parent) => json!({"ok": false, "fork": true, "parent": parent}),
    };
    v["site"] = json!(s.name);
    v["branch"] = json!(s.branch);
    v
}

/// 사람이 적어 준 것과, 적지 않았으면 일에서 뽑은 것.
struct Asked {
    title: String,
    body: String,
    draft: bool,
    to: String,
}

impl Asked {
    fn new(app: &A, job: i64, d: &Value) -> Asked {
        let given = |k: &str| Some(st(&d[k]).trim().to_string()).filter(|s| !s.is_empty());
        let j = app.store.job(job).unwrap_or_default();
        let title = given("title").unwrap_or_else(|| j.s("title").to_string());
        Asked { title: head(&title, 120), body: given("body").unwrap_or_else(|| body(app, &j)), draft: d["draft"] == true, to: st(&d["to"]).into() }
    }
}

/// 아무것도 적지 않고 올리면 적힐 제목과 설명.
pub fn words(app: &A, job: i64) -> (String, String) {
    let a = Asked::new(app, job, &Value::Null);
    (a.title, a.body)
}

/// GitHub 에 적을 일의 요약. 이 PC 의 폴더 이름(사용자 이름이 들었다)과 열쇠처럼 보이는 글은 걷어 낸다.
pub(super) fn story(j: &Row) -> String {
    let mut text = [j.s("summary"), j.s("result_text")].into_iter().find(|s| !s.trim().is_empty()).map(crate::result::lines::unmarked).unwrap_or_default();
    for s in crate::site::rec::load(crate::site::rec::owner(j)).sites {
        for at in [s.dir, s.origin].iter().filter(|p| !p.as_os_str().is_empty()) {
            let at = at.to_string_lossy();
            text = text.replace(&format!("{at}{}", std::path::MAIN_SEPARATOR), "").replace(&*at, &s.name);
        }
    }
    if let Some(home) = std::env::home_dir() {
        text = text.replace(&*home.to_string_lossy(), "~");
    }
    scrub(text.trim(), SUMMARY)
}

/// 일의 요약과 바뀐 파일.
fn body(app: &A, j: &Row) -> String {
    let told = Some(story(j)).filter(|t| !t.is_empty()).unwrap_or_else(|| "plop 이 만든 변경 내용이에요.".into());
    let mut lines = vec![told];
    let files = crate::result::diff(app, j)["files"].as_array().cloned().unwrap_or_default();
    if !files.is_empty() {
        lines.push(format!("\n바뀐 파일 {}개", files.len()));
        lines.extend(files.iter().take(FILES).map(|f| format!("- {} (+{} -{})", st(&f["path"]), int(&f["add"]), int(&f["del"]))));
    }
    lines.join("\n")
}

fn one(app: &A, s: &Site, asked: &Asked) -> Out {
    let failed = |why: &str, said: String| Out::Failed { why: why.into(), said };
    let Some(r) = remote::of(&s.origin) else { return failed(NOT_HUB, String::new()) };
    let base = s.base_branch.as_deref().unwrap_or("main");
    let to = if r.github() { target(app, &r, &s.branch, &asked.to) } else { Ok((r.path.clone(), s.branch.clone())) };
    let (repo, head) = match to {
        Ok(to) => to,
        Err(out) => return out,
    };
    if let Err(said) = push(app, s, &r) {
        return failed(NOT_SENT, scrub(&said, SUMMARY));
    }
    if let (Some(url), Some(number), Some(repo)) = (&s.pr, s.pr_number, &s.pr_repo) {
        if !["merged", "closed"].contains(&st(&s.pr_last["state"])) {
            return Out::Made { url: url.clone(), number, repo: repo.clone(), again: true };
        }
    }
    if let Some(url) = r.request(base, &s.branch) {
        return Out::Open(url);
    }
    let compare = format!("https://github.com/{repo}/compare/{}...{}?expand=1", url_part(base), head.split(':').map(url_part).collect::<Vec<_>>().join(":"));
    if gh::program(app).is_none() {
        return Out::Open(compare);
    }
    let mut args = vec!["pr", "create", "--repo", &repo, "--head", &head, "--base", base, "--title", &asked.title, "--body-file", "-"];
    if asked.draft {
        args.push("--draft");
    }
    let o = gh::run(app, &args, Some(&asked.body));
    // 이미 만든 PR 이 있으면 gh 는 실패하면서 그 주소를 말한다
    match MADE.captures(&format!("{}\n{}", o.out, o.err)) {
        Some(m) => Out::Made { url: m[0].to_string(), number: m[1].parse().unwrap_or(0), repo, again: false },
        None if gh::ready(app) => failed("PR 을 만들지 못했어요.", scrub(&gh::why(&o), SUMMARY)),
        None => Out::Open(compare),
    }
}

/// 어느 저장소의 어느 가지로 낼까. 내 포크면 원본에 낼지 먼저 묻는다.
fn target(app: &A, r: &Remote, branch: &str, to: &str) -> Result<(String, String), Out> {
    let own = Ok((r.path.clone(), branch.to_string()));
    if to == "fork" {
        return own;
    }
    // 보지 못하면(gh 가 없거나 로그인 전) 그 저장소에 그대로 낸다
    let v = gh::ask(app, &["repo", "view", &r.path, "--json", "isFork,parent"]).unwrap_or_default();
    let parent = format!("{}/{}", st(&v["parent"]["owner"]["login"]), st(&v["parent"]["name"]));
    if v["isFork"] != true || parent.starts_with('/') || parent.ends_with('/') {
        return own;
    }
    if to == "parent" {
        let me = r.path.split('/').next().unwrap_or("");
        return Ok((parent, format!("{me}:{branch}")));
    }
    Err(Out::Fork(parent))
}

/// 옮겨 온(fork) 저장소면 그 원본. 화면이 어디에 낼지 미리 고르게 한다.
pub fn parent(app: &A, s: &Site) -> Option<String> {
    let r = remote::of(&s.origin).filter(Remote::github)?;
    gh::program(app)?;
    match target(app, &r, &s.branch, "") {
        Err(Out::Fork(parent)) => Some(parent),
        _ => None,
    }
}

/// 가지를 올린다. PC 의 git 로그인으로 안 되면 gh 의 로그인을 이번 한 번만 빌린다(설정은 고치지 않는다).
fn push(app: &A, s: &Site, r: &Remote) -> Result<(), String> {
    let Some(tip) = tip(s) else { return Err(NOWHERE.into()) };
    let spec = format!("{tip}:refs/heads/{}", s.branch);
    // 큰 파일(LFS)은 훅이 올린다
    let send = |more: &[&str]| git(&s.origin).with_hooks().long(&[more, &["push", "origin", &spec]].concat());
    let first = send(&[]);
    if first.ok() {
        return Ok(());
    }
    if let Some(gh) = gh::program(app).filter(|_| r.github() && r.https && gh::ready(app)) {
        let lend = format!("credential.helper=!'{}' auth git-credential", gh.to_string_lossy().replace('\\', "/"));
        if send(&["-c", "credential.helper=", "-c", &lend]).ok() {
            return Ok(());
        }
    }
    Err(tail(&first))
}

/// 까닭은 끝의 몇 줄에 있다.
fn tail(o: &Output) -> String {
    let all = format!("{}\n{}", o.out.trim(), o.err.trim());
    let lines: Vec<&str> = all.lines().filter(|l| !l.trim().is_empty()).collect();
    lines[lines.len().saturating_sub(12)..].join("\n")
}
