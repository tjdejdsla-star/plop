//! 일하는 동안 AI 가 한 말을 기록에 남긴다. 스레드의 대화가 이것을 plop 의 말로 이어 보인다(threads/telling).
//! 어느 말이 결과 글인지는 뒤를 봐야 안다: 말한 뒤에 도구를 쓰면 하는 중에 한 말이다.
use super::steps::{self, NOT_NEWS};
use crate::app::A;
use crate::util::*;
use regex::Regex;
use std::sync::LazyLock;

/// 대화에 한 번에 보일 글자 수
const LONG: usize = 240;
/// 이보다 짧은 말은 알려 주는 것이 없다
const SHORT: usize = 8;
/// 묶음에 든 단계 표시와 이어 하기 순서 줄
static SIGNS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[(?:단계\s*\d+|검토)\]|\[이어\s*계획\][^\n]*").unwrap());
static END: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[.!?…](?:\s+|$)").unwrap());

/// 다음 도구를 쓰기 전까지는 아직 결과 글인지 모른다. 단계 안내만 줄이 끝나는 즉시 보낸다.
#[derive(Default)]
pub struct Aloud {
    pending: Option<String>,
    shown: String,
}

impl Aloud {
    /// 여러 단계가 한 덩어리로 끝나는 AI 도 있다. 마지막에 같은 글이 다시 오면 이미 보낸 앞부분을 뺀다.
    pub fn streaming(&mut self, app: &A, jid: i64, text: &str) {
        let Some(rest) = text.strip_prefix(&self.shown) else { return };
        let mut start = 0;
        let mut end = 0;
        let mut marked = false;
        for line in rest.split_inclusive('\n').take_while(|s| s.ends_with('\n')) {
            end += line.len();
            let line = line.trim();
            if line.starts_with("[단계") && SIGNS.is_match(line) {
                marked = true;
            } else if marked && !line.is_empty() {
                if line.starts_with('[') {
                    break;
                }
                self.record(app, jid, &rest[start..end]);
                start = end;
                marked = false;
            }
        }
        self.shown.push_str(&rest[..start]);
    }

    /// AI 의 말 한 덩어리. 단계 표시와 함께 온 말은 바로 남는다.
    pub fn said(&mut self, app: &A, jid: i64, text: &str) {
        let shown = std::mem::take(&mut self.shown);
        self.record(app, jid, text.strip_prefix(&shown).unwrap_or(text));
    }

    fn record(&mut self, app: &A, jid: i64, text: &str) {
        if steps::heard(app, jid, text) {
            self.pending = None;
        } else if !unsigned(text).trim().is_empty() {
            self.pending = Some(text.to_string());
        }
    }

    /// 말한 뒤에 도구를 썼다: 앞의 말은 하는 중에 한 것이다.
    pub fn went_on(&mut self, app: &A, jid: i64) {
        let Some(said) = self.pending.take().and_then(|t| news(&unsigned(&t))) else { return };
        let _g = app.store.lock();
        let notes = app.store.job(jid).map(|j| j.json("notes")).unwrap_or_default();
        let last = notes.as_array().into_iter().flatten().rev().find(|n| n["ai"] == true);
        if last.is_none_or(|n| n["t"] != said.as_str()) {
            app.store.note_said(jid, &said);
        }
    }
}

/// 단계 표시를 뗀 글.
pub fn unsigned(text: &str) -> std::borrow::Cow<'_, str> {
    SIGNS.replace_all(text, "")
}

/// 결과 글의 줄머리가 나오기 전까지를 문장 단위로 줄인 한 마디. 알려 줄 것이 없으면 None.
pub fn news(text: &str) -> Option<String> {
    let lines = text.lines().map(str::trim).skip_while(|l| l.is_empty());
    let said = crate::threads::text::clean_note(&lines.take_while(|l| !NOT_NEWS.iter().any(|n| l.starts_with(n))).collect::<Vec<_>>().join(" "));
    let mut keep = 0;
    for m in END.find_iter(&said) {
        if said[..m.end()].trim_end().chars().count() > LONG {
            break;
        }
        keep = m.end();
    }
    let out = if said.chars().count() <= LONG {
        said
    } else if keep > 0 {
        said[..keep].trim_end().to_string()
    } else {
        cut(&said, LONG)
    };
    (out.chars().count() >= SHORT).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::work::tests::{open, Desk};
    use serde_json::json;

    fn said(d: &Desk, id: i64) -> Vec<String> {
        let notes = d.app.store.job(id).unwrap().json("notes");
        notes.as_array().into_iter().flatten().filter(|n| n["ai"] == true).map(|n| st(&n["t"]).to_string()).collect()
    }

    #[test]
    fn words_before_a_tool_are_kept_and_the_closing_words_are_not() {
        let d = open(json!({}));
        let id = d.add("보고서");
        d.app.store.update_job(id, json!({"status": "running", "plan": [{"t": "읽기", "s": "c"}, {"t": "쓰기", "s": "w"}]}));
        let mut ear = Aloud::default();
        ear.said(&d.app, id, "자료 세 개를 찾았어요. 이제 하나씩 읽어 볼게요.");
        assert!(said(&d, id).is_empty(), "결과 글일 수도 있다");
        ear.went_on(&d.app, id);
        ear.went_on(&d.app, id);
        assert_eq!(said(&d, id), ["자료 세 개를 찾았어요. 이제 하나씩 읽어 볼게요."]);
        ear.said(&d.app, id, "[단계 2]");
        ear.said(&d.app, id, "자료 세 개 중 한 개는 열리지 않아요.");
        ear.went_on(&d.app, id);
        assert_eq!(said(&d, id)[1], "자료 세 개 중 한 개는 열리지 않아요.");
        ear.said(&d.app, id, "[단계 2]\n자료는 다 읽었어요. 표가 둘뿐이라 하나로 합쳐 쓸게요.\n\n- 표 1");
        ear.went_on(&d.app, id);
        ear.said(&d.app, id, "한 장으로 정리했어요.\n\n요약: 다 했어요.");
        assert_eq!(said(&d, id).len(), 3, "끝맺는 말은 결과가 말한다");
        assert_eq!(said(&d, id)[2], "자료는 다 읽었어요. 표가 둘뿐이라 하나로 합쳐 쓸게요.");
    }

    #[test]
    fn a_stream_reports_each_complete_stage_before_the_next_tool() {
        let d = open(json!({}));
        let id = d.add("초대장");
        d.app.store.update_job(id, json!({"status":"running","plan":[{"t":"읽기","s":"c"},{"t":"쓰기","s":"w"}]}));
        let mut ear = Aloud::default();
        let first = "[단계 1]\n자료를 읽고 있어요.\n";
        let both = format!("{first}[단계 2]\n모임 장소를 찾았어요. 초안을 쓸게요.\n");
        ear.streaming(&d.app, id, "[단계 1]\n자료를 읽고");
        assert!(said(&d, id).is_empty());
        ear.streaming(&d.app, id, first);
        assert_eq!(said(&d, id).len(), 1);
        ear.streaming(&d.app, id, &both);
        assert_eq!(said(&d, id).len(), 2);
        ear.said(&d.app, id, &both);
        ear.went_on(&d.app, id);
        let notes = d.app.store.job(id).unwrap().json("notes");
        let ids: Vec<_> = notes.as_array().unwrap().iter().filter(|n| n["ai"] == true).map(|n| int(&n["step"])).collect();
        assert_eq!(ids, [0, 1]);
    }

    #[test]
    fn long_words_end_at_a_sentence() {
        let long = "후기를 하나씩 읽으며 계단 이야기가 있는 곳을 가려내고 있어요. ".repeat(12);
        let out = news(&long).unwrap();
        assert!(out.ends_with("있어요.") && out.chars().count() <= LONG);
        assert_eq!(news("네."), None);
        assert_eq!(news("요약: 다 했어요 정말로"), None);
    }
}
