//! Mac 판과 한 벌인 화면에서 윈도우에 없는 것을 뺀다. 바꿀 자리가 사라지면 짓기를 멈춰 알린다.

fn swap(s: String, from: &str, to: &str) -> String {
    assert!(s.contains(from), "화면에서 고칠 자리를 찾지 못했어요: {from}");
    s.replace(from, to)
}

/// 첫 화면: 설정의 "Mac 권한" 묶음을 뺀다. 윈도우에는 앱마다 켜 줘야 하는 화면·파일 권한이 없다.
pub fn page(s: String) -> String {
    swap(s, "(macHere()?macpRows():'')", "''")
}

/// 처음 안내: 같은 까닭으로 권한 장을 뺀다.
pub fn welcome(name: &str, s: String) -> String {
    match name {
        "welcome.js" => swap(s, "MARK=['ai','mac','level','phone']", "MARK=['ai','level','phone']"),
        _ => s,
    }
}
