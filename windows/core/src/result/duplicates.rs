//! 한 결과의 원본과 별도로 저장된 축소 확인 사진만 비교한다.
//! 크롭, 다른 화면, 앞뒤 한 쌍, 동영상은 이곳에서 합치지 않는다.
use image::{codecs::png::PngDecoder, imageops::FilterType, metadata::Orientation, DynamicImage, ImageDecoder, ImageFormat, ImageReader};
use parking_lot::Mutex;
use std::collections::HashMap;
use std::io::{BufReader, Cursor, Read};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock};
use std::time::SystemTime;

struct Sample {
    size: (u32, u32),
    rgb: Vec<u8>,
}

type Cache = HashMap<(PathBuf, SystemTime, u64), Option<Arc<Sample>>>;
const MAX_BYTES: u64 = 12 * 1024 * 1024;

fn sample(path: &Path) -> Option<Arc<Sample>> {
    static CACHE: LazyLock<Mutex<Cache>> = LazyLock::new(Default::default);
    let info = path.metadata().ok()?;
    if !info.is_file() || info.len() > MAX_BYTES {
        return None;
    }
    let key = (path.to_owned(), info.modified().ok()?, info.len());
    if let Some(hit) = CACHE.lock().get(&key) {
        return hit.clone();
    }
    let out = read(path).map(Arc::new);
    let mut cache = CACHE.lock();
    if cache.len() >= 32 {
        cache.clear();
    }
    cache.insert(key, out.clone());
    out
}

fn read(path: &Path) -> Option<Sample> {
    let mut raw = Vec::new();
    std::fs::File::open(path).ok()?.take(MAX_BYTES + 1).read_to_end(&mut raw).ok()?;
    if raw.len() as u64 > MAX_BYTES {
        return None;
    }
    let input = || BufReader::new(Cursor::new(&raw));
    let reader = ImageReader::new(input()).with_guessed_format().ok()?;
    match reader.format()? {
        ImageFormat::Png if !PngDecoder::new(input()).ok()?.is_apng().ok()? => {}
        ImageFormat::Jpeg => {}
        _ => return None,
    }
    let mut decoder = reader.into_decoder().ok()?;
    let size @ (w, h) = decoder.dimensions();
    if w.min(h) < 80
        || w.max(h) > 8192
        || u64::from(w) * u64::from(h) > 9_000_000
        || decoder.total_bytes() > 40_000_000
        || decoder.orientation().ok()? != Orientation::NoTransforms
    {
        return None;
    }
    let pic = DynamicImage::from_decoder(decoder).ok()?;
    if pic.color().has_alpha() && pic.to_rgba8().pixels().any(|p| p[3] < 255) {
        return None;
    }
    // 같은 격자에 맞춘다. 세로 화면의 가로세로 비는 원본 픽셀로 별도 대조한다.
    let dim = if h > w { (192, 384) } else { (384, 192) };
    let rgb = image::imageops::resize(&pic.into_rgb8(), dim.0, dim.1, FilterType::Triangle).into_raw();
    Some(Sample { size, rgb })
}

fn close(a: &Sample, b: &Sample) -> bool {
    let ((w, h), (dw, dh)) = (a.size, b.size);
    if dw > w || dh > h || (h > w) != (dh > dw) || (w * dh).abs_diff(h * dw) > (w * dh) / 500 {
        return false;
    }
    let mut sum = 0usize;
    // 8×8 단위로도 확인한다. 빈 배경이 넓고 단추나 표시만 바뀐 화면을 보호한다.
    let mut peak = 0;
    let mut blocks = [0usize; 48 * 24];
    let width = if h > w { 192 } else { 384 };
    for (n, (&x, &y)) in a.rgb.iter().zip(&b.rgb).enumerate() {
        let delta = usize::from(x.abs_diff(y));
        sum += delta;
        peak = peak.max(delta);
        let p = n / 3;
        blocks[(p / width / 8) * (width / 8) + (p % width / 8)] += delta;
    }
    sum * 10 <= a.rgb.len() * 11 && peak <= 30 && blocks.iter().all(|&d| d <= 8 * 8 * 3 * 7)
}

pub(super) fn same(original: &Path, proof: &Path) -> bool {
    if original == proof {
        return true;
    }
    if !proof.extension().and_then(|e| e.to_str()).is_some_and(|e| ["jpeg", "jpg"].contains(&e.to_ascii_lowercase().as_str())) {
        return false;
    }
    let (Some(a), Some(b)) = (sample(original), sample(proof)) else { return false };
    close(&a, &b)
}
