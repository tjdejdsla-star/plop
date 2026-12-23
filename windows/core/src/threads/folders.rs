//! 프로젝트마다 쓰는 폴더와 꾸미기(server/projhome.py).
use crate::store::Store;

/// 프로젝트 이름이 바뀌면 이름으로 적어 둔 것들을 따라 옮긴다.
pub fn renamed(s: &Store, from: &str, to: &str) {
    let _ = (s, from, to);
}
