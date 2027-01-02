//! 결과의 작은 미리 보기(server/server.py 의 _thumb). 긴 변 600(화면을 찍은 것은 960), JPEG, 100KB 아래로 자료 폴더의 thumbs/ 에 둔다.
//! 그림은 여기서 줄이고, 글·페이지·문서·영상의 첫 모습은 Mac 의 훑어보기가 그린다. 그것이 없는 곳에서는 화면이 그림 없이 보여 준다.
use super::files::{self, stamp, text_of, Found};
use super::page::escape;
use super::plain::md_plain;
use super::viewable;
use crate::conf;
use crate::os::media;
use crate::util::*;
use image::codecs::jpeg::JpegEncoder;
use image::{DynamicImage, ImageDecoder, ImageReader, Rgb, RgbImage};
use std::path::{Path, PathBuf};

/// 자료 폴더에서 만든 것을 두는 자리
pub const KEPT: &str = "thumbs";
const SIDE: u32 = 600;
/// 화면은 글이 작아 더 크게 둔다. 훑어보기에는 자르고도 이만큼 남게 넉넉히 그리게 한다.
const PAGE: u32 = 960;
const DRAWN: u32 = 1200;
const BYTES: usize = 100 * 1024;
/// 이보다 큰 그림은 펼치지 않는다(메모리)
const PIXELS: u64 = 80_000_000;
/// 글의 첫 모습에 드는 줄
const LINES: usize = 40;

// WebM은 시스템에서 첫 장을 만들지 못할 수 있어 플레이어에서 직접 읽는다.
pub(super) fn system_preview(ext: &str) -> bool {
    media::HERE && ext != "webm"
}

pub fn can(f: &Found) -> bool {
    let picture = f.kind == "image" && ["png", "jpg", "jpeg", "gif", "webp", "bmp"].contains(&ext(&f.path).as_str());
    picture || (system_preview(&ext(&f.path)) && f.kind != "audio" && ext(&f.path) != "zip") || rendered(f).is_some()
}

/// HTML을 열어야만 채워지는 표와 목록도 보이도록, 만든 쪽이 화면을 찍어 둔 경우 그 사진을 쓴다.
/// 서버에서 HTML을 실행하지 않는다. 결과 폴더 안의 같은 파일명에 붙인 실제 그림만 허용한다.
pub(crate) fn rendered(f: &Found) -> Option<PathBuf> {
    if f.kind != "html" {
        return None;
    }
    let mut name = f.path.as_os_str().to_os_string();
    name.push(".preview.png");
    let shot = PathBuf::from(name);
    if f.path.starts_with(conf::data()) {
        return files::fits(shot).map(|p| p.path); // 지난 판의 사본에 나란히 담아 둔 그림
    }
    let meta = shot.symlink_metadata().ok()?;
    if !meta.is_file() || meta.modified().ok()? < f.path.metadata().ok()?.modified().ok()? {
        return None;
    }
    if !shot.starts_with(files::real(&conf::drafts_dir())?) {
        return None;
    }
    let checked = files::look(&files::relative(&shot))?;
    (checked.kind == "image" && checked.path == shot).then_some(shot)
}

/// 파일을 여는 주소에서 그 작은 그림의 주소로.
pub fn at(url: &str) -> String {
    format!("{}/thumb", url.strip_suffix("/file").map_or(url.into(), |u| u.replacen("/jobs/", "/done/", 1)))
}

/// 만들어 둔 것이 있으면 그것, 없으면 만든다. key 는 어느 결과의 것인가("12", "12-s0").
pub fn of(key: &str, f: &Found) -> Option<PathBuf> {
    if let Some(shot) = rendered(f) {
        let meta = shot.metadata().ok()?;
        let identity = format!("{}-{:?}-{}", shot.display(), meta.modified().ok()?, meta.len());
        let key = format!("{key}-near-{}.jpg", &sha256_hex(identity.as_bytes())[..20]);
        let out = conf::data().join(KEPT).join(key);
        if out.is_file() {
            return Some(out);
        }
        if let Some(bytes) = open(&shot).and_then(|img| small(near(img), PAGE)) {
            write_file(&out, &bytes).ok()?;
            return Some(out);
        }
    }
    if !can(f) {
        return None;
    }
    let page = f.kind == "html";
    let out = conf::data().join(KEPT).join(format!("{key}-{}{}.jpg", stamp(&f.path), if page { "-near" } else { "" }));
    if !out.is_file() {
        let img = open(&f.path).or_else(|| drawn(f, &out))?;
        write_file(&out, &if page { small(near(img), PAGE) } else { small(img, SIDE) }?).ok()?;
    }
    Some(out)
}

/// 훑어보기가 그린 첫 모습. 영상은 훑어보기가 못 그려도 첫 장면을 뽑아 본다.
fn drawn(f: &Found, out: &Path) -> Option<DynamicImage> {
    if ext(&f.path) == "svg" {
        return open(&viewable::picture(&f.path)?);
    }
    let base = out.with_extension(token(6));
    let (sheet, png) = (base.with_extension("html"), base.with_extension("png"));
    let from = match f.kind {
        "text" => write_file(&sheet, sheet_of(&f.path).as_bytes()).ok().map(|()| &sheet)?,
        _ => &f.path,
    };
    let mut shot = media::drawn(from, &png, if f.kind == "html" { DRAWN } else { SIDE }).then_some(png);
    if shot.is_none() && f.kind == "video" {
        shot = media::film(&f.path, &base, 1)?.shots.pop();
    }
    let img = shot.as_deref().and_then(open);
    for left in shot.iter().chain([&sheet]) {
        let _ = std::fs::remove_file(left);
    }
    img
}

/// 글의 앞부분을 흰 바탕에 짙고 큰 글씨로 짠 한 장. 작은 그림에서도 읽힌다.
fn sheet_of(path: &Path) -> String {
    let text = text_of(path, 8000);
    let text = if ext(path) == "md" { md_plain(&text, false) } else { text };
    let rows: String = text.lines().take(LINES).map(|l| format!("<div>{}</div>", if l.trim().is_empty() { "&nbsp;".into() } else { escape(l) })).collect();
    format!(
        r#"<!doctype html><meta charset="utf-8"><meta name="color-scheme" content="light only"><style>body{{margin:0;padding:5vw 5vw 0;background:#fff;color:#16181c;font:400 3.5vw/1.3 -apple-system,"Apple SD Gothic Neo",sans-serif;overflow:hidden}}div{{white-space:pre-wrap;word-break:break-all}}</style>{rows}"#
    )
}

/// 그림을 펼친다. 폰으로 찍은 사진은 돌려 저장된 것이 많아 방향을 맞춘다.
pub fn open(path: &Path) -> Option<DynamicImage> {
    let (w, h) = image::image_dimensions(path).ok()?;
    if w as u64 * h as u64 > PIXELS {
        return None;
    }
    let mut from = ImageReader::open(path).ok()?.with_guessed_format().ok()?.into_decoder().ok()?;
    let turn = from.orientation().ok();
    let mut img = DynamicImage::from_decoder(from).ok()?;
    if let Some(t) = turn {
        img.apply_orientation(t);
    }
    Some(img)
}

fn small(img: DynamicImage, side: u32) -> Option<Vec<u8>> {
    let img = if img.width().max(img.height()) > side { img.thumbnail(side, side) } else { img };
    let flat = on_white(&img);
    let mut last = None;
    for quality in [70, 50, 35, 20] {
        let mut out = vec![];
        JpegEncoder::new_with_quality(&mut out, quality).encode_image(&flat).ok()?;
        let fits = out.len() <= BYTES;
        last = Some(out);
        if fits {
            break;
        }
    }
    last
}

/// 화면을 찍은 그림에서 빈 바탕을 덜어 내용을 크게 보인다. 내용은 자르지 않고, 카드의 그림 자리(16:10)보다 납작하면 아래 바탕을 남겨 맞춘다.
fn near(img: DynamicImage) -> DynamicImage {
    let (w, h) = (img.width(), img.height());
    let Some((left, top, right, bottom)) = drawn_on(&on_white(&img)) else { return img };
    let pad = w / 25;
    let (x, y) = (left.saturating_sub(pad), top.saturating_sub(pad));
    let wide = ((right + pad).min(w) - x).max(w * 2 / 5).min(w);
    let x = x.min(w - wide);
    let tall = ((bottom + pad).min(h) - y).max(wide * 5 / 8).min(h);
    img.crop_imm(x, y.min(h - tall), wide, tall)
}

/// 내용이 놓인 자리 (왼쪽, 위, 오른쪽, 아래). 줄마다 왼쪽 끝의 색을 바탕으로 보므로 화면을 가로지르는 띠와 선은 내용이 아니다.
fn drawn_on(img: &RgbImage) -> Option<(u32, u32, u32, u32)> {
    let mut at: Option<(u32, u32, u32, u32)> = None;
    for (x, y, p) in img.enumerate_pixels() {
        let ground = img.get_pixel(0, y);
        if p.0.iter().zip(ground.0).all(|(a, b)| a.abs_diff(b) <= 10) {
            continue;
        }
        let (l, t, r, b) = at.unwrap_or((x, y, x, y));
        at = Some((l.min(x), t, r.max(x + 1), b.max(y + 1)));
    }
    at
}

/// 비치는 곳은 흰 바탕으로(JPEG 에는 비침이 없어 검게 나온다).
pub fn on_white(img: &DynamicImage) -> RgbImage {
    let from = img.to_rgba8();
    RgbImage::from_fn(from.width(), from.height(), |x, y| {
        let [r, g, b, a] = from.get_pixel(x, y).0;
        let mix = |c: u8| ((c as u32 * a as u32 + 255 * (255 - a as u32)) / 255) as u8;
        Rgb([mix(r), mix(g), mix(b)])
    })
}

#[cfg(test)]
mod tests {
    use super::super::files::{look, tests::room};
    use super::*;

    #[test]
    fn a_rendered_page_keeps_its_picture_and_its_interactive_original_separate() {
        let work = room();
        let page = work.join("작업실/drafts/화면.html");
        let picture = work.join("작업실/drafts/화면.html.preview.png");
        std::fs::write(&page, "<main>원본</main>").unwrap();
        let f = look("작업실/drafts/화면.html").unwrap();
        assert_eq!(rendered(&f), None);
        image::RgbImage::from_pixel(800, 380, image::Rgb([20, 30, 40])).save(&picture).unwrap();
        assert!(can(&f));
        let t = of("9-A", &f).unwrap();
        assert_eq!(of("9-A", &f), Some(t.clone()));
        assert_eq!(image::image_dimensions(t).unwrap(), (800, 380));
        assert_eq!(std::fs::read_to_string(&f.path).unwrap(), "<main>원본</main>");
        std::fs::File::options()
            .write(true)
            .open(&picture)
            .unwrap()
            .set_modified(std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(60))
            .unwrap();
        assert_eq!(rendered(&f), None, "본문을 고치기 전의 사진은 쓰지 않는다");
        let other = work.join("작업실/drafts/다른.html");
        std::fs::write(&other, "<main>다른 내용</main>").unwrap();
        let other = look("작업실/drafts/다른.html").unwrap();
        let preview = work.join("작업실/drafts/다른.html.preview.png");
        std::fs::write(preview, "파일 이름만 그림").unwrap();
        assert_eq!(rendered(&other), None);
        #[cfg(unix)]
        {
            let target = work.join("작업실/drafts/다른2.html");
            std::fs::write(target, "<main>다른 내용</main>").unwrap();
            let link = work.join("작업실/drafts/다른2.html.preview.png");
            std::os::unix::fs::symlink(&picture, &link).unwrap();
            assert_eq!(rendered(&look("작업실/drafts/다른2.html").unwrap()), None);
        }
    }

    #[test]
    fn a_page_is_seen_up_close_without_cutting_what_is_on_it() {
        let paint = |spots: &[(u32, u32, u32, u32)]| {
            let mut img = RgbImage::from_pixel(1000, 1000, Rgb([30, 30, 30]));
            for (l, t, r, b) in spots {
                (*l..*r).flat_map(|x| (*t..*b).map(move |y| (x, y))).for_each(|(x, y)| img.put_pixel(x, y, Rgb([240, 240, 240])));
            }
            let got = near(DynamicImage::from(img));
            (got.width(), got.height())
        };
        assert_eq!(paint(&[]), (1000, 1000), "빈 화면은 그대로");
        assert_eq!(paint(&[(0, 60, 1000, 62), (300, 100, 700, 200)]), (480, 300), "가로지르는 선은 내용이 아니다");
        assert_eq!(paint(&[(450, 400, 460, 410)]), (400, 250), "작은 점을 지나치게 키우지 않는다");
        assert_eq!(paint(&[(300, 100, 700, 900)]), (480, 880), "긴 내용은 자르지 않는다");
        assert_eq!(paint(&[(20, 20, 980, 980)]), (1000, 1000));
    }

    #[test]
    fn a_big_picture_gets_a_small_one() {
        let work = room();
        image::RgbaImage::from_pixel(1200, 300, image::Rgba([0, 0, 0, 0])).save(work.join("작업실/drafts/a.png")).unwrap();
        let f = look("작업실/drafts/a.png").unwrap();
        let t = of("7", &f).unwrap();
        assert!(t.starts_with(conf::data().join("thumbs")));
        let img = image::open(&t).unwrap().to_rgb8();
        assert_eq!((img.width(), img.height()), (600, 150));
        assert!(img.get_pixel(10, 10).0.iter().all(|c| *c > 250));
        assert_eq!(of("7", &f).unwrap(), t);
    }

    #[test]
    fn a_page_shows_its_first_look_only_where_it_can_be_drawn() {
        let work = room();
        std::fs::write(work.join("작업실/a.md"), "# 봄 소풍\n\n- 김밥 <20>줄").unwrap();
        std::fs::write(work.join("작업실/a.svg"), r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 20"><rect width="40" height="20"/></svg>"#)
            .unwrap();
        assert!(sheet_of(&work.join("작업실/a.md")).ends_with("<div>봄 소풍</div><div>&nbsp;</div><div>· 김밥 &lt;20&gt;줄</div>"));
        for name in ["a.md", "a.svg"] {
            assert_eq!(of(name, &look(&format!("작업실/{name}")).unwrap()).is_some(), media::HERE, "{name}");
        }
        assert_eq!((at("/jobs/7/file"), at("/done/7/show/1")), ("/done/7/thumb".into(), "/done/7/show/1/thumb".into()));
    }

    /// 훑어보기가 정말 그린 것을 본다: 세로로 긴 그림이 잘리지 않고, 글과 페이지와 영상에 무언가 그려져 있다.
    #[cfg(target_os = "macos")]
    #[test]
    fn first_looks_are_really_drawn() {
        let work = room().join("작업실");
        let tall = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 400"><rect width="100" height="400" fill="#fff"/><rect y="300" width="100" height="100" fill="#f00"/></svg>"##;
        std::fs::write(work.join("a.svg"), tall).unwrap();
        std::fs::write(work.join("a.md"), "# 봄 소풍\n\n- 김밥 스무 줄").unwrap();
        std::fs::write(work.join("a.html"), "<body style='background:#0a0'><h1>봄 소풍</h1>").unwrap();
        std::fs::copy(concat!(env!("CARGO_MANIFEST_DIR"), "/../../server/tests/sample.mov"), work.join("a.mov")).unwrap();
        let drawn = |name: &str| image::open(of(name, &look(&format!("작업실/{name}")).unwrap()).unwrap_or_else(|| panic!("{name}"))).unwrap().to_rgb8();
        let red = drawn("a.svg");
        assert_eq!((red.width(), red.height()), (150, 600));
        assert!(red.get_pixel(75, 300)[1] > 200 && red.get_pixel(75, 590)[1] < 60);
        let colors = |img: RgbImage| img.pixels().map(|p| p.0.map(|c| c / 64)).collect::<std::collections::HashSet<_>>().len();
        for name in ["a.md", "a.html", "a.mov"] {
            assert!(colors(drawn(name)) > 1, "{name}");
        }
    }
}
