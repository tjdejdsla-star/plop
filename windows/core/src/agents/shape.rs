//! 맡긴 쪽이 바라는 답의 꼴(JSON Schema): 일 글에 적어 주고, 결과 글에서 그 꼴의 답을 꺼낸다(server/plopcall.py).
use crate::prelude::*;
use crate::threads::text::rx;

const MOST: usize = 6000;
const TYPES: [&str; 6] = ["object", "array", "string", "number", "integer", "boolean"];
const MARK: &str = "답 꼴:";
rx!(BLOCK, r"(?s)```json\s*\n(.*?)\n?```");

/// 받은 꼴을 확인한다. 보내지 않았으면 Null.
pub fn clean(v: &Value) -> Result<Value, Bad> {
    if v.is_null() {
        return Ok(Value::Null);
    }
    if !v.is_object() || !TYPES.contains(&st(&v["type"])) {
        return bad(400, "schema 는 type 이 있는 JSON Schema 객체여야 해요.");
    }
    if v.to_string().chars().count() > MOST {
        return bad(400, format!("schema 가 너무 길어요({MOST}자까지)."));
    }
    Ok(v.clone())
}

fn key(entry: i64) -> String {
    format!("answer_shape:entry:{entry}")
}

/// 이 글로 생기는 일들에 답의 꼴을 단다. 나중에 나뉘는 일까지 같은 글에 묶인다.
pub fn keep(s: &Store, entry: i64, shape: &Value) {
    if shape.is_object() {
        s.set(&key(entry), shape.clone());
    }
}

/// 일 글에 덧붙일 말. 바라는 꼴이 없으면 빈 글.
pub fn note(s: &Store, j: &Row) -> String {
    let shape = j.oi("entry_id").map(|e| s.get(&key(e))).unwrap_or_default();
    if !shape.is_object() {
        return String::new();
    }
    format!("\n\n[답 꼴] 이 일을 맡긴 쪽이 결과를 아래 JSON Schema 꼴로 받기를 바란다. 마지막 답의 맨 끝에 '{MARK}' 줄을 쓰고, 그 다음에 ```json 블록 하나로 적는다.\n{shape}")
}

/// 결과 글에서 '답 꼴:' 뒤의(없으면 글에서 마지막) JSON 을 꺼낸다.
pub fn answer(text: &str) -> Value {
    let from = text.rfind(MARK).unwrap_or(0);
    let blocks: Vec<&str> = BLOCK.captures_iter(&text[from..]).filter_map(|c| c.get(1)).map(|m| m.as_str()).collect();
    blocks.into_iter().rev().find_map(|b| serde_json::from_str(b).ok()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_answer_is_the_block_after_the_mark() {
        let text = "요약: 했어요\n```json\n{\"n\": 1}\n```\n\n답 꼴:\n```json\n{\"n\": 2}\n```\n파일: 없음";
        assert_eq!(answer(text), json!({"n": 2}));
        assert_eq!(answer("보기\n```json\n{\"n\": 1}\n```\n```json\n부서짐\n```"), json!({"n": 1}));
        assert_eq!(answer("그냥 글"), Value::Null);
    }

    #[test]
    fn a_shape_must_be_a_small_schema() {
        assert_eq!(clean(&Value::Null).unwrap(), Value::Null);
        assert!(clean(&json!({"type": "object"})).is_ok());
        for wrong in [json!("글"), json!({}), json!({"type": "date"}), json!({"type": "object", "description": "가".repeat(MOST)})] {
            assert_eq!(clean(&wrong).unwrap_err().code, 400);
        }
    }
}
