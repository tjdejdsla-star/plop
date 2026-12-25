//! 결과 카드에 싣는 것: 볼 것 가운데 몇을 고르고, 파일을 사람 말로 부른다. 무엇을 볼 것으로 칠지는 result/show 가 정한다.
use crate::util::*;
use serde_json::Value;

/// 결과 카드 한 장에 싣는 것 수
const CARD_MAX: usize = 6;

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

/// 카드 한 장에 실을 만큼만: 파일이 있으면 모두, 그림·소리가 여럿이면 넷까지, 아니면 하나.
pub fn for_card(show: &[Value]) -> Vec<Value> {
    let is = |s: &Value, kinds: &[&str]| kinds.contains(&st(&s["kind"]));
    let pick = |kinds: &[&str], n: usize| show.iter().filter(|s| is(s, kinds)).take(n).cloned().collect::<Vec<_>>();
    if show.iter().any(|s| is(s, &["file", "pdf"])) {
        return pick(&["file", "pdf", "image", "video", "audio", "page", "doc"], CARD_MAX);
    }
    match pick(&["audio", "video", "image"], 4) {
        media if media.len() > 1 => media,
        _ => show.iter().take(1).cloned().collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_card_shows_files_first() {
        let show = [json!({"kind": "doc"}), json!({"kind": "pdf"}), json!({"kind": "pair"})];
        assert_eq!(for_card(&show).len(), 2);
        let pics = [json!({"kind": "image"}), json!({"kind": "image"}), json!({"kind": "page"})];
        assert_eq!(for_card(&pics).len(), 2);
        assert_eq!(for_card(&[json!({"kind": "page"}), json!({"kind": "image"})]), [json!({"kind": "page"})]);
    }

    #[test]
    fn a_file_is_called_by_its_name_and_kind() {
        assert_eq!((base_name("C:\\일\\보고.md"), file_word("표.csv")), ("보고.md", "표"));
    }
}
