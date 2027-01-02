//! 앱을 내기 직전의 검토. 이번 결과의 글과 공개 가능한 화면만 한 묶음으로 고정한다.
use crate::prelude::*;
use crate::result::{files, lines, shots, show};
use crate::threads::text::{key, plain};

#[derive(Copy, Clone, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) enum Destination {
    Flight,
    Connect,
    Store,
    Multiple,
    Unverified,
}

impl Destination {
    pub(crate) fn named(text: &str) -> Option<Self> {
        let w = key(text);
        if w.contains("testflight") || w.contains("테스트플라이트") {
            Some(Self::Flight)
        } else if w.contains("appstoreconnect") || w.contains("앱스토어커넥트") {
            Some(Self::Connect)
        } else if w.contains("appstore") || w.contains("앱스토어") {
            Some(Self::Store)
        } else {
            None
        }
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Flight => "TestFlight에 올리기",
            Self::Connect => "App Store Connect에 올리기",
            Self::Store => "App Store에 올리기",
            Self::Multiple => "여러 곳에 올리기",
            Self::Unverified => "앱 내보내기 설정 확인",
        }
    }

    pub(crate) fn question(self) -> String {
        self.label().replace("올리기", "올릴까요?")
    }
}

fn changed(j: &Row) -> String {
    let text = super::tail(j.s("result_text"));
    let mut facts = vec![];
    for entry in lines::all(&text, r"바뀐\s*것") {
        let entry = plain(&entry, Some(160));
        if !entry.is_empty() && !facts.contains(&entry) {
            facts.push(entry);
        }
        if facts.len() == 3 {
            break;
        }
    }
    if facts.is_empty() {
        let summary = lines::last(&text, "요약");
        let r = j.json("report");
        let tip = summary.as_deref().unwrap_or_else(|| if st(&r["head"]).trim().is_empty() { j.s("summary") } else { st(&r["head"]) });
        return plain(tip, Some(200));
    }
    head(&facts.join("\n"), 240)
}

fn file_id(f: &files::Found) -> String {
    // 서명을 보관할 때도 개인 폴더의 실제 경로는 내보내지 않는다.
    let Ok(m) = f.path.metadata() else { return String::new() };
    if m.len() <= 16 * 1024 * 1024 && f.kind == "image" {
        return std::fs::read(&f.path).map(|data| sha256_hex(&data)).unwrap_or_default();
    }
    sha256_hex(format!("{:?}-{}-{:?}", f.path, m.len(), m.modified()).as_bytes())
}

pub(crate) fn preview(s: &Store, j: &Row) -> Value {
    let id = j.i("id");
    let report = j.json("report");
    let pairs = shots::current(s, &[id]).remove(&id).unwrap_or_default();
    let shown = show::of(id, j.s("title"), j.s("path"), &report, &pairs);
    let mut screens = vec![];
    let mut marks = vec![];
    for (pair, x) in pairs.iter().zip(&shown.shots).take(3) {
        marks.push(file_id(&pair.after));
        if let Some(before) = &pair.before {
            marks.push(file_id(before));
        }
        screens.push(json!({"kind":"pair","name":x["name"],"before":x["before"],"after":x["after"],"ratios":x["ratios"]}));
    }
    if screens.is_empty() {
        for mut x in shown.show.into_iter().filter(|x| matches!(st(&x["kind"]), "image" | "video")) {
            if x["kind"] == "video" && !x["thumb"].is_string() {
                continue;
            }
            let url = st(&x["url"]);
            let p = if url == format!("/jobs/{id}/file") {
                j.s("path")
            } else if let Some(i) = url.strip_prefix(&format!("/done/{id}/show/")).and_then(|v| v.split('?').next()?.parse::<usize>().ok()) {
                st(&report["show_files"][i]["path"])
            } else {
                continue;
            };
            let Some(f) = files::seen(p).filter(|f| f.kind == st(&x["kind"])) else { continue };
            let mark = file_id(&f);
            if mark.is_empty() || marks.contains(&mark) {
                continue;
            }
            // 같은 주소에서 그림이 바뀌어도 방금 확인한 그림과 저장된 표시가 일치하게 한다.
            for key in ["url", "thumb"] {
                if let Some(url) = x[key].as_str().filter(|url| !url.contains('?')) {
                    x[key] = json!(format!("{url}?v={}", &mark[..12]));
                }
            }
            screens.push(x);
            marks.push(mark);
            if screens.len() == 3 {
                break;
            }
        }
    }
    let line = changed(j);
    let ready = !line.trim().is_empty() && !screens.is_empty() && marks.iter().all(|m| !m.is_empty());
    json!({"line":line,"show":screens,"ready":ready,"mark":sha256_hex(json!([id,j.f("finished"),marks]).to_string().as_bytes())})
}

pub(crate) fn check(s: &Store, j: &Row, approved: &Value) -> Result<(), &'static str> {
    if approved["ready"] != true {
        return Err(MISSING);
    }
    let current = preview(s, j);
    if ["mark", "show", "line", "ready"].iter().any(|k| current[*k] != approved[*k]) {
        return Err(STALE);
    }
    Ok(())
}

pub(crate) const NO_COMMAND: &str = "어떤 방법으로 올릴지 정해지지 않았어요. 먼저 올릴 방법을 준비해 달라고 해 주세요.";
pub(crate) const MISSING: &str = "변경 내용과 테스트 화면을 함께 확인할 수 있어야 올릴 수 있어요.";
pub(crate) const STALE: &str = "검토한 내용이나 화면이 바뀌었어요. 새 내용을 확인해 주세요.";
