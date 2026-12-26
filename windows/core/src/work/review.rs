//! 다른 AI 의 검토: 무엇을 보고 어떻게 판정하는지(server/worker.py 의 _review_prompt·_verdict).
use super::{handoff, missions, prompt, trial};
use crate::app::A;
use crate::store::{att_block, Row};
use crate::{engines, site, threads};
use regex::Regex;
use std::sync::LazyLock;

/// 큰 일의 검토를 맡은 AI 에게 줄 글.
pub fn prompt(app: &A, j: &Row, before: Option<&str>) -> String {
    let p = app.store.job(j.i("parent")).unwrap_or_else(|| j.clone());
    let kids: Vec<Row> = app.store.children(p.i("id")).into_iter().filter(|k| k.s("kind") != "review" && k.s("status") == "done").collect();
    let last = kids.last().cloned().unwrap_or_default();
    let mut got = String::new();
    if kids.len() > 1 {
        got += "\n\n[이 일은 미션으로 나눠 처리했다]\n";
        got += &kids.iter().map(missions::result_line).collect::<Vec<_>>().join("\n");
    }
    got += &format!("\n\n[검토할 결과]\n요약: {}\n파일: {}", last.s("summary"), last.os("path").unwrap_or("없음"));
    if last.b("path") {
        got += "\n(결과 파일을 직접 읽고 본다.)";
    } else if let Some(t) = last.os("result_text") {
        got += &format!("\n\n[결과 글의 끝부분]\n{}", end_of(t, 4000));
    }
    let who = engines::get(last.s("engine")).map(|e| e.label()).unwrap_or_else(|| "다른 AI".into());
    let mut out = about(app, &p, &who, &got);
    if let Some(b) = before {
        out += &format!("\n\n(앞서 {b} 이(가) 검토하다가 멈췄다. 처음부터 다시 본다.)");
    }
    out
}

/// 무엇을 부탁받아 어떤 결과(got)가 나왔는지. p 는 부탁받은 일, who 는 한 AI.
pub fn about(app: &A, p: &Row, who: &str, got: &str) -> String {
    asked(app, p, who, &(trial::criteria(&app.store, p) + got))
}

/// 부탁받은 일과 거기에 이어 줄 글(rest).
pub fn asked(app: &A, p: &Row, who: &str, rest: &str) -> String {
    let entry = p.oi("entry_id").and_then(|e| app.store.entry(e));
    let source = prompt::source(p.s("raw"), entry.as_ref());
    let details = p.os("body").unwrap_or(&source);
    let who = if who.is_empty() { String::new() } else { format!("({who})") };
    let mut out = format!(
        "[검토 맡은 일] {}\n다른 AI{who}가 아래 부탁을 처리했다. 그 결과를 검토한다.\n\n[사용자가 쓴 원문]\n{source}\n\n[자세한 지시]\n{details}",
        p.s("title")
    );
    out += rest;
    if let Some(att) = entry.as_ref().and_then(|e| att_block(e.s("text"))) {
        out += &format!("\n\n[첨부]\n{att}");
    }
    out + &site::review_note(p) + &threads::ahead::review_note(&app.store, p)
}

/// 글의 끝 n 자.
pub fn end_of(text: &str, n: usize) -> String {
    text.chars().skip(text.chars().count().saturating_sub(n)).collect()
}

/// 판정: (통과인가, 고칠 것). 판정 줄이 없거나 "확인 못 함"이면 None(고칠 것을 찾은 것은 아니다).
pub fn verdict(text: &str) -> (Option<bool>, String) {
    static BAD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"고칠|불통과|아님|통과하지\s*못").unwrap());
    static END: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*(?:요약|파일|판정|확인|남는\s*것)\s*[:：]").unwrap());
    let Some(said) = handoff::lines_of(text, "판정", 1).pop() else { return (None, String::new()) };
    let ok = if BAD.is_match(&said) { Some(false) } else { (said.contains("통과") && !said.contains('못')).then_some(true) };
    let mut notes: Vec<String> = vec![];
    let mut inside = false;
    for l in text.lines() {
        if let Some(rest) = l.trim_start().strip_prefix("고칠 것").map(str::trim_start).and_then(|r| r.strip_prefix([':', '：'])) {
            notes = vec![rest.trim().into()];
            inside = true;
        } else if END.is_match(l) {
            inside = false;
        } else if inside {
            notes.push(l.into());
        }
    }
    let notes = notes.join("\n").trim().to_string();
    (ok, if handoff::nothing(&notes) { String::new() } else { notes })
}

/// 검토 일의 요약 한 줄. 판정을 못 읽으면 None.
pub fn verdict_line(text: &str) -> Option<String> {
    match verdict(text) {
        (Some(true), _) => handoff::lines_of(text, "요약", 1).pop(),
        (Some(false), _) => Some("검토에서 고칠 것을 찾았어요.".into()),
        (None, _) if handoff::lines_of(text, "판정", 1).is_empty() => Some("판정을 읽지 못했어요.".into()),
        (None, _) => Some("확인하지 못한 기준이 남아 있어요.".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_verdict_is_read_with_its_notes() {
        assert_eq!(verdict("요약: 좋아요\n판정: 통과\n고칠 것: 없음"), (Some(true), String::new()));
        let (ok, notes) = verdict("판정: 고칠 것 있음\n고칠 것:\n1. 날짜가 틀림\n2. 표가 비어 있음\n요약: 두 곳");
        assert_eq!((ok, notes.as_str()), (Some(false), "1. 날짜가 틀림\n2. 표가 비어 있음"));
        assert_eq!(verdict("그냥 글"), (None, String::new()));
        assert_eq!(verdict("판정: 통과하지 못했어요").0, Some(false));
    }

    #[test]
    fn what_could_not_be_checked_is_neither_a_pass_nor_a_fault() {
        let text = "요약: 앱을 켤 수 없었어요\n판정: 확인 못 함\n고칠 것: 없음";
        assert_eq!(verdict(text), (None, String::new()));
        assert_eq!(verdict_line(text).as_deref(), Some("확인하지 못한 기준이 남아 있어요."));
    }
}
