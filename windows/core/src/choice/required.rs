//! 필수 질문은 답이 저장될 때까지 같은 일을 다시 시작하지 않는다.
//! 보기를 그대로 적은 말만 여기서 받고, 그 밖의 말은 대화 AI 가 말 전체를 읽고 답인지 가린다(talk/answered.rs).
//! 낱말로는 "장소는 강당입니다"와 "장소는 설문 조사 중입니다"를 가를 수 없다.
use super::*;
use crate::{prompts, threads, work};

pub fn required(m: &Value) -> bool {
    m["hold"] == true && m["race"].is_null() && m["then"].is_null() && m["auto"] != true
}

pub fn waiting_for_reply(s: &Store, job: i64) -> bool {
    pending_for(s, &[job]).iter().any(|a| required(&a.json("more")))
}

// 공백, 제어 문자, 한글 채움 문자, 조합 부호만으로는 답이 되지 않는다.
// 보이는 글자 사이에 있는 결합 문자 등은 원문 그대로 보존한다.
pub fn visible(text: &str) -> bool {
    static INK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[^\s\p{C}\p{M}\p{Default_Ignorable_Code_Point}\x{2800}]").unwrap());
    INK.is_match(text)
}

/// 글로 답할 수 있는 필수 질문인가. 개인 자료를 쓸지 묻는 것은 카드에서 직접 고른다.
pub(super) fn by_words(m: &Value) -> bool {
    required(m) && m["via"] != "personal"
}

/// 띄어쓰기와 문장 끝의 점, 보이지 않는 글자를 뺀 글.
fn compact(text: &str) -> String {
    let all: String = text.chars().filter(|c| !c.is_whitespace() && !matches!(c, '\u{200b}'..='\u{200f}' | '\u{feff}')).collect();
    all.trim_end_matches(['.', '!', '~', '。', '！']).to_lowercase()
}

/// 보기의 이름이나 번호만 그대로 적은 말이면 그 보기. 한 마디라도 더 붙으면 뜻을 읽어야 해서 고르지 않는다.
pub fn exact(m: &Value, text: &str) -> Option<usize> {
    let line = compact(text);
    let line = ["답:", "답변:"].iter().find_map(|head| line.strip_prefix(head)).unwrap_or(&line);
    let names: Vec<String> = m["options"].as_array()?.iter().map(|o| compact(st(&o["label"]))).collect();
    let by_number = |(i, name): (usize, &String)| {
        let n = i + 1;
        [format!("{n}"), format!("{n}번"), format!("{n}번{name}"), format!("{n}.{name}")].iter().any(|x| x == line)
    };
    names.iter().position(|name| !name.is_empty() && name == line).or_else(|| names.iter().enumerate().position(by_number))
}

/// 이 자리에서 한 말이 답할 수 있는 필수 질문(오래된 것부터, 첫 것이 화면에 보인다). 카드에 적은 글(answers)은 그 카드의 답으로만 본다.
/// 일 AI 가 보낸 말(capped)은 사용자의 답이 아니다.
pub fn asked(s: &Store, here: &Value) -> Vec<Row> {
    let Some(thread) = here["thread"].as_i64().filter(|_| !truthy(&here["capped"])) else { return vec![] };
    let mut all = match here["answers"].as_i64() {
        Some(id) => s.ask(id).filter(|a| is_choice(a) && a.s("status") == "pending").into_iter().collect(),
        None => carry::open_in(s, thread, &[]),
    };
    all.retain(|a| by_words(&a.json("more")));
    all
}

/// 대화 AI 에게 건네는 질문과 가리는 법.
pub fn reading(questions: &str) -> String {
    prompts::read("talk_answer.md").replace("{질문}", questions)
}

/// 보기를 그대로 적은 말은 AI 를 기다리지 않고 바로 받는다.
pub fn direct(app: &A, here: &Value, text: &str) -> Option<Value> {
    let a = asked(&app.store, here).into_iter().next()?;
    let pick = exact(&a.json("more"), text)?;
    settle(app, a.i("id"), &Reply::Pick(pick), "card", "").then(|| json!({"parts": [], "thread": here["thread"], "picked": pick}))
}

/// 답을 적고 멈춰 있던 일을 잇는다. said 는 답을 말한 글 전체로, 함께 한 말을 일이 알게 한다. 이미 답한 질문이면 false.
pub fn settle(app: &A, id: i64, reply: &Reply<'_>, by: &str, said: &str) -> bool {
    if !answer_with(&app.store, id, reply, by, said) {
        return false;
    }
    carry_on(app, id);
    work::kick(app);
    true
}

/// 카드에 적은 글을 읽을 스레드. 아직 줄이 없는 일이면 연다.
pub(super) fn thread_of(s: &Store, job: i64) -> Option<i64> {
    let j = s.job(job)?;
    let top = j.oi("parent").filter(|p| *p > 0).unwrap_or(job);
    threads::of(s, "job", top).or_else(|| threads::of(s, "job", job)).or_else(|| {
        let t = threads::open(s, None, j.s("title"));
        threads::attach(s, "job", top, t);
        Some(t)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_bare_option_is_taken_without_reading() {
        let m = json!({"options":[{"label":"도서관"}, {"label":"교실"}]});
        for line in ["2", "2번", "교실", "2번 교실", "2. 교실", "답: 교실", "답변: 2번", " 교실. "] {
            assert_eq!(exact(&m, line), Some(1), "{line}");
        }
        // 뜻을 읽어야 하는 말은 맞는 답이어도 여기서 정하지 않는다
        for line in [
            "",
            "3",
            "0",
            "2번 도서관",
            "교실로 할게요",
            "2번 교실로 할게요. 모임 시간은 나중에 정하죠",
            "장소는 설문 조사 중입니다",
            "교실은 아니에요",
            "교실?",
            "2번 줄도 바꿔 줘",
            "장소는 교실입니다",
        ] {
            assert_eq!(exact(&m, line), None, "{line}");
        }
    }

    #[test]
    fn an_option_name_wins_over_a_number() {
        let m = json!({"options":[{"label":"3"}, {"label":"2"}, {"label":"Room A"}]});
        assert_eq!((exact(&m, "2"), exact(&m, "3"), exact(&m, "1"), exact(&m, "room a")), (Some(1), Some(0), Some(0), Some(2)));
    }
}
