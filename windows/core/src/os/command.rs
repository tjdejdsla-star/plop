//! 이름만 쳐서 부르는 명령을 켜고 끈다. 윈도우는 사용자 PATH 에 명령이 든 폴더를 더하고, 그 밖에서는 ~/.local/bin 에 링크를 둔다.
//! 남이 적어 둔 PATH 와 남의 파일은 건드리지 않는다.
use std::io;
use std::path::{Path, PathBuf};

pub struct Look {
    /// 명령이 놓인 자리
    pub path: PathBuf,
    pub on: bool,
    /// 새 터미널이 찾을 수 있나
    pub ready: bool,
    /// 그 자리에 남의 파일이 있나
    pub taken: bool,
}

pub fn look(program: &Path) -> Look {
    imp::look(program)
}

pub fn set(program: &Path, on: bool) -> io::Result<()> {
    imp::set(program, on)
}

/// PATH 의 글에 폴더를 더하거나 뺀다. 이미 그러면 None. 다른 것은 글자 하나 바꾸지 않는다.
#[cfg(any(windows, test))]
fn edited(path: &str, dir: &str, on: bool) -> Option<String> {
    let bare = |s: &str| s.trim().trim_matches('"').trim_end_matches('\\').to_lowercase();
    let mine = |s: &&str| bare(s) == bare(dir);
    match (on, path.split(';').any(|s| mine(&s))) {
        (true, false) if path.is_empty() || path.ends_with(';') => Some(format!("{path}{dir}")),
        (true, false) => Some(format!("{path};{dir}")),
        (false, true) => Some(path.split(';').filter(|s| !mine(s)).collect::<Vec<_>>().join(";")),
        _ => None,
    }
}

#[cfg(windows)]
mod imp {
    use super::super::imp::wide;
    use super::*;
    use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS, LPARAM};
    use windows_sys::Win32::System::Registry::*;
    use windows_sys::Win32::UI::WindowsAndMessaging::{SendMessageTimeoutW, HWND_BROADCAST, SMTO_ABORTIFHUNG, WM_SETTINGCHANGE};

    const NAME: &str = "Path";

    struct Key(HKEY);

    impl Drop for Key {
        fn drop(&mut self) {
            // SAFETY: open 이 연 손잡이를 한 번만 닫는다
            unsafe { RegCloseKey(self.0) };
        }
    }

    fn done(code: u32) -> io::Result<()> {
        if code == ERROR_SUCCESS {
            Ok(())
        } else {
            Err(io::Error::from_raw_os_error(code as i32))
        }
    }

    fn open() -> io::Result<Key> {
        let mut h = std::ptr::null_mut();
        // SAFETY: 이름은 부르는 동안 살아 있고, 손잡이는 Key 가 닫는다
        done(unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, wide("Environment").as_ptr(), 0, KEY_QUERY_VALUE | KEY_SET_VALUE, &mut h) })?;
        Ok(Key(h))
    }

    /// 적힌 그대로의 글과 종류(%USERPROFILE% 같은 것을 풀지 않는다). 읽지 못하면 고치지도 않도록 Err 로 준다.
    fn read(k: &Key) -> io::Result<(String, REG_VALUE_TYPE)> {
        let (name, mut kind, mut size) = (wide(NAME), REG_EXPAND_SZ, 0u32);
        // SAFETY: 크기만 묻는다
        match unsafe { RegQueryValueExW(k.0, name.as_ptr(), std::ptr::null(), &mut kind, std::ptr::null_mut(), &mut size) } {
            ERROR_FILE_NOT_FOUND => return Ok((String::new(), REG_EXPAND_SZ)),
            code => done(code)?,
        }
        let mut buf = vec![0u16; size as usize / 2 + 1];
        size = (buf.len() * 2) as u32;
        // SAFETY: 마련한 자리와 그 크기를 준다
        done(unsafe { RegQueryValueExW(k.0, name.as_ptr(), std::ptr::null(), &mut kind, buf.as_mut_ptr().cast(), &mut size) })?;
        let end = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
        match String::from_utf16(&buf[..end]) {
            Ok(text) if kind == REG_SZ || kind == REG_EXPAND_SZ => Ok((text, kind)),
            _ => Err(io::Error::new(io::ErrorKind::InvalidData, "PATH 를 읽지 못했어요")),
        }
    }

    fn folder(program: &Path) -> String {
        program.parent().unwrap_or(program).to_string_lossy().into_owned()
    }

    pub fn look(program: &Path) -> Look {
        let on = open().and_then(|k| read(&k)).is_ok_and(|(path, _)| edited(&path, &folder(program), true).is_none());
        Look { path: program.into(), on, ready: on, taken: false }
    }

    pub fn set(program: &Path, on: bool) -> io::Result<()> {
        let key = open()?;
        let (path, kind) = read(&key)?;
        let Some(new) = edited(&path, &folder(program), on) else { return Ok(()) };
        let (name, text) = (wide(NAME), wide(&new));
        // SAFETY: 끝의 0 까지 바이트로 센 크기를 준다
        done(unsafe { RegSetValueExW(key.0, name.as_ptr(), 0, kind, text.as_ptr().cast(), (text.len() * 2) as u32) })?;
        let what = wide("Environment");
        let mut answer = 0;
        // 탐색기가 새로 읽어야 거기서 여는 터미널이 바뀐 PATH 를 물려받는다
        // SAFETY: 글은 답을 기다리는 동안 살아 있다
        unsafe { SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, 0, what.as_ptr() as LPARAM, SMTO_ABORTIFHUNG, 1000, &mut answer) };
        Ok(())
    }
}

#[cfg(not(windows))]
mod imp {
    use super::*;

    fn link() -> PathBuf {
        crate::conf::home().join(".local/bin/plop")
    }

    pub fn look(program: &Path) -> Look {
        let path = link();
        let on = path.read_link().is_ok_and(|to| to == program);
        let folder = path.parent().unwrap_or(&path).to_path_buf();
        let ready = std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|p| p == folder));
        let taken = !on && path.symlink_metadata().is_ok();
        Look { path, on, ready, taken }
    }

    pub fn set(program: &Path, on: bool) -> io::Result<()> {
        let now = look(program);
        match (on, now.on) {
            (true, false) => {
                std::fs::create_dir_all(now.path.parent().unwrap_or(&now.path))?;
                std::os::unix::fs::symlink(program, &now.path)
            }
            (false, true) => std::fs::remove_file(&now.path),
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_our_own_folder_is_added_and_taken_away() {
        let own = r"C:\Users\me\AppData\Local\Programs\plop\bin";
        let old = r"%USERPROFILE%\go\bin;C:\Tools\";
        let new = edited(old, own, true).unwrap();
        assert_eq!(new, format!("{old};{own}"));
        assert_eq!(edited(&new, own, true), None, "두 번 더하지 않는다");
        assert_eq!(edited(&new, &own.to_uppercase(), false).unwrap(), old);
        assert_eq!(edited(old, own, false), None);
        assert_eq!(edited("", own, true).unwrap(), own);
        assert_eq!(edited(r"C:\a;", own, true).unwrap(), format!(r"C:\a;{own}"));
        assert_eq!(edited(&format!("\"{own}\\\";C:\\b"), own, false).unwrap(), r"C:\b");
    }
}
