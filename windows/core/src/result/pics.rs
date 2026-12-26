//! 화면에 보일 그림의 이름과 비율(server/mediaout.py 의 pic_names·pic_ratio).
//! 저장된 파일의 이름은 사람이 볼 것이 아니라서, 무엇인지 알려 주는 짧은 이름(title)과 저장할 이름(save)을 따로 붙인다.
use crate::prelude::*;
use image::{metadata::Orientation, ImageDecoder, ImageReader};
use parking_lot::Mutex;
use regex::Regex;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::SystemTime;

static EXT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\.(?:jpe?g|png|webp|gif|heic|heif|avif|svg|bmp|tiff?)$").expect("고정 정규식"));
/// 지은 글자와 숫자: IMG7043, 20251225, (2)
static NUMBER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[A-Za-z]{0,6}[\d.:()]+$").expect("고정 정규식"));
static HEX: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^[0-9a-f]{8,}$").expect("고정 정규식"));
static PLAIN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^(?:plop|플롭|kakaotalk|screenshot|subject|img|dsc|image|photo|pic(?:ture)?|download|untitled|unnamed|thumb|file|사진|그림|이미지)$")
        .expect("고정 정규식")
});
static CUT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+[|:·–—-]\s+|\s*[|(\[]|,\s").expect("고정 정규식"));
static UNSAVABLE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"[\\/:*?"<>|]"#).expect("고정 정규식"));

fn code(w: &str) -> bool {
    NUMBER.is_match(w) || HEX.is_match(w) && w.contains(|c: char| c.is_ascii_digit())
}

/// 파일 이름이나 긴 설명에서 무엇인지 알려 주는 짧은 말만. 뜻 있는 말이 없으면 빈 글.
fn word(s: &str) -> String {
    let mut s = one_line(s);
    if let Some(end) = EXT.find(&s).map(|m| m.start()) {
        let parts = s[..end].split([' ', '_', '-']).filter(|w| !w.is_empty());
        let named = parts.skip_while(|w| code(w) || PLAIN.is_match(w));
        s = named.take_while(|w| !code(w)).collect::<Vec<_>>().join(" "); // 이름 뒤의 날짜와 번호부터는 버린다
    }
    if s.chars().count() > 24 {
        let first = CUT.split(&s).find(|p| p.chars().count() > 1).map(String::from);
        s = first.unwrap_or(s);
    }
    head(&s, 40).trim().to_string()
}

fn save_as(title: &str, file: &str, number: Option<usize>) -> String {
    let ext = EXT.find(file).map_or(".jpg".into(), |m| m.as_str().to_lowercase().replace(".jpeg", ".jpg"));
    let stem = Some(one_line(&UNSAVABLE.replace_all(title, " "))).filter(|s| !s.is_empty()).unwrap_or("사진".into());
    number.map_or(format!("{stem}{ext}"), |n| format!("{stem} {n}{ext}"))
}

/// 그림마다 짧은 이름(title)과 저장할 이름(save)을 붙인다. 사진 아래에도 적어야 하는지를 돌려준다:
/// 하나뿐이거나 모두 같은 것이면 답의 글이 이미 말한다.
pub fn name(items: &mut [Value]) -> bool {
    let mut pics: Vec<&mut Value> = items.iter_mut().filter(|i| i["kind"] == "image").collect();
    let label = |p: &Value| Some(word(st(&p["caption"]))).filter(|w| !w.is_empty()).unwrap_or_else(|| word(st(&p["name"])));
    let titles: Vec<String> = pics.iter().map(|p| label(p)).collect();
    for (n, pic) in pics.iter_mut().enumerate() {
        let same = |list: &[String]| list.iter().filter(|t| **t == titles[n]).count();
        let number = (same(&titles) > 1).then(|| same(&titles[..=n]));
        pic["save"] = json!(save_as(&titles[n], st(&pic["name"]), number));
        if !titles[n].is_empty() {
            pic["title"] = json!(titles[n]);
        }
    }
    titles.iter().filter(|t| !t.is_empty()).collect::<HashSet<_>>().len() > 1
}

/// 대화에 내보낼 그림에서 파일 이름을 뺀다. 사진 아래의 글은 서로 다른 그림이 여럿일 때만.
pub fn for_talk(items: &mut [Value]) {
    let differ = name(items);
    for pic in items.iter_mut().filter(|i| i["kind"] == "image") {
        let under = Some(pic["title"].clone()).filter(|t| differ && truthy(t));
        if let Some(p) = pic.as_object_mut() {
            p.shift_remove("name");
            p.shift_remove("caption");
            p.extend(under.map(|t| ("caption".to_string(), t)));
        }
    }
}

/// 그림 파일과 고친 때마다, 재어 둔 너비 나누기 높이.
type Ratios = HashMap<(PathBuf, SystemTime), Option<f64>>;

/// 너비 나누기 높이를 적어 둔다. 나란히 놓을 때 칸을 맞추는 데 쓴다. 모르면 그대로.
pub fn measure(item: &mut Value, path: &Path) {
    if item["kind"] == "image" && path.metadata().is_ok() {
        item["ratio"] = json!(wide(path));
    }
}

/// 그림의 너비 나누기 높이. 화면이 물을 때마다 그림을 다시 열지 않게 기억해 둔다.
pub fn wide(path: &Path) -> Option<f64> {
    static SEEN: LazyLock<Mutex<Ratios>> = LazyLock::new(Default::default);
    let at = path.metadata().and_then(|m| m.modified()).ok()?;
    let mut seen = SEEN.lock();
    if seen.len() >= 512 {
        seen.clear();
    }
    *seen.entry((path.into(), at)).or_insert_with(|| ratio(path))
}

fn ratio(path: &Path) -> Option<f64> {
    use Orientation::*;
    let mut from = ImageReader::open(path).ok()?.with_guessed_format().ok()?.into_decoder().ok()?;
    let (w, h) = from.dimensions();
    // 폰으로 찍은 사진은 돌려서 보라는 표시가 따로 있다
    let turned = matches!(from.orientation(), Ok(Rotate90 | Rotate270 | Rotate90FlipH | Rotate270FlipH));
    let (w, h) = if turned { (h, w) } else { (w, h) };
    (w > 0 && h > 0).then(|| (f64::from(w) / f64::from(h) * 1000.0).round() / 1000.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pics(captions: &[&str]) -> Vec<Value> {
        let one = |(n, c): (usize, &&str)| json!({"kind": "image", "url": format!("/found/{n}"), "name": format!("{n:012x}.jpg"), "caption": c});
        captions.iter().enumerate().map(one).collect()
    }

    fn all(items: &[Value], key: &str) -> Vec<String> {
        items.iter().map(|i| st(&i[key]).to_string()).collect()
    }

    #[test]
    fn a_file_name_becomes_a_short_word_or_nothing() {
        for (from, to) in [
            ("eef3728fa91c0b2d44aa.jpg", ""),
            ("IMG_7043.png", ""),
            ("subject-1.jpg", ""),
            ("KakaoTalk_20251225_101010.jpg", ""),
            ("플롭-914-고양이_우산.png", "고양이 우산"),
            ("판다 (2).jpg", "판다"),
            ("스크린샷 2025-12-25 오후 3.12.11.png", "스크린샷"),
            ("달빛온실", "달빛온실"),
            ("달빛온실 산책하기 좋은 길과 코스 추천 : 어느 블로그", "달빛온실 산책하기 좋은 길과 코스 추천"),
        ] {
            assert_eq!(word(from), to, "{from}");
        }
    }

    #[test]
    fn names_go_under_the_pictures_only_when_they_differ() {
        let mut two = pics(&["달빛온실", "별빛 전망대"]);
        for_talk(&mut two);
        assert_eq!(all(&two, "caption"), ["달빛온실", "별빛 전망대"]);
        assert_eq!(all(&two, "save"), ["달빛온실.jpg", "별빛 전망대.jpg"]);
        assert!(!json!(two).to_string().contains("00000"), "저장된 파일의 이름은 나가지 않는다");
        let mut same = pics(&["판다", "판다", ""]);
        for_talk(&mut same);
        assert_eq!(all(&same, "save"), ["판다 1.jpg", "판다 2.jpg", "사진.jpg"]);
        assert_eq!(all(&same, "caption"), ["", "", ""]);
        assert_eq!(save_as("앞/뒤: 모습", "a.jpeg", None), "앞 뒤 모습.jpg");
    }

    #[test]
    fn the_ratio_follows_how_the_photo_is_looked_at() {
        let room = crate::temp::folder("pics");
        let (png, jpg, side) = (room.join("a.png"), room.join("a.jpg"), room.join("b.jpg"));
        image::RgbImage::new(300, 200).save(&png).unwrap();
        image::RgbImage::new(400, 300).save(&jpg).unwrap();
        let turned = b"\xff\xe1\0\x22Exif\0\0MM\0*\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0\x06\0\0\0\0\0\0";
        let plain = std::fs::read(&jpg).unwrap();
        std::fs::write(&side, [&plain[..2], turned, &plain[2..]].concat()).unwrap();
        assert_eq!([&png, &jpg, &side].map(|p| ratio(p)), [Some(1.5), Some(1.333), Some(0.75)]);
        assert_eq!(ratio(&room.join("없음.png")), None);
    }
}
