//! 받아 둔 그림들을 번호와 함께 한 장에 모은다. AI 가 하나씩 열지 않고 한눈에 견주게.
use image::{imageops, DynamicImage, ImageReader, Limits, Rgb, RgbImage};
use std::path::{Path, PathBuf};

const ACROSS: u32 = 4;
const CELL: (u32, u32) = (252, 266);
const LABEL: u32 = 26;
const GAP: u32 = 8;
const DOT: u32 = 3;
const QUALITY: u8 = 65;
const INK: Rgb<u8> = Rgb([20; 3]);
const BACK: Rgb<u8> = Rgb([238; 3]);
/// 0~9 를 세로 다섯 줄, 가로 세 점으로
const DIGITS: [[u8; 5]; 10] = [
    [7, 5, 5, 5, 7],
    [2, 6, 2, 2, 7],
    [7, 1, 7, 4, 7],
    [7, 1, 7, 1, 7],
    [5, 5, 7, 1, 1],
    [7, 4, 7, 1, 7],
    [7, 4, 7, 5, 7],
    [7, 1, 2, 2, 2],
    [7, 5, 7, 5, 7],
    [7, 5, 7, 1, 7],
];

pub fn draw(files: &[PathBuf], to: &Path) -> Result<(), String> {
    let step = (CELL.0 + GAP, CELL.1 + LABEL + GAP);
    let down = (files.len() as u32).div_ceil(ACROSS);
    let mut page = RgbImage::from_pixel(ACROSS * step.0 + GAP, down * step.1 + GAP, Rgb([255; 3]));
    for (n, file) in files.iter().enumerate() {
        let (x, y) = (GAP + n as u32 % ACROSS * step.0, GAP + n as u32 / ACROSS * step.1);
        imageops::replace(&mut page, &RgbImage::from_pixel(CELL.0, CELL.1, BACK), x.into(), y.into());
        if let Some(small) = open(file) {
            let (left, top) = ((CELL.0 - small.width()) / 2, (CELL.1 - small.height()) / 2);
            imageops::overlay(&mut page, &small, (x + left).into(), (y + top).into());
        }
        number(&mut page, &file.file_stem().unwrap_or_default().to_string_lossy(), x, y + CELL.1 + 6);
    }
    let mut raw = vec![];
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut raw, QUALITY).encode_image(&page).map_err(|e| e.to_string())?;
    crate::util::write_file(to, &raw).map_err(|e| e.to_string())
}

fn open(file: &Path) -> Option<RgbImage> {
    let mut read = ImageReader::open(file).ok()?.with_guessed_format().ok()?;
    let mut most = Limits::default();
    most.max_alloc = Some(256 * 1024 * 1024);
    read.limits(most);
    let small = read.decode().ok()?.thumbnail(CELL.0, CELL.1).to_rgba8();
    // 비치는 곳은 바탕색으로
    let mut on = DynamicImage::ImageRgb8(RgbImage::from_pixel(small.width(), small.height(), BACK)).to_rgba8();
    imageops::overlay(&mut on, &small, 0, 0);
    Some(DynamicImage::ImageRgba8(on).to_rgb8())
}

fn number(page: &mut RgbImage, name: &str, x: u32, y: u32) {
    for (n, d) in name.chars().filter_map(|c| c.to_digit(10)).enumerate() {
        for (row, bits) in DIGITS[d as usize].iter().enumerate() {
            for col in (0..3).filter(|col| bits & (4 >> col) != 0) {
                let at = (x + (n as u32 * 4 + col) * DOT, y + row as u32 * DOT);
                (0..DOT * DOT).for_each(|p| page.put_pixel(at.0 + p % DOT, at.1 + p / DOT, INK));
            }
        }
    }
}
