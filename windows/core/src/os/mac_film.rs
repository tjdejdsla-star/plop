//! 영상에서 길이, 크기, 찍은 때를 읽고 장면을 JPEG 로 뽑는다(server/videoshot.swift). AVFoundation 은 쓸 때만 연다: 늘 붙여 두면 램이 는다.
use super::mac_allow::function;
use super::mac_cf::{Own, Raw};
use super::media::Film;
use std::ffi::{c_char, c_void, CStr};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

const AV: &CStr = c"/System/Library/Frameworks/AVFoundation.framework/AVFoundation";
const IMAGE: &CStr = c"/System/Library/Frameworks/ImageIO.framework/ImageIO";
/// 장면의 긴 변
const SIDE: f64 = 1024.0;

/// CMTime. 셈의 단위는 1/600 초.
#[repr(C)]
#[derive(Clone, Copy)]
struct Time {
    value: i64,
    scale: i32,
    flags: u32,
    epoch: i64,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Size {
    w: f64,
    h: f64,
}

type Any = unsafe extern "C" fn();

#[link(name = "objc")]
extern "C" {
    fn objc_getClass(name: *const c_char) -> Raw;
    fn sel_registerName(name: *const c_char) -> Raw;
    fn objc_msgSend();
    // 인텔 맥에서는 큰 답을 받는 길이 따로 있다
    #[cfg_attr(target_arch = "x86_64", link_name = "objc_msgSend_stret")]
    #[cfg_attr(not(target_arch = "x86_64"), link_name = "objc_msgSend")]
    fn send_for_big();
    fn objc_autoreleasePoolPush() -> *mut c_void;
    fn objc_autoreleasePoolPop(pool: *mut c_void);
}

extern "C" {
    fn CFURLCreateFromFileSystemRepresentation(alloc: Raw, bytes: *const u8, len: isize, dir: u8) -> Raw;
    fn CFArrayGetCount(a: Raw) -> isize;
    fn CFArrayGetValueAtIndex(a: Raw, at: isize) -> Raw;
    fn CFNumberCreate(alloc: Raw, kind: isize, from: *const c_void) -> Raw;
}

/// 물건에게 시켜 다른 물건을 받는다. 없으면 빈 것(빈 것에게 시켜도 빈 것이 온다).
fn ask(to: Raw, what: &CStr) -> Raw {
    // SAFETY: 받는 것 없이 물건을 돌려주는 방법만 이렇게 부른다
    unsafe { std::mem::transmute::<Any, unsafe extern "C" fn(Raw, Raw) -> Raw>(objc_msgSend)(to, sel_registerName(what.as_ptr())) }
}

fn ask_with(to: Raw, what: &CStr, with: Raw) -> Raw {
    // SAFETY: 물건 하나를 받아 물건을 돌려주는 방법만 이렇게 부른다
    unsafe { std::mem::transmute::<Any, unsafe extern "C" fn(Raw, Raw, Raw) -> Raw>(objc_msgSend)(to, sel_registerName(what.as_ptr()), with) }
}

fn url(path: &Path) -> Option<Own> {
    let b = path.as_os_str().as_bytes();
    // SAFETY: 살아 있는 바이트와 그 길이를 준다. 받은 것은 Own 이 놓는다
    Own::new(unsafe { CFURLCreateFromFileSystemRepresentation(std::ptr::null(), b.as_ptr(), b.len() as isize, 0) })
}

/// 이 종류("vide", "soun")의 첫 트랙. 없으면 빈 것.
fn track(film: Raw, kind: &str) -> Raw {
    let Some(kind) = Own::text(kind) else { return std::ptr::null() };
    let all = ask_with(film, c"tracksWithMediaType:", kind.raw());
    // SAFETY: NSArray 는 CFArray 로 읽어도 되고, 있는 차례만 꺼낸다
    unsafe {
        if all.is_null() || CFArrayGetCount(all) == 0 {
            return std::ptr::null();
        }
        CFArrayGetValueAtIndex(all, 0)
    }
}

pub fn film(from: &Path, stem: &Path, n: usize) -> Option<Film> {
    // SAFETY: 짝을 맞춰 열고 닫는다. 그 사이에 받은 물건은 밖으로 나가지 않는다
    let pool = unsafe { objc_autoreleasePoolPush() };
    let got = read(from, stem, n.clamp(1, 8));
    // SAFETY: 위와 같다
    unsafe { objc_autoreleasePoolPop(pool) };
    got
}

fn read(from: &Path, stem: &Path, n: usize) -> Option<Film> {
    function(AV, c"AVMediaTypeVideo")?; // 여기서 열린다
    let at = url(from)?;
    // SAFETY: 끝이 0 인 이름
    let class = |name: &CStr| unsafe { objc_getClass(name.as_ptr()) };
    let film = ask_with(class(c"AVURLAsset"), c"assetWithURL:", at.raw());
    let picture = track(film, "vide");
    if picture.is_null() {
        return None;
    }
    // SAFETY: 살아 있는 물건에게 CMTime duration, CGSize naturalSize, double timeIntervalSince1970 을 그 모양대로 묻는다
    let (long, size, made) = unsafe {
        let long = std::mem::transmute::<Any, unsafe extern "C" fn(Raw, Raw) -> Time>(send_for_big)(film, sel_registerName(c"duration".as_ptr()));
        let size = std::mem::transmute::<Any, unsafe extern "C" fn(Raw, Raw) -> Size>(objc_msgSend)(picture, sel_registerName(c"naturalSize".as_ptr()));
        let day = ask(ask(film, c"creationDate"), c"dateValue");
        let since = std::mem::transmute::<Any, unsafe extern "C" fn(Raw, Raw) -> f64>(objc_msgSend);
        (long, size, (!day.is_null()).then(|| since(day, sel_registerName(c"timeIntervalSince1970".as_ptr()))))
    };
    let seconds = if long.flags & 1 == 1 && long.scale > 0 { long.value as f64 / long.scale as f64 } else { 0.0 };
    if seconds <= 0.0 {
        return None;
    }
    let maker = maker(class(c"AVAssetImageGenerator"), film);
    let mut out = Film { seconds: (seconds * 10.0).round() / 10.0, made, sound: !track(film, "soun").is_null(), ..Film::default() };
    let mut tall = false;
    for i in 0..n {
        let Some((cg, w, h)) = scene(maker, seconds * (i as f64 + 0.5) / n as f64) else { continue };
        let to = PathBuf::from(format!("{}-{}.jpg", stem.display(), i + 1));
        if save(&cg, &to).is_some() {
            tall = h > w;
            out.shots.push(to);
        }
    }
    // 세워 찍은 영상은 누운 크기로 적혀 있고 돌리라는 표시가 따로 있다. 돌려서 뽑힌 장면을 보고 안다
    let (long, short) = (size.w.abs().max(size.h.abs()) as u32, size.w.abs().min(size.h.abs()) as u32);
    (out.width, out.height) = if tall { (short, long) } else { (long, short) };
    Some(out)
}

fn maker(class: Raw, film: Raw) -> Raw {
    let maker = ask_with(class, c"assetImageGeneratorWithAsset:", film);
    // SAFETY: void setAppliesPreferredTrackTransform:(BOOL), void setMaximumSize:(CGSize)
    unsafe {
        let turn = std::mem::transmute::<Any, unsafe extern "C" fn(Raw, Raw, bool)>(objc_msgSend);
        turn(maker, sel_registerName(c"setAppliesPreferredTrackTransform:".as_ptr()), true);
        let fit = std::mem::transmute::<Any, unsafe extern "C" fn(Raw, Raw, Size)>(objc_msgSend);
        fit(maker, sel_registerName(c"setMaximumSize:".as_ptr()), Size { w: SIDE, h: SIDE });
    }
    maker
}

/// 그때의 장면과 그 크기.
fn scene(maker: Raw, sec: f64) -> Option<(Own, usize, usize)> {
    type Copy = unsafe extern "C" fn(Raw, Raw, Time, *mut Time, *mut Raw) -> Raw;
    let at = Time { value: (sec * 600.0) as i64, scale: 600, flags: 1, epoch: 0 };
    let side = |name: &CStr| function(super::mac_allow::APPS, name);
    // SAFETY: CGImageRef copyCGImageAtTime:actualTime:error: 은 받은 쪽이 놓는다(Own). 뒤의 둘은 비워도 된다. size_t CGImageGet…(CGImageRef)
    unsafe {
        let what = sel_registerName(c"copyCGImageAtTime:actualTime:error:".as_ptr());
        let cg = Own::new(std::mem::transmute::<Any, Copy>(objc_msgSend)(maker, what, at, std::ptr::null_mut(), std::ptr::null_mut()))?;
        let size = |f: *mut c_void| std::mem::transmute::<*mut c_void, extern "C" fn(Raw) -> usize>(f)(cg.raw());
        let (w, h) = (size(side(c"CGImageGetWidth")?), size(side(c"CGImageGetHeight")?));
        Some((cg, w, h))
    }
}

fn save(cg: &Own, to: &Path) -> Option<()> {
    const DOUBLE: isize = 13; // kCFNumberDoubleType
    let (at, kind, quality) = (url(to)?, Own::text("public.jpeg")?, Own::text("kCGImageDestinationLossyCompressionQuality")?);
    let good = 0.8f64;
    let (open, add, end) = (
        function(IMAGE, c"CGImageDestinationCreateWithURL")?,
        function(IMAGE, c"CGImageDestinationAddImage")?,
        function(IMAGE, c"CGImageDestinationFinalize")?,
    );
    // SAFETY: 세 함수를 적힌 모양대로 부르고, 만든 것은 모두 Own 이 놓는다
    unsafe {
        let good = Own::new(CFNumberCreate(std::ptr::null(), DOUBLE, (&raw const good).cast()))?;
        let how = Own::dict(&[(quality.raw(), good.raw())])?;
        let file = Own::new(std::mem::transmute::<*mut c_void, extern "C" fn(Raw, Raw, usize, Raw) -> Raw>(open)(at.raw(), kind.raw(), 1, std::ptr::null()))?;
        std::mem::transmute::<*mut c_void, extern "C" fn(Raw, Raw, Raw)>(add)(file.raw(), cg.raw(), how.raw());
        std::mem::transmute::<*mut c_void, extern "C" fn(Raw) -> bool>(end)(file.raw()).then_some(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_not_a_film_has_no_scenes() {
        let dir = crate::temp::folder("film");
        std::fs::write(dir.join("a.mp4"), b"not a film").unwrap();
        assert!(film(&dir.join("a.mp4"), &dir.join("a"), 4).is_none());
    }
}
