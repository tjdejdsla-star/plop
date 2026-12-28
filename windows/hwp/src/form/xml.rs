//! HWPX는 본문에서 바뀐 글자 범위만 고친다. 나머지 그림과 서식 파일은 압축된 채로 옮긴다.
use super::{limited, Changes, Preview, Result, MAX_BODY};
use roxmltree::{Document, Node};
use std::io::{Cursor, Write};
use std::ops::Range;
use zip::{write::SimpleFileOptions, ZipArchive, ZipWriter};

pub fn patch(data: Vec<u8>, changes: &mut Changes, preview: Option<&Preview>) -> Result<Vec<u8>> {
    let mut zip = ZipArchive::new(Cursor::new(data))?;
    let mut out = ZipWriter::new(Cursor::new(Vec::new()));
    let mut budget = MAX_BODY;
    for index in 0..zip.len() {
        let mut part = zip.by_index(index)?;
        let name = part.name()?.into_owned();
        if preview.is_some() && (name == "Preview/PrvText.txt" || name.starts_with("Preview/PrvImage.")) {
            continue;
        }
        if preview.is_none() && name.starts_with("Contents/section") && name.ends_with(".xml") {
            let bytes = limited(&mut part, budget)?;
            budget -= bytes.len() as u64;
            if let Some(new) = section(std::str::from_utf8(&bytes)?, changes)? {
                out.start_file(name, SimpleFileOptions::default().compression_method(part.compression()))?;
                out.write_all(new.as_bytes())?;
                continue;
            }
            drop(part);
            part = zip.by_index(index)?;
        }
        out.raw_copy_file(part)?;
    }
    if let Some(preview) = preview {
        out.start_file("Preview/PrvText.txt", SimpleFileOptions::default())?;
        out.write_all(preview.text.as_bytes())?;
        out.start_file("Preview/PrvImage.png", SimpleFileOptions::default())?;
        out.write_all(&preview.png)?;
    }
    Ok(out.finish()?.into_inner())
}

type Patch = (Range<usize>, String);

fn section(raw: &str, changes: &mut Changes) -> Result<Option<String>> {
    let doc = Document::parse(raw)?;
    let mut patches = vec![];
    for p in doc.descendants().filter(|n| n.tag_name().name() == "p") {
        let before = patches.len();
        let mut runs = vec![];
        for item in p.children().filter(|n| n.tag_name().name() == "run").flat_map(|r| r.children()).filter(Node::is_element) {
            if item.tag_name().name() == "t" {
                for child in item.children() {
                    if child.is_text() {
                        runs.push(child);
                    } else {
                        group(&mut runs, changes, &mut patches)?;
                    }
                }
            } else {
                // 표 안과 밖, 그림과 줄 바꿈 양쪽을 잇지 않는다.
                group(&mut runs, changes, &mut patches)?;
            }
        }
        group(&mut runs, changes, &mut patches)?;
        if patches.len() != before {
            for seg in p.children().filter(|n| n.tag_name().name().eq_ignore_ascii_case("linesegarray")) {
                patches.push((seg.range(), String::new()));
            }
        }
    }
    if patches.is_empty() {
        return Ok(None);
    }
    patches.sort_by_key(|x| x.0.start);
    let mut out = String::with_capacity(raw.len());
    let mut pos = 0;
    for (range, new) in patches {
        out.push_str(raw.get(pos..range.start).ok_or("겹치는 글자 범위예요")?);
        out.push_str(&new);
        pos = range.end;
    }
    out.push_str(&raw[pos..]);
    Ok(Some(out))
}

// 글꼴이 갈리는 자리에서 원문이 여러 조각에 걸쳐 있어도 앞뒤 서식은 남긴다.
fn group(runs: &mut Vec<Node<'_, '_>>, changes: &mut Changes, patches: &mut Vec<Patch>) -> Result<()> {
    if runs.is_empty() {
        return Ok(());
    }
    let text = runs.iter().filter_map(|r| r.text()).collect::<String>();
    let edits = changes.find(&text)?;
    let mut start = 0;
    for node in runs.drain(..) {
        let old = node.text().unwrap_or("");
        let end = start + old.len();
        let mut new = old.to_owned();
        for edit in edits.iter().rev().filter(|e| e.from < end && start < e.to) {
            let left = edit.from.max(start);
            let right = edit.to.min(end);
            let offset = |at| text[edit.from..at].chars().count();
            let a = offset(left);
            let b = if right == edit.to { edit.new.len() } else { offset(right) };
            let piece = edit.new.chars().skip(a).take(b.saturating_sub(a)).collect::<String>();
            new.replace_range(left - start..right - start, &piece);
        }
        if new != old {
            patches.push((node.range(), new.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")));
        }
        start = end;
    }
    Ok(())
}

#[test]
fn editing_across_styles_keeps_the_runs_and_other_cells() {
    let raw = r#"<p><run id="1"><t>첫 번째 &amp; 하</t></run><run id="2"><t>늘 아래</t></run><linesegarray/></p>"#;
    let mut changes = Changes::read(r#"[["하늘","나무 & 별"]]"#.as_bytes()).unwrap();
    let new = section(raw, &mut changes).unwrap().unwrap();
    assert_eq!(new, r#"<p><run id="1"><t>첫 번째 &amp; 나</t></run><run id="2"><t>무 &amp; 별 아래</t></run></p>"#);
}
