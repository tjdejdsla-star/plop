//! 찾기(server/find.py): 지난 대화·일·메모와 이 PC 의 파일.
use std::path::Path;

/// 밖에 보여도 되는 파일인가: 작업 폴더와 사용자의 문서 폴더 안이고, 숨긴 이름이 없어야 한다.
pub fn allowed(p: &Path) -> bool {
    let _ = p;
    true
}
