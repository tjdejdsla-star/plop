//! 질문만 맞아도 단추나 펼친 내용이 다르면 무슨 일인지 알 수 없다.
use super::*;
use crate::permissions::{card as explain, doing};
use crate::store::{memory_store, NewAsk};

fn shown(kind: Kind, tool: &str, input: Value) -> Value {
    let g = unix();
    let p = card(&g, kind, tool, input.clone(), "", "");
    let mut more = Value::Object(explain::explain(&g, kind, tool, &input));
    more["plain"] = p.json();
    let s = memory_store();
    let id = s.add_ask(NewAsk { tool: Some(tool.into()), input, more, ..NewAsk::default() });
    crate::turn::card::of(&s, &s.ask(id).unwrap())
}

#[test]
fn filter_approval_names_the_condition_and_comments_name_the_action() {
    let c = shown(Kind::Tools, "mcp__gmail__create_filter", json!({"criteria":{"from":"a@example.org"}}));
    assert_eq!(c["text"], "메일 분류 규칙을 만들어도 될까요?", "{c}");
    assert_eq!(c["line"], "도구: Gmail\n조건: a@example.org");
    assert_eq!(c["acts"][0]["label"], "허용");
    let c = shown(Kind::Tools, "mcp__github__add_issue_comment", json!({"issue_number":12,"body":"thanks"}));
    assert_eq!(c["acts"][0]["label"], "댓글 달기");
    assert!(st(&c["line"]).contains("#12") && st(&c["line"]).contains("thanks"));
}

#[test]
fn scheduled_deletion_and_remote_commands_name_the_action() {
    let clear = shown(Kind::System, "Bash", json!({"command":"crontab -r"}));
    let ssh = shown(Kind::Send, "Bash", json!({"command":"ssh studio.example.org 'date'"}));
    assert!(st(&clear["text"]).contains("예약 작업을 모두 지울까요?"), "{clear}");
    assert_eq!(clear["acts"][0]["label"], "지우기");
    assert!(st(&clear["line"]).contains("되돌릴 수 없어요."));
    assert_eq!(ssh["text"], "다른 컴퓨터에서 명령을 실행할까요?");
    assert_eq!(ssh["acts"][0]["label"], "실행");
    assert_eq!(ssh["line"], "접속할 컴퓨터: studio.example.org");
    assert_eq!(ssh["acts"][0]["call"]["body"]["after"], 5);
}

#[test]
fn linked_files_name_both_ends_and_unknown_requests_can_be_opened() {
    let write = shown(Kind::Tools, "mcp__files__write_file", json!({"path":"모임/공지.txt","content":"금요일 모임"}));
    let mv = shown(Kind::Tools, "mcp__files__move_file", json!({"source":"공지.txt","destination":"모임/공지.txt"}));
    let dir = shown(Kind::Tools, "mcp__files__create_directory", json!({"path":"모임"}));
    let other = shown(Kind::Tools, "mcp__files__custom", json!({"path":"공지.txt","query":"모임 날짜"}));
    assert!(st(&write["text"]).contains("파일을 써") && st(&write["line"]).contains("공지.txt"));
    assert!(st(&write["detail"]).contains("금요일 모임"));
    assert_eq!(mv["text"], "파일을 옮겨도 될까요?");
    assert!(st(&mv["line"]).contains("파일: 공지.txt\n옮길 곳: 모임/공지.txt"));
    assert_eq!(dir["text"], "폴더를 만들어도 될까요?");
    assert_eq!(dir["line"], "폴더: 모임");
    assert!(st(&other["detail"]).contains("모임 날짜") && st(&other["detail"]).contains("공지.txt"));
    assert!(st(&other["detail"]).contains("검색어") && st(&other["detail"]).contains("파일 위치"));
    for c in [write, mv, dir, other] {
        assert!(!st(&c["line"]).contains("files"));
    }
}

#[test]
fn messages_and_shares_identify_the_destination() {
    let chat = shown(Kind::Outbox, "mcp__slack__send_message", json!({"channel":"C08ABCDEF","text":"금요일에 만나요."}));
    let share = shown(Kind::Outbox, "mcp__google_drive__share_file", json!({"file_id":"ABC123","emailAddress":"club@example.com"}));
    assert!(st(&chat["line"]).contains("슬랙"));
    assert!(st(&share["line"]).contains("drive.google.com") && st(&share["line"]).contains("club@example.com"));
}

#[test]
fn progress_and_questions_use_the_same_plain_words() {
    let rows = [
        ("git merge news", "나눠 둔 코드 합치기"),
        ("npm run lint", "코드 실행하기"),
        ("python3 notes.py", "코드 실행하기"),
        ("docker run demo", "개발용 프로그램 실행하기"),
        ("docker push workshop/demo", "프로그램 실행 환경 올리기"),
        ("ssh studio.example.org date", "다른 컴퓨터에서 명령 실행하기"),
        ("crontab -r", "예약 작업 모두 지우기"),
    ];
    let got = rows.map(|(cmd, _)| doing::of(&unix(), "Bash", &json!({"command":cmd}), ""));
    let push = shown(Kind::Send, "Bash", json!({"command":"docker push workshop/demo"}));
    assert_eq!(got, rows.map(|(_, label)| label));
    assert!(!st(&push["text"]).contains("도커"));
    assert!(st(&push["text"]).contains("올릴까요?"));
}

#[test]
fn schedule_changes_and_connections_do_not_all_mean_the_same_thing() {
    let all = cmd(Kind::System, "crontab -u worker -ir");
    assert!(all.0.contains("모두 지워") && all.1.contains("worker"));
    assert!(!cmd(Kind::System, "crontab -e").0.contains("지워"));
    assert_eq!(cmd(Kind::System, "crontab -l").0, "예약 작업을 봐도 될까요?");
    let task = |command| say(&windows(), Kind::System, "PowerShell", json!({"command":command}), "");
    let one = task("schtasks /Delete /TN Daily /F");
    assert_eq!(one.0, "예약 작업을 지워도 될까요?");
    assert!(one.1.contains("Daily"));
    assert!(task("schtasks /DELETE /TN * /F").0.contains("모두 지워"));
    assert!(task("Unregister-ScheduledTask -TaskName Daily").0.contains("지워"));
    assert!(task("schtasks /Change /TN Daily /Disable").0.contains("꺼도"));
    for command in ["ssh -p 2222 -i key me@studio.example.org 'echo a@b'", "plink -P 2222 studio.example.org date"] {
        let c = cmd(Kind::Send, command);
        assert!(c.0.contains("명령을 실행") && c.1 == "접속할 컴퓨터: studio.example.org", "{c:?}");
    }
    let login = shown(Kind::Send, "Bash", json!({"command":"ssh -J jump studio.example.org"}));
    assert_eq!(login["acts"][0]["label"], "접속");
    assert_eq!(login["line"], "접속할 컴퓨터: studio.example.org");
}

#[test]
fn different_file_fields_and_sensitive_details() {
    let copy = shown(Kind::Tools, "mcp__files__copyFile", json!({"sourcePath":"a.txt","destinationPath":"b.txt"}));
    assert_eq!(copy["line"], "파일: a.txt\n복사할 곳: b.txt");
    let dir = shown(Kind::Tools, "mcp__files__create_folder", json!({"folderPath":"모임/자료"}));
    assert_eq!(dir["line"], "폴더: 모임/자료");
    let other = shown(Kind::Tools, "mcp__files__check", json!({"query":"모임","options":{"password":"hidden","access_token":"secret-test"}}));
    let body = st(&other["detail"]);
    assert!(body.contains("모임") && body.contains("[가림]") && !body.contains("hidden") && !body.contains("secret-test"));
    assert_eq!(doing::recorded_tool("연결된 도구 'files' 쓰기 (move_file)"), Some("파일 옮기기"));
    assert_eq!(doing::tool_step("mcp__files__create_directory"), Some("폴더 만들기"));
    assert_eq!(doing::tool_step("mcp__files__write_file"), Some("파일 쓰기"));
}

#[test]
fn use_real_names_first_and_do_not_make_links_for_other_services() {
    let chat = shown(Kind::Outbox, "mcp__slack__chat_postMessage", json!({"channel":"C078901","channelName":"#알림","text":"공지"}));
    assert!(st(&chat["line"]).contains("슬랙 · #알림"));
    let drive = "mcp__codex_apps__google_drive__share_file";
    let share = shown(Kind::Outbox, drive, json!({"fileId":"ABC","fileName":"일정.pdf","permission":{"emailAddress":"club@example.com"}}));
    let line = st(&share["line"]);
    assert!(line.contains("파일: 일정.pdf") && line.contains("club@example.com") && !line.contains("drive.google.com"));
    let dropbox = shown(Kind::Outbox, "mcp__dropbox__share_file", json!({"file_id":"ABC","recipient":"club@example.com"}));
    assert!(st(&dropbox["line"]).contains("드롭박스") && !st(&dropbox["line"]).contains("drive.google.com"));
}

#[test]
fn destructive_actions_and_invitation_responses_label_both_buttons() {
    for (kind, tool, input, expected) in [
        (Kind::Outbox, "mcp__calendar__accept_invitation", json!({"summary":"회의"}), "수락"),
        (Kind::Outbox, "mcp__calendar__decline_invitation", json!({"summary":"회의"}), "거절"),
        (Kind::Tools, "mcp__blog__delete_post", json!({"title":"옛 글"}), "지우기"),
        (Kind::Tools, "mcp__github__merge_pull_request", json!({"repo":"demo"}), "합치기"),
        (Kind::Command, "Bash", json!({"command":"docker rm demo"}), "지우기"),
        (Kind::Command, "Bash", json!({"command":"psql -c 'DROP TABLE notes'"}), "지우기"),
        (Kind::Send, "Bash", json!({"command":"gh pr close 32"}), "닫기"),
    ] {
        let c = shown(kind, tool, input);
        assert_eq!(c["acts"][0]["label"], expected, "{c}");
        assert_eq!(c["acts"][1]["label"], "그만두기", "{c}");
    }
}
