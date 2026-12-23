//! 끝난 일이 보여 줄 것: 결과 파일이 무엇이고 어떤 창으로 여는지(server/readable.py show_for, server.py _result_file).
use super::text::rx;
use crate::conf;
use crate::store::Row;
use crate::util::*;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

rx!(WRITING, r"메모|글\b|글 |안내문|공문|편지|해설|설명서|조사|정리|요약|점검표|목록|계획|기획안|보고서|원고|대본|문구|목차|체크리스트|일정표|명단|레시피");
rx!(SECRET, r"(?i)(^|[/\\])(\.env|secrets?|credentials?)([/\\]|$)|\.key$|token|oauth");

const MB: u64 = 1024 * 1024;
/// 결과 카드 한 장에 싣는 것 수
const CARD_MAX: usize = 6;

/// 보여 줄 수 있는 파일.
pub struct Found {
    pub path: PathBuf,
    /// image, text, html, pdf, video, audio, file
    pub kind: &'static str,
}

fn ext(name: &str) -> String {
    Path::new(name).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}

pub fn base_name(path: &str) -> &str {
    path.trim_end_matches(['/', '\\']).rsplit(['/', '\\']).next().unwrap_or(path)
}

pub fn kind_of(name: &str) -> Option<&'static str> {
    Some(match ext(name).as_str() {
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" | "bmp" | "avif" => "image",
        "md" | "txt" | "csv" | "json" => "text",
        "html" | "htm" => "html",
        "pdf" => "pdf",
        "mp4" | "mov" | "m4v" | "webm" => "video",
        "mp3" | "m4a" | "wav" | "aac" | "ogg" | "oga" | "opus" | "flac" | "aiff" | "aif" | "caf" => "audio",
        "hwp" | "hwpx" | "xlsx" | "docx" | "pptx" | "xls" | "doc" | "ppt" | "zip" => "file",
        _ => return None,
    })
}

/// 파일 이름을 사람 말로: 글, 표, 그림 …
pub fn file_word(name: &str) -> &'static str {
    match ext(name).as_str() {
        "hwp" | "hwpx" => "한글 문서",
        "pdf" => "PDF",
        "md" | "txt" => "글",
        "docx" => "워드 문서",
        "xlsx" | "csv" => "표",
        "pptx" => "발표 자료",
        "html" => "웹 문서",
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" => "그림",
        "mp4" | "mov" => "영상",
        "mp3" | "m4a" | "wav" => "소리",
        "json" => "자료",
        _ => "파일",
    }
}

/// 작업 폴더에서 본 길이나 전체 길을 진짜 자리로. 없으면 None.
fn real(path: &str) -> Option<PathBuf> {
    let p = Path::new(path);
    let p = if p.is_absolute() { p.to_path_buf() } else { conf::work_dir().join(path) };
    p.canonicalize().ok().filter(|p| p.is_file())
}

fn fits(p: &Path, kind: &str) -> bool {
    let limit = match kind {
        "video" => 100 * MB,
        "audio" => 50 * MB,
        _ => 20 * MB,
    };
    p.metadata().is_ok_and(|m| m.len() > 0 && m.len() <= limit)
}

fn inside(p: &Path, dir: &Path) -> bool {
    dir.canonicalize().is_ok_and(|d| p.starts_with(d))
}

/// 작업실 안의 결과 파일이면 그 자리와 종류. plop 의 자료 폴더와 비밀 파일은 내주지 않는다.
pub fn result_file(path: &str) -> Option<Found> {
    if path.is_empty() || SECRET.is_match(path) {
        return None;
    }
    let p = real(path)?;
    let kind = kind_of(path)?;
    let ok = inside(&p, &conf::workshop_dir()) && !inside(&p, &conf::data()) && !SECRET.is_match(&p.to_string_lossy()) && fits(&p, kind);
    ok.then_some(Found { path: p, kind })
}

/// 작업실 밖이라도 사용자의 폴더에 있는 그림·소리·영상·문서면 보여 준다.
pub fn any_file(path: &str) -> Option<Found> {
    result_file(path).or_else(|| {
        let p = real(path).filter(|p| super::find::allowed(p))?;
        let kind = kind_of(path).filter(|k| !["text", "html"].contains(k))?;
        (!SECRET.is_match(&p.to_string_lossy()) && fits(&p, kind)).then_some(Found { path: p, kind })
    })
}

/// 일 하나가 보여 줄 것. 화면이 창(글, 화면, 그림 …)으로 연다.
pub fn of(j: &Row, rep: &Value) -> Vec<Value> {
    let id = j.i("id");
    let mut out = vec![];
    let mut seen: Vec<PathBuf> = vec![];
    for (n, f) in rep["show_files"].as_array().into_iter().flatten().enumerate() {
        let Some(got) = any_file(st(&f["path"])) else { continue };
        let mut it = item(got.kind, &format!("/done/{id}/show/{n}"), base_name(st(&f["path"])));
        if truthy(&f["caption"]) {
            it["caption"] = f["caption"].clone();
        }
        seen.push(got.path);
        out.push(it);
    }
    let main = j.s("path");
    let Some(got) = any_file(main).filter(|g| !seen.contains(&g.path)) else { return out };
    match got.kind {
        // 결과물이 글 자체인 일만 글 창으로. 나머지 글은 작업 기록이라 과정에서 연다
        "text" if out.is_empty() && WRITING.is_match(j.s("title")) => out.push(json!({"kind": "doc", "url": format!("/done/{id}/doc")})),
        "text" => {}
        kind => out.insert(0, item_main(kind, id, base_name(main))),
    }
    out
}

/// 보고의 보여 줄 것에 파일을 붙이고(있으면 그대로) 카드에서 열 수 있는 꼴로. 열 수 없는 파일이면 None.
pub fn add(job: i64, rep: &mut Value, path: &str, caption: &str) -> Option<Value> {
    let got = any_file(path)?;
    if !rep["show_files"].is_array() {
        rep["show_files"] = json!([]);
    }
    let list = rep["show_files"].as_array_mut()?;
    let n = list.iter().position(|f| f["path"] == path).unwrap_or_else(|| {
        list.push(json!({"path": path, "caption": caption}));
        list.len() - 1
    });
    let mut it = item(got.kind, &format!("/done/{job}/show/{n}"), base_name(path));
    if !caption.is_empty() {
        it["caption"] = json!(caption);
    }
    Some(it)
}

/// 확인 부탁에 담아 둔 볼 것을 지금 보고의 자리로 맞춘다. 같은 일을 다시 돌리면 자리 번호가 달라진다.
pub fn fresh(job: i64, rep: &Value, kept: &Value) -> Value {
    let path = st(&kept["path"]);
    let known = rep["show_files"].as_array().is_some_and(|l| l.iter().any(|f| f["path"] == path));
    let now = known.then(|| add(job, &mut rep.clone(), path, st(&kept["caption"]))).flatten();
    let mut out = now.unwrap_or_else(|| kept.clone());
    if let Some(o) = out.as_object_mut() {
        o.shift_remove("path");
    }
    out
}

fn item(kind: &str, url: &str, name: &str) -> Value {
    match kind {
        "html" => json!({"kind": "page", "url": url, "thumb": format!("{url}/thumb")}),
        "text" => json!({"kind": "doc", "url": format!("{url}/doc")}),
        "video" => json!({"kind": "video", "url": url, "thumb": format!("{url}/thumb"), "name": name}),
        kind => json!({"kind": kind, "url": url, "name": name}),
    }
}

fn item_main(kind: &str, id: i64, name: &str) -> Value {
    let (url, thumb) = (format!("/jobs/{id}/file"), format!("/done/{id}/thumb"));
    match kind {
        "html" => json!({"kind": "page", "url": url, "thumb": thumb}),
        "video" => json!({"kind": "video", "url": url, "name": name, "thumb": thumb}),
        kind => json!({"kind": kind, "url": url, "name": name}),
    }
}

/// 카드 한 장에 실을 만큼만: 파일이 있으면 모두, 그림·소리가 여럿이면 넷까지, 아니면 하나.
pub fn for_card(show: &[Value]) -> Vec<Value> {
    let is = |s: &Value, kinds: &[&str]| kinds.contains(&st(&s["kind"]));
    let pick = |kinds: &[&str], n: usize| show.iter().filter(|s| is(s, kinds)).take(n).cloned().collect::<Vec<_>>();
    if show.iter().any(|s| is(s, &["file", "pdf"])) {
        return pick(&["file", "pdf", "image", "video", "audio", "page", "doc"], CARD_MAX);
    }
    match pick(&["audio", "video", "image"], 4) {
        media if media.len() > 1 => media,
        _ => show.iter().take(1).cloned().collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_card_shows_files_first() {
        let show = [json!({"kind": "doc"}), json!({"kind": "pdf"}), json!({"kind": "pair"})];
        assert_eq!(for_card(&show).len(), 2);
        let pics = [json!({"kind": "image"}), json!({"kind": "image"}), json!({"kind": "page"})];
        assert_eq!(for_card(&pics).len(), 2);
        assert_eq!(for_card(&[json!({"kind": "page"}), json!({"kind": "image"})]), [json!({"kind": "page"})]);
    }

    #[test]
    fn secrets_are_not_results() {
        assert!(result_file("작업실/.env").is_none());
        assert_eq!((kind_of("a.HWPX"), kind_of("a.exe"), file_word("표.csv")), (Some("file"), None, "표"));
        assert_eq!(base_name("C:\\일\\보고.md"), "보고.md");
    }
}
