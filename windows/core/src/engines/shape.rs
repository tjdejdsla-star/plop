//! 답을 정해 준 모양(JSON)으로 받기. 모양을 스스로 지키지 못하는 AI 에게는 글로 적어 주고, 온 글에서 JSON 을 찾아낸다.
use serde_json::Value;

/// 지시문 끝에 붙일 말.
pub fn ask_for(schema: &Value) -> String {
    format!("\n\n[답의 모양] 아래 JSON Schema 에 맞는 JSON 하나만 답한다. 앞뒤에 다른 말이나 ``` 를 붙이지 않는다.\n{schema}")
}

/// 글에서 JSON 하나를 꺼낸다. 앞뒤의 말과 ``` 는 버린다. 마지막에 온전히 나온 것이 답이다.
pub fn find(text: &str) -> Option<Value> {
    let whole = text.trim();
    if let Ok(v) = serde_json::from_str::<Value>(whole) {
        return (v.is_object() || v.is_array()).then_some(v);
    }
    let mut best: Option<(usize, Value)> = None;
    let mut from = 0;
    while let Some(i) = whole[from..].find(['{', '[']).map(|i| i + from) {
        let mut items = serde_json::Deserializer::from_str(&whole[i..]).into_iter::<Value>();
        match items.next() {
            Some(Ok(v)) => {
                let n = items.byte_offset();
                // "[단계 1]" 같은 표시보다 큰 것이 답이다
                if best.as_ref().is_none_or(|(size, _)| n >= *size) {
                    best = Some((n, v));
                }
                from = i + n.max(1);
            }
            _ => from = i + 1,
        }
    }
    best.map(|(_, v)| v)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn json_is_found_among_words() {
        assert_eq!(find("```json\n{\"items\": [1, 2]}\n```"), Some(json!({"items": [1, 2]})));
        assert_eq!(find("[1] 이렇게 나눴어요.\n{\"a\": {\"b\": 1}} 끝"), Some(json!({"a": {"b": 1}})));
        assert_eq!(find("{\"a\": 1"), None);
        assert_eq!(find("그냥 글"), None);
    }
}
