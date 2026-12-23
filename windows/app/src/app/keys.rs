//! 레지스트리(HKEY_CURRENT_USER)의 값 하나를 읽고 쓰고 지운다.
use windows::core::HSTRING;
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::*;

/// 크기만큼 바이트로 읽는다. 없거나 종류가 다르면 None.
fn read(key: &str, name: &str, kind: REG_ROUTINE_FLAGS) -> Option<Vec<u8>> {
    let (key, name) = (HSTRING::from(key), HSTRING::from(name));
    let mut size = 0u32;
    // SAFETY: 먼저 크기를 묻고, 그만큼 마련한 자리에 받는다
    unsafe {
        if RegGetValueW(HKEY_CURRENT_USER, &key, &name, kind, None, None, Some(&mut size)) != ERROR_SUCCESS {
            return None;
        }
        let mut buf = vec![0u8; size as usize];
        let got = RegGetValueW(HKEY_CURRENT_USER, &key, &name, kind, None, Some(buf.as_mut_ptr().cast()), Some(&mut size));
        buf.truncate(size as usize);
        (got == ERROR_SUCCESS).then_some(buf)
    }
}

pub fn number(key: &str, name: &str) -> Option<u32> {
    read(key, name, RRF_RT_REG_DWORD)?.try_into().ok().map(u32::from_le_bytes)
}

pub fn text(key: &str, name: &str) -> Option<String> {
    let raw = read(key, name, RRF_RT_REG_SZ)?;
    let wide: Vec<u16> = raw.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    Some(String::from_utf16_lossy(&wide).trim_end_matches('\0').to_string())
}

pub fn bytes(key: &str, name: &str) -> Option<Vec<u8>> {
    read(key, name, RRF_RT_REG_BINARY)
}

/// 글 하나를 적는다. 열쇠가 없으면 만든다. name 이 "" 이면 그 열쇠의 기본값.
pub fn set_text(key: &str, name: &str, value: &str) -> bool {
    let wide: Vec<u16> = value.encode_utf16().chain(Some(0)).collect();
    // SAFETY: 끝에 0 이 붙은 글과 그 바이트 수를 준다
    unsafe {
        RegSetKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(key), &HSTRING::from(name), REG_SZ.0, Some(wide.as_ptr().cast()), wide.len() as u32 * 2)
            == ERROR_SUCCESS
    }
}

pub fn drop_value(key: &str, name: &str) {
    // SAFETY: 이름만 준다
    let _ = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(key), &HSTRING::from(name)) };
}
