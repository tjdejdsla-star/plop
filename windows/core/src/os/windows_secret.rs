//! 열쇠 보관: 윈도우 자격 증명 관리자. 제어판의 "자격 증명 관리자 > Windows 자격 증명"에 plop/… 로 보인다.
//!
//! 한 칸에 2560 바이트까지만 들어가므로 긴 것은 나눠 담는다. 첫 칸(plop/이름)의 사용자 이름에 "plop <칸 수> <묶음>"을 적고,
//! 나머지는 plop/이름#<묶음>.1, .2 … 에 둔다. 새로 적을 때마다 묶음이 달라 쓰다가 꺼져도 앞의 것이 그대로 읽힌다.
use super::imp::wide;
use crate::util::token;
use windows_sys::Win32::Security::Credentials::*;

const MOST: usize = CRED_MAX_CREDENTIAL_BLOB_SIZE as usize;

struct Head {
    first: Vec<u8>,
    parts: usize,
    group: String,
}

/// 앞에 붙는 말. 시험은 나란히 도는 다른 시험과 섞이지 않게 자료 폴더마다 따로 둔다.
fn top() -> String {
    #[cfg(test)]
    return format!("plop/시험/{}/", &crate::util::sha256_hex(crate::conf::data().to_string_lossy().as_bytes())[..12]);
    #[cfg(not(test))]
    "plop/".into()
}

fn place(name: &str) -> String {
    format!("{}{name}", top())
}

fn part(name: &str, group: &str, i: usize) -> String {
    format!("{}{name}#{group}.{i}", top())
}

fn put(target: &str, user: &str, value: &[u8]) -> Result<(), String> {
    let (mut to, mut user, mut blob) = (wide(target), wide(user), value.to_vec());
    let c = CREDENTIALW {
        Type: CRED_TYPE_GENERIC,
        TargetName: to.as_mut_ptr(),
        CredentialBlobSize: blob.len() as u32,
        CredentialBlob: blob.as_mut_ptr(),
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        UserName: user.as_mut_ptr(),
        // SAFETY: 나머지 칸은 0(없음)이 맞는 값이다
        ..unsafe { std::mem::zeroed() }
    };
    // SAFETY: 가리키는 것들이 부르는 동안 살아 있다
    if unsafe { CredWriteW(&c, 0) } == 0 {
        return Err(format!("자격 증명 관리자에 넣지 못했어요: {}", std::io::Error::last_os_error()));
    }
    Ok(())
}

/// (담긴 것, 사용자 이름)
fn take(target: &str) -> Option<(Vec<u8>, String)> {
    let mut p: *mut CREDENTIALW = std::ptr::null_mut();
    // SAFETY: 받은 자리를 옮겨 적은 뒤 돌려준다. 빈 것은 자리가 없을 수 있다
    unsafe {
        if CredReadW(wide(target).as_ptr(), CRED_TYPE_GENERIC, 0, &mut p) == 0 {
            return None;
        }
        let c = &*p;
        let blob = if c.CredentialBlob.is_null() { vec![] } else { std::slice::from_raw_parts(c.CredentialBlob, c.CredentialBlobSize as usize).to_vec() };
        let user = if c.UserName.is_null() {
            String::new()
        } else {
            let n = (0..).take_while(|i| *c.UserName.add(*i) != 0).count();
            String::from_utf16_lossy(std::slice::from_raw_parts(c.UserName, n))
        };
        CredFree(p.cast());
        Some((blob, user))
    }
}

fn erase(target: &str) -> bool {
    // SAFETY: 이름만 준다
    unsafe { CredDeleteW(wide(target).as_ptr(), CRED_TYPE_GENERIC, 0) != 0 }
}

fn head(name: &str) -> Option<Head> {
    let (first, user) = take(&place(name))?;
    let mut w = user.split(' ').skip(1);
    let parts = w.next().and_then(|n| n.parse().ok()).unwrap_or(1);
    Some(Head { first, parts, group: w.next().unwrap_or("").into() })
}

fn erase_parts(name: &str, h: &Head) {
    for i in 1..h.parts {
        erase(&part(name, &h.group, i));
    }
}

pub fn set(name: &str, value: &[u8]) -> Result<(), String> {
    let was = head(name);
    let (first, rest) = value.split_at(value.len().min(MOST));
    let new = Head { first: vec![], parts: 1 + rest.len().div_ceil(MOST), group: token(8) };
    let done = rest
        .chunks(MOST)
        .enumerate()
        .try_for_each(|(i, c)| put(&part(name, &new.group, i + 1), "plop", c))
        .and_then(|_| put(&place(name), &format!("plop {} {}", new.parts, new.group), first));
    match &done {
        Ok(()) => was.iter().for_each(|h| erase_parts(name, h)),
        Err(_) => erase_parts(name, &new),
    }
    done
}

pub fn get(name: &str) -> Option<Vec<u8>> {
    let h = head(name)?;
    let mut all = h.first;
    for i in 1..h.parts {
        all.extend(take(&part(name, &h.group, i))?.0);
    }
    Some(all)
}

pub fn del(name: &str) -> bool {
    if let Some(h) = head(name) {
        erase_parts(name, &h);
    }
    erase(&place(name))
}

/// plop 이 둔 것을 모두 지운다.
pub fn clear() {
    let mut list: *mut *mut CREDENTIALW = std::ptr::null_mut();
    let mut n = 0u32;
    // SAFETY: 받은 목록에서 이름만 읽어 지우고 목록을 돌려준다
    unsafe {
        if CredEnumerateW(wide(&(top() + "*")).as_ptr(), 0, &mut n, &mut list) == 0 {
            return;
        }
        for c in std::slice::from_raw_parts(list, n as usize) {
            CredDeleteW((**c).TargetName, (**c).Type, 0);
        }
        CredFree(list.cast());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_secrets_come_back_whole() {
        let _ = crate::temp::data("secret-parts");
        let name = token(6);
        for size in [0usize, 1, MOST, MOST + 1, MOST * 3 + 7, 10] {
            let v: Vec<u8> = (0..size).map(|i| (i % 251) as u8).collect();
            set(&name, &v).unwrap();
            assert_eq!(get(&name), Some(v), "{size}");
        }
        assert!(del(&name));
        assert_eq!(get(&name), None);
        assert!(!del(&name));
    }

    #[test]
    fn shorter_ones_leave_nothing_behind() {
        let _ = crate::temp::data("secret-parts");
        let name = token(6);
        set(&name, &vec![7; MOST * 2]).unwrap();
        let h = head(&name).unwrap();
        set(&name, b"short").unwrap();
        assert!(take(&part(&name, &h.group, 1)).is_none());
        del(&name);
    }
}
