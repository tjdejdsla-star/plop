//! 앱에 이미 들어간 일의 보고. 옛 plop 은 앱에 넣은 기록(kv 의 appfix)을 따로 두고 카드를 그릴 때마다 겹쳐 보였다(server/app_receipts.py).
//! 새 plop 에는 그 기록이 없으니 옮길 때 한 번 겹친다. 그러지 않으면 "앱에는 아직 없어요"가 지난 일의 카드에 다시 나온다.
use super::old::Old;
use crate::prelude::*;
use crate::result::words::{sentences, until};
use fancy_regex::Regex;
use std::sync::LazyLock;

static ASIDE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s*\([^()]*(?:앱 쪽|아직)[^()]*\)").unwrap());
static WAIT: LazyLock<Regex> = LazyLock::new(|| {
    let apps = "(?:앱|아이폰|맥|웹|기기|원본|배포|반영|설치|승인|새 판)";
    let yet = "(?:필요|고쳐야|넣어야|남아|남았|아직|기다|대기|멈춰|기존 판|예전 모습|올리지)";
    Regex::new(&format!("{apps}[^.!?]*{yet}|아직[^.!?]*{apps}|{apps}[^.!?]*끝나야")).unwrap()
});

/// 설치하기 전에 쓴 글에서 "앱에는 아직 없어요" 같은 지난 말만 뺀다.
fn settled(text: &str) -> String {
    let text = ASIDE.replace_all(text, "");
    sentences(&text).iter().map(|s| until(s, &WAIT)).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ")
}

fn over(mut rep: Value, said: &str) -> Value {
    if !rep.is_object() {
        rep = json!({}); // 결과를 틀에 맞춰 적기 앞의 일
    }
    rep["head"] = json!(said);
    if let Some(points) = rep.get_mut("points").and_then(Value::as_array_mut) {
        points.iter_mut().for_each(|p| p["text"] = json!(settled(st(&p["text"]))));
        points.retain(|p| truthy(&p["text"]));
    }
    if let Some(more) = rep.get_mut("more").and_then(Value::as_array_mut) {
        more.iter_mut().for_each(|m| *m = json!(settled(st(m))));
        more.retain(truthy);
    }
    rep.as_object_mut().map(|r| r.shift_remove("missed"));
    rep
}

/// 앱에 들어간 뒤로 다시 하지 않은 일에만 겹친다.
pub fn settle(old: &Old, s: &Store) {
    for (id, rec) in old.get("appfix").as_object().into_iter().flatten() {
        let (said, at) = (st(&rec["summary"]), num(&rec["in_at"]));
        let Some(j) = id.parse().ok().and_then(|id| s.job(id)).filter(|_| rec["state"] == "in" && !said.is_empty()) else { continue };
        let rep = j.json("report");
        if j.s("status") == "done" && j.f("finished") > 0.0 && j.f("finished") <= at {
            s.x("UPDATE jobs SET report=?, summary=? WHERE id=?", (over(rep, said).to_string(), said, j.i("id")));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_from_before_the_install_are_dropped() {
        for (wrote, now) in [
            ("물결 효과를 껐어요(앱 쪽 고침 필요).", "물결 효과를 껐어요."),
            ("긴 말풍선이 더 오래 보이게 고쳤어요. 앱 쪽 고침은 반영 대기 중이에요.", "긴 말풍선이 더 오래 보이게 고쳤어요."),
            ("다시 누르면 풀리게 고쳤는데, 앱 쪽은 고쳐야 해요.", "다시 누르면 풀리게 고쳤어요."),
            ("맥 앱의 여백을 고쳤고, 좁은 화면에서는 아직 왼쪽에 나와요.", "맥 앱의 여백을 고쳤고, 좁은 화면에서는 아직 왼쪽에 나와요."),
            ("앱에는 아직 들어가지 않았어요.", ""),
        ] {
            assert_eq!(settled(wrote), now);
        }
        let rep = json!({"head": "고쳤어요.", "missed": "앱에는 아직 없어요.", "points": [{"name": "어디에", "text": "첫 화면이에요."}, {"name": "앱", "text": "아이폰에는 아직 없어요."}]});
        assert_eq!(over(rep, "들어갔어요."), json!({"head": "들어갔어요.", "points": [{"name": "어디에", "text": "첫 화면이에요."}]}));
        assert_eq!(over(Value::Null, "들어갔어요."), json!({"head": "들어갔어요."}));
    }
}
