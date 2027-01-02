//! 마지막 카드의 답(POST /ask/N). 맡긴 일은 이 주소를 부르지 못한다.
//!   {"allow": true, "seen": true, "skip": ["a1", …]}   적용하기. skip 은 뺀 것. seen 은 적힌 것을 다 보여 준 카드만 보낸다
//!   {"allow": true, "seen": true, "only": true}        원본에만 넣기
//!   {"text": "…"}                                      고칠 곳 말하기. 적어 둔 것은 거두고 이어서 고친다
//!   {"allow": false}                                   버리기
use super::apply::{apply, discard, refuse, Press};
use crate::prelude::*;
use crate::work;

const SKIPS: usize = 200;
const WORDS: usize = 20000;

/// 답대로 하지 못한 까닭.
#[derive(Debug)]
pub(super) enum No {
    /// 이미 답했거나 없어진 카드
    Closed(String),
    /// 카드는 그대로 두고 까닭만 보인다
    Stay(String),
}

fn press(d: &Value) -> Result<Press, Bad> {
    let skip = match &d["skip"] {
        Value::Null => vec![],
        Value::Array(l) if l.len() <= SKIPS => l.iter().map(|v| st(v).to_string()).collect(),
        _ => return bad(400, "skip 은 뺄 것의 목록이에요."),
    };
    Ok(Press { skip, old: d.get("skip").is_none(), only: d["only"] == true })
}

fn said(out: Result<String, No>) -> Res {
    match out {
        Ok(say) => Ok(json!({"ok": true, "say": say}).into()),
        Err(No::Closed(why)) => bad(409, why),
        Err(No::Stay(why)) => Ok(json!({"ok": false, "say": why}).into()),
    }
}

/// 적힌 것이 다 보이는 카드에서만 온다(need_of).
fn unseen(d: &Value) -> Option<No> {
    (d["seen"] != true).then(|| No::Stay("카드를 열어 내용을 확인한 뒤 눌러 주세요.".into()))
}

/// 몇 초 뒤에 할 허락인데 지금 보아도 할 수 없으면 그 까닭.
pub fn refusal(app: &A, a: &Row, d: &Value) -> Option<Res> {
    let why = match press(d) {
        Ok(p) => unseen(d).or_else(|| refuse(app, a, p))?,
        Err(e) => return Some(Err(e)),
    };
    Some(said(Err(why)))
}

pub fn answer_card(app: &A, a: &Row, d: &Value) -> Res {
    let press = press(d)?;
    let words = d["text"].as_str().map(str::trim);
    let out = match (words, d["allow"].as_bool()) {
        (Some(w), _) if !w.is_empty() => fix(app, a, w),
        (Some(_), None) => Err(No::Stay("고칠 곳을 적어 주세요.".into())), // 옛 화면이 '고칠 곳 말하기' 를 그냥 단추로 눌렀다
        (_, None) => return bad(400, "allow 나 text 가 필요해요."),
        (_, Some(true)) => unseen(d).map_or_else(|| apply(app, a, press), Err),
        (_, Some(false)) => discard(app, a),
    };
    said(out)
}

fn fix(app: &A, a: &Row, words: &str) -> Result<String, No> {
    let now = app.store.ask(a.i("id")).filter(|a| a.s("status") == "pending");
    let j = now.and_then(|a| app.store.job(a.i("job_id"))).filter(|j| j.s("status") == "done");
    let Some(j) = j else { return Err(No::Closed("이미 답한 확인이에요.".into())) };
    if work::carry_on(app, &j, &head(words, WORDS), "고칠 곳") {
        Ok("이어서 고치고 있어요".into())
    } else {
        Err(No::Stay("이 일을 지금 하고 있어요. 끝난 뒤에 다시 말해 주세요.".into()))
    }
}
