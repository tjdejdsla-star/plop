//! 일마다 남기는 자리의 기록(server/worksite.py 의 load·save·status). 자료 폴더의 site/<일>.json, 칸 이름은 Mac 판과 같다.
use super::git::git;
use super::Sites;
use crate::app::A;
use crate::store::Row;
use crate::util::*;
use crate::{conf, note};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    /// 하는 중이거나, 끝내지 못하고 멈췄다
    #[default]
    Open,
    /// 끝났지만 원본에 넣지 않고 자리에 두었다
    Held,
    Merged,
    /// 바뀐 것이 없었다
    Empty,
    /// 사람이 버렸다
    Dropped,
    Undone,
    /// 오래돼 자리만 치웠다. 고친 것은 가지에 있다
    Left,
    /// 다른 일이 가지와 자리를 이어 쓴다
    Reused,
}

impl State {
    /// 고친 것이 아직 원본에 들어가지 않았나.
    pub fn waits(self) -> bool {
        matches!(self, State::Open | State::Held | State::Left)
    }
}

/// 원본에 한 번 합친 것.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Round {
    pub at: f64,
    pub before: String,
    pub merge: String,
    pub files: Vec<String>,
    pub branch: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reverted: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reverted_at: Option<f64>,
}

/// 저장소 하나에 낸 자리.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Site {
    pub kind: String,
    pub name: String,
    pub origin: PathBuf,
    /// 원본의 하위 폴더에서 하는 일이면 그 폴더
    #[serde(skip_serializing_if = "String::is_empty")]
    pub sub: String,
    pub dir: PathBuf,
    pub branch: String,
    pub base_branch: Option<String>,
    pub base: String,
    pub opened: f64,
    pub state: State,
    pub title: String,
    pub rounds: Vec<Round>,
    pub why: Option<String>,
    pub held_at: Option<f64>,
    pub merged_at: Option<f64>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub branch_gone: bool,
    /// 자리를 내자마자 바뀐 것으로 보인 파일(줄 끝 설정 탓). 일이 고친 것이 아니다
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub noise: Vec<String>,
    /// 자리를 낼 때 원본에서 사람이 고치던 파일
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub dirty: Vec<String>,
    /// 원본이 GitHub 같은 곳에 있는 저장소인가(자리를 낼 때 본 것)
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub hosted: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pr: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pr_number: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pr_repo: Option<String>,
    #[serde(skip_serializing_if = "Value::is_null")]
    pub pr_last: Value,
    /// PR 에 올려 둔 커밋. 그 뒤에 더 고쳤는지 안다
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pr_tip: Option<String>,
    /// 프로젝트 규칙에서 온 것: 커밋 첫 줄의 틀, 준비 명령, 원본과 함께 쓰는 폴더, PR 을 권하지 않기
    #[serde(skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub setup: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub shared: Vec<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub no_pr: bool,
}

impl Site {
    /// AI 가 서는 폴더.
    pub fn stand(&self) -> PathBuf {
        if self.sub.is_empty() {
            self.dir.clone()
        } else {
            self.dir.join(&self.sub)
        }
    }

    pub fn standing(&self) -> bool {
        !self.dir.as_os_str().is_empty() && self.dir.is_dir()
    }

    pub fn hold(&mut self, why: &str) {
        self.state = State::Held;
        self.why = Some(why.into());
        self.held_at = Some(now());
    }

    /// 자리를 새로 내도 이어지는 것.
    pub fn carried(&self) -> Site {
        let (pr, pr_number, pr_repo) = (self.pr.clone(), self.pr_number, self.pr_repo.clone());
        Site { rounds: self.rounds.clone(), pr, pr_number, pr_repo, pr_last: self.pr_last.clone(), pr_tip: self.pr_tip.clone(), ..Site::default() }
    }

    fn can_undo(&self) -> bool {
        self.rounds.iter().any(|r| r.reverted.is_none())
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Rec {
    pub job: i64,
    pub sites: Vec<Site>,
    /// Mac 판이 제 코드를 고칠 때 쓰는 칸. 여기서는 늘 비었다
    pub hub: Vec<Value>,
}

/// 자리의 주인: 미션은 나누기 앞의 일이 자리 하나를 함께 쓴다.
pub fn owner(j: &Row) -> i64 {
    j.oi("parent").filter(|p| *p > 0).unwrap_or_else(|| j.i("id"))
}

fn folder() -> PathBuf {
    conf::data().join("site")
}

fn place(job: i64) -> PathBuf {
    folder().join(format!("{job}.json"))
}

pub fn load(job: i64) -> Rec {
    let read = fs::read(place(job)).ok().and_then(|b| serde_json::from_slice(&b).ok());
    Rec { job, ..read.unwrap_or_default() }
}

pub fn save(app: &A, rec: &Rec) {
    let made = fs::create_dir_all(folder()).and_then(|_| write_file(&place(rec.job), json!(rec).to_string().as_bytes()));
    if let Err(e) = made {
        note!("자리의 기록을 적지 못했어요: {e}");
    }
    app.of::<Sites>().mark(rec);
}

/// 기록이 있는 일, 새것부터.
pub fn jobs() -> Vec<i64> {
    let when = |e: &fs::DirEntry| e.metadata().and_then(|m| m.modified()).ok();
    let mut all: Vec<_> = fs::read_dir(folder()).into_iter().flatten().flatten().filter_map(|e| Some((when(&e), id_of(&e)?))).collect();
    all.sort_by(|a, b| b.cmp(a));
    all.into_iter().map(|x| x.1).collect()
}

fn id_of(e: &fs::DirEntry) -> Option<i64> {
    e.file_name().to_string_lossy().strip_suffix(".json")?.parse().ok()
}

impl Rec {
    pub fn can_undo(&self) -> bool {
        self.sites.iter().any(Site::can_undo)
    }

    pub fn held(&self) -> bool {
        self.sites.iter().any(|s| s.state == State::Held)
    }

    /// 가지를 올려 합쳐 달라고 할 만한가: 바깥 저장소에서 나왔고 고친 것이 남아 있다.
    pub fn hosted(&self) -> bool {
        self.sites.iter().any(|s| s.hosted && !s.no_pr && (s.state.waits() || s.can_undo()))
    }

    /// 만들어 둔 PR 의 마지막 모습(목록과 단추가 본다). 없으면 Null.
    pub fn pr(&self) -> Value {
        let Some(s) = self.sites.iter().rev().find(|s| s.pr_number.is_some()) else { return Value::Null };
        let last = |k: &str, or: &str| if s.pr_last[k].is_null() { json!(or) } else { s.pr_last[k].clone() };
        let tip = git(&s.origin).word(&["rev-parse", "--verify", "--quiet", &format!("refs/heads/{}", s.branch)]);
        let behind = tip.is_some() && tip != s.pr_tip;
        json!({"number": s.pr_number, "url": s.pr, "state": last("state", "open"), "checks": last("checks", "none"), "behind": behind})
    }

    /// 화면이 읽는 모양(GET /site/N).
    pub fn status(&self) -> Value {
        let row = |s: &Site| {
            let left = !s.branch_gone && matches!(s.state, State::Held | State::Left | State::Dropped);
            json!({
                "name": s.name, "origin": s.origin, "dir": s.standing().then_some(&s.dir), "branch": s.branch, "base_branch": s.base_branch,
                "state": s.state, "why": s.why, "rounds": s.rounds.len(), "reverted": s.rounds.iter().filter(|r| r.reverted.is_some()).count(),
                "branch_left": left, "from": null, "fresh": null,
            })
        };
        json!({
            "job": self.job, "sites": self.sites.iter().map(row).collect::<Vec<_>>(), "hub": self.hub, "can_undo": self.can_undo(), "held": self.held(),
            "open": self.sites.iter().any(|s| s.state == State::Open),
        })
    }
}
