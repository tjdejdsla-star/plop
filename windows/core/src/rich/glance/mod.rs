//! 한눈에 도식: 답하는 AI 는 ```한눈에 블록에 내용만 적고, 생김새는 화면이 늘 같게 그린다(web/glance.js).
//!   rows  줄과 칸 읽기      shapes  종류마다 읽은 줄을 그릴 칸으로      tests  시험
//!
//! 첫 줄은 언제나 제목이다. `제목 | 왼쪽 | 오른쪽` 처럼 이름이 더 필요한 종류는 그 뒤에 잇는다.
//!   전후        `무엇 | 전 | 후`                        달라진 수   첫 줄 `제목 | 전 이름 | 후 이름`, `이름 | 42% | 92%`
//!   견주기      첫 줄 `제목 | 왼쪽 | 오른쪽`, `이름 | 왼쪽 | 오른쪽`
//!   되는 것     `O | 되는 것`, `X | 안 되는 것`          비중        `이름 | 값`
//!   수          `이름 | 값 | 한마디`                     차례        `단계 | 한마디`
//!   갈래        `시작 | 한마디`, `- 갈래 | 한마디 | 값`. 둘을 나란히 보이려면 앞에 `[지금 | 값]`
//!   진행        `단계 | 마침/지금/남음 | 한마디`         판단        `시작 | 한마디`, `- 이러면 | 이렇게`
//!   되풀이      `단계 | 한마디`, 끝에 `다시 | 언제까지`  시간        `때 | 이름 | 한마디`
//!   경위        `때 | 일 | 한마디`                       이어짐      `들어옴 | 이름 | 한마디`, `가운데 | …`, `나감 | …`
//!   주고받기    `누가 > 누구 | 무엇`                     구성        `전체 | 한마디`, `- 부분 | 한마디 | 값`, 더 들여 쓴 `- 속한 것`
//! 어디서나: 가장 중요한 하나는 앞에 `*`, 칸 안의 ` / ` 뒤는 작은 글, `> ` 로 시작하는 줄은 맨 아래 한마디.
//!
//! 도식을 모르는 화면과 복사한 글에는 함께 보내는 표가 간다. 보내는 칸은 server/API.md 의 "답의 모양"에 있다.
mod rows;
mod shapes;
#[cfg(test)]
mod tests;

use super::read::plain;
use crate::util::st;
use rows::{Row, Sheet};
use serde_json::{json, Value};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Form {
    Change,
    Gain,
    Compare,
    Can,
    Share,
    Number,
    Split,
    Steps,
    Progress,
    Decide,
    Cycle,
    Time,
    Story,
    Hub,
    Talk,
    Tree,
}

/// 이름과, AI 가 적을 만한 말. 앞의 것이 지시문에 적은 말이다.
const WORDS: [(Form, &str, &str); 16] = [
    (Form::Change, "change", "전후 변화 바뀐것"),
    (Form::Gain, "gain", "달라진수 전후수 수변화"),
    (Form::Compare, "compare", "비교하기 비교 견주기"),
    (Form::Can, "can", "되는것 되는일 가능 범위"),
    (Form::Share, "share", "비중 비율 구성비"),
    (Form::Number, "number", "수 숫자 점수 순위"),
    (Form::Split, "split", "갈래 흐름 분기 나누기"),
    (Form::Steps, "steps", "차례 단계 순서"),
    (Form::Progress, "progress", "진행 진척 상태"),
    (Form::Decide, "decide", "판단 고르기 조건"),
    (Form::Cycle, "cycle", "되풀이 반복 순환"),
    (Form::Time, "time", "시간 시간표 기간"),
    (Form::Story, "story", "경위 까닭 기록"),
    (Form::Hub, "hub", "이어짐 연결 관계"),
    (Form::Talk, "talk", "주고받기 오가기"),
    (Form::Tree, "tree", "구성 구조 속한것"),
];

impl Form {
    fn name(self) -> &'static str {
        WORDS.iter().find(|w| w.0 == self).map_or("", |w| w.1)
    }

    fn of(word: &str) -> Option<Form> {
        let word = word.to_lowercase().replace(' ', "");
        WORDS.iter().find(|w| w.1 == word || w.2.split(' ').any(|x| x == word)).map(|w| w.0)
    }

    /// 종류를 적지 않았거나 모르는 말이면 줄의 꼴로 안다.
    fn guess(rows: &[Row]) -> Form {
        let any = |f: fn(&Row) -> bool| rows.iter().any(f);
        if any(|r| shapes::side(r.at(0)).is_some()) {
            Form::Hub
        } else if any(|r| shapes::way(r.at(0)).is_some()) {
            Form::Talk
        } else if any(|r| r.depth > 0) && any(|r| r.depth == 0) {
            Form::Split
        } else if rows.iter().all(|r| r.cells.len() == 3) {
            Form::Change
        } else {
            Form::Steps
        }
    }
}

/// 블록 하나 → 표 덩이에 붙인 도식. 도식으로 그릴 수 없으면 표만, 표도 안 되면 None.
pub(super) fn make(body: &str, want: &str) -> Option<Value> {
    let sheet = Sheet::read(body);
    let form = Form::of(want).unwrap_or_else(|| Form::guess(&sheet.rows));
    let rows = shapes::table(form, &sheet);
    if sheet.rows.is_empty() {
        return None;
    }
    let mut out = json!({"t": "table", "rows": rows, "head": true});
    if let Some(mut g) = shapes::draw(form, &sheet) {
        g["kind"] = json!(form.name());
        for (key, text) in [("title", sheet.top.at(0)), ("foot", sheet.foot.as_str())] {
            if !text.is_empty() {
                g[key] = json!(text);
            }
        }
        out["glance"] = g;
    }
    Some(out)
}

/// 흐름 블록(```flow)의 단계 → 같은 도식. 갈래가 있으면 갈래, 없으면 차례다.
pub fn flow(steps: &[Value]) -> Option<Value> {
    let one = |s: &Value| {
        let mut out = json!({"name": st(&s["title"])});
        let sub = plain(st(&s["sub"]));
        if !sub.is_empty() {
            out["sub"] = json!(sub);
        }
        out
    };
    let mut forked = false;
    let all: Vec<Value> = steps
        .iter()
        .map(|s| {
            let mut out = one(s);
            if let Some(b) = s["branch"].as_array() {
                forked = true;
                out["to"] = b.iter().map(one).collect();
            }
            out
        })
        .collect();
    crate::rich::on().then(|| if forked { json!({"kind": "split", "parts": [{"steps": all}]}) } else { json!({"kind": "steps", "steps": all}) })
}
