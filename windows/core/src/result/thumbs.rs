//! 결과의 작은 미리 보기. 긴 변 600(화면을 찍은 것은 960). 일반 축소판은 JPEG, 비교용 화면은 투명도를 보존하는 PNG.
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
    beside(f, ".preview.png")
}

/// 열었을 때와 별도로, 비교할 부분만 실제 크기로 찍은 그림. 서버는 HTML을 실행하지 않는다.
pub(crate) fn focused(f: &Found) -> Option<PathBuf> {
    rendered(f)?;
    beside(f, ".focus.png")
}

fn beside(f: &Found, suffix: &str) -> Option<PathBuf> {
    if f.kind != "html" {
        return None;
    }
    let mut name = f.path.as_os_str().to_os_string();
    name.push(suffix);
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

/// 목록과 카드가 동시에 처음 열려도 같은 그림은 한 번만 그린다.
/// 다른 파일을 그리는 동안이나 이미 만들어 둔 그림을 읽을 때는 기다리지 않는다.
fn cached(out: PathBuf, draw: impl FnOnce(&Path) -> Option<Vec<u8>>) -> Option<PathBuf> {
    use parking_lot::Mutex;
    use std::collections::HashMap;
    use std::sync::{Arc, LazyLock, Weak};

    type Pending = HashMap<PathBuf, Weak<Mutex<()>>>;
    static MAKING: LazyLock<Mutex<Pending>> = LazyLock::new(Mutex::default);
    if out.is_file() {
        return Some(out);
    }
    let gate = {
        let mut pending = MAKING.lock();
        if let Some(gate) = pending.get(&out).and_then(Weak::upgrade) {
            gate
        } else {
            pending.retain(|_, gate| gate.strong_count() != 0);
            let gate = Arc::new(Mutex::new(()));
            pending.insert(out.clone(), Arc::downgrade(&gate));
            gate
        }
    };
    let _guard = gate.lock();
    if !out.is_file() {
        write_file(&out, &draw(&out)?).ok()?;
    }
    Some(out)
}

/// 만들어 둔 것이 있으면 그것, 없으면 만든다. key 는 어느 결과의 것인가("12", "12-s0").
pub fn of(key: &str, f: &Found) -> Option<PathBuf> {
    if let Some(shot) = rendered(f) {
        let meta = shot.metadata().ok()?;
        let identity = format!("{}-{:?}-{}", shot.display(), meta.modified().ok()?, meta.len());
        let key = format!("{key}-near-{}.jpg", &sha256_hex(identity.as_bytes())[..20]);
        let out = conf::data().join(KEPT).join(key);
        if let Some(saved) = cached(out, |_| small(near(open(&shot)?), PAGE)) {
            return Some(saved);
        }
    }
    if !can(f) {
        return None;
    }
    let page = f.kind == "html";
    let out = conf::data().join(KEPT).join(format!("{key}-{}{}.jpg", stamp(&f.path), if page { "-near" } else { "" }));
    cached(out, |path| {
        let img = open(&f.path).or_else(|| drawn(f, path))?;
        if page {
            small(near(img), PAGE)
        } else {
            small(img, SIDE)
        }
    })
}

/// 흰색으로 합성하면 둥근 모서리에 흰 선이 남으므로 핵심 영역은 투명도를 유지한다.
/// 별도 그림이 낡거나 손상되면 호출자가 언제든 일반 미리 보기로 돌아간다.
pub(crate) fn draft_screen(key: &str, f: &Found, focus: bool) -> Option<PathBuf> {
    let (shot, scope) = if focus { (focused(f)?, "focus") } else { (rendered(f)?, "whole") };
    let meta = shot.metadata().ok()?;
    let identity = format!("{}-{:?}-{}", shot.display(), meta.modified().ok()?, meta.len());
    let out = conf::data().join(KEPT).join(format!("{key}-{scope}-{}.png", &sha256_hex(identity.as_bytes())[..20]));
    cached(out, |_| {
        let image = open(&shot)?;
        let img = if image.width().max(image.height()) > PAGE { image.thumbnail(PAGE, PAGE) } else { image };
        let mut bytes = std::io::Cursor::new(Vec::new());
        DynamicImage::ImageRgba8(img.into_rgba8()).write_to(&mut bytes, image::ImageFormat::Png).ok()?;
        Some(bytes.into_inner())
    })
}

/// 대화에 다시 펼친 HTML 결과도 같은 부분을 더 높은 해상도로 보여 준다.
/// 별도 촬영본이 없는 긴 화면은 목록과 같은 영역을 찾는다. 원본을 여는 주소는 바꾸지 않는다.
pub(crate) fn result_screen(key: &str, f: &Found) -> Option<PathBuf> {
    if let Some(path) = draft_screen(key, f, true) {
        return Some(path);
    }
    let src = rendered(f)?;
    let meta = src.metadata().ok()?;
    let id = format!("{}-{:?}-{}", src.display(), meta.modified().ok()?, meta.len());
    let out = conf::data().join(KEPT).join(format!("{key}-detail1-{}.png", &sha256_hex(id.as_bytes())[..20]));
    cached(out, |_| {
        let pic = open(&src)?;
        let pic = if pic.width().max(pic.height()) > PAGE { pic.thumbnail(PAGE, PAGE) } else { pic };
        let pic = if pic.height() > pic.width() {
            let (x, y, w, h) = strip_area(&pic);
            pic.crop_imm(x, y, w, h)
        } else {
            pic
        };
        let mut bytes = std::io::Cursor::new(Vec::new());
        pic.write_to(&mut bytes, image::ImageFormat::Png).ok()?;
        Some(bytes.into_inner())
    })
}

/// 제목 아래 실선에 붙는 66×44 그림 전용. 큰 미리 보기나 원본의 주소와 크기는 바꾸지 않는다.
/// 먼저 사람이 지정한 그림, 다음은 저장된 첫 화면, 끝으로 기존 썸네일을 쓴다.
pub(crate) fn strip(key: &str, f: &Found) -> Option<PathBuf> {
    let render = |src: &Path, fixed: bool| -> Option<PathBuf> {
        let meta = src.metadata().ok()?;
        let id = format!("{}-{:?}-{}-{fixed}", src.display(), meta.modified().ok()?, meta.len());
        let out = conf::data().join(KEPT).join(format!("{key}-strip2-{}.png", &sha256_hex(id.as_bytes())[..20]));
        cached(out, |_| {
            let pic = open(src)?;
            let pic = if pic.width().max(pic.height()) > PAGE { pic.thumbnail(PAGE, PAGE) } else { pic };
            let tile = strip_tile(pic, fixed)?;
            let mut bytes = std::io::Cursor::new(Vec::new());
            tile.write_to(&mut bytes, image::ImageFormat::Png).ok()?;
            Some(bytes.into_inner())
        })
    };
    focused(f)
        .and_then(|p| render(&p, true))
        .or_else(|| rendered(f).and_then(|p| render(&p, false)))
        .or_else(|| (f.kind == "image").then(|| render(&f.path, false)).flatten())
        .or_else(|| render(&of(key, f)?, false))
}

/// 3배 크기의 한 장을 만든다. 이미 잘라 둔 시안과 가로세로 비가 비슷하면 글자를 자르지 않고 끝 색만 잇는다.
fn strip_tile(img: DynamicImage, fixed: bool) -> Option<DynamicImage> {
    let (w, h) = (img.width(), img.height());
    if w == 0 || h == 0 {
        return None;
    }
    let (x, y, width, height) = if fixed { (0, 0, w, h) } else { strip_area(&img) };
    let view = img.crop_imm(x, y, width, height);
    let fit = view.resize(198, 132, image::imageops::FilterType::Lanczos3).to_rgba8();
    let (w, h) = fit.dimensions();
    if w == 0 || h == 0 || fit.pixels().all(|p| p[3] == 0) {
        return None;
    }
    let dx = (198 - w) / 2;
    let dy = (132 - h) / 2;
    // 세로 포스터나 긴 띠를 끝 픽셀로 길게 늘리지 않는다. 여백에서만 같은 그림을 흐리게 잇는다.
    if fixed && (dx > 14 || dy > 10) {
        let mut behind = view.resize_to_fill(198, 132, image::imageops::FilterType::Triangle).blur(10.0).to_rgba8();
        image::imageops::replace(&mut behind, &fit, dx.into(), dy.into());
        return Some(DynamicImage::ImageRgba8(behind));
    }
    Some(DynamicImage::ImageRgba8(image::RgbaImage::from_fn(198, 132, |x, y| *fit.get_pixel(x.saturating_sub(dx).min(w - 1), y.saturating_sub(dy).min(h - 1)))))
}

/// 예전 페이지는 쪽 머리와 아래 설명 사이에 있는 그림을 찾는다.
/// 양옆 바탕이 비슷하면서 넓게 색이 이어지는 줄을 한데 묶는다. 긴 문서는 첫 내용부터, 일반 사진은 가운데부터 본다.
fn strip_area(img: &DynamicImage) -> (u32, u32, u32, u32) {
    let (w, h) = (img.width(), img.height());
    if w < 8 || h < 8 {
        return (0, 0, w, h);
    }
    let sample = on_white(&img.thumbnail(180, 270));
    let (sx, sy) = sample.dimensions();
    if sx < 6 || sy < 6 {
        return (0, 0, w, h);
    }
    let diff = |p: Rgb<u8>, q: Rgb<u8>| p.0.into_iter().zip(q.0).map(|(a, b)| a.abs_diff(b)).max().unwrap_or(0);
    let mut flat = 0;
    let mut best = (0u32, 0, 0, 0, 0);
    let mut run = (0u32, sx, 0, 0, 0);
    let mut first = None;
    let mut min_x = sx;
    let mut max_x = 0;
    for y in 0..sy {
        let ground = *sample.get_pixel(0, y);
        if diff(ground, *sample.get_pixel(sx - 1, y)) > 26 {
            continue;
        }
        flat += 1;
        let (mut count, mut left, mut right, mut color) = (0, sx, 0, 0);
        for x in 1..sx - 1 {
            let pix = *sample.get_pixel(x, y);
            if diff(pix, ground) <= 22 {
                continue;
            }
            count += 1;
            left = left.min(x);
            right = x + 1;
            if pix.0.iter().max().unwrap() - pix.0.iter().min().unwrap() > 38 {
                color += 1;
            }
        }
        if count * 20 >= sx {
            if first.is_none() {
                first = Some(y);
            }
            min_x = min_x.min(left);
            max_x = max_x.max(right);
        }
        if count * 3 < sx && color * 6 < sx {
            continue;
        }
        if run.0 == 0 || y > run.4 + 3 {
            run = (0, sx, 0, y, 0);
        }
        run = (run.0 + count + color * 2, run.1.min(left), run.2.max(right), run.3, y + 1);
        if run.0 > best.0 && (run.4 - run.3) * 7 >= sx {
            best = run;
        }
    }
    let document = flat * 3 > sy * 2 && max_x > min_x;
    let mut box_w = w;
    let mut mid_x = w / 2;
    let mut mid_y = h / 2;
    let mut top = None;
    if document {
        let (l, r) = if best.0 > 0 { (best.1, best.2) } else { (min_x, max_x) };
        let left = l * w / sx;
        let right = r * w / sx;
        box_w = (right - left + if best.0 > 0 { 0 } else { w / 30 }).max(w / 2).min(w);
        mid_x = (left + right) / 2;
        if best.0 > 0 {
            let start = best.3 * h / sy;
            let end = best.4 * h / sy;
            mid_y = (start + end) / 2;
            // 그림 아래에 제목이 이어진 포스터는 이전 절의 머리글 대신 그림 아랫부분을 함께 둔다.
            if (end - start) * 5 < box_w * 3 {
                top = Some(start.saturating_sub(box_w / 90));
            }
        } else {
            top = Some((first.unwrap_or(0) * h / sy).saturating_sub(box_w / 20));
        }
    }
    box_w = box_w.min((h * 3 / 2).max(1));
    let box_h = (box_w * 2 / 3).clamp(1, h);
    let left = mid_x.saturating_sub(box_w / 2).min(w - box_w);
    let y = top.unwrap_or_else(|| mid_y.saturating_sub(box_h / 2)).min(h - box_h);
    (left, y, box_w, box_h)
}

/// 훑어보기가 그린 첫 모습. 영상은 훑어보기가 못 그려도 첫 장면을 뽑아 본다.
fn drawn(f: &Found, out: &Path) -> Option<DynamicImage> {
    if ext(&f.path) == "svg" {
        return open(&viewable::picture(&f.path)?);
    }
    // 확장자를 html, png, ql로 바꿔도 요청마다 작업 이름이 달라야 한다.
    let base = out.with_file_name(format!("look-{}", token(16)));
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
    fn list_strip_prefers_the_saved_region_and_finds_old_inset_art() {
        let work = room();
        let page = work.join("작업실/drafts/목록.html");
        std::fs::write(&page, "<h1>원본</h1>").unwrap();
        let mut image = RgbImage::from_pixel(390, 844, Rgb([249, 248, 242]));
        for y in 282..492 {
            for x in 25..365 {
                image.put_pixel(x, y, Rgb([32, 58, 140]));
            }
        }
        for y in 28..33 {
            for x in 20..80 {
                image.put_pixel(x, y, Rgb([26, 26, 26]));
            }
        }
        image.save(page.with_extension("html.preview.png")).unwrap();
        let f = look("작업실/drafts/목록.html").unwrap();
        let large = open(&result_screen("32", &f).unwrap()).unwrap().to_rgb8();
        assert!(large.width() > 198 && large.height() > 132);
        assert_eq!(large.get_pixel(large.width() / 2, large.height() / 2)[2], 140);
        let first = strip("32", &f).unwrap();
        let item = open(&first).unwrap().to_rgb8();
        assert_eq!(item.dimensions(), (198, 132));
        assert!(item.pixels().filter(|p| p[2] == 140).count() * 4 > 198 * 132 * 3);
        let mut art = image::RgbaImage::from_pixel(336, 202, image::Rgba([218, 78, 10, 255]));
        art.put_pixel(0, 0, image::Rgba([0, 0, 0, 0]));
        art.save(page.with_extension("html.focus.png")).unwrap();
        let next = strip("32", &f).unwrap();
        assert_ne!(first, next);
        assert_eq!(open(&next).unwrap().to_rgb8().get_pixel(99, 66)[0], 218);
        assert_eq!(strip("32", &f), Some(next));
        assert_eq!(open(&rendered(&f).unwrap()).unwrap().height(), 844);
        std::fs::write(page.with_extension("html.focus.png"), b"bad").unwrap();
        assert_eq!(strip("32", &f), Some(first));
        assert_eq!(std::fs::read_to_string(page).unwrap(), "<h1>원본</h1>");
    }

    #[test]
    fn list_strip_handles_text_margins_transparency_and_tiny_images() {
        let mut img = RgbImage::from_pixel(400, 820, Rgb([255; 3]));
        for y in [90, 105, 120, 780] {
            for x in 35..110 {
                img.put_pixel(x, y, Rgb([20; 3]));
            }
        }
        let (_, top, _, height) = strip_area(&DynamicImage::from(img));
        assert!(top < 90 && top + height > 120);
        assert!(strip_tile(DynamicImage::new_rgba8(30, 30), true).is_none());
        let band = RgbImage::from_fn(600, 80, |x, _| if x == 0 { Rgb([250, 10, 0]) } else { Rgb([10, 25, 201]) });
        let card = strip_tile(DynamicImage::from(band), true).unwrap().to_rgb8();
        assert_eq!(card.dimensions(), (198, 132));
        assert!(card.get_pixel(0, 0)[2] > 180);
        assert_eq!(card.get_pixel(99, 66)[2], 201);
        for (w, h) in [(1, 1), (800, 5), (8, 9), (50, 1024), (600, 400)] {
            let pic = strip_tile(DynamicImage::new_rgb8(w, h), false).unwrap();
            assert_eq!((pic.width(), pic.height()), (198, 132));
        }
    }

    #[test]
    fn focus_is_optional_current_bounded_and_preserves_transparency() {
        let work = room();
        let page = work.join("작업실/drafts/두장.html");
        let preview = page.with_extension("html.preview.png");
        let focus = page.with_extension("html.focus.png");
        std::fs::write(&page, "<main>시안</main>").unwrap();
        let f = look("작업실/drafts/두장.html").unwrap();
        image::RgbaImage::new(1280, 720).save(&focus).unwrap();
        assert_eq!(focused(&f), None);
        image::RgbImage::new(390, 844).save(&preview).unwrap();
        let full = draft_screen("18-A", &f, false).unwrap();
        assert_eq!(image::image_dimensions(full).unwrap(), (390, 844));
        let crop = draft_screen("18-A", &f, true).unwrap();
        assert_eq!(image::image_dimensions(&crop).unwrap(), (960, 540));
        assert_eq!(open(&crop).unwrap().to_rgba8().get_pixel(0, 0)[3], 0);
        assert_ne!(of("18-A", &f), Some(crop));
        std::fs::write(&focus, b"invalid").unwrap();
        assert_eq!(draft_screen("18-A", &f, true), None);
        image::RgbaImage::new(64, 64).save(&focus).unwrap();
        let old = std::time::SystemTime::now() - std::time::Duration::from_secs(600);
        std::fs::File::options().write(true).open(&focus).unwrap().set_modified(old).unwrap();
        assert!(focused(&f).is_none());
        std::fs::remove_file(&focus).unwrap();
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&preview, &focus).unwrap();
            assert_eq!(focused(&f), None);
        }
    }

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
    #[test]
    fn a_failed_thumbnail_can_be_retried_and_the_next_render_is_shared() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let out = crate::temp::folder("preview-cache").join("first.png");
        assert!(cached(out.clone(), |_| None).is_none());
        let start = std::sync::Barrier::new(4);
        let calls = AtomicUsize::new(0);
        std::thread::scope(|pool| {
            for _ in 0..4 {
                pool.spawn(|| {
                    start.wait();
                    let got = cached(out.clone(), |_| {
                        calls.fetch_add(1, Ordering::SeqCst);
                        Some(vec![1, 2, 3])
                    });
                    assert_eq!(std::fs::read(got.unwrap()).unwrap(), [1, 2, 3]);
                });
            }
        });
        assert_eq!(calls.load(Ordering::SeqCst), 1);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn the_list_and_the_open_card_can_request_the_first_picture_together() {
        let work = room();
        std::fs::write(work.join("작업실/shop.html"), "<body style='background:#0a0'><h1>가게 첫 화면</h1>").unwrap();
        let page = look("작업실/shop.html").unwrap();
        let start = std::sync::Barrier::new(4);
        let pictures = std::thread::scope(|pool| {
            let requests = [of, strip, of, strip].map(|get| {
                let (page, start) = (&page, &start);
                pool.spawn(move || {
                    start.wait();
                    get("1", page).and_then(|path| open(&path).map(|_| path))
                })
            });
            requests.map(|request| request.join().unwrap())
        });
        assert!(pictures.iter().all(Option::is_some), "{pictures:?}");
        assert_eq!(pictures[0], pictures[2]);
        assert_eq!(pictures[1], pictures[3]);
        assert_ne!(pictures[0], pictures[1]);
    }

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
