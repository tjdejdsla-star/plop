//! GitHub 릴리스 목록에서 이 컴퓨터에 맞는 설치 파일(윈도우 setup.exe, Mac dmg)을 고른다.
use crate::prelude::*;
use regex::Regex;
use std::sync::LazyLock;

/// 설치 파일 이름의 끝. 같은 저장소에 두 컴퓨터의 릴리스가 섞여 있다
const END: &str = if cfg!(target_os = "macos") { ".dmg" } else { "-setup.exe" };

/// 설치 파일의 이름. 판 번호는 릴리스의 이름표가 아니라 여기서 읽는다.
static NAME: LazyLock<Regex> = LazyLock::new(|| {
    const VERSION: &str = r"\d{1,9}\.\d{1,9}\.\d{1,9}(?:-(?:preview|alpha|beta|rc)(?:\.\d{1,9})?)?";
    Regex::new(&format!("^plop-({VERSION}){}$", regex::escape(END))).expect("고정된 꼴")
});

/// 그 판의 설치 파일 이름.
pub fn file(version: &str) -> String {
    format!("plop-{version}{END}")
}

/// 받을 수 있는 판 하나.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub version: String,
    pub notes: String,
    pub url: String,
    pub size: u64,
    /// "sha256:…"
    pub digest: String,
    pub published: String,
    pub pre: bool,
}

impl Found {
    pub fn record(&self) -> Value {
        json!({"at": now(), "latest": self.version, "notes": head(&self.notes, 1200), "url": self.url, "size": self.size,
            "digest": self.digest, "published": self.published, "pre": self.pre})
    }

    /// 적어 둔 것에서. 받을 파일이 없으면 None.
    pub fn from(v: &Value) -> Option<Found> {
        let word = |k: &str| st(&v[k]).to_string();
        let f = Found {
            version: word("latest"),
            notes: word("notes"),
            url: word("url"),
            size: v["size"].as_u64().unwrap_or(0),
            digest: word("digest"),
            published: word("published"),
            pre: truthy(&v["pre"]),
        };
        (!f.version.is_empty() && !f.url.is_empty()).then_some(f)
    }

    /// 나온 때(초). 모르면 None.
    pub fn at(&self) -> Option<f64> {
        chrono::DateTime::parse_from_rfc3339(&self.published).ok().map(|t| t.timestamp() as f64)
    }
}

/// 견줄 판 번호. 미리 보기(1.17.0-preview.10)는 같은 번호의 정식 판보다 앞이다.
pub fn rank(version: &str) -> ([u64; 3], bool, u64) {
    let (base, pre) = version.trim().trim_start_matches('v').split_once('-').map_or((version.trim().trim_start_matches('v'), None), |(b, p)| (b, Some(p)));
    let mut n = base.split('.').map(|x| x.parse().unwrap_or(0));
    let base = [n.next().unwrap_or(0), n.next().unwrap_or(0), n.next().unwrap_or(0)];
    let nth = pre.and_then(|p| p.rsplit_once('.')).and_then(|(_, n)| n.parse().ok()).unwrap_or(0);
    (base, pre.is_none(), nth)
}

fn installer(release: &Value) -> Option<Found> {
    release["assets"].as_array()?.iter().find_map(|a| {
        let version = NAME.captures(st(&a["name"]))?[1].to_string();
        let ready = a["state"].as_str().is_none_or(|s| s == "uploaded");
        let url = a["browser_download_url"].as_str().filter(|u| ready && !u.is_empty())?;
        Some(Found {
            version,
            notes: st(&release["body"]).into(),
            url: url.into(),
            size: a["size"].as_u64().unwrap_or(0),
            digest: st(&a["digest"]).into(),
            published: st(&release["published_at"]).into(),
            pre: truthy(&release["prerelease"]),
        })
    })
}

/// 이 컴퓨터의 설치 파일이 있는 릴리스 가운데 가장 높은 판. 목록은 만든 차례가 아닐 때가 있어 번호로 고른다.
/// 다른 컴퓨터의 파일만 올라온 릴리스는 없는 것으로 친다.
pub fn newest(releases: &Value, beta: bool) -> Option<Found> {
    let open = releases.as_array()?.iter().filter(|r| !truthy(&r["draft"]) && (beta || !truthy(&r["prerelease"])));
    open.filter_map(installer).max_by_key(|f| rank(&f.version))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(file: &str, pre: bool) -> Value {
        json!({"tag_name": "아무거나", "prerelease": pre, "published_at": "2026-12-20T00:00:00Z", "body": "바뀐 것",
            "assets": [{"name": file, "size": 7, "digest": "sha256:ab", "state": "uploaded", "browser_download_url": format!("https://x/{file}")}]})
    }

    #[test]
    fn a_preview_comes_before_the_same_final_version() {
        assert!(rank("1.17.0-preview.10") < rank("1.17.0"));
        assert!(rank("1.17.0-preview.9") < rank("1.17.0-preview.10"));
        assert!(rank("v1.18.0") < rank("1.18.1") && rank("1.9.0") < rank("1.10.0"));
    }

    /// 다른 컴퓨터의 설치 파일.
    const OTHER: &str = if cfg!(target_os = "macos") { "plop-1.30.0-setup.exe" } else { "plop-1.30.0.dmg" };

    #[test]
    fn only_releases_with_an_installer_for_this_computer_count() {
        let all = json!([one(OTHER, false), one(&file("1.19.0"), false), one(&file("1.20.0"), false), one(&file("1.21.0-preview.1"), true)]);
        assert_eq!(newest(&all, false).unwrap().version, "1.20.0");
        assert_eq!(newest(&all, true).unwrap().version, "1.21.0-preview.1");
        assert_eq!(newest(&json!([one(OTHER, false)]), true), None);
        assert_eq!(newest(&json!({"message": "Not Found"}), true), None);
    }

    #[test]
    fn a_half_uploaded_file_is_not_offered() {
        let mut r = one(&file("1.20.0"), false);
        r["assets"][0]["state"] = json!("starter");
        assert_eq!(newest(&json!([r]), false), None);
    }

    #[test]
    fn what_was_found_can_be_written_down_and_read() {
        let f = newest(&json!([one(&file("1.20.0"), false)]), false).unwrap();
        assert_eq!(Found::from(&f.record()), Some(f.clone()));
        assert!(f.at().is_some_and(|t| t > 1.7e9));
        assert_eq!(Found::from(&json!({"at": 1, "latest": "", "url": null})), None);
    }
}
