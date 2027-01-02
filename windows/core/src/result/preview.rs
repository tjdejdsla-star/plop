//! 끝나기 전에 작업 중인 실제 화면 한 쌍과 PDF 한 부만 보여 준다.
//! 파일 이름·경로를 대화나 요청에서 받지 않는다. 완료 결과와 기록은 바꾸지 않는다.
use super::files::{self, Found};
use super::shots;
use crate::conf;
use crate::store::{Row, Store};
use crate::threads::{rounds::History, telling};
use crate::util::{cut, one_line};
use serde_json::{json, Value};
use std::io::{Read, Seek, SeekFrom};

fn name(id: i64) -> String {
    format!("plop-{id}-preview.pdf")
}

pub(crate) fn guide(j: &Row) -> String {
    if j.i("id") <= 0 || matches!(j.s("kind"), "quick" | "review" | "mission") {
        return String::new();
    }
    let id = j.i("id");
    let (folder, pdf) = (conf::drafts_dir().display().to_string(), name(id));
    format!("\n\n[작업 중 미리 보기]\n- 여러 단계로 만드는 PDF·문서·화면은 처음 볼 수 있는 분량이 나오거나 눈에 띄게 달라질 때마다 실제로 바뀐 곳을 짧게 알린다. 진행 소식에는 어느 쪽의 무엇을 어떻게 고쳤는지 쓴다. 요청 범위와 읽기 전용 조건을 지키고, 비밀·다른 사람의 자료·개인정보가 보이는 화면을 싣지 않는다.\n- 결과를 만들기로 한 일에만, 중간본은 {folder} 안에 둔다. PDF는 바뀐 쪽을 발췌한 열리는 PDF를 별도로 만든 뒤 {pdf}로 한 번에 교체한다. 화면이나 쪽의 실제 캡처는 플롭-{id}-후-짧은설명.png, 비교할 원본 캡처가 있으면 플롭-{id}-전-짧은설명.png를 같은 설명으로 저장한다. 저장 후 진행 상황을 알린다. 모형을 실제 결과처럼 보이거나 중간 PDF를 최종 결과로 보고하지 않는다.")
}

fn active(j: &Row) -> bool {
    j.i("id") > 0 && j.s("status") == "running" && j.s("kind") != "review"
}

/// 기존 결과 파일 정책을 먼저 적용하고, 경로 변경이나 덜 쓰인 PDF를 거른다.
fn pdf(j: &Row, since: f64) -> Option<(Found, f64, String)> {
    if !active(j) {
        return None;
    }
    let dir = conf::drafts_dir();
    let file = name(j.i("id"));
    let path = dir.join(&file);
    if !path.symlink_metadata().ok()?.is_file() {
        return None;
    }
    let f = files::look(&files::relative(&path))?;
    if f.kind != "pdf" || f.path != files::real(&dir)?.join(&file) {
        return None;
    }
    let (time, key) = shots::version(&f.path)?;
    if time < since.max(j.f("started")) {
        return None;
    }
    let mut src = std::fs::File::open(&f.path).ok()?;
    let mut header = [0u8; 5];
    src.read_exact(&mut header).ok()?;
    if &header != b"%PDF-" {
        return None;
    }
    let mut tail = [0u8; 1024];
    let count = src.metadata().ok()?.len().min(tail.len() as u64) as usize;
    src.seek(SeekFrom::End(-(count as i64))).ok()?;
    src.read_exact(&mut tail[..count]).ok()?;
    if !tail[..count].trim_ascii_end().ends_with(b"%%EOF") || shots::version(&f.path)?.1 != key {
        return None;
    }
    Some((f, time, key))
}

/// 옛 주소로 새 문서가 열리지 않게 차례와 판을 다시 확인한다.
pub(super) fn open(s: &Store, j: &Row, version: &str) -> Option<Found> {
    if !active(j) || version.len() != 24 {
        return None;
    }
    let r = History::read(s, &[j]).rounds(j).pop()?;
    let (file, _, key) = pdf(j, r.start)?;
    (key == version).then_some(file)
}

pub(crate) fn during(s: &Store, j: &Row, start: f64) -> Option<Value> {
    if !active(j) {
        return None;
    }
    let id = j.i("id");
    let since = start.max(j.f("started"));
    let mut media = vec![];
    let mut at = since;
    let pairs = shots::current(s, &[id]).remove(&id).unwrap_or_default();
    let newest = pairs
        .iter()
        .enumerate()
        .filter_map(|(n, p)| {
            let (time, ver) = shots::version(&p.after.path)?;
            (time >= since).then_some((n, p, time, ver))
        })
        .max_by(|a, b| a.2.total_cmp(&b.2));
    if let Some((n, p, time, ver)) = newest {
        let label = cut(&one_line(&p.name), 40);
        let image = |title: &str, side: &str, key: &str| {
            let caption = if label.is_empty() { title.to_owned() } else { format!("{title} · {label}") };
            json!({"kind":"image", "url":format!("/done/{id}/shot/{n}{side}?v={key}"), "caption":caption, "title":caption})
        };
        if let Some((_, key)) = p.before.as_ref().and_then(|b| shots::version(&b.path)).filter(|(t, _)| *t >= since) {
            media.push(image("수정 전", "b", &key));
        }
        media.push(image(if media.is_empty() { "작업 중" } else { "수정 후" }, "a", &ver));
        at = time;
    }
    let compared = media.len() == 2;
    if let Some((f, time, key)) = pdf(j, since) {
        let mut item = json!({"kind":"pdf", "url":format!("/done/{id}/preview.pdf?v={key}"), "name":"작업 중인 문서.pdf", "caption":"중간 PDF 열기"});
        if super::thumbs::can(&f) {
            item["thumb"] = json!(format!("/done/{id}/preview.pdf/thumb?v={key}"));
        }
        media.push(item);
        at = at.max(time);
    }
    if media.is_empty() {
        return None;
    }
    let mut word = telling::word(if compared { "작업 중인 부분의 수정 전후예요." } else { "지금까지 만든 중간본이에요." }.into(), at);
    word["media"] = json!(media);
    Some(word)
}

#[cfg(test)]
mod tests {
    use super::super::files::tests::room;
    use super::*;
    use std::fs;

    #[test]
    fn current_version_of_a_complete_work_in_progress_is_the_only_one_served() {
        let work = room();
        let app = work.app();
        let s = &app.store;
        let id = s.ins("INSERT INTO jobs(title,status,created,started) VALUES('도판 바꾸기','running',1,2)", []);
        let mut j = s.job(id).unwrap();
        let dir = work.join("작업실/drafts");
        let p = dir.join(name(id));
        assert!(guide(&j).contains(&name(id)));
        assert!(during(s, &j, 1.0).is_none());
        for bad in [b"%PDF-1.5\nstill writing".as_slice(), b"notes\n%%EOF\n", b""] {
            fs::write(&p, bad).unwrap();
            assert!(during(s, &j, 1.0).is_none());
        }
        fs::write(&p, b"%PDF-1.5\ntrailer\n%%EOF\n").unwrap();
        assert!(during(s, &j, f64::MAX).is_none());
        let first = during(s, &j, 1.0).unwrap();
        let url = first["media"][0]["url"].as_str().unwrap();
        let ver = url.split_once("?v=").unwrap().1;
        assert_eq!(open(s, &j, ver).unwrap().kind, "pdf");
        assert!(!first.to_string().contains("drafts"));
        fs::write(&p, b"%PDF-1.5\nnext\ntrailer\n%%EOF\n").unwrap();
        assert!(open(s, &j, ver).is_none());
        for side in ["전", "후"] {
            image::RgbImage::new(50, 90).save(dir.join(format!("플롭-{id}-{side}-도판 2쪽.png"))).unwrap();
        }
        let row = during(s, &j, 1.0).unwrap();
        assert_eq!(row["kind"], "talk");
        assert_eq!(row["media"][0]["caption"], "수정 전 · 도판 2쪽");
        assert_eq!(row["media"][1]["caption"], "수정 후 · 도판 2쪽");
        assert_eq!(row["media"][2]["kind"], "pdf");
        let ver = row["media"][2]["url"].as_str().unwrap().split_once("?v=").unwrap().1;
        assert!(open(s, &j, ver).is_some());
        j.set("status", json!("done"));
        assert!(open(s, &j, ver).is_none());
        assert!(during(s, &j, 1.0).is_none());
        j.set("kind", json!("review"));
        assert!(guide(&j).is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn a_link_to_another_document_is_not_a_preview() {
        let work = room();
        let app = work.app();
        let id = app.store.ins("INSERT INTO jobs(title,status,created,started) VALUES('도판','running',1,2)", []);
        let j = app.store.job(id).unwrap();
        let outside = work.join("different.pdf");
        fs::write(&outside, b"%PDF-1.5\ntrailer\n%%EOF").unwrap();
        std::os::unix::fs::symlink(outside, work.join("작업실/drafts").join(name(id))).unwrap();
        assert!(during(&app.store, &j, 1.0).is_none());
    }
}
