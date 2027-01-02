use super::*;

/// 화면이 받는 사람은 이름표로, 보내는 글은 한 칸으로 그리게 조각으로도 싣는다.
#[test]
fn a_card_carries_its_people_and_words_apart() {
    let p = Plop::new();
    let mail = |body: &str| {
        let what = format!("받는 사람  guest@example.com, 김민지 <b@example.com>\n제목  예약 안내\n첨부  menu.pdf\n\n{body}");
        shown(
            &p,
            NewAsk {
                kind: card::MAIL.into(), title: "메일을 보낼까요?".into(), what, more: json!({"why": "자리를 확정하려고 해요."}), ..NewAsk::default()
            },
        )
    };
    let around = |text: Value| {
        json!([
            {"as": "why", "label": "이유", "text": "자리를 확정하려고 해요."},
            {"as": "who", "label": "받는 사람", "text": "guest@example.com, 김민지 <b@example.com>", "tags": ["guest@example.com", "김민지 <b@example.com>"]},
            {"as": "head", "label": "제목", "text": "예약 안내"},
            text,
            {"as": "attach", "label": "첨부", "text": "menu.pdf", "tags": ["menu.pdf"]},
            {"as": "note", "text": "보낸 것은 되돌릴 수 없어요."},
        ])
    };
    let c = mail("세 시에 뵐게요.");
    assert_eq!((&c["parts"], &c["detail"]), (&around(json!({"as": "text", "label": "내용", "text": "세 시에 뵐게요."})), &Value::Null));
    // 접어 둔 글은 앞부분을 칸에 두고, 다 보인 것인지 알린다
    let some = "토요일 오후에 열두 명이 함께 앉을 자리가 있을까요? 두 시간 정도 쓸 수 있으면 좋겠어요. 답장 주세요.";
    let c = mail(some);
    assert_eq!((&c["parts"], st(&c["detail"])), (&around(json!({"as": "text", "label": "내용", "text": some, "whole": true})), some));
    let c = mail(&"의자는 넉넉해요. ".repeat(30));
    let text = &c["parts"][3];
    assert!(st(&text["text"]).ends_with('…') && text["whole"] == false && c["detail_label"] == "내용", "{text}");
}

#[test]
fn mail_body_preserves_lines_and_never_includes_sender_headers() {
    let p = Plop::new();
    for body in ["세 시에 뵐게요.".into(), "첫 줄\n\n받는 사람  me@example.com".into(), "모임 안내입니다.\n".repeat(20)] {
        let head = "보내는 계정  from@example.com\n받는 사람  to@example.com";
        let what = format!("{head}\n\n{body}");
        let c = shown(&p, NewAsk { kind: card::MAIL.into(), title: "메일을 보낼까요?".into(), what, ..NewAsk::default() });
        let parts = c["parts"].as_array().unwrap();
        assert!(parts.iter().any(|v| v["as"] == "head" && v["text"] == "제목 없음"));
        assert!(parts.iter().any(|v| v["label"] == "보내는 계정" && v["tags"][0] == "from@example.com"));
        assert_eq!(parts.iter().filter(|v| v["label"] == "받는 사람").count(), 1);
        let text = parts.iter().find(|v| v["as"] == "text").unwrap();
        assert_eq!(text["detail"], body.trim_end());
        assert_eq!(text["whole"], body.chars().count() < 100);
        assert!(st(&c["detail"]).contains("보내는 계정"), "옛 화면에서도 보낸 계정이 남는다");
    }
}

fn saved(p: &Plop, input: Value) -> Value {
    let line = "받는 사람: room@example.com. 제목: 모임 문의. 보낸 것은 되돌릴 수 없어요.";
    let plain = json!({"text": "메일을 보내도 될까요?", "line": line, "out": true, "label": "내용"});
    shown(p, NewAsk { tool: Some("mcp__gmail__send_message".into()), input, more: json!({"plain": plain}), ..NewAsk::default() })
}

#[test]
fn saved_mail_uses_original_fields_and_preserves_the_send_delay() {
    let p = Plop::new();
    let body = "첫 줄입니다.\n받는 사람: 글 안의 예시\n제목: 주소가 아니에요.";
    let c = saved(&p, json!({"to": "room@example.com", "subject": "모임 문의", "body": body, "other": "표시하지 않을 값"}));
    let parts = c["parts"].as_array().unwrap();
    assert_eq!(parts[0]["tags"], json!(["room@example.com"]));
    assert_eq!(parts[1], json!({"as": "head", "label": "제목", "text": "모임 문의"}));
    assert_eq!((&parts[2]["whole"], st(&c["detail"])), (&json!(true), body));
    assert_eq!(parts[3]["text"], "보낸 것은 되돌릴 수 없어요.");
    assert_eq!(parts.len(), 4);
    assert!(!c.to_string().contains("표시하지 않을 값"));
    assert_eq!(c["acts"][0]["call"], yes(json!({"allow": true, "after": 5})));
    assert_eq!(c["acts"][1]["call"], yes(json!({"allow": false})));
}

#[test]
fn full_mail_fields_replace_counts_without_repeating_headers_in_body() {
    let p = Plop::new();
    let to = json!(["a@example.com", "b@example.com", "c@example.com", "d@example.com"]);
    let files = json!(["안내.pdf", "지도.png", "일정.pdf", "질문.txt"]);
    let title = "참석 인원과 예약 가능 시간 문의 ".repeat(5).trim_end().to_owned();
    for body in ["세 시에 뵐게요.", "첫 줄\n받는 사람: example@example.com\n제목: 본문 속 예시"] {
        let c = saved(&p, json!({"to": to, "cc": "staff@example.com", "subject": title, "attachments": files, "body": body}));
        let ps = c["parts"].as_array().unwrap();
        assert_eq!(ps[0]["tags"], to);
        assert_eq!(ps[1]["label"], "참조");
        assert_eq!(ps[2]["text"], title);
        assert_eq!(ps[3]["detail"], body);
        assert_eq!(ps[4]["tags"], files);
        assert!(ps.iter().all(|part| part["more"].is_null() && part["as"] != "raw"));
        assert!(st(&c["detail"]).contains("d@example.com"), "옛 화면에서 전체 주소를 읽을 수 있다");
    }
}

#[test]
fn mail_summary_never_invents_a_recipient_from_mismatched_detail() {
    let p = Plop::new();
    let line = "받는 사람: a@example.com\n제목: 모임 문의\n내용: \"안녕하세요.\"";
    let plain = json!({"text": "메일을 보내도 될까요?", "line": line, "out": true, "label": "내용"});
    let detail = "받는 사람: a@example.com, b@example.com\n제목: 모임 문의\n본문:\n안녕하세요.";
    let input = json!({"to": "a@example.com", "subject": "모임 문의", "body": "안녕하세요."});
    let c = shown(&p, NewAsk { tool: Some("mcp__gmail__send_message".into()), input, more: json!({"plain": plain, "detail": detail}), ..NewAsk::default() });
    let parts = c["parts"].as_array().unwrap();
    assert_eq!(parts[0]["tags"], json!(["a@example.com"]));
    assert!(parts.iter().any(|part| part["as"] == "raw" && st(&part["text"]).contains("b@example.com")));
}

#[test]
fn incomplete_saved_mail_keeps_the_sentence_without_fake_address_tags() {
    let p = Plop::new();
    for input in [json!({"body": "받는 사람: other@example.com"}), json!({"to": "room@example.com"})] {
        let c = saved(&p, input);
        assert!(c["parts"].is_null());
        assert!(st(&c["line"]).contains("room@example.com. 제목: 모임 문의."));
    }
}
