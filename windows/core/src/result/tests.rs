//! AI 가 낼 법한 어지러운 글을 넣어 결과를 본다.
use super::*;
use files::tests::room;

fn job(v: Value) -> Row {
    let mut r = Row::default();
    for (k, x) in v.as_object().unwrap() {
        r.set(k, x.clone());
    }
    r
}

const MESSY: &str = "[단계 1]
Let me look at the files first.
[단계 2]
## 정리

**보고서**를 새로 썼어요. `작업실/drafts/보고 서.md` 에 있어요.

| 항목 | 값 |
|---|---|
| 쪽수 | 3 |

```python
print('요약: 가짜')
```

**요약:** 11월 매출을 `보고서` 로 정리했어요.
- 바뀐 것: 흩어진 표 세 개 → **한 장 보고서**
바뀐 것: 없음
근거: 원래 표 세 개의 합을 다시 계산해 맞춰 봤어요
파일: [보고서](file:///ROOT/작업실/drafts/보고%20서.md)
보여 줄 것: 작업실/drafts/없는그림.png | 표 그림
내가 할 일: 은행 사이트 로그인 | 통장 내역을 내려받아 주세요 | 오늘
내가 할 일: 결과 확인하기 | 읽어 보기
다음: 짧게 다듬기 | 한 쪽으로 줄여 줘
다음: 없음
못 한 것: 10월 자료는 비밀번호가 걸려 있어 넣지 못했어요
판단: 위험 | 10월이 빠져 있어 분기 합계로 쓰면 숫자가 모자라요.
고르기: {\"q\": \"어느 쪽으로 할까요\", \"options\": [{\"label\": \"한 장\", \"does\": \"짧게\"}, \"세 장\"], \"rec\": 5}";

#[test]
fn a_messy_answer_becomes_a_clean_result() {
    let work = room();
    std::fs::write(work.join("작업실/drafts/보고 서.md"), "# 보고").unwrap();
    let text = MESSY.replace("/ROOT", &work.to_string_lossy());
    let d = digest(&job(json!({"id": 7, "title": "매출 보고서 쓰기", "status": "running"})), &text);
    assert_eq!(d.fin.summary.as_deref(), Some("11월 매출을 보고서 로 정리했어요."));
    assert_eq!(d.fin.path.as_deref(), Some("작업실/drafts/보고 서.md"));
    assert_eq!(d.report["changes"], json!([{"before": "흩어진 표 세 개", "after": "한 장 보고서"}]));
    assert_eq!(d.report["missed"], "10월 자료는 비밀번호가 걸려 있어 넣지 못했어요");
    assert_eq!(d.report["more"], json!(["직접 하실 것: 은행 사이트 로그인 · 통장 내역을 내려받아 주세요 · 오늘"]));
    assert_eq!(d.report["judge"]["kind"], "risk");
    assert_eq!(d.report["dropped"], json!([{"title": "결과 확인하기"}]));
    assert!(d.mine.is_empty());
    assert_eq!(d.next[0]["label"], "짧게 다듬기");
    assert_eq!(d.choices[0]["options"].as_array().unwrap().len(), 2);
    assert_eq!(d.choices[0]["rec"], 0);
    let said = st(&d.report["said"]);
    assert!(said.contains("보고서를 새로 썼어요") && said.contains("쪽수 · 3"), "{said}");
    assert!(!said.contains("**") && !said.contains("drafts") && !said.contains("요약: 11월") && !said.contains("단계 1"), "{said}");
}

#[test]
fn a_lost_file_is_told_and_not_shown() {
    let _room = room();
    let d = digest(&job(json!({"id": 1, "title": "쓰기"})), "다 썼어요.\n요약: 다 썼어요.\n파일: 작업실/drafts/없음.md");
    assert_eq!(d.fin.path, None);
    assert_eq!(d.lost.as_deref(), Some("작업실/drafts/없음.md"));
}

#[test]
fn an_answer_without_end_lines_still_reads_well() {
    let _room = room();
    let d = digest(&job(json!({"id": 1, "title": "묻기"})), "찾아봤어요.\n\n- 하나\n- 둘\n\n모두 두 개예요.");
    assert_eq!(d.fin.summary.as_deref(), Some("모두 두 개예요."));
    assert_eq!(digest(&job(json!({"id": 1})), "").fin.summary.as_deref(), Some("끝났어요."));
}

#[test]
fn a_limit_message_is_not_shown_as_a_result() {
    let _room = room();
    let d = digest(&job(json!({"id": 1, "title": "조사"})), "You've hit your usage limit. Try again later.");
    assert_eq!(d.fin.summary.as_deref(), Some("사용 한도에 도달해 결과를 받지 못했어요."));
    assert_eq!(d.next[0]["do"], "rerun");
}

#[test]
fn a_quick_answer_keeps_only_the_answer() {
    let _room = room();
    let d = digest(&job(json!({"id": 1, "kind": "quick"})), "서울은 맑아요.\n요약: 맑아요\n파일: 없음");
    assert_eq!(d.fin.text.as_deref(), Some("서울은 맑아요."));
    assert!(d.report.is_null());
}

/// Mac 판의 문지기로 만든 기준 표와 견준다. 일부러 다르게 한 칸은 표에서 뺐다.
#[test]
fn reports_match_the_mac_app() {
    let _room = room();
    for r in parse(include_str!("gold.json")).as_array().unwrap() {
        let (text, level) = (st(&r["text"]), Level::of(st(&r["level"])).unwrap());
        let got = gate::gate("", text, &lines::last(text, "요약").unwrap_or_default(), level).value(level);
        for (k, want) in r["gold"].as_object().unwrap() {
            assert_eq!(&got[k], want, "{k}: {text}");
        }
    }
}

#[test]
fn another_program_tells_what_it_finished() {
    let p = crate::testing::Plop::new();
    assert_eq!(p.call("POST", "/internal/done", json!({"title": " "})), Err(400));
    let d = json!({"title": "월요일 점검", "cat": "작업실", "path": "reports/점검.html", "summary": "고칠 것 둘"});
    p.call("POST", "/internal/done", d).unwrap();
    let done = &p.call("GET", "/state", Value::Null).unwrap()["done"][0];
    assert_eq!((&done["title"], &done["summary"]), (&json!("월요일 점검"), &json!("고칠 것 둘")));
}

#[test]
fn the_record_tells_each_step_then_what_was_said_and_the_log_file() {
    let work = room();
    std::fs::write(work.join("작업실/drafts/점검-작업기록.md"), "버튼 셋을 눌러 봤어요.").unwrap();
    let j = json!({"title": "점검", "notes": [{"at": 1_790_000_000, "t": "시작했어요"}, {"at": 0, "t": ""}], "result_text": "모두 됐어요.", "path": "작업실/drafts/점검-작업기록.md"});
    let rows = serve::record(&job(j.clone()));
    let text = rows.iter().map(|r| r["text"].to_string()).collect::<Vec<_>>().join("|");
    assert!(rows.len() == 4 && text.contains("시작했어요") && text.contains("AI가 남긴 말") && text.contains("버튼 셋"), "{rows:?}");
    let old = job(json!({"notes": [{"at": 1_790_000_000, "t": "자동 허용: 연결된 도구 'wiki' 쓰기 (search_pages)"}]}));
    assert!(serve::record(&old)[0]["text"].as_str().unwrap().ends_with("페이지 찾기"));
    // 결과물인 글은 결과 자리에서 읽는다
    std::fs::write(work.join("작업실/drafts/점검.md"), "버튼 셋을 눌러 봤어요.").unwrap();
    assert_eq!(serve::record(&job(json!({"path": "작업실/drafts/점검.md"}))), Vec::<Value>::new());
}

/// 번호가 붙은 것만 plop 에게 하는 말이다. 사람에게 한 말은 남는다.
#[test]
fn words_about_what_is_not_needed_stay_unless_they_name_a_question() {
    let t = lines::last_words("출석부를 고쳤어요.\n- 필요 없음: 다시 켜기\n\n요약: 했어요\n필요 없음: a1, a2");
    assert_eq!(t, "출석부를 고쳤어요.\n- 필요 없음: 다시 켜기");
}
