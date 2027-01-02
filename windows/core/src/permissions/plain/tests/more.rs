use super::*;
use crate::permissions::doing;

#[test]
fn consent_and_progress_match_the_operation() {
    use Kind::*;
    let g = unix();
    let mut wrong = Vec::new();
    let mut check = |kind, tool: &str, input: Value, question: &str, step: &str, target: &str| {
        let p = card(&g, kind, tool, input.clone(), "", "");
        let actual = doing::of(&g, tool, &input, "");
        let detail = whole(tool, &input);
        if !p.text.contains(question) || actual != step || !p.line.contains(target) {
            wrong.push(format!("{tool} {input} → {} / {} / {actual}", p.text, p.line));
        }
        if ["pull_number", "message_id", "page_id", "{", "98765"].iter().any(|key| detail.contains(key)) {
            wrong.push(detail);
        }
    };
    check(Tools, "mcp__github__merge_pull_request", json!({"repo":"school","pull_number":98765,"title":"메뉴 정리"}), "합쳐", "변경 요청 합치기", "GitHub");
    check(Tools, "mcp__blog__delete_post", json!({"page_id":"98765","title":"지난 공지"}), "지워", "글 지우기", "블로그");
    check(Tools, "mcp__database__delete_record", json!({"table":"notes","filter":{"name":"연습"}}), "지워", "자료 지우기", "notes");
    check(Tools, "mcp__codex_apps__gmail_create_label", json!({"name":"동아리"}), "라벨을 만들어", "메일 라벨 만들기", "동아리");
    check(Outbox, "mcp__google_calendar__accept_invitation", json!({"summary":"도서 모임"}), "수락", "초대 수락하기", "도서 모임");
    check(Tools, "mcp__wordpress__publish_post", json!({"title":"첫 공지"}), "공개", "글 공개하기", "첫 공지");
    check(Tools, "mcp__notion__create_page", json!({"title":"연습장"}), "만들어", "페이지 만들기", "노션");
    check(Tools, "mcp__gmail__add_label", json!({"message_id":"98765","label":"공지"}), "붙여", "메일에 라벨 붙이기", "공지");
    for (kind, cmd, question, step, target) in [
        (Send, "gh pr close 32", "닫아", "변경 요청 닫기", "32"),
        (System, "schtasks /create /tn morning /tr notify /sc daily", "만들어", "예약 작업 만들기", "morning"),
        (Web, "wget https://example.org/news.pdf", "파일을 받아", "파일 받기", "news.pdf"),
        (Command, "docker run --name preview sample", "실행", "개발용 프로그램 실행하기", "sample"),
        (Command, "docker build -t sample .", "만들어", "프로그램 실행 환경 만들기", "sample"),
        (Command, "docker rm preview", "지워", "개발용 프로그램 지우기", "preview"),
        (Command, "docker system prune", "지워", "쓰지 않는 개발 자료 지우기", "쓰지 않는"),
        (Command, "tar -czf notes.tar.gz notes", "압축", "압축 파일 만들기", "notes.tar.gz"),
        (Command, "tar -xf notes.tar -C work", "풀어", "압축 풀기", "notes.tar"),
        (Command, "git tag v2", "붙여", "버전에 이름 붙이기", "v2"),
        (Command, "git tag -d old", "지워", "버전 이름 지우기", "old"),
        (Command, "git stash drop stash@{0}", "지워", "임시 보관한 변경 내용 지우기", "최근에 보관한 내용"),
        (Send, "git push origin --delete old", "지워", "저장소의 코드 버전 지우기", "old"),
        (Command, "git checkout -b new", "만들어", "새 코드 버전 만들기", "new"),
        (Command, "npm run build", "만들어", "앱 만들기", ""),
        (Command, "sqlite3 records.db 'DELETE FROM notes WHERE id=7'", "지워", "자료 지우기", "notes"),
        (Command, "psql -d archive -c 'DROP TABLE notes'", "지워", "자료 표 지우기", "notes"),
    ] {
        check(kind, "Bash", json!({"command":cmd}), question, step, target);
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn details_show_the_request_without_internal_keys_or_numbers() {
    let mut wrong = Vec::new();
    let letter = crate::lastask::letter(&json!({"message_id":"98765","reply_to":"a@example.org","options":{"name":"안내"}}));
    if !letter.contains("답장 받을 주소") || letter.contains('{') || letter.contains("98765") {
        wrong.push(letter);
    }
    let data = json!({"query":"DELETE FROM notes WHERE old = true", "page_id":"hidden", "nested":[{"name":"지난 공지","no":98765}]});
    let expanded = whole("mcp__db__execute_sql", &data);
    assert!(expanded.contains("실행할 명령") && expanded.contains("지난 공지"), "{expanded}");
    assert!(!["검색어", "98765", "page_id", "hidden", "{", "["].iter().any(|s| expanded.contains(s)));
    let db = card(&unix(), Kind::Tools, "mcp__db__execute_sql", data, "", "");
    assert!(db.text.contains("조건에 맞는 자료") && db.line.contains("notes"));
    let long = "학년별 회의에서 나온 제안과 안내문에 빠진 항목이 있는지 원문과 비교해서 확인하기";
    if named(long) != long {
        wrong.push(named(long));
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn related_actions_keep_their_own_names() {
    let g = unix();
    for (command, expected) in [
        ("git -C workspace push origin :gone", "저장소의 코드 버전 지우기"),
        ("git branch --delete old", "코드 버전 지우기"),
        ("git stash clear", "임시 보관한 변경 내용 모두 지우기"),
        ("git switch -c topic", "새 코드 버전 만들기"),
        ("git tag --list", "버전 이름 보기"),
        ("git rm --cached example.txt", "기록할 파일에서 제외하기"),
        ("git rm old.txt", "파일을 지우고 기록에서 제외하기"),
        ("docker run --rm -e ENV=test demo", "개발용 프로그램 실행하기"),
        ("docker image rm sample", "프로그램 실행 환경 지우기"),
        ("docker volume prune", "쓰지 않는 개발 자료 지우기"),
        ("tar -tf old.tar", "압축 파일 목록 보기"),
        ("gh pr edit 14 --title news", "변경 요청 수정하기"),
        ("gh pr reopen 14", "변경 요청 다시 열기"),
        ("gh issue delete 20", "문제 지우기"),
        ("npm run test", "테스트 실행하기"),
        ("sqlite3 book.db 'delete from notes;'", "자료 모두 지우기"),
        ("psql -c 'DROP DATABASE old'", "데이터베이스 지우기"),
        ("curl -o file.zip https://example.org/sample", "파일 받기"),
    ] {
        assert_eq!(doing::of(&g, "Bash", &json!({"command":command}), ""), expected, "{command}");
    }
    assert!(cmd(Kind::Web, "wget -O - https://example.org/").0.contains("읽어"));
    assert!(cmd(Kind::Web, "wget -O notes.txt https://example.org/").1.contains("notes.txt"));
    assert!(cmd(Kind::Command, "tar -xf notes.tar -C work").1.contains("work"));
    let task = card(&windows(), Kind::System, "PowerShell", json!({"command":"Register-ScheduledTask -TaskName Daily"}), "", "");
    assert!(task.text.contains("만들어") && task.line.contains("Daily"));
}

#[test]
fn old_and_new_tool_names_match_the_card() {
    for (tool, input, expected) in [
        ("mcp__codex_apps__github_merge_pull_request", json!({}), "변경 요청 합치기"),
        ("mcp__github__create_pull_request", json!({}), "변경 요청 만들기"),
        ("mcp__blog__create_post", json!({}), "글 만들기"),
        ("mcp__blog__create_post", json!({"status":"publish"}), "글 공개하기"),
        ("mcp__db__delete_data", json!({}), "자료 지우기"),
        ("mcp__notion__delete_page", json!({}), "페이지 지우기"),
        ("mcp__gmail__remove_label", json!({}), "메일에서 라벨 떼기"),
        ("mcp__gmail__delete_label", json!({}), "메일 라벨 지우기"),
        ("mcp__gmail__modify_message", json!({"addLabelIds":["Label_123"]}), "메일에 라벨 붙이기"),
        ("mcp__calendar__respond_to_invitation", json!({"responseStatus":"declined"}), "초대 거절하기"),
        ("mcp__calendar__rsvp", json!({"response":"accepted"}), "초대 수락하기"),
    ] {
        let step = doing::of(&unix(), tool, &input, "연결된 도구 사용하기");
        assert_eq!(step, expected, "{tool}");
        if input == json!({}) {
            assert_eq!(doing::recorded_tool(tool), Some(expected));
        }
    }
    assert_eq!(named("연결된 도구 'blog' 쓰기 (delete_post)"), "글 지우기");
    assert_eq!(named("mcp__github__merge_pull_request"), "변경 요청 합치기");
    assert_eq!(named(&"단계 ".repeat(40)), crate::threads::text::step_name(&"단계 ".repeat(40)));
}
