//! 내 저장소의 GitHub Actions 실행이 실패했는지. `gh` 가 깔려 있고 로그인돼 있을 때만 본다.
//!
//! 저장소마다 원본 가지(default branch)만 본다. 작업하던 가지나 남이 보낸 PR 의 실패로는 사람을 부르지 않는다.
use super::card::{self, News};
use super::sources::{self, Source};
use super::{issues, Live};
use crate::os::proc;
use crate::prelude::*;
use crate::workfolders::clones;
use std::collections::BTreeMap;
use std::process::Command;
use std::time::Duration;

/// `gh api <주소>` 한 번. 시험에서는 가짜를 준다.
pub type Ask<'a> = &'a dyn Fn(&str) -> Result<Value, String>;

const LIMIT: Duration = Duration::from_secs(25);
/// 본 것을 이만큼만 기억한다
const SEEN: usize = 1500;
const BROKEN: [&str; 3] = ["failure", "timed_out", "startup_failure"];
pub(super) const NO_GH: &str = pc!("GitHub 프로그램(gh)이 이 PC 에 없어요. 설치하고 로그인하면 지켜볼 수 있어요.");
pub(super) const NO_LOGIN: &str = "gh 로 GitHub 에 로그인돼 있지 않아요. 명령 창에서 gh auth login 을 해 주세요.";
/// gh 는 로그인이 필요하면 이 번호로 끝난다
const NEEDS_LOGIN: i32 = 4;

pub fn ask(path: &str) -> Result<Value, String> {
    let name = std::env::var("PLOP_GH").unwrap_or("gh".into());
    let gh = proc::find(&name, &["C:/Program Files/GitHub CLI".into()]).ok_or(NO_GH)?;
    let mut cmd = Command::new(gh);
    cmd.args(["api", path]).env("GH_PROMPT_DISABLED", "1").env("GH_NO_UPDATE_NOTIFIER", "1");
    let o = proc::output(&mut cmd, None, LIMIT).map_err(|_| format!("GitHub 가 {}초 넘게 답이 없어 이번엔 건너뛰었어요(시간 초과)", LIMIT.as_secs()))?;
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
    /// 어느 가지든 마지막으로 올라온 때
    pushed: String,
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

    fn has(&self, id: &str) -> bool {
        self.ids.iter().any(|x| x == id)
    }

    /// 처음 보는 것이면 적고 true.
    pub fn add(&mut self, id: String) -> bool {
        let new = !self.has(&id);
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
    let (ring, quiet) = (c.events().contains(&"fail"), num(&c.raw["quiet_min"]).max(0.0) * 60.0);
    for r in &repos {
        runs(app, gh, r, &mut seen, ring, quiet)?;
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
    let one = |r: &Value| Repo { full: st(&r["full_name"]).into(), branch: st(&r["default_branch"]).into(), pushed: st(&r["pushed_at"]).into() };
    Ok(all.as_array().into_iter().flatten().filter(live).take(most).map(one).collect())
}

/// 원본 가지의 실행 하나(이름이 같은 것끼리)가 지금 어떤가.
#[derive(Default)]
struct Flow<'a> {
    last: Option<&'a Value>,
    /// 마지막으로 성공한 실행
    passed: i64,
    /// 그 뒤에 깨진 실행들
    broke: Vec<&'a Value>,
}

/// 원본 가지가 깨진 채 한동안 아무도 손대지 않으면 한 번 묻는다. 누가 고치는 동안에는 끼어들지 않는다.
fn runs(app: &A, gh: Ask, repo: &Repo, seen: &mut Seen, ring: bool, quiet: f64) -> Result<(), String> {
    let got = gh(&format!("repos/{}/actions/runs?branch={}&per_page=20", repo.full, url_part(&repo.branch)))?;
    // 남의 갈래 저장소에서 온 PR 도 제 가지 이름을 main 이라 적을 수 있다
    let own = |r: &&Value| {
        let from = st(&r["head_repository"]["full_name"]);
        r["head_branch"] == repo.branch.as_str() && !st(&r["event"]).starts_with("pull_request") && (from.is_empty() || from == repo.full)
    };
    let mut all: Vec<&Value> = got["workflow_runs"].as_array().into_iter().flatten().filter(own).collect();
    all.sort_by_key(|r| int(&r["id"]));
    let mut flows: BTreeMap<String, Flow> = BTreeMap::new();
    for r in all {
        let how = if r["status"] == "completed" { st(&r["conclusion"]) } else { "" };
        // 멈추거나 건너뛴 실행은 깨진 것도 나은 것도 아니다
        if !how.is_empty() && how != "success" && !BROKEN.contains(&how) {
            continue;
        }
        let f = flows.entry(what(r)).or_default();
        f.last = Some(r);
        match how {
            "success" => (f.passed, f.broke) = (int(&r["id"]), vec![]),
            "" => {}
            _ => f.broke.push(r),
        }
    }
    settle(app, repo, &flows);
    for (of, f) in &flows {
        let Some(r) = f.last.filter(|r| r["status"] == "completed") else { continue }; // 도는 중이면 끝난 뒤에 본다
        let id = int(&r["id"]).to_string();
        if seen.has(&id) {
            continue;
        }
        let mut real = vec![];
        for bad in &f.broke {
            if seen.first || began(app, gh, repo, bad)? {
                real.push(*bad);
            }
        }
        match real[..] {
            // 시작도 못 한 실행뿐이다. 다시 돌려 정말 깨지면 그때 묻게, 본 것으로 치지 않는다
            [] if !f.broke.is_empty() => continue,
            [bad, ..] if ring && !seen.first && !asked(app, repo, of, bad, r) => {
                if !left_alone(app, repo, st(&bad["updated_at"]), quiet) {
                    continue; // 조용해진 뒤에도 깨진 채면 그때 묻는다
                }
                failed(app, repo, (r, real[real.len() - 1]), quiet);
            }
            _ => {}
        }
        seen.add(id);
    }
    Ok(())
}

/// 깨졌다고 나온 실행이 정말 돌다가 깨졌는가. GitHub 이 돌릴 컴퓨터를 주지 못했거나 결제가 막혀 시작도 못 한 실행은 걸음(steps)이 하나도 없다.
/// 일(jobs) 자체가 없으면 설정 파일이 틀려 못 뜬 것이라 진짜 실패다. 다시 돌려도 번호는 그대로라 몇 번째인지까지 보고 기억한다.
fn began(app: &A, gh: Ask, repo: &Repo, r: &Value) -> Result<bool, String> {
    let live = app.of::<Live>();
    let key = (repo.full.clone(), int(&r["id"]), int(&r["run_attempt"]));
    if let Some(known) = live.began.lock().get(&key).copied() {
        return Ok(known);
    }
    let got = gh(&format!("repos/{}/actions/runs/{}/jobs?per_page=100", repo.full, key.1))?;
    let jobs = got["jobs"].as_array().map_or(&[][..], Vec::as_slice);
    let broke = |j: &Value| truthy(&j["steps"]) && !["success", "skipped", "neutral"].contains(&st(&j["conclusion"]));
    let real = jobs.is_empty() || jobs.iter().any(broke);
    live.began.lock().insert(key, real);
    Ok(real)
}

/// 다시 성공한 것과, 원본 가지의 일이 아닌 카드를 내린다.
fn settle(app: &A, repo: &Repo, flows: &BTreeMap<String, Flow>) {
    for old in app.store.q("SELECT key, detail FROM signals WHERE source='github' AND state='new' AND who=?", [&repo.full]) {
        let d = old.json("detail");
        let (of, run) = (st(&d["of"]), int(&d["run"]));
        if run > 0 && !of.ends_with(&format!(" {}", repo.branch)) {
            card::resolve(&app.store, old.s("key"), "다른 곳에서 작업 중인 브랜치라 카드를 내렸어요.", None);
        } else if run > 0 && flows.get(of).is_some_and(|f| f.passed >= run) {
            card::resolve(&app.store, old.s("key"), "그 뒤에 한 실행이 성공해서 카드를 내렸어요.", None);
        }
    }
}

/// 이번에 깨진 뒤로 이미 물었나. 괜찮다고 했으면 다시 성공할 때까지 묻지 않고, 맡긴 일이 끝났는데 새로 올라온 것도 깨졌으면 또 묻는다.
fn asked(app: &A, repo: &Repo, of: &str, bad: &Value, now: &Value) -> bool {
    let rows = app.store.q("SELECT state, detail FROM signals WHERE source='github' AND who=? ORDER BY id DESC LIMIT 50", [&repo.full]);
    rows.iter()
        .map(|s| (s.s("state"), s.json("detail")))
        .find(|(_, d)| d["of"] == of)
        .is_some_and(|(state, d)| int(&d["run"]) >= int(&bad["id"]) && (state != "go" || d["sha"] == now["head_sha"]))
}

/// 깨진 뒤로 quiet 초 동안 손댄 곳이 없나: 어느 가지든 올라온 것, plop 이 맡아 하는 일, 이 컴퓨터의 사본에서 바뀐 것과 도는 AI.
fn left_alone(app: &A, repo: &Repo, broke: &str, quiet: f64) -> bool {
    let since = now() - quiet;
    let ours = "SELECT 1 FROM signals s JOIN jobs j ON j.id=s.job WHERE s.source='github' AND s.who=? AND j.status IN ('planning','queued','running')";
    repo.pushed.as_str().max(broke) <= utc(since).as_str()
        && app.store.one(ours, [&repo.full]).is_none()
        && !clones::in_use(&clones::of(app, &repo.full), since)
}

/// 실행 이름과 가지. 같은 것끼리만 앞뒤를 견준다.
fn what(r: &Value) -> String {
    format!("{} {}", st(&r["name"]), st(&r["head_branch"]))
}

/// 카드로 묻는다. last 는 가장 새 실행이고, r 은 정말 돌다가 깨진 마지막 실행이다(거의 늘 같다).
fn failed(app: &A, repo: &Repo, (last, r): (&Value, &Value), quiet: f64) {
    let (full, name, branch) = (&repo.full, repo.name(), &repo.branch);
    let flow = r["name"].as_str().filter(|n| !n.is_empty()).unwrap_or("빌드");
    let (url, sha, id) = (st(&r["html_url"]), st(&last["head_sha"]), int(&last["id"]));
    let min = (quiet / 60.0) as i64;
    let long = if min % 60 == 0 && min > 0 { format!("{}시간", min / 60) } else { format!("{min}분") };
    card::fire(
        app,
        News {
            source: "github",
            key: format!("github:{id}"),
            title: format!("{name} 빌드 실패"),
            ask: format!("{name} 저장소의 기본 브랜치({branch})에서 '{flow}' 실행이 실패했는데 {long} 넘게 해결되지 않았어요. 원인을 찾아 고쳐 볼까요?"),
            task: format!(
                "GitHub {full} 저장소의 원본 가지 {branch} 에서 '{flow}' 실행이 실패했어요(커밋 {}, {url}). 먼저 gh 로 그 뒤에 성공한 실행이 있는지, \
                 다른 AI 나 사람이 이미 고치고 있는지(열린 PR, 새로 올라온 가지) 보고, 그렇다면 고치지 말고 그렇게 알려 주세요. \
                 아니면 실패한 단계의 기록을 읽고 원인을 찾아 고쳐 주세요. 저장소에 올리기 전에는 확인을 받아요.",
                head(sha, 7)
            ),
            text: format!("{full} · {flow} · {} · {}", st(&r["conclusion"]), head(st(&r["display_title"]), 200)),
            who: full.clone(),
            project: Some(name.into()),
            detail: json!({"url": url, "run": id.to_string(), "of": what(r), "sha": sha}),
            ..News::default()
        },
    );
}
