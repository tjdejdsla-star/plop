//! 결과 카드에 싣는 것과, 파일을 부르는 사람 말. 무엇을 볼 것으로 칠지는 result/show 가 정한다.
use crate::util::*;
use serde_json::Value;

/// 결과 카드 한 장에 싣는 것 수
const CARD_MAX: usize = 12;

pub fn base_name(path: &str) -> &str {
    path.trim_end_matches(['/', '\\']).rsplit(['/', '\\']).next().unwrap_or(path)
}

/// 파일 이름을 사람 말로: 글, 표, 그림 …
pub fn file_word(name: &str) -> &'static str {
    match ext(name).as_str() {
        "hwp" | "hwpx" => "한글 문서",
        "pdf" => "PDF",
        "md" | "txt" => "글",
        "docx" => "워드 문서",
        "xlsx" | "csv" => "표",
        "pptx" => "발표 자료",
        "html" => "웹 문서",
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" => "그림",
        "mp4" | "mov" => "영상",
        "mp3" | "m4a" | "wav" => "소리",
        "json" => "자료",
        _ => "파일",
    }
}

/// 카드에 실을 결과물. 만든 것은 빠짐없이 싣는다.
pub fn for_card(show: &[Value]) -> Vec<Value> {
    show.iter().filter(|s| s.is_object()).take(CARD_MAX).cloned().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_card_shows_everything_that_was_made() {
        let show = [json!({"kind": "image"}), json!({"kind": "pdf"}), json!({"kind": "pair"})];
        assert_eq!(for_card(&show), show);
        assert_eq!(for_card(&vec![json!({"kind": "image"}); 20]).len(), CARD_MAX);
    }

    #[test]
    fn a_file_is_called_by_its_name_and_kind() {
        assert_eq!((base_name("C:\\일\\보고.md"), file_word("표.csv")), ("보고.md", "표"));
    }
}
