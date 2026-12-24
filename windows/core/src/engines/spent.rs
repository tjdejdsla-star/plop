//! 이어 한 대화에서는 처음부터 쓴 합을 알려 주는 AI 가 있다(Claude 는 돈, Gemini 는 토큰). 이번 차례에 쓴 것만 남긴다.
use super::Outcome;
use crate::app::A;
use crate::util::*;
use serde_json::{json, Map, Value};

/// 대화마다 앞 차례까지의 합을 적어 두는 자리.
const KEY: &str = "spent_before";
/// 적어 두는 대화의 수.
const KEEP: usize = 300;

/// sums: 합으로 오는 칸.
pub fn only_this_time(app: &A, sums: &[&str], mut out: Outcome) -> Outcome {
    let Some(id) = out.session.clone().filter(|_| sums.iter().any(|k| num(&out.usage[*k]) > 0.0)) else { return out };
    let _one = app.store.lock();
    let mut book = app.store.get(KEY).as_object().cloned().unwrap_or_default();
    let before = book.shift_remove(&id).unwrap_or_default();
    let mut total = Map::new();
    for k in sums {
        let now = std::mem::take(&mut out.usage[*k]);
        // 줄었으면 새로 세기 시작한 것이다
        let was = if num(&before[*k]) <= num(&now) { &before[*k] } else { &Value::Null };
        out.usage[*k] = if now.is_f64() { json!(num(&now) - num(was)) } else { json!(int(&now) - int(was)) };
        total.insert(k.to_string(), now);
    }
    book.insert(id, Value::Object(total));
    let over = book.len().saturating_sub(KEEP);
    app.store.set(KEY, Value::Object(book.into_iter().skip(over).collect()));
    out
}

#[cfg(test)]
mod tests {
    use super::super::tests::own_app;
    use super::*;

    fn turn(app: &A, session: &str, input: i64, cost: f64) -> (i64, f64) {
        let out = Outcome { session: Some(session.into()), usage: json!({"input_tokens": input, "cost": cost}), ..Default::default() };
        let u = only_this_time(app, &["input_tokens", "cost"], out).usage;
        (int(&u["input_tokens"]), num(&u["cost"]))
    }

    #[test]
    fn a_running_total_is_cut_to_this_turn() {
        let app = own_app();
        assert_eq!(turn(&app, "a", 100, 0.5), (100, 0.5));
        assert_eq!(turn(&app, "a", 130, 0.75), (30, 0.25));
        assert_eq!(turn(&app, "b", 40, 0.25), (40, 0.25));
        assert_eq!(turn(&app, "a", 20, 0.25), (20, 0.25)); // 새로 세기 시작했다
    }
}
