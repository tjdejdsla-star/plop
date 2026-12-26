//! 확장의 파일을 두는 자리. Chrome 은 이 폴더에서 바로 읽으므로, 관리자만 고칠 수 있는 곳에 둔다:
//! 자료 폴더에 두면 셸을 쓰는 일이 확장의 글을 바꿔 문(permissions/chrome)을 통째로 건너뛸 수 있다.
//! 여기에 plop 의 공개 열쇠(home.js)도 함께 두어, 확장이 가짜 plop 의 말을 듣지 않는다.
use super::home;
use crate::link::noise::{b64, random, Raw};
use crate::util::sha256_hex;
use crate::{conf, os};
use std::path::PathBuf;
use x25519_dalek::{PublicKey, StaticSecret};

const FILES: [(&str, &[u8]); 14] = [
    ("manifest.json", include_bytes!("extension/manifest.json")),
    ("worker.js", include_bytes!("extension/worker.js")),
    ("page.js", include_bytes!("extension/page.js")),
    ("noise.js", include_bytes!("extension/noise.js")),
    ("near.js", include_bytes!("extension/near.js")),
    ("words.js", include_bytes!("extension/words.js")),
    ("popup.html", include_bytes!("extension/popup.html")),
    ("popup.js", include_bytes!("extension/popup.js")),
    ("connect.html", include_bytes!("extension/connect.html")),
    ("connect.js", include_bytes!("extension/connect.js")),
    ("icon-16.png", include_bytes!("extension/icon-16.png")),
    ("icon-32.png", include_bytes!("extension/icon-32.png")),
    ("icon-48.png", include_bytes!("extension/icon-48.png")),
    ("icon-128.png", include_bytes!("extension/icon-128.png")),
];
/// plop 의 공개 열쇠를 적는 파일. extension/ 의 것은 비어 있고, 스토어에 올리는 묶음에만 든다
const HOME: &str = "home.js";

/// 관리자만 고칠 수 있는 자리가 있는 컴퓨터인가. 윈도우는 아직 없다.
pub const fn possible() -> bool {
    cfg!(any(target_os = "macos", test, all(unix, feature = "practice")))
}

/// Chrome 이 깔려 있나. 없으면 처음 안내가 이 장을 건너뛴다.
pub fn browser() -> bool {
    let at = |dir: PathBuf| dir.join("Google Chrome.app").is_dir();
    cfg!(any(test, feature = "practice")) || at("/Applications".into()) || at(conf::home().join("Applications"))
}

pub fn place() -> PathBuf {
    if cfg!(any(test, feature = "practice")) {
        return conf::data().join("chrome-plop");
    }
    "/Library/Application Support/plop/chrome-plop".into()
}

/// 이 판의 파일들에서 나온 표. 확장이 이어 올 때 제 것을 대므로, 옛 판이 도는지 안다.
pub fn mark() -> String {
    sha256_hex(FILES.map(|(_, text)| sha256_hex(text)).concat().as_bytes())[..16].into()
}

/// 확장이 읽을 plop 의 공개 열쇠. 포트는 달라질 수 있어 맨 끝에 두고 견주지 않는다.
fn home_js(key: &StaticSecret) -> String {
    format!("export const HOME = '{}';\nexport const MARK = '{}';\nexport const PORT = ", b64(PublicKey::from(key).as_bytes()), mark())
}

/// 이 판의 글이 관리자만 고칠 수 있는 채로 있나. 모르는 파일이 하나라도 더 있어도 아니다.
pub fn whole() -> bool {
    let read = |n: &str| std::fs::read(place().join(n)).unwrap_or_default();
    let names = std::fs::read_dir(place()).map(|d| d.flatten().count()).unwrap_or(0);
    names == FILES.len() + 1
        && os::sealed(&place())
        && FILES.iter().all(|(n, text)| read(n) == *text)
        && home().is_some_and(|key| read(HOME).starts_with(home_js(&key).as_bytes()))
}

/// 파일을 편다. 관리자 암호를 한 번 묻는다. 열쇠는 둘 때마다 새로 만든다: 누가 미리 넣어 둔 것을 쓰지 않게.
pub fn lay(port: u16) -> Result<(), String> {
    if whole() {
        return Ok(());
    }
    let raw: Raw = random();
    let home = home_js(&StaticSecret::from(raw)) + &format!("{port};\n");
    let files: Vec<(&str, &[u8])> = FILES.into_iter().chain([(HOME, home.as_bytes())]).collect();
    os::seal(&place(), &files, "plop 이 Chrome 확장 프로그램을 다른 프로그램이 바꾸지 못하는 곳에 두려고 해요.")?;
    os::secret_fresh(super::HOME, &raw)
}
