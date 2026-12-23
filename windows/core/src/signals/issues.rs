//! GitHub 에서 사람을 기다리는 것: 남이 연 새 이슈, 내게 배정, 리뷰 부탁. 남이 쓴 글로는 바로 맡기지 않고 묻는다.
use super::card::{self, News};
use super::github::{Ask, Repo, Seen};
use super::sources::Source;
use crate::prelude::*;

/// 어디를 보나.
pub struct Place<'a> {
    /// 로그인한 계정
    pub me: &'a str,
    pub repos: &'a [Repo],
    /// 이때부터 생긴 것만
    pub since: &'a str,
}

impl Place<'_> {
    fn is_me(&self, it: &Value) -> bool {
        !self.me.is_empty() && st(&it["user"]["login"]).eq_ignore_ascii_case(self.me)
    }
}

pub fn look(app: &A, c: &Source, gh: Ask, at: &Place, seen: &mut Seen) -> Result<(), String> {
    for kind in c.events() {
        let first = !seen.kinds.iter().any(|k| k == kind); // 처음 보는 종류는 기준만 잡는다
        for (repo, it) in new(gh, kind, at, seen)? {
            if first {
                continue;
            }
            match kind {
                "issue" if at.is_me(&it) || st(&it["created_at"]) < at.since => {}
                // 내가 연 PR 의 담당자가 나인 것은 맡겨진 일이 아니다
                "assigned" if at.is_me(&it) && is_pr(&it) => {}
                "assigned" => fire(app, kind, &repo, &it, !at.is_me(&it)),
                _ => fire(app, kind, &repo, &it, true),
            }
        }
        if first {
            seen.kinds.push(kind.into());
        }
    }
    Ok(())
}

fn is_pr(it: &Value) -> bool {
    it.get("pull_request").is_some()
}

/// 아직 못 본 것 [(저장소, 이슈나 PR)].
fn new(gh: Ask, kind: &str, at: &Place, seen: &mut Seen) -> Result<Vec<(String, Value)>, String> {
    let list = |v: Value| v.as_array().cloned().unwrap_or_default();
    let (mark, rows): (&str, Vec<(String, Value)>) = match kind {
        "issue" => {
            let mut rows = vec![];
            for r in at.repos {
                let path = format!("repos/{}/issues?state=open&sort=created&direction=desc&per_page=10&since={}", r.full, at.since);
                rows.extend(list(gh(&path)?).into_iter().filter(|it| !is_pr(it)).map(|it| (r.full.clone(), it)));
            }
            ("issue", rows)
        }
        "assigned" => {
            let got = list(gh(&format!("issues?filter=assigned&state=open&per_page=20&since={}", at.since))?);
            ("assign", got.into_iter().map(|it| (st(&it["repository"]["full_name"]).to_string(), it)).collect())
        }
        "review" if !at.me.is_empty() => {
            let q = url_part(&format!("is:pr is:open review-requested:{}", at.me));
            let got = list(gh(&format!("search/issues?q={q}&per_page=20"))?["items"].take());
            let repo = |it: &Value| st(&it["repository_url"]).split_once("/repos/").map_or("", |(_, r)| r).to_string();
            ("review", got.into_iter().map(|it| (repo(&it), it)).collect())
        }
        _ => return Ok(vec![]),
    };
    let fresh = |(repo, it): &(String, Value)| seen.add(format!("gh-{mark}:{}", it["id"])) && repo.contains('/');
    Ok(rows.into_iter().filter(fresh).collect())
}

fn fire(app: &A, kind: &'static str, full: &str, it: &Value, ask_only: bool) {
    let name = full.rsplit('/').next().unwrap_or(full);
    let (n, url) = (&it["number"], st(&it["html_url"]));
    let title = head(&one_line(st(&it["title"])), 120);
    let brief = head(&title, 60);
    let thing = if is_pr(it) { "PR" } else { "이슈" };
    let (tail, ask) = match kind {
        "issue" => ("새 이슈", format!("{name} 저장소에 새 이슈 #{n} '{brief}'가 올라왔어요. 살펴보고 처리해 볼까요?")),
        "assigned" => ("내게 배정", format!("{name} 저장소의 {thing} #{n} '{brief}'가 내게 배정됐어요. 살펴보고 처리해 볼까요?")),
        _ => ("리뷰 요청", format!("{name} 저장소의 PR #{n} '{brief}' 리뷰를 부탁받았어요. 살펴볼까요?")),
    };
    let task = if kind == "review" || is_pr(it) {
        format!("GitHub {full} 저장소의 PR #{n}({url})에서 바뀐 곳을 gh 로 읽고 리뷰 의견 초안을 써 주세요. 댓글·승인은 올리지 말고 초안까지만 해요.")
    } else {
        format!(
            "GitHub {full} 저장소의 이슈 #{n}({url})를 gh 로 읽고 무엇을 해야 하는지 정리한 뒤, 고칠 수 있으면 고쳐 주세요. \
             저장소에 올리거나 댓글을 달기 전에는 확인을 받아요."
        )
    };
    card::fire(
        app,
        News {
            source: "github",
            key: format!("github:{kind}:{}", it["id"]),
            title: format!("{} #{n} {tail}", head(name, 20)),
            ask,
            task,
            text: format!("{full} · #{n} {title}\n{}", head(st(&it["body"]), 3000)),
            who: full.into(),
            project: Some(name.into()),
            detail: json!({"url": url, "kind": kind, "number": n}),
            ask_only,
            alone: true,
        },
    );
}

/// 답을 기다리는 사이 닫히거나 합쳐진 것의 카드는 내린다.
pub fn tidy(s: &Store, gh: Ask) -> Result<(), String> {
    for r in s.q("SELECT * FROM signals WHERE source='github' AND state='new' ORDER BY id DESC LIMIT 10", []) {
        let n = r.json("detail")["number"].clone();
        if n.is_null() {
            continue;
        }
        if gh(&format!("repos/{}/issues/{n}", r.s("who")))?["state"] == "closed" {
            card::resolve(s, r.s("key"), "GitHub 에서 이미 닫혀서 카드를 내렸어요.", None);
        }
    }
    Ok(())
}
