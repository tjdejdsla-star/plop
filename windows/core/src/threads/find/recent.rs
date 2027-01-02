//! "최근 스크린샷 5장 참고해서 …": 맡기는 말이 가리킨 그림을 찾아 그 일에 붙인다(server/find.py wanted·shots, server/worker.py _ref_att).
use super::{day_text, files, query};
use crate::prelude::*;
use regex::Regex;
use std::sync::LazyLock;

/// 한 번에 붙이는 그림의 수
const MOST: usize = 10;
const USUAL: usize = 5;

macro_rules! rx {
    ($($name:ident = $pat:expr;)*) => { $(static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new($pat).unwrap());)* };
}

rx! {
    SHOT = r"스크린\s*샷|캡처|캡쳐|화면\s*찍";
    LATELY = r"최근|방금|아까|오늘|어제|마지막|요즘|찍은|찍어\s*[둔놓]|캡[처쳐]한|캡처해\s*[둔놓]|참고|\d\s*(장|개)|[한두세네]\s*장";
    PHOTO = r"(최근|방금|아까|오늘|어제).{0,8}(찍은|받은)?\s*(사진|이미지)|찍은\s*(사진|이미지)";
    ALL = r"(스크린\s*샷|캡[처쳐]|사진)\s*(들|중|가운데)|캡처한\s*(거|것)|전부|모두|다\s";
    COUNT = r"(\d+)\s*(?:장|개)|([한두세네])\s*장";
}

/// 말이 가리킨 그림.
#[derive(Debug, PartialEq)]
struct Wanted {
    n: usize,
    /// shot 은 화면 찍은 것, image 는 사진
    kind: &'static str,
    since: Option<f64>,
    until: Option<f64>,
}

fn wanted(text: &str) -> Option<Wanted> {
    let t = one_line(text);
    let shot = SHOT.is_match(&t);
    if !(shot && LATELY.is_match(&t) || PHOTO.is_match(&t)) {
        return None;
    }
    let said = COUNT.captures(&t).and_then(|c| match c.get(2) {
        Some(w) => "한두세네".chars().position(|x| w.as_str().starts_with(x)).map(|i| i + 1),
        None => c[1].parse().ok(),
    });
    let n = said.unwrap_or(if ALL.is_match(&t) { MOST } else { USUAL });
    let when = query::read(&t);
    Some(Wanted { n: n.clamp(1, MOST), kind: if shot { "shot" } else { "image" }, since: when.since, until: when.until })
}

/// 가리킨 그림이 있으면 (글 끝에 붙일 첨부 덩어리, 일에 남길 한 줄).
pub fn attach(text: &str) -> Option<(String, String)> {
    let w = wanted(text)?;
    let name = if w.kind == "shot" { "스크린샷" } else { "사진" };
    let (found, places) = files::recent(query::Ask { kind: Some(w.kind), since: w.since, until: w.until, ..Default::default() }, w.n);
    let Some((_, newest)) = found.first() else {
        let told = format!(
            "{}(사용자가 말한 최근 {name}을 plop 이 이 컴퓨터에서 찾아봤지만 없었다. 그 그림 없이 할 수 있는 데까지 하고, 결과의 '못 한 것'에 그림을 받지 못했다고 적는다.)",
            crate::talk::ATT_MARK
        );
        return Some((told, format!("말씀하신 최근 {name}을 찾지 못했어요. {places}")));
    };
    let note = format!("최근 {name} {}장을 찾아 첨부했어요 (가장 최근: {}).", found.len(), day_text(*newest));
    let pictures: Vec<_> = found.into_iter().map(|(p, at)| (p, format!("{}에 찍음", day_text(at)))).collect();
    Some((crate::talk::bring_in(&pictures)?, note))
}

/// POST /wanted {text}: 이 글이 최근에 찍은 것을 가리키나. 아이폰은 보내기 전에 물어, 폰에서 찾아 함께 붙인다.
pub fn asked(_: &A, rq: &Rq) -> Res {
    let out = match wanted(st(&rq.json()?["text"])) {
        Some(w) => json!({"ok": true, "n": w.n, "kind": w.kind, "since": w.since.map(|t| t as i64)}),
        None => json!({"ok": true, "n": 0}),
    };
    Ok(out.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(t: &str) -> Option<(usize, &'static str)> {
        wanted(t).map(|w| (w.n, w.kind))
    }

    #[test]
    fn words_that_point_at_new_pictures_are_understood() {
        assert_eq!(read("최근 스크린샷 3장 참고해서 고쳐 줘"), Some((3, "shot")));
        assert_eq!(read("방금 캡처한 거 보고 정리해 줘"), Some((MOST, "shot")));
        assert_eq!(read("어제 찍은 사진 두 장으로 카드 만들어 줘"), Some((2, "image")));
        assert_eq!(read("아까 찍은 사진으로 카드 만들어 줘"), Some((USUAL, "image")));
        assert_eq!(read("스크린샷 200장 참고"), Some((MOST, "shot")));
        assert!(wanted("오늘 찍은 사진으로").unwrap().since.is_some());
    }

    #[test]
    fn pictures_the_person_took_are_put_on_the_job() {
        crate::temp::data("recent");
        let work = conf::work_dir();
        for p in [work.join("화면/스크린샷 1.png"), work.join("화면/스크린샷 2.png"), work.join("화면/가을.png"), conf::workshop_dir().join("스크린샷 3.png")]
        {
            write_file(&p, b"x").unwrap();
        }
        let (said, note) = attach("방금 찍은 스크린샷 참고해서 고쳐 줘").unwrap();
        assert!(note.starts_with("최근 스크린샷 2장을 찾아 첨부했어요"), "{note}");
        assert_eq!(crate::store::talk_pics(&said).len(), 2, "AI 가 만든 것과 화면이 아닌 것은 뺀다: {said}");
        let (said, note) = attach("어제 캡처한 거 보고 고쳐 줘").unwrap();
        assert!(note.contains("찾지 못했어요") && said.contains("못 한 것"));
        assert!(attach("표를 고쳐 줘").is_none());
    }

    #[test]
    fn other_words_about_pictures_are_left_alone() {
        for t in ["스크린샷 찍는 법 알려 줘", "앱 아이콘 이미지를 만들어 줘", "사진 정리 앱 이름 지어 줘", "표를 고쳐 줘"]
        {
            assert_eq!(read(t), None, "{t}");
        }
    }
}
