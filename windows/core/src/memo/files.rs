//! 메모에 붙인 사진과 파일, 링크의 대표 그림(server/memo.py 의 붙인 것).
//! 파일은 모두 작업실의 첨부 폴더에 있고, 화면은 GET /memos/N/files/I 로만 연다(자리는 표에서만 꺼내므로 주소로 다른 파일에 닿을 수 없다).
use super::net::{Web, PICTURE};
use super::table;
use crate::prelude::*;
use crate::result::{files, thumbs};
use crate::talk::ATT_MARK;
use regex::Regex;
use std::path::Path;
use std::sync::LazyLock;

const MOST: usize = 20;
/// 펼치면 너무 커지는 그림은 받지 않는다(점 수)
const PIXELS: u64 = 50_000_000;

/// 저장한 첨부 글(talk::save_files)과 보낸 것 → 메모에 둘 목록. 보낸 이름을 차례로 붙인다.
pub fn from_att(att: &str, sent: &Value) -> Vec<Value> {
    static LINE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^- (사진|음성|문서|영상): (\S.*?)\s*$").expect("고정 정규식"));
    let att = att.strip_prefix(ATT_MARK).unwrap_or(att);
    let found = att.lines().filter_map(|l| LINE.captures(l));
    found
        .enumerate()
        .map(|(i, c)| {
            let path = c[2].to_string();
            let given = st(&sent[i]["name"]).rsplit(['/', '\\']).next().unwrap_or("").trim();
            let name = if given.is_empty() { files::name(Path::new(&path)) } else { head(given, 120) };
            json!({"kind": &c[1], "path": path, "name": name})
        })
        .collect()
}

pub fn of(m: &Row) -> Vec<Value> {
    m.json("files").as_array().into_iter().flatten().filter(|f| truthy(&f["path"])).cloned().collect()
}

/// 화면에 줄 목록. view 는 결과 보기 창의 종류다.
pub fn public(m: &Row) -> Vec<Value> {
    let view = |p: &str| match files::kind_of(Path::new(p)) {
        Some((k @ ("image" | "pdf" | "text" | "audio" | "video"), _)) => k,
        _ => "file",
    };
    let one = |(i, f): (usize, &Value)| {
        let path = st(&f["path"]);
        let or = |v: &Value, d: String| if truthy(v) { st(v).to_string() } else { d };
        let mut d = json!({"n": i, "kind": or(&f["kind"], "문서".into()), "name": or(&f["name"], files::name(Path::new(path))), "view": view(path),
            "url": format!("/memos/{}/files/{i}", m.i("id"))});
        if f["cover"] == true {
            d["cover"] = json!(true); // 붙인 것이 아니라 링크의 대표 그림
        }
        d
    };
    of(m).iter().enumerate().map(one).collect()
}

/// "사진 2장 · 파일 1개"
pub fn label(list: &[Value]) -> String {
    let mut n: Vec<(&str, usize)> = vec![];
    for f in list {
        let kind = Some(st(&f["kind"])).filter(|k| !k.is_empty()).unwrap_or("문서");
        match n.iter_mut().find(|(k, _)| *k == kind) {
            Some(x) => x.1 += 1,
            None => n.push((kind, 1)),
        }
    }
    let word = |(k, n): &(&str, usize)| format!("{} {n}{}", if *k == "문서" { "파일" } else { k }, if *k == "사진" { "장" } else { "개" });
    n.iter().map(word).collect::<Vec<_>>().join(" · ")
}

/// 붙인 것을 더하고 기록에 적는다.
pub fn attach(s: &Store, id: i64, new: &[Value]) {
    if new.is_empty() || !keep(s, id, new, |_| true) {
        return;
    }
    table::log(s, id, &format!("{} 붙였어요.", label(new)));
}

/// 있던 것 가운데 고른 것만 남기고 새것을 뒤에 둔다.
fn keep(s: &Store, id: i64, new: &[Value], stay: impl Fn(&Value) -> bool) -> bool {
    let _one = s.lock();
    let Some(m) = table::row(s, id) else { return false };
    let all: Vec<Value> = of(&m).into_iter().filter(|f| stay(f)).chain(new.iter().cloned()).collect();
    let from = all.len().saturating_sub(MOST);
    s.x("UPDATE memos SET files=? WHERE id=?", (json!(all[from..]).to_string(), id));
    true
}

/// 링크의 대표 그림을 받아 둔다. 못 받으면 그림 없이 둔다.
pub fn cover(s: &Store, web: &Web, id: i64, url: &str) {
    let Ok(got) = web.get(url, &PICTURE) else { return };
    let Some(ext) = picture(&got.body) else { return };
    let path = conf::attach_dir().join(day(now())).join(format!("메모-{id}-{}.{ext}", token(4)));
    match write_file(&path, &got.body) {
        Ok(()) => drop(keep(s, id, &[json!({"kind": "사진", "path": path, "name": "링크의 그림", "cover": true})], |f| f["cover"] != true)),
        Err(e) => note!("메모의 그림을 저장하지 못했어요: {e}"),
    }
}

/// 정말 그림이면 그 확장자. 이름표만 그림인 것과, 펼치면 메모리를 다 쓰는 것은 받지 않는다.
fn picture(raw: &[u8]) -> Option<&'static str> {
    let from = image::ImageReader::new(std::io::Cursor::new(raw)).with_guessed_format().ok()?;
    let ext = match from.format()? {
        image::ImageFormat::Png => "png",
        image::ImageFormat::Jpeg => "jpg",
        image::ImageFormat::Gif => "gif",
        image::ImageFormat::WebP => "webp",
        _ => return None,
    };
    let (w, h) = from.into_dimensions().ok()?;
    (w >= 40 && h >= 40 && w as u64 * h as u64 <= PIXELS).then_some(ext)
}

/// 붙인 것 하나를 내준다. small 이면 목록에 쓸 작은 그림.
pub fn send(m: &Row, i: usize, small: bool) -> Res {
    let all = of(m);
    let Some(f) = all.get(i) else { return bad(404, "그 파일이 없어요.") };
    let room = files::real(&conf::attach_dir());
    let path = files::real(Path::new(st(&f["path"]))).filter(|p| room.as_ref().is_some_and(|r| p.starts_with(r)));
    let Some(found) = path.and_then(|p| files::look(&p.to_string_lossy())) else { return bad(404, "그 파일을 찾지 못했어요.") };
    let little = if small { thumbs::of(&format!("memo-{}-{i}", m.i("id")), &found) } else { None };
    files::send(&little.map_or(found, |path| files::Found { path, kind: "image", ctype: "image/jpeg" }), false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_files_are_read_back_with_the_names_they_were_sent_by() {
        let att = format!("{ATT_MARK}- 사진: /a/1.png\n- 문서: /a/2.hwp\n  뽑은 글: /a/2.hwp.txt (약 10자)\n(사진은 Read 도구로 …)");
        let got = from_att(&att, &json!([{"name": "C:\\꽃.png"}, {}]));
        assert_eq!(got, [json!({"kind": "사진", "path": "/a/1.png", "name": "꽃.png"}), json!({"kind": "문서", "path": "/a/2.hwp", "name": "2.hwp"})]);
        assert_eq!(label(&got), "사진 1장 · 파일 1개");
    }

    #[test]
    fn only_a_real_picture_is_kept() {
        let mut png = std::io::Cursor::new(vec![]);
        image::RgbImage::new(60, 60).write_to(&mut png, image::ImageFormat::Png).unwrap();
        assert_eq!(picture(png.get_ref()), Some("png"));
        let mut dot = std::io::Cursor::new(vec![]);
        image::RgbImage::new(1, 1).write_to(&mut dot, image::ImageFormat::Png).unwrap();
        assert_eq!(picture(dot.get_ref()), None, "발자국 재는 점 그림");
        assert_eq!(picture(b"<html>"), None);
    }
}
