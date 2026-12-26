//! 열쇠고리(로그인 키체인). plop 본체만 꺼낼 수 있게 넣는다: 다른 프로그램이나 `security` 명령이 꺼내려 하면 macOS 가 사람에게 묻는다.
//! 본체는 창을 띄우지 않는다. 물어야만 꺼낼 수 있는 것은 없는 것으로 본다.
#![cfg_attr(any(test, feature = "practice"), allow(dead_code))] // 시험은 mac_fake 를 쓴다
use super::mac_cf::{bytes_of, Own, Raw};
use std::ffi::c_int;
use std::sync::Once;

#[link(name = "Security", kind = "framework")]
extern "C" {
    static kSecClass: Raw;
    static kSecClassGenericPassword: Raw;
    static kSecAttrService: Raw;
    static kSecAttrAccount: Raw;
    static kSecAttrLabel: Raw;
    static kSecValueData: Raw;
    static kSecReturnData: Raw;
    fn SecItemAdd(item: Raw, result: *mut Raw) -> c_int;
    fn SecItemCopyMatching(query: Raw, result: *mut Raw) -> c_int;
    fn SecItemUpdate(query: Raw, change: Raw) -> c_int;
    fn SecItemDelete(query: Raw) -> c_int;
    fn SecCopyErrorMessageString(code: c_int, reserved: Raw) -> Raw;
    fn SecKeychainSetUserInteractionAllowed(on: u8) -> c_int;
}

extern "C" {
    static kCFBooleanTrue: Raw;
}

const MISSING: c_int = -25300; // errSecItemNotFound
const BAD: c_int = -50; // errSecParam

/// 열쇠고리에 보이는 이름. 다른 자료 폴더로 켠 plop 끼리 섞이지 않게 폴더마다 다르다.
fn service() -> String {
    let data = crate::conf::data();
    if data == crate::conf::usual_data() {
        return "plop-core".into();
    }
    format!("plop-core {}", &crate::util::sha256_hex(data.to_string_lossy().as_bytes())[..12])
}

/// 우리 항목을 가리키는 물음. account 가 없으면 우리 것 모두.
struct Item {
    service: Own,
    account: Option<Own>,
}

impl Item {
    fn at(service: &str, name: Option<&str>) -> Option<Item> {
        static QUIET: Once = Once::new();
        // SAFETY: 값만 준다. 이 프로그램에서만 바뀐다
        QUIET.call_once(|| unsafe {
            SecKeychainSetUserInteractionAllowed(0);
        });
        Some(Item {
            service: Own::text(service)?,
            account: match name {
                Some(n) => Some(Own::text(n)?),
                None => None,
            },
        })
    }

    fn with(&self, more: &[(Raw, Raw)]) -> Option<Own> {
        // SAFETY: Security 가 늘 갖고 있는 이름들을 읽는다
        let mut all = unsafe { vec![(kSecClass, kSecClassGenericPassword), (kSecAttrService, self.service.raw())] };
        if let Some(a) = &self.account {
            // SAFETY: 위와 같다
            all.push((unsafe { kSecAttrAccount }, a.raw()));
        }
        all.extend_from_slice(more);
        Own::dict(&all)
    }

    fn delete(&self) -> c_int {
        // SAFETY: 살아 있는 물음을 준다
        self.with(&[]).map_or(MISSING, |q| unsafe { SecItemDelete(q.raw()) })
    }

    fn put(&self, value: &[u8]) -> Result<(), c_int> {
        let data = Own::data(value).ok_or(BAD)?;
        // SAFETY: 살아 있는 물음과 바꿀 값을 준다
        unsafe {
            let (find, change) = (self.with(&[]).ok_or(BAD)?, Own::dict(&[(kSecValueData, data.raw())]).ok_or(BAD)?);
            match SecItemUpdate(find.raw(), change.raw()) {
                0 => return Ok(()),
                MISSING => {}
                // 다른 서명으로 지은 plop 이 넣은 것은 고칠 수 없다. 우리 것이니 지우고 새로 넣는다
                _ => drop(self.delete()),
            }
        }
        self.add(value)
    }

    /// 새로 넣는다. 이미 있으면 안 된다.
    fn add(&self, value: &[u8]) -> Result<(), c_int> {
        let (data, label) = (Own::data(value).ok_or(BAD)?, Own::text("plop").ok_or(BAD)?);
        // SAFETY: 새로 넣을 것을 준다. 결과는 받지 않는다
        unsafe {
            let item = self.with(&[(kSecValueData, data.raw()), (kSecAttrLabel, label.raw())]).ok_or(BAD)?;
            match SecItemAdd(item.raw(), std::ptr::null_mut()) {
                0 => Ok(()),
                code => Err(code),
            }
        }
    }

    fn read(&self) -> Option<Vec<u8>> {
        let mut out: Raw = std::ptr::null();
        // SAFETY: 살아 있는 물음과 받을 자리를 준다. 받은 것은 Own 이 놓는다
        let got = unsafe {
            let q = self.with(&[(kSecReturnData, kCFBooleanTrue)])?;
            let code = SecItemCopyMatching(q.raw(), &mut out);
            Own::new(out).filter(|_| code == 0)
        }?;
        bytes_of(got.raw())
    }
}

fn why(code: c_int) -> String {
    // SAFETY: 번호를 주고 글을 받는다. 받은 것은 Own 이 놓는다
    let text = Own::new(unsafe { SecCopyErrorMessageString(code, std::ptr::null()) }).and_then(|t| super::mac_cf::text_of(t.raw()));
    text.unwrap_or_else(|| format!("열쇠고리 오류 {code}"))
}

pub fn set(name: &str, value: &[u8]) -> Result<(), String> {
    Item::at(&service(), Some(name)).ok_or("이름을 적을 수 없어요")?.put(value).map_err(why)
}

/// 있던 것을 지우고 새로 넣는다. 고쳐 쓰면 다른 프로그램이 누구나 읽게 미리 넣어 둔 항목의 접근 설정이 남는다.
pub fn fresh(name: &str, value: &[u8]) -> Result<(), String> {
    let item = Item::at(&service(), Some(name)).ok_or("이름을 적을 수 없어요")?;
    while item.delete() == 0 {}
    item.add(value).map_err(why)
}

pub fn get(name: &str) -> Option<Vec<u8>> {
    Item::at(&service(), Some(name))?.read()
}

pub fn del(name: &str) -> bool {
    Item::at(&service(), Some(name)).is_some_and(|i| i.delete() == 0)
}

/// 한 번에 하나만 지우기도 해서 없다고 할 때까지 되풀이한다.
pub fn clear() {
    const MOST: usize = 500;
    if let Some(ours) = Item::at(&service(), None) {
        for _ in 0..MOST {
            if ours.delete() != 0 {
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 진짜 로그인 키체인에 버릴 항목 하나를 넣었다 지운다. 사람이 골라 돌린다:
    /// cargo test -p plop-core --lib a_throwaway_key -- --ignored
    #[test]
    #[ignore = "진짜 열쇠고리를 쓴다"]
    fn a_throwaway_key_comes_and_goes() {
        let place = format!("plop-core-test-throwaway-{}", crate::util::token(8));
        let (one, two) = (Item::at(&place, Some("a/b")).unwrap(), Item::at(&place, Some("c")).unwrap());
        assert_eq!(one.read(), None);
        assert_eq!(one.put(b"first"), Ok(()));
        assert_eq!(one.read().as_deref(), Some(&b"first"[..]));
        assert_eq!(one.put(&[0, 255, 7]), Ok(()), "있던 것은 고쳐 적는다");
        assert_eq!(one.read(), Some(vec![0, 255, 7]));
        assert!(one.add(b"again").is_err(), "있는 것 위에는 새로 넣지 못한다");
        assert_eq!(two.put(b"other"), Ok(()));
        assert_eq!((one.delete(), one.read(), two.read().is_some()), (0, None, true));
        let all = Item::at(&place, None).unwrap();
        while all.delete() == 0 {}
        assert_eq!(two.read(), None);
    }

    #[test]
    fn an_error_is_told_in_words() {
        assert!(!why(MISSING).is_empty() && !why(1).is_empty());
    }
}
