//! 결과 그림의 작은 미리 보기(server/server.py 의 _thumb). 긴 변 600, JPEG, 100KB 아래로 자료 폴더의 thumbs/ 에 둔다.
//! 그림 파일만 만든다. 글, 페이지, 문서, 영상은 첫 장을 그려 줄 도구가 아직 없어서 화면이 그림 없이 보여 준다.
use super::files::{stamp, Found};
use crate::conf;
use crate::util::{ext, write_file};
use image::codecs::jpeg::JpegEncoder;
use image::{DynamicImage, ImageDecoder, ImageReader, Rgb, RgbImage};
use std::path::PathBuf;

const SIDE: u32 = 600;
const BYTES: usize = 100 * 1024;
/// 이보다 큰 그림은 펼치지 않는다(메모리)
const PIXELS: u64 = 80_000_000;

pub fn can(f: &Found) -> bool {
    f.kind == "image" && ["png", "jpg", "jpeg", "gif", "webp", "bmp"].contains(&ext(&f.path).as_str())
}

/// 만들어 둔 것이 있으면 그것, 없으면 만든다. key 는 어느 결과의 것인가("12", "12-s0").
pub fn of(key: &str, f: &Found) -> Option<PathBuf> {
    if !can(f) {
        return None;
    }
    let out = conf::data().join("thumbs").join(format!("{key}-{}.jpg", stamp(&f.path)));
    if !out.is_file() {
        write_file(&out, &small(open(f)?)?).ok()?;
    }
    Some(out)
}

/// 그림을 펼친다. 폰으로 찍은 사진은 돌려 저장된 것이 많아 방향을 맞춘다.
fn open(f: &Found) -> Option<DynamicImage> {
    let (w, h) = image::image_dimensions(&f.path).ok()?;
    if w as u64 * h as u64 > PIXELS {
        return None;
    }
    let mut from = ImageReader::open(&f.path).ok()?.with_guessed_format().ok()?.into_decoder().ok()?;
    let turn = from.orientation().ok();
    let mut img = DynamicImage::from_decoder(from).ok()?;
    if let Some(t) = turn {
        img.apply_orientation(t);
    }
    Some(img)
}

fn small(img: DynamicImage) -> Option<Vec<u8>> {
    let img = if img.width().max(img.height()) > SIDE { img.thumbnail(SIDE, SIDE) } else { img };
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

/// 비치는 곳은 흰 바탕으로(JPEG 에는 비침이 없어 검게 나온다).
fn on_white(img: &DynamicImage) -> RgbImage {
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
    fn text_has_no_small_picture() {
        let work = room();
        std::fs::write(work.join("작업실/a.md"), "글").unwrap();
        assert!(of("7", &look("작업실/a.md").unwrap()).is_none());
    }
}
