//! CoreFoundation 의 값을 만들고 읽는 얇은 껍질. 만들거나 베껴 받은 것(Create·Copy)은 놓을 때 돌려준다.
use std::ffi::c_void;

pub type Raw = *const c_void;
const UTF8: u32 = 0x0800_0100;

/// 속을 볼 일이 없는, 주소만 넘기는 값.
#[repr(C)]
struct Calls([usize; 6]);

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    pub static kCFBooleanTrue: Raw;
    static kCFTypeDictionaryKeyCallBacks: Calls;
    static kCFTypeDictionaryValueCallBacks: Calls;
    fn CFRelease(v: Raw);
    fn CFRetain(v: Raw) -> Raw;
    fn CFEqual(a: Raw, b: Raw) -> u8;
    fn CFURLGetTypeID() -> usize;
    fn CFURLGetString(u: Raw) -> Raw;
    fn CFGetTypeID(v: Raw) -> usize;
    fn CFStringGetTypeID() -> usize;
    fn CFDataGetTypeID() -> usize;
    fn CFNumberGetTypeID() -> usize;
    fn CFArrayGetTypeID() -> usize;
    fn CFDictionaryGetTypeID() -> usize;
    fn CFStringCreateWithBytes(alloc: Raw, bytes: *const u8, len: isize, code: u32, external: u8) -> Raw;
    fn CFStringGetLength(s: Raw) -> isize;
    fn CFStringGetMaximumSizeForEncoding(len: isize, code: u32) -> isize;
    fn CFStringGetCString(s: Raw, to: *mut u8, room: isize, code: u32) -> u8;
    fn CFDataCreate(alloc: Raw, bytes: *const u8, len: isize) -> Raw;
    fn CFDataGetBytePtr(d: Raw) -> *const u8;
    fn CFDataGetLength(d: Raw) -> isize;
    fn CFNumberGetValue(n: Raw, kind: isize, to: *mut c_void) -> u8;
    fn CFArrayGetCount(a: Raw) -> isize;
    fn CFArrayGetValueAtIndex(a: Raw, at: isize) -> Raw;
    fn CFDictionaryGetValue(d: Raw, key: Raw) -> Raw;
    fn CFDictionaryCreate(alloc: Raw, keys: *const Raw, values: *const Raw, n: isize, k: *const Calls, v: *const Calls) -> Raw;
}

/// 다 쓰면 우리가 돌려줄 값 하나.
pub struct Own(Raw);

impl Drop for Own {
    fn drop(&mut self) {
        // SAFETY: 비어 있지 않은 값을 한 번만 돌려준다
        unsafe { CFRelease(self.0) };
    }
}

impl Own {
    pub fn new(raw: Raw) -> Option<Own> {
        (!raw.is_null()).then(|| Own(raw)) // then_some 이면 빈 것까지 만들어 놓다가 멎는다
    }

    pub fn raw(&self) -> Raw {
        self.0
    }

    pub fn text(s: &str) -> Option<Own> {
        Own::coded(s.as_bytes(), UTF8)
    }

    /// 다른 글자표로 적힌 글. 그 글자표에 없는 글자가 있으면 None.
    pub fn coded(b: &[u8], code: u32) -> Option<Own> {
        // SAFETY: 살아 있는 바이트와 그 길이를 준다. 값은 베껴 간다
        Own::new(unsafe { CFStringCreateWithBytes(std::ptr::null(), b.as_ptr(), b.len() as isize, code, 0) })
    }

    pub fn data(b: &[u8]) -> Option<Own> {
        // SAFETY: 살아 있는 바이트와 그 길이를 준다. 값은 베껴 간다
        Own::new(unsafe { CFDataCreate(std::ptr::null(), b.as_ptr(), b.len() as isize) })
    }

    /// 이름과 값의 묶음. 담긴 것은 묶음이 따로 붙든다.
    pub fn dict(pairs: &[(Raw, Raw)]) -> Option<Own> {
        let (keys, values): (Vec<Raw>, Vec<Raw>) = pairs.iter().copied().unzip();
        let calls = (&raw const kCFTypeDictionaryKeyCallBacks, &raw const kCFTypeDictionaryValueCallBacks);
        // SAFETY: 길이가 같은 두 줄과 그 수를 준다. 모두 살아 있는 CF 값이다
        Own::new(unsafe { CFDictionaryCreate(std::ptr::null(), keys.as_ptr(), values.as_ptr(), keys.len() as isize, calls.0, calls.1) })
    }
}

/// 빌려 온 값이 글이면 그 글.
pub fn text_of(v: Raw) -> Option<String> {
    // SAFETY: 비어 있지 않고 글인 것만 읽는다. 자리는 가장 길 때와 끝의 0 까지 마련한다
    unsafe {
        if v.is_null() || CFGetTypeID(v) != CFStringGetTypeID() {
            return None;
        }
        let room = CFStringGetMaximumSizeForEncoding(CFStringGetLength(v), UTF8) + 1;
        let mut buf = vec![0u8; room.max(1) as usize];
        if CFStringGetCString(v, buf.as_mut_ptr(), buf.len() as isize, UTF8) == 0 {
            return None;
        }
        buf.truncate(buf.iter().position(|b| *b == 0).unwrap_or(buf.len()));
        String::from_utf8(buf).ok()
    }
}

/// 빌려 온 값을 따로 붙들어 둔다.
pub fn kept(v: Raw) -> Option<Own> {
    // SAFETY: 비어 있지 않은 값만 붙들고, 놓는 것은 Own 이 한 번 한다
    (!v.is_null()).then(|| Own::new(unsafe { CFRetain(v) }))?
}

/// 값의 종류.
pub fn kind(v: Raw) -> Option<usize> {
    // SAFETY: 비어 있지 않은 값에만 묻는다
    (!v.is_null()).then(|| unsafe { CFGetTypeID(v) })
}

pub fn same(a: Raw, b: Raw) -> bool {
    // SAFETY: 비어 있지 않은 두 값을 견준다
    !a.is_null() && !b.is_null() && unsafe { CFEqual(a, b) } != 0
}

/// 글이 몇 자인지만. 글이 아니면 0.
pub fn length(v: Raw) -> usize {
    // SAFETY: 비어 있지 않고 글인 것에만 묻는다
    unsafe {
        if kind(v) == Some(CFStringGetTypeID()) {
            CFStringGetLength(v).max(0) as usize
        } else {
            0
        }
    }
}

pub fn url_of(v: Raw) -> Option<String> {
    // SAFETY: 비어 있지 않고 주소인 것에만 묻는다. 받은 글은 그 주소가 붙들고 있다
    unsafe { (kind(v) == Some(CFURLGetTypeID())).then(|| text_of(CFURLGetString(v)))? }
}

pub fn bytes_of(v: Raw) -> Option<Vec<u8>> {
    // SAFETY: 비어 있지 않고 바이트 묶음인 것만, 그 길이만큼 베낀다. 빈 묶음의 주소는 읽지 않는다
    unsafe {
        if v.is_null() || CFGetTypeID(v) != CFDataGetTypeID() {
            return None;
        }
        let n = CFDataGetLength(v).max(0) as usize;
        Some(if n == 0 { vec![] } else { std::slice::from_raw_parts(CFDataGetBytePtr(v), n).to_vec() })
    }
}

pub fn int_of(v: Raw) -> Option<i64> {
    const LONG: isize = 4; // kCFNumberSInt64Type
    let mut n = 0i64;
    // SAFETY: 비어 있지 않고 수인 것만, 종류에 맞는 크기의 자리에 받는다
    let ok = unsafe { !v.is_null() && CFGetTypeID(v) == CFNumberGetTypeID() && CFNumberGetValue(v, LONG, (&raw mut n).cast()) != 0 };
    ok.then_some(n)
}

/// 켜짐으로 적힌 값인가. 자리에 따라 예·아니요로도, 수 1 로도 온다.
pub fn on(v: Raw) -> bool {
    // SAFETY: 늘 있는 값의 주소와 견주기만 한다
    v == unsafe { kCFBooleanTrue } || int_of(v) == Some(1)
}

/// 줄에 든 글 모두. 글이 아닌 것은 뺀다.
pub fn texts_of(list: Raw) -> Vec<String> {
    // SAFETY: 비어 있지 않고 줄인 것만, 그 수 안에서 빌려 읽는다
    unsafe {
        if list.is_null() || CFGetTypeID(list) != CFArrayGetTypeID() {
            return vec![];
        }
        (0..CFArrayGetCount(list)).filter_map(|at| text_of(CFArrayGetValueAtIndex(list, at))).collect()
    }
}

/// 줄에 든 것을 하나씩 빌려 읽는다.
pub fn each<T>(list: Raw, read: impl Fn(Raw) -> Option<T>) -> Vec<T> {
    // SAFETY: 비어 있지 않고 줄인 것만, 그 수 안에서 빌려 읽는다
    unsafe {
        if list.is_null() || CFGetTypeID(list) != CFArrayGetTypeID() {
            return vec![];
        }
        (0..CFArrayGetCount(list)).filter_map(|at| read(CFArrayGetValueAtIndex(list, at))).collect()
    }
}

/// 빌려 온 묶음에서 이름으로 찾은 값. 묶음이 아니거나 없으면 빈 주소.
pub fn peek(dict: Raw, name: &str) -> Raw {
    let key = Own::text(name);
    // SAFETY: 비어 있지 않고 묶음인 것에만, 살아 있는 글로 묻는다
    unsafe {
        match key {
            Some(k) if !dict.is_null() && CFGetTypeID(dict) == CFDictionaryGetTypeID() => CFDictionaryGetValue(dict, k.raw()),
            _ => std::ptr::null(),
        }
    }
}

/// 묶음에서 이름으로 찾은 값. 묶음이 붙들고 있는 것을 빌려 보여 주기만 한다.
pub fn look<T>(dict: &Own, name: &str, read: impl Fn(Raw) -> T) -> T {
    let key = Own::text(name);
    // SAFETY: 살아 있는 묶음과 글을 준다. 없으면 빈 주소가 오고, 읽는 쪽이 그것을 가린다
    read(key.map_or(std::ptr::null(), |k| unsafe { CFDictionaryGetValue(dict.0, k.raw()) }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_not_released() {
        assert!(Own::new(std::ptr::null()).is_none());
        assert!(Own::coded(&[0xff, 0xfe], UTF8).is_none());
    }

    #[test]
    fn words_and_bytes_come_back_as_they_went() {
        assert_eq!(text_of(Own::text("맡긴 일 🌊").unwrap().raw()).as_deref(), Some("맡긴 일 🌊"));
        assert_eq!(text_of(Own::text("").unwrap().raw()).as_deref(), Some(""));
        let data = Own::data(&[0, 1, 255]).unwrap();
        assert_eq!((bytes_of(data.raw()), text_of(data.raw()), int_of(data.raw())), (Some(vec![0, 1, 255]), None, None));
        assert_eq!(bytes_of(Own::data(&[]).unwrap().raw()), Some(vec![]));
    }

    #[test]
    fn a_value_is_found_by_its_name() {
        let (k, v) = (Own::text("이름").unwrap(), Own::text("값").unwrap());
        let d = Own::dict(&[(k.raw(), v.raw())]).unwrap();
        assert_eq!((look(&d, "이름", text_of).as_deref(), look(&d, "없는 이름", text_of)), (Some("값"), None));
        assert_eq!(texts_of(d.raw()), Vec::<String>::new());
    }
}
