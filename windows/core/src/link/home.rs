//! 이 PC 의 연결 열쇠와 이름(server/link.py 의 _load_keys, mac_name).
//! 열쇠는 자격 증명 관리자에만 두고, 자료 폴더의 home.json 에는 그것을 찾는 번호만 적는다.
use super::noise::{self, Raw};
use crate::prelude::*;
use std::path::{Path, PathBuf};
use x25519_dalek::{PublicKey, StaticSecret};

pub struct Home {
    pub key: StaticSecret,
    pub public: Raw,
    /// 중계에 이 방의 주인임을 보이는 열쇠
    pub token: Raw,
    pub room: String,
    /// 자격 증명 관리자에서 찾는 이름. 폰마다의 알림 열쇠도 이 아래에 둔다
    pub secret: String,
    /// 다른 plop 의 자료 폴더를 베껴 온 것. 같은 열쇠로 중계에 붙으면 진짜를 밀어낸다
    pub copy: bool,
}

impl Home {
    /// 적어 둔 열쇠를 꺼낸다. 없으면 새로 만든다(그러면 앞서 짝지은 폰은 다시 짝지어야 한다).
    pub fn open(data: &Path) -> Home {
        let file = data.join("link").join("home.json");
        let card = std::fs::read_to_string(&file).map(|s| parse(&s)).unwrap_or(Value::Null);
        let here = std::fs::canonicalize(data).unwrap_or(data.to_path_buf());
        let was = PathBuf::from(st(&card["home"]));
        if let Some(h) = Home::from_secret(st(&card["id"])) {
            let copy = was != here && std::fs::read_to_string(was.join("link").join("home.json")).is_ok_and(|s| parse(&s)["id"] == card["id"]);
            if was != here && !copy {
                h.remember(&file, &here);
            }
            return Home { copy, ..h };
        }
        let id = token(16);
        let both: [u8; 64] = noise::random();
        if let Err(e) = crate::os::secret_set(&format!("link/{id}"), &both) {
            note!("폰 연결 열쇠를 적어 두지 못했어요: {e}");
        }
        let h = Home::new(&id, &both).expect("64바이트로 만든 열쇠");
        h.remember(&file, &here);
        h
    }

    fn from_secret(id: &str) -> Option<Home> {
        if id.is_empty() {
            return None;
        }
        Home::new(id, &crate::os::secret_get(&format!("link/{id}"))?)
    }

    fn new(id: &str, both: &[u8]) -> Option<Home> {
        let (key, token) = both.split_first_chunk::<32>()?;
        let (key, token) = (StaticSecret::from(*key), Raw::try_from(token).ok()?);
        Some(Home { public: PublicKey::from(&key).to_bytes(), key, token, room: noise::room(&token), secret: format!("link/{id}"), copy: false })
    }

    fn remember(&self, file: &Path, here: &Path) {
        let id = self.secret.trim_start_matches("link/");
        let card = json!({"v": 1, "id": id, "home": here.to_string_lossy()});
        if let Err(e) = write_file(file, card.to_string().as_bytes()) {
            note!("폰 연결 자리를 적지 못했어요: {e}");
        }
    }
}

/// 폰에 보일 이 PC 의 이름.
pub fn pc_name() -> String {
    let set = conf::get()["link"]["name"].as_str().map(String::from);
    let host = || std::env::var("COMPUTERNAME").or_else(|_| std::env::var("HOSTNAME")).ok();
    let file = || std::fs::read_to_string("/etc/hostname").ok();
    let name = [set, host(), file()].into_iter().flatten().map(|s| s.trim().to_string()).find(|s| !s.is_empty());
    head(&name.unwrap_or_else(|| "PC".into()), 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder() -> PathBuf {
        let d = std::env::temp_dir().join(format!("plop-home-{}", token(8)));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn the_same_folder_keeps_the_same_key() {
        let d = folder();
        conf::use_data(&d);
        let (a, b) = (Home::open(&d), Home::open(&d));
        assert_eq!((a.public, a.token, a.room.len()), (b.public, b.token, 26));
        assert!(!b.copy);
        let card = std::fs::read_to_string(d.join("link/home.json")).unwrap();
        assert!(!card.contains(&noise::b64(&a.token)));
    }

    #[test]
    fn a_copied_folder_is_noticed_and_a_moved_one_is_not() {
        let (d, other) = (folder(), folder());
        conf::use_data(&d);
        let a = Home::open(&d);
        std::fs::create_dir_all(other.join("link")).unwrap();
        std::fs::copy(d.join("link/home.json"), other.join("link/home.json")).unwrap();
        assert!(Home::open(&other).copy);
        std::fs::remove_file(d.join("link/home.json")).unwrap();
        let moved = Home::open(&other);
        assert_eq!((moved.copy, moved.public), (false, a.public));
    }
}
