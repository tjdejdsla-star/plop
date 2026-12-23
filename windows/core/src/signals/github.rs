//! 내 저장소의 GitHub Actions 실행이 실패했는지. `gh` 가 깔려 있고 로그인돼 있을 때만 본다.
//!
//! 저장소마다 원본 가지(default branch)만 본다. 작업하던 가지나 남이 보낸 PR 의 실패로는 사람을 부르지 않는다.
use super::card::{self, News};
use super::sources::{self, Source};
use super::{issues, Live};
use crate::os::proc;
use crate::prelude::*;
use std::collections::HashMap;
use std::process::Command;
use std::time::Duration;

/// `gh api <주소>` 한 번. 시험에서는 가짜를 준다.
pub type Ask<'a> = &'a dyn Fn(&str) -> Result<Value, String>;

const LIMIT: Duration = Duration::from_secs(25);
/// 본 것을 이만큼만 기억한다
const SEEN: usize = 1500;
pub(super) const NO_GH: &str = pc!("GitHub 프로그램(gh)이 이 PC 에 없어요. 깔고 로그인하면 지켜볼 수 있어요.");
pub(super) const NO_LOGIN: &str = "gh 로 GitHub 에 로그인돼 있지 않아요. 명령 창에서 gh auth login 을 해 주세요.";
/// gh 는 로그인이 필요하면 이 번호로 끝난다
const NEEDS_LOGIN: i32 = 4;

pub fn ask(path: &str) -> Result<Value, String> {
    let name = std::env::var("PLOP_GH").unwrap_or("gh".into());
    let gh = proc::find(&name, &["C:/Program Files/GitHub CLI".into()]).ok_or(NO_GH)?;
    let mut cmd = Command::new(gh);
    cmd.args(["api", path]).env("GH_PROMPT_DISABLED", "1").env("GH_NO_UPDATE_NOTIFIER", "1");
    let o = proc::output(&mut cmd, None, LIMIT).map_err(|_| format!("GitHub 가 {}초 넘게 답이 없어 이번엔 건너뛰었어요(시간 넘김)", LIMIT.as_secs()))?;
    match o.code {
        0 => Ok(parse(&o.out)),
        NEEDS_LOGIN => Err(NO_LOGIN.into()),
        _ => Err(match head(&one_line(&o.err), 200) {
            e if e.is_empty() => "gh 실패".into(),
            e => e,
        }),
    }
}

/// 살펴볼 저장소.
pub struct Repo {
    /// "나/앱"
    pub full: String,
    branch: String,
}

impl Repo {
    pub fn name(&self) -> &str {
        self.full.rsplit('/').next().unwrap_or(&self.full)
    }
}

/// 지난번까지 본 것. 처음 보는 것은 기준으로만 삼는다.
pub struct Seen {
    ids: Vec<String>,
    /// 이미 본 적 있는 종류
    pub kinds: Vec<String>,
    first: bool,
}

impl Seen {
    fn read(s: &Store) -> Seen {
        let v = s.get(&sources::seen_key("github"));
        let list = |k: &str| v[k].as_array().into_iter().flatten().filter_map(Value::as_str).map(String::from).collect();
        Seen { ids: list("ids"), kinds: list("ev"), first: !truthy(&v) }
    }

    /// 처음 보는 것이면 적고 true.
    pub fn add(&mut self, id: String) -> bool {
        let new = !self.ids.contains(&id);
        if new {
            self.ids.push(id);
        }
        new
    }

    fn write(mut self, s: &Store) {
        let old = self.ids.len().saturating_sub(SEEN);
        self.ids.drain(..old);
        s.set(&sources::seen_key("github"), json!({"at": now(), "ids": self.ids, "ev": self.kinds}));
    }
}

pub fn look(app: &A, c: &Source, gh: Ask) -> Result<(), String> {
    let live = app.of::<Live>();
    let me = match live.github.lock().clone() {
        Some(me) => me,
        None => st(&gh("user")?["login"]).to_string(),
    };
    *live.github.lock() = Some(me.clone()).filter(|m| !m.is_empty());
    let days = num(&c.raw["days"]).max(1.0);
    let since = utc(now() - days * 86400.0);
    let repos = repos(gh, &since, int(&c.raw["max_repos"]).clamp(1, 30) as usize)?;
    let mut seen = Seen::read(&app.store);
    let ring = c.events().contains(&"fail");
    for r in &repos {
        runs(app, gh, r, &mut seen, ring)?;
    }
    issues::look(app, c, gh, &issues::Place { me: &me, repos: &repos, since: &since }, &mut seen)?;
    seen.write(&app.store);
    issues::tidy(&app.store, gh)
}

fn utc(at: f64) -> String {
    chrono::DateTime::from_timestamp(at as i64, 0).map(|t| t.format("%Y-%m-%dT%H:%M:%SZ").to_string()).unwrap_or_default()
}

/// 요즘 손댄 내 저장소.
fn repos(gh: Ask, since: &str, most: usize) -> Result<Vec<Repo>, String> {
    let all = gh("user/repos?sort=pushed&per_page=30")?;
    let live = |r: &&Value| st(&r["pushed_at"]) >= since && !truthy(&r["archived"]) && truthy(&r["default_branch"]);
    let one = |r: &Value| Repo { full: st(&r["full_name"]).into(), branch: st(&r["default_branch"]).into() };
    Ok(all.as_array().into_iter().flatten().filter(live).take(most).map(one).collect())
}

/// 원본 가지에서 끝난 실행을 본다. 뒤에 성공한 실행이 있으면 앞의 실패는 이미 풀린 것이다.
fn runs(app: &A, gh: Ask, repo: &Repo, seen: &mut Seen, ring: bool) -> Result<(), String> {
    let got = gh(&format!("repos/{}/actions/runs?branch={}&per_page=5", repo.full, url_part(&repo.branch)))?;
    // 남의 갈래 저장소에서 온 PR 도 제 가지 이름을 main 이라 적을 수 있다
    let own = |r: &&Value| {
        let from = st(&r["head_repository"]["full_name"]);
        r["head_branch"] == repo.branch.as_str() && !st(&r["event"]).starts_with("pull_request") && (from.is_empty() || from == repo.full)
    };
    let all: Vec<&Value> = got["workflow_runs"].as_array().into_iter().flatten().filter(own).collect();
    let mut passed: HashMap<String, i64> = HashMap::new();
    for r in all.iter().filter(|r| r["conclusion"] == "success") {
        let last = passed.entry(what(r)).or_default();
        *last = int(&r["id"]).max(*last);
    }
    let over = |of: &str, id: i64| passed.get(of).is_some_and(|p| *p > id);
    for old in app.store.q("SELECT key, detail FROM signals WHERE source='github' AND state='new' AND who=?", [&repo.full]) {
        let d = old.json("detail");
        if over(st(&d["of"]), int(&d["run"])) {
            card::resolve(&app.store, old.s("key"), "그 뒤에 한 실행이 성공해서 카드를 내렸어요.", None);
        }
    }
    for r in all {
        let id = int(&r["id"]);
        // 도는 중이면 끝난 뒤 다음 차례에 본다
        if r["status"] != "completed" || !seen.add(id.to_string()) || seen.first || !ring {
            continue;
        }
        if ["failure", "timed_out", "startup_failure"].contains(&st(&r["conclusion"])) && !over(&what(r), id) {
            failed(app, repo, r);
        }
    }
    Ok(())
}

/// 실행 이름과 가지. 같은 것끼리만 앞뒤를 견준다.
fn what(r: &Value) -> String {
    format!("{} {}", st(&r["name"]), st(&r["head_branch"]))
}

fn failed(app: &A, repo: &Repo, r: &Value) {
    let (full, name, branch) = (&repo.full, repo.name(), &repo.branch);
    let flow = r["name"].as_str().filter(|n| !n.is_empty()).unwrap_or("빌드");
    let (url, id) = (st(&r["html_url"]), int(&r["id"]));
    card::fire(
        app,
        News {
            source: "github",
            key: format!("github:{id}"),
            title: format!("{name} 빌드 실패"),
            ask: format!("{name} 저장소의 {flow} 실행이 {branch} 가지에서 실패했어요. 원인을 찾아 고쳐 볼까요?"),
            task: format!(
                "GitHub {full} 저장소의 {flow} 실행이 실패했어요(가지 {branch}, 커밋 {}, {url}). gh 로 실패한 단계의 기록을 읽고 원인을 찾아 고쳐 주세요. \
                 저장소에 올리기 전에는 확인을 받아요.",
                head(st(&r["head_sha"]), 7)
            ),
            text: format!("{full} · {flow} · {} · {}", st(&r["conclusion"]), head(st(&r["display_title"]), 200)),
            who: full.clone(),
            project: Some(name.into()),
            detail: json!({"url": url, "run": id.to_string(), "of": what(r)}),
            ..News::default()
        },
    );
}
