//! 한글 문서(hwp, hwpx) 미리 보기(server/docview.py). 쪽마다 그린 그림을 한 장으로 붙여 보인다.
//! 그리는 것은 plop 옆에 둔 작은 프로그램(windows/hwp)이다. 남이 만든 문서를 읽다가 꺼지거나 멈춰도 plop 은 멀쩡하다.
use super::{files, page};
use crate::http::{bad, Blob, FileReply, Reply, Res, Rq};
use crate::util::*;
use crate::{conf, i18n, os};
use base64::prelude::*;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

/// windows/hwp/Cargo.toml 의 rhwp 와 같은 판. 달라지면 그려 둔 것을 쓰지 않고 새로 그린다.
const DRAWN_BY: &str = "rhwp 0.9.2";
/// 자료 폴더에서 그린 것을 두는 자리
pub const KEPT: &str = "doc_preview";
const MOST_BYTES: u64 = 40 * 1024 * 1024;
const MOST_PAGES: usize = 40;
const LIMIT: Duration = Duration::from_secs(90);
const SORRY: &str = "미리 보기를 만들지 못했어요. 내려받아서 한글로 열어 주세요.";

/// 그려 주는 프로그램의 자리. PLOP_HWP 는 plop 을 짓는 자리에서 쓴다.
fn drawer() -> Option<PathBuf> {
    let given = std::env::var_os("PLOP_HWP").map(PathBuf::from);
    let beside = || Some(std::env::current_exe().ok()?.with_file_name(format!("plop-hwp{}", std::env::consts::EXE_SUFFIX)));
    given.or_else(beside).filter(|p| p.is_file())
}

fn can(name: &str) -> bool {
    ["hwp", "hwpx"].contains(&ext(name).as_str()) && drawer().is_some()
}

/// 보여 줄 것 한 칸이 한글 문서면 미리 볼 주소를 붙인다.
pub fn tag(mut item: Value) -> Value {
    if item["kind"] == "file" && can(st(&item["name"])) {
        let url = st(&item["url"]);
        item["preview"] = json!(format!("{url}{}preview=1", if url.contains('?') { '&' } else { '?' }));
    }
    item
}

/// 주소에 preview 가 붙은 한글 문서면 미리 보기로 답한다: html 이면 그림을 붙인 한 장, 그 밖에는 PDF(아이폰 앱).
pub fn asked(rq: &Rq, src: &Path) -> Option<Res> {
    let how = rq.q("preview").filter(|v| !["0", "false"].contains(v))?;
    can(&files::name(src)).then(|| if how == "html" { sheet(src) } else { pdf(src) })
}

fn pdf(src: &Path) -> Res {
    let Some(at) = drawn(src, "pdf") else { return bad(404, SORRY) };
    Ok(Reply::File(FileReply { path: at.join("preview.pdf"), ctype: "application/pdf".into(), headers: files::guarded(files::MEDIA_CSP) }))
}

/// 그리지 못했으면 그렇다는 말만 있는 한 장. 틀 안에 그대로 보이는 것이라 오류로 답하지 않는다.
fn sheet(src: &Path) -> Res {
    let (mut pages, mut all): (Vec<PathBuf>, usize) = (vec![], 0);
    if let Some(at) = drawn(src, "svg") {
        pages.extend(std::fs::read_dir(&at).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| ext(p) == "svg"));
        pages.sort();
        all = std::fs::read_to_string(at.join("pages")).ok().and_then(|n| n.parse().ok()).unwrap_or(pages.len());
    }
    let html = joined(&files::name(src), &pages, all);
    Ok(Reply::Bytes(Blob { ctype: "text/html; charset=utf-8".into(), body: html.into(), headers: files::guarded(files::PAGE_CSP) }))
}

/// 그림은 <img> 안에 담는다. 문서에 무엇이 적혀 있든 스크립트로 돌지 않는다.
fn joined(name: &str, pages: &[PathBuf], all: usize) -> String {
    let picture = |(n, p): (usize, &PathBuf)| {
        let svg = std::fs::read(p).unwrap_or_default();
        format!(r#"<img alt="{}" src="data:image/svg+xml;base64,{}">"#, i18n::t(&format!("{}쪽", n + 1)), BASE64_STANDARD.encode(svg))
    };
    let body: String = pages.iter().enumerate().map(picture).collect();
    let mut note = i18n::t(if pages.is_empty() { SORRY } else { "보기용 그림이에요. 글꼴은 한글에서 연 것과 조금 다를 수 있어요." });
    if all > pages.len() {
        note = format!("{} {note}", i18n::t(&format!("앞 {}쪽만 보여 드려요(모두 {all}쪽).", pages.len())));
    }
    format!(
        r#"<!doctype html><html lang="{}"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>{}</title><style>{}</style></head><body>{body}<p>{note}</p></body></html>"#,
        i18n::lang(),
        page::escape(name),
        include_str!("hwp.css")
    )
}

/// 그려 둔 폴더. 없으면 그린다. 문서를 고치면 고친 때가 달라져 새로 그린다.
fn drawn(src: &Path, how: &str) -> Option<PathBuf> {
    static ONE: parking_lot::Mutex<()> = parking_lot::Mutex::new(()); // 여럿을 한꺼번에 그리면 PC 가 무거워진다
    let meta = std::fs::metadata(src).ok().filter(|m| m.is_file() && (1..=MOST_BYTES).contains(&m.len()))?;
    let key = sha256_hex(format!("{}|{:?}|{}|{DRAWN_BY}", src.display(), meta.modified().ok()?, meta.len()).as_bytes());
    let at = conf::data().join(KEPT).join(format!("{}-{how}", &key[..20]));
    let _turn = ONE.lock();
    if at.is_dir() {
        return Some(at);
    }
    // 다 그린 다음에 제 이름을 준다. 그리다 만 폴더가 다 된 것으로 보이지 않게
    let part = at.with_extension("part");
    let _ = std::fs::remove_dir_all(&part);
    std::fs::create_dir_all(&part).ok()?;
    let ok = draw(src, how, &part) && std::fs::rename(&part, &at).is_ok();
    let _ = std::fs::remove_dir_all(&part);
    ok.then_some(at)
}

fn draw(src: &Path, how: &str, to: &Path) -> bool {
    let Some(exe) = drawer() else { return false };
    let mut cmd = Command::new(exe);
    cmd.arg(how).args([src, to]).arg(MOST_PAGES.to_string());
    match os::proc::output(&mut cmd, None, LIMIT) {
        Ok(o) if o.ok() => {
            let all = o.out.lines().filter_map(|l| l.strip_prefix("pages ")).next_back().unwrap_or("");
            std::fs::write(to.join("pages"), all.trim()).is_ok()
        }
        // 까닭에는 문서의 글이 섞일 수 있어 적지 않는다
        Ok(o) => {
            log(&format!("한글 문서를 그리지 못했어요(끝난 번호 {})", o.code));
            false
        }
        Err(e) => {
            log(&format!("한글 문서를 그리는 프로그램이 돌지 않았어요: {e}"));
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::files::tests::room;
    use super::*;

    #[test]
    fn pages_are_joined_as_pictures_in_order() {
        let work = room();
        let pages: Vec<PathBuf> = (0..2).map(|n| work.join(format!("r00{n}.svg"))).collect();
        for p in &pages {
            std::fs::write(p, "<svg><script>1</script></svg>").unwrap();
        }
        let html = joined("급식 <안내>.hwp", &pages, 2);
        assert!(html.contains("<title>급식 &lt;안내&gt;.hwp</title>") && !html.contains("<script"));
        assert!(html.find(r#"alt="1쪽""#) < html.find(r#"alt="2쪽""#) && !html.contains("앞 2쪽만"));
        assert!(joined("a.hwp", &pages, 57).contains("앞 2쪽만 보여 드려요(모두 57쪽). 보기용"));
        assert!(joined("a.hwp", &[], 0).contains(&format!("<body><p>{SORRY}</p>")));
    }

    #[test]
    fn other_files_have_no_preview() {
        let sheet = json!({"kind": "file", "url": "/jobs/1/file", "name": "표.xlsx"});
        assert_eq!(tag(sheet.clone()), sheet);
    }
}
