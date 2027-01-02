use super::*;
use crate::permissions::doing;

#[test]
fn question_target_and_progress_describe_the_same_action() {
    let g = unix();
    let mut bad = vec![];
    let mut labels = vec![];
    let mut check = |tool: &str, input: Value, ask: &str, step: &str, target: &str| {
        let p = card(&g, Kind::Command, tool, input.clone(), "", "");
        let name = doing::of(&g, tool, &input, "");
        labels.extend([p.text.clone(), name.clone(), crate::threads::text::going(step.strip_suffix('기').unwrap())]);
        if !p.text.contains(ask) || name != step || !p.line.contains(target) {
            bad.push(format!("{tool} {input}: {} / {} / {name}", p.text, p.line));
        }
    };
    for (command, ask, step, target) in [
        ("git merge --abort", "취소", "코드 합치기 취소하기", ""),
        ("git restore --staged -- note.txt", "제외", "기록할 파일에서 제외하기", "note.txt"),
        ("git checkout -- .", "되돌려", "파일을 이전 내용으로 되돌리기", "사라"),
        ("docker compose down", "중지", "개발용 프로그램 중지하고 지우기", ""),
        ("docker compose -f compose.yml down -v", "저장 공간", "개발용 프로그램과 저장 공간 지우기", "자료"),
        ("docker restart demo", "다시", "개발용 프로그램 다시 시작하기", "demo"),
        ("make clean", "지워", "앱을 만들 때 생긴 파일 지우기", ""),
        ("make deploy", "올려", "인터넷에 새 버전 올리기", ""),
        ("make test", "테스트", "테스트 실행하기", ""),
        ("scp -P 22 user@host:/file .", "가져", "다른 컴퓨터에서 파일 가져오기", "file"),
        ("rsync -a --delete src/ dst/", "지워", "폴더 동기화하고 파일 지우기", "dst/"),
        ("rsync -an --delete src/ dst/", "확인", "동기화할 항목 확인하기", "파일은 바뀌지 않아요"),
        ("scp first.txt final.txt", "복사", "파일 복사하기", "final.txt"),
        ("mysql -e \"DROP TABLE users\"", "표를 지워", "자료 표 지우기", "users"),
        ("sqlite3 test.db 'DELETE FROM a WHERE x=1; DROP TABLE b'", "지워", "자료와 표 지우기", "b"),
    ] {
        check("Bash", json!({"command":command}), ask, step, target);
    }
    for (tool, input, ask, step, target) in [
        ("mcp__gmail__create_filter", json!({"criteria":{"from":"a@example.org"}}), "분류 규칙", "메일 분류 규칙 만들기", "a@example.org"),
        ("mcp__gmail__mark_as_spam", json!({"subject":"광고"}), "스팸", "스팸으로 표시하기", "광고"),
        ("mcp__gmail__untrash_message", json!({"subject":"공지"}), "휴지통에서", "휴지통에서 메일 꺼내기", "공지"),
        ("mcp__google_sheets__clear_values", json!({"range":"B2:C3"}), "비워", "시트 내용 비우기", "B2:C3"),
        ("mcp__github__create_or_update_file", json!({"repo":"site","path":"book.md"}), "파일", "저장소에 파일 올리기", "book.md"),
        ("mcp__github__add_issue_comment", json!({"repo":"site","issue_number":12}), "댓글", "댓글 달기", "#12"),
        ("mcp__github__push_files", json!({"repo":"site","files":[{"path":"notes.txt"}]}), "파일", "저장소에 파일 올리기", "notes.txt"),
        ("mcp__gmail__delete_filter", json!({"criteria":"news"}), "규칙을 지워", "메일 분류 규칙 지우기", "news"),
        ("mcp__google_sheets__batch_clear_values", json!({"ranges":["A1","C4"]}), "비워", "시트 내용 비우기", "A1, C4"),
        ("mcp__github__create_pull_request_review", json!({"pullNumber":13,"event":"APPROVE"}), "승인", "변경 요청 승인하기", "#13"),
        ("mcp__supabase__apply_migration", json!({"query":"DROP TABLE notes"}), "표를 지워", "자료 표 지우기", "notes"),
        ("mcp__stripe__create_refund", json!({"payment_intent":"pi_1234","amount":1250,"currency":"usd"}), "환불", "결제 환불하기", "12.50 USD"),
        ("mcp__notion__update_page", json!({"title":"안내문"}), "수정", "페이지 수정하기", "안내문"),
        ("mcp__home__turn_on", json!({"entity_id":"light.kitchen"}), "켜", "집 기기 켜기", "kitchen"),
        ("mcp__slack__post_message", json!({"channel":"#news","text":"Hi"}), "메시지", "메시지 보내기", "슬랙"),
    ] {
        check(tool, input, ask, step, target);
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
    assert_eq!(crate::testing::without_english(labels), [""; 0]);
}

#[test]
fn no_false_loss_or_guesses() {
    let (_, note, _) = cmd(Kind::Command, "git restore --staged notes");
    assert!(note.contains("그대로") && !note.contains("사라"), "{note}");
    assert!(cmd(Kind::Command, "git restore -SW notes").1.contains("사라"));
    for tool in ["mcp__gmail__unknown_action", "mcp__google_sheets__unknown_action", "mcp__google_drive__unknown_action", "mcp__feature__turn_on"] {
        let p = card(&unix(), Kind::Tools, tool, json!({}), "", "");
        assert_eq!(p.text, "연결한 도구를 써도 될까요?", "{p:?}");
    }
    assert_eq!(doing::recorded_tool("연결된 도구 'github' 쓰기 (push_files)"), Some("저장소에 파일 올리기"));
    assert_eq!(doing::recorded_tool("연결된 도구 'gmail' 쓰기 (create_filter)"), Some("메일 분류 규칙 만들기"));
}

#[test]
fn every_deletion_is_visible_but_quoted_examples_are_ignored() {
    for c in [
        "sqlite3 db 'DELETE FROM notices WHERE x=2; DROP TABLE old_notes'",
        "psql -c 'DELETE FROM notices' -c 'DROP TABLE old_notes'",
        "mysql --execute='DELETE FROM notices; DROP TABLE IF EXISTS old_notes'",
        "mysql -e 'DELETE FROM notices' && mysql -e 'DROP TABLE old_notes'",
    ] {
        let (_, line, _) = cmd(Kind::Command, c);
        assert!(line.contains("notices") && line.contains("old_notes"), "{c}: {line}");
        english([line.as_str()]);
    }
    let sql = "select '; DROP TABLE example'; /*DROP TABLE sample;*/ DROP TABLE a, b;";
    let op = operations::sql(sql).unwrap();
    assert_eq!(op.target, "a, b");
    assert_eq!(op.step, "자료 표 지우기");
}
