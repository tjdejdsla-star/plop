//! 원본 저장소가 어느 누리집에 있는지(server/gitpr.py 의 remote·request_url).
use crate::site::git::git;
use crate::util::*;
use regex::Regex;
use std::path::Path;
use std::sync::LazyLock;

static WEB: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(?:https?://|ssh://)?(?:[^@/]+@)?([^/:]+\.[^/:]+)(?::\d+)?[:/]+(.+?)(?:\.git)?/?$").unwrap());

#[derive(Debug, PartialEq)]
pub struct Remote {
    pub host: String,
    /// "나/앱"
    pub path: String,
    /// https 로 이어졌나. ssh 는 열쇠로 들어간다
    pub https: bool,
}

pub fn of(origin: &Path) -> Option<Remote> {
    parse(&git(origin).word(&["remote", "get-url", "origin"])?)
}

fn parse(url: &str) -> Option<Remote> {
    let m = WEB.captures(url.trim())?;
    let r = Remote { host: m[1].to_lowercase(), path: m[2].to_string(), https: url.starts_with("http") };
    (r.github() || r.request("a", "b").is_some()).then_some(r)
}

impl Remote {
    pub fn github(&self) -> bool {
        self.host == "github.com"
    }

    /// GitHub 이 아닌 곳에서 합쳐 달라는 요청을 만드는 화면의 주소.
    pub fn request(&self, base: &str, branch: &str) -> Option<String> {
        let (host, path, base, branch) = (&self.host, &self.path, url_part(base), url_part(branch));
        if host.contains("gitlab") {
            Some(format!(
                "https://{host}/{path}/-/merge_requests/new?merge_request%5Bsource_branch%5D={branch}&merge_request%5Btarget_branch%5D={base}"
            ))
        } else if host == "bitbucket.org" {
            Some(format!("https://bitbucket.org/{path}/pull-requests/new?source={branch}&dest={base}"))
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_way_to_write_a_remote_is_understood() {
        for url in ["https://github.com/me/app.git", "https://me@github.com/me/app", "git@github.com:me/app.git", "ssh://git@github.com:22/me/app.git"] {
            let r = parse(url).unwrap_or_else(|| panic!("{url}"));
            assert_eq!((r.host.as_str(), r.path.as_str()), ("github.com", "me/app"), "{url}");
        }
        assert!(parse("git@gitlab.com:team/sub/app.git").is_some_and(|r| r.path == "team/sub/app" && !r.https));
        for other in ["/home/me/app.git", r"C:\repos\app.git", "file:///srv/app.git", "https://git.example.com/me/app.git"] {
            assert_eq!(parse(other), None, "{other}");
        }
    }
}
