//! 여러 그림을 번호를 달아 한 장에 모은다. AI 가 한 번에 보고 고른다(pick).
use crate::result::thumbs;
use image::codecs::jpeg::JpegEncoder;
use image::imageops::{overlay, replace, FilterType};
use image::{Rgb, RgbImage};
use std::path::Path;

/// 칸 사이의 틈
const GAP: u32 = 8;
/// 숫자의 점 하나의 크기
const DOT: u32 = 5;
const FLOOR: Rgb<u8> = Rgb([128; 3]);
/// 0~9. 가로 다섯 점씩 일곱 줄
const DIGITS: [[u8; 7]; 10] = [
    [0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110],
    [0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
    [0b01110, 0b10001, 0b00001, 0b00110, 0b01000, 0b10000, 0b11111],
    [0b01110, 0b10001, 0b00001, 0b00110, 0b00001, 0b10001, 0b01110],
    [0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010],
    [0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110],
    [0b00110, 0b01000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110],
    [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000],
    [0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110],
    [0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00010, 0b01100],
];

/// 그림들을 1부터 번호를 달아 out(JPEG)에 모은다. 열지 못한 그림의 칸은 비어 있다. 하나도 열지 못했으면 None.
pub fn collect(pics: &[&Path], out: &Path) -> Option<()> {
    let count = pics.len() as u32;
    let (most, wide) = if count > 20 { (6, 256) } else { (if count > 6 { 4 } else { 3 }, 384) };
    let (across, high) = (count.min(most).max(1), wide * 3 / 4);
    let mut sheet = RgbImage::from_pixel(across * (wide + GAP) + GAP, count.div_ceil(across) * (high + GAP) + GAP, FLOOR);
    let mut some = false;
    for (n, path) in (0u32..).zip(pics) {
        let (x, y) = (GAP + n % across * (wide + GAP), GAP + n / across * (high + GAP));
        if let Some(pic) = thumbs::open(path) {
            let pic = thumbs::on_white(&pic.resize(wide, high, FilterType::Triangle));
            let (dx, dy) = ((wide - pic.width()) / 2, (high - pic.height()) / 2);
            replace(&mut sheet, &pic, (x + dx).into(), (y + dy).into());
            some = true;
        }
        overlay(&mut sheet, &mark(n + 1), x.into(), y.into());
    }
    let mut made = vec![];
    JpegEncoder::new_with_quality(&mut made, 85).encode_image(&sheet).ok()?;
    std::fs::write(out, made).ok().filter(|()| some)
}

/// 흰 바탕의 검은 번호.
fn mark(n: u32) -> RgbImage {
    let digits: Vec<[u8; 7]> = n.to_string().bytes().map(|d| DIGITS[(d - b'0') as usize]).collect();
    RgbImage::from_fn((digits.len() as u32 * 6 + 1) * DOT, 9 * DOT, |x, y| {
        let (x, y) = (x / DOT, y / DOT); // 둘레로 한 점씩 비운다
        let on = x % 6 > 0 && (1..8).contains(&y) && digits[(x / 6) as usize][(y - 1) as usize] >> (5 - x % 6) & 1 == 1;
        Rgb([if on { 0 } else { 255 }; 3])
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_are_gathered_on_one_numbered_sheet() {
        let room = crate::temp::folder("sheet");
        let paths: Vec<_> = (0..7u8).map(|n| room.join(format!("{n}.png"))).collect();
        for (n, p) in paths.iter().enumerate().filter(|(n, _)| *n != 5) {
            RgbImage::from_pixel(640, 480, Rgb([30 * n as u8, 0, 200])).save(p).unwrap();
        }
        let out = room.join("모음.jpg");
        collect(&paths.iter().map(|p| p.as_path()).collect::<Vec<_>>(), &out).unwrap();
        let sheet = image::open(&out).unwrap().to_rgb8();
        assert_eq!((sheet.width(), sheet.height()), (4 * 392 + 8, 2 * 296 + 8));
        let near = |x: u32, y: u32, want: [u8; 3]| sheet.get_pixel(x, y).0.iter().zip(want).all(|(a, b)| a.abs_diff(b) < 12);
        assert!(near(GAP + 2, GAP + 2, [255; 3]) && near(GAP + 17, GAP + 22, [0; 3]), "첫 칸의 흰 바탕에 검은 1");
        assert!(near(200, 200, [0, 0, 200]) && near(392 + 200, 200, [30, 0, 200]) && near(392 + 200, 296 + 200, [128; 3]), "못 연 칸은 비어 있다");
        assert!(collect(&[room.join("없음.png").as_path()], &out).is_none());
    }
}
