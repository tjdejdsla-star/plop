//! 카드의 모양 고르기. 몇 안 되면 큰 사진, 많거나 까닭이 길면 목록, 사진 말고 볼 것이 없으면 넘겨 보기.
use crate::util::st;
use serde_json::Value;

/// 이보다 길면(글자) 사진 옆에 두고 읽을 글이다
const LONG: usize = 45;
/// 이보다 짧으면 볼 것은 사진뿐이다
const SHORT: usize = 5;
/// 큰 사진으로 보이는 카드
const FEW: usize = 4;
/// 너비 나누기 높이가 이만큼이면 포스터나 책 표지처럼 선 그림
const TALL: f64 = 0.8;

/// waiting: 아직 사진을 찾기 전이라 모두 있을 것으로 친다. asked: 사용자가 바란 모양.
pub(super) fn choose(kind: &str, asked: &str, items: &[Value], waiting: bool) -> &'static str {
    let n = items.len();
    let pics = items.iter().filter(|x| waiting || !x["photo"].is_null()).count();
    if kind == "plan" {
        return "plan";
    }
    if pics == 0 || pics * 2 < n {
        return "list"; // 사진이 거의 없으면 글이 주인이다
    }
    if let Some(want) = ["big", "list", "flip"].into_iter().find(|l| *l == asked) {
        return want;
    }
    let said: usize = items.iter().map(|x| st(&x["say"]).chars().count()).sum();
    let tall = items.iter().filter(|x| !x["photo"].is_null() && x["ratio"].as_f64().is_some_and(|r| r <= TALL)).count();
    match () {
        _ if n == 1 => "big",
        _ if said < SHORT * n => "flip",
        _ if n > FEW || (said > LONG * n && n > 2) => "list",
        _ if kind == "thing" && tall * 2 > pics => "poster",
        _ => "big",
    }
}
