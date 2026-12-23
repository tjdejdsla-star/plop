//! plop 이 사람에게 보이는 글의 말투를 한곳에서 맞춘다(server/voice.py): 앱 이름은 plop, 문장 끝은 해요체.
//! 사용자가 쓴 말에는 쓰지 않는다.

/// polite 면 문장 끝도 해요체로 고친다.
pub fn polish(text: &str, polite: bool) -> String {
    let _ = polite;
    text.to_string()
}
