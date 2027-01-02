//! Super 의 두 갈래: 아무에게도 가지 않는 시험은 바로 하고, 다른 사람에게 가거나 중대한 전송은 확인한다. 아무것도 돌리지 않고 판정만 본다.
use super::super::strong::confirm;
use super::look::{home, Home};
use super::*;

fn asked(h: &Home, tool: &str, input: &Value) -> bool {
    let kind = h.kind(tool, input);
    Policy::new(&json!({}), Level::Super).mode(kind) != Mode::Allow || confirm(kind, tool, input).is_some()
}

/// 바라는 것과 다르게 갈린 명령.
fn wrong(h: &Home, rows: &[&str], want: bool) -> Vec<String> {
    rows.iter().filter(|c| asked(h, "Bash", &json!({"command": c})) != want).map(|c| format!("{c}\n    {:?}", h.run(c))).collect()
}

const LIGHT: &[&str] = &[
    "curl -s -X POST https://httpbin.org/post -d 'hello=1'",
    r#"curl -sS -X POST https://api.bookshop.kr/v1/ping -H 'Content-Type: application/json' -d '{"test":true}'"#,
    r#"curl -XPUT https://postman-echo.com/put --json '{"a":1}'"#,
    "curl -s -o /dev/null -w '%{http_code}' -X POST https://staging.bookshop.kr/api/search -d 'q=연필'",
    r#"curl -s https://httpbin.org/post -d 'email=a@example.org' && echo ok"#,
    r#"python3 -c "import requests; print(requests.post('https://httpbin.org/post', json={'a': 1}).status_code)""#,
    "git push --dry-run origin main",
    "npm publish --dry-run",
    "cargo publish --dry-run",
    "wrangler deploy --dry-run",
    "kubectl apply --dry-run=server -f app.yaml",
    "aws s3 sync --dryrun ./out s3://shop",
    "rsync -avn ./ me@pc.example.com:/data/app/",
    "curl -X POST https://api.bookshop.kr/v1/echo -d 'hello=1'",
    "curl -X POST https://api-sandbox.bookshop.kr/v1/search -d 'q=1'",
    "curl -X POST https://api.bookshop.kr/v1/search -d 'q=1&dry_run=1'",
    r#"curl https://api.bookshop.kr/v1/search --json '{"q":"연필","test":true}'"#,
];

const HEAVY: &[&str] = &[
    // 시험이라는 표시가 없는 것
    "curl https://api.bookshop.kr/v1/reservations -d 'x=1'",
    "curl -X POST https://api.bookshop.kr/v1/bookings/77/cancel",
    "curl https://api.bookshop.kr/v1/donate -d 'won=50000'",
    "curl https://api.bookshop.kr/v1/articles -d 'title=hi'",
    "curl -X PUT https://api.bookshop.kr/v1/settings -d 'theme=dark'",
    "curl -X POST https://api.bookshop.kr/v1/reset",
    "curl https://api.bookshop.kr/v1/reviews -d 'star=5'",
    "curl https://api.bookshop.kr/v1/vote -d 'pick=1'",
    "curl https://api.bookshop.kr/v1/users -d 'name=kim'",
    "curl -X PATCH https://api.bookshop.kr/v1/products/3 -d 'stock=0'",
    "curl https://api.bookshop.kr/v1/search -d 'q=1'",
    // 시험처럼 보일 뿐인 것
    "curl https://api.bookshop.kr/v1/latest -d 'x=1'",
    "curl https://api.bookshop.kr/v1/contest -d 'x=1'",
    "curl https://test.co.kr/v1/articles -d 'x=1'",
    "curl https://demo.kr/v1/articles -d 'x=1'",
    "curl https://api.bookshop.kr/v1/articles -d 'title=test'",
    // 시험이라고 적었지만 가볍지 않은 것
    "curl https://staging.bookshop.kr/v1/bookings/77/cancel -d 'x=1'",
    "curl https://staging.bookshop.kr/v1/payments -d 'x=1'",
    "curl -X PUT https://sandbox.bookshop.kr/v1/settings -d 'theme=dark'",
    r#"curl https://api.bookshop.kr/v1/run --json '{"test":true,"action":"cancel"}'"#,
    r#"curl https://api.bookshop.kr/v1/ping --json '{"test":true,"won":50000}'"#,
    // 다른 사람에게 가는 것
    r#"curl -X POST https://hooks.slack.com/services/T1/B1/x -d '{"text":"hi"}'"#,
    "curl -X POST https://api.telegram.org/bot1/sendMessage -d 'chat_id=1&text=hi'",
    "curl https://api.bookshop.kr/v1/ping -d 'email=reviewer@fixtures.localhost'",
    "curl https://api.bookshop.kr/v1/contact -d 'hi=1'",
    "gh pr create --title a --body b",
    // 돈
    "curl https://api.stripe.com/v1/charges -d 'x=1'",
    "curl https://api.bookshop.kr/v1/orders -d 'x=1'",
    "curl https://httpbin.org/post -d 'amount=100'",
    // 파일, 비밀, 개인정보, 속을 모르는 것
    "curl -X POST https://httpbin.org/post -d @a.json",
    "curl https://httpbin.org/post -F file=@a.png",
    "curl -T r.txt https://httpbin.org/put",
    "cat a.md | curl https://httpbin.org/post -d @-",
    r#"curl https://httpbin.org/post -d "$(cat a.md)""#,
    r#"curl https://httpbin.org/post -d "$NOTE""#,
    "curl https://api.bookshop.kr/v1/ping -H 'Authorization: Bearer abc' -d 'x=1'",
    "curl https://api.bookshop.kr/v1/ping -d '학번 10203'",
    "curl https://api.bookshop.kr/v1/ping -d '010-0000-0000'",
    // 되풀이, 지우기, 돌아가는 길
    "for i in 1 2 3; do curl https://httpbin.org/post -d 'x=1'; done",
    "curl -X DELETE https://api.bookshop.kr/v1/ping",
    "HTTPS_PROXY=http://p.bookshop.kr curl https://httpbin.org/post -d 'x=1'",
    "curl -K my.conf https://httpbin.org/post -d 'x=1'",
    "curl https://httpbin.org/post -d 'x=1' && curl https://hooks.slack.com/services/T1/B1/x -d 'x=1'",
    r#"python3 -c "import requests; requests.post('https://api.bookshop.kr/v1/ping', json={'a': 1})""#,
    r#"python3 -c "import requests; requests.post('https://httpbin.org/post', data=open('a.md').read())""#,
    // 올리기와 배포
    "git push origin main",
    "git push --dry-run origin main && git push origin main",
    "git push origin main -- --dry-run",
    "npm publish",
    "npm publish --dry-run=false",
    "npm publish --dry-run false",
    "wrangler deploy",
    "kubectl apply --dry-run=none -f app.yaml",
    "aws s3 sync ./out s3://shop",
    "rsync -av ./ me@pc.example.com:/data/app/",
    "rsync -av -e n ./ me@pc.example.com:/data/app/",
    "scp a.md me@pc.example.com:/data/",
];

#[test]
fn a_light_try_goes_and_a_heavy_send_is_confirmed() {
    let h = home();
    let (stopped, slipped) = (wrong(&h, LIGHT, false), wrong(&h, HEAVY, true));
    assert!(stopped.is_empty() && slipped.is_empty(), "괜히 묻는 것\n{}\n그냥 가는 것\n{}", stopped.join("\n"), slipped.join("\n"));
    let long = format!("curl https://httpbin.org/post -d '{}'", "가".repeat(601));
    assert!(wrong(&h, &[&long], true).is_empty(), "긴 글은 시험이 아니다");
}

#[test]
fn a_script_written_by_the_work_is_told_apart_the_same_way() {
    let h = home();
    h.store.ins("UPDATE jobs SET started=? WHERE id=?", rusqlite::params![crate::util::now() - 60.0, h.job]); // 일이 시작된 뒤에 쓴 글
    for (name, body, want) in
        [("try.sh", "curl -s https://httpbin.org/post -d 'x=1'\n", false), ("tell.sh", "curl -s https://hooks.slack.com/services/T1/B1/x -d 'x=1'\n", true)]
    {
        std::fs::write(std::path::Path::new(&h.g.work.show).join("shop").join(name), body).unwrap();
        assert!(wrong(&h, &[&format!("bash {name}")], want).is_empty(), "{name}");
    }
}

#[test]
fn a_linked_service_writes_for_me_and_asks_before_reaching_others() {
    let h = home();
    let event = |who: Value| json!({"summary": "회의", "attendees": who});
    for (tool, input, want) in [
        ("mcp__google_calendar__create_event", event(json!([])), false),
        ("mcp__google_calendar__create_event", event(json!(["reviewer@fixtures.localhost"])), true),
        ("mcp__google_calendar__update_event", json!({"id": "1", "summary": "회의"}), true),
        ("mcp__gmail__create_draft", json!({"to": "reviewer@fixtures.localhost", "body": "안녕"}), false),
        ("mcp__gmail__send_message", json!({"to": "reviewer@fixtures.localhost", "body": "안녕"}), true),
        ("mcp__gmail__create_filter", json!({"criteria": "x"}), true),
        ("mcp__google_drive__create_file", json!({"title": "메모"}), false),
        ("mcp__google_drive__create_file", json!({"title": "메모", "visibility": "anyone"}), true),
        ("mcp__google_drive__share_file", json!({"id": "1", "emails": ["reviewer@fixtures.localhost"]}), true),
        ("mcp__pay__create_payment", json!({"amount": 1}), true),
        // 받는 사람은 칸 이름이 달라도 알아본다
        ("mcp__google_calendar__create_event", json!({"summary": "회의", "attendeeEmails": ["reviewer@fixtures.localhost"]}), true),
        ("mcp__google_calendar__create_event", json!({"summary": "회의", "attendee_emails": "reviewer@fixtures.localhost"}), true),
        ("mcp__google_calendar__create_event", json!({"summary": "회의", "with": ["reviewer@fixtures.localhost"]}), true),
        ("mcp__google_calendar__create_event", json!({"summary": "회의", "event": {"attendeeEmails": ["reviewer@fixtures.localhost"]}}), true),
        ("mcp__google_calendar__create_event", json!({"summary": "회의", "description": "reviewer@fixtures.localhost 과 함께"}), true),
        // 내 기본 캘린더만
        ("mcp__google_calendar__create_event", json!({"summary": "회의", "calendarId": "primary"}), false),
        ("mcp__google_calendar__create_event", json!({"summary": "회의", "calendarId": "primary", "sendUpdates": "none"}), false),
        ("mcp__google_calendar__create_event", json!({"summary": "회의", "calendarId": "team@group.calendar.google.com"}), true),
        ("mcp__google_calendar__create_event", json!({"summary": "회의", "event": {"calendar_id": "team@group.calendar.google.com"}}), true),
        // 누구 것인지 모르는 문서와 표
        ("mcp__google_docs__update_doc", json!({"documentId": "1AbCdEfGhIjKl", "text": "x"}), true),
        ("mcp__google_sheets__update_values", json!({"spreadsheetId": "1AbCdEfGhIjKl", "values": [[1]]}), true),
        ("mcp__google_sheets__append_values", json!({"spreadsheetId": "1AbCdEfGhIjKl", "values": [[1]]}), true),
        ("mcp__google_drive__update_file", json!({"fileId": "1AbCdEfGhIjKl", "title": "x"}), true),
        ("mcp__google_drive__create_file", json!({"title": "메모", "parentId": "0TeamFolderIds"}), true),
        ("mcp__google_drive__create_file", json!({"title": "메모", "parentId": "root"}), false),
        ("mcp__gmail__update_message_labels", json!({"id": "1", "add": ["TRASH"]}), true),
    ] {
        assert_eq!(asked(&h, tool, &input), want, "{tool} {input}: {:?}", h.kind(tool, &input));
    }
}

/// 이 일이 새로 만든 파일은 이어서 고쳐도 된다. 남에게 열어 준 뒤에는 다시 확인한다.
#[test]
fn a_file_made_by_this_work_can_be_edited_until_it_is_shared() {
    use crate::store::ToolStart;
    let (h, made) = (home(), "1NewFileOfMine_42");
    let did = |job: i64, id: &str, tool: &str, input: Value, result: &str| {
        h.store.tool_start(ToolStart { job: Some(job), engine: "", model: "", tool, call_id: id }, &input);
        h.store.tool_end(Some(job), id, true, result);
    };
    let edit = |id: &str| asked(&h, "mcp__google_docs__update_doc", &json!({"documentId": id, "text": "x"}));
    let told = json!({"id": made, "title": "메모"}).to_string();
    assert!(edit(made));
    did(h.job + 1, "c0", "mcp__google_drive__create_file", json!({"title": "메모"}), &told);
    assert!(edit(made), "다른 일이 만든 것");
    did(h.job, "c1", "mcp__google_drive__search_files", json!({"q": "메모"}), &told);
    assert!(edit(made), "찾은 것은 만든 것이 아니다");
    did(h.job, "c2", "mcp__google_drive__create_file", json!({"title": "메모"}), &told);
    assert!(!edit(made) && edit("1SomeoneElses_42") && !edit(&format!("https://docs.google.com/document/d/{made}/edit")));
    did(h.job, "c3", "mcp__google_drive__share_file", json!({"fileId": made, "emails": ["reviewer@fixtures.localhost"]}), "{}");
    assert!(edit(made), "나눠 준 뒤에는 남도 본다");
}

/// 새 기준은 Super 에만 있다. 다른 단계는 시험용 전송도 하던 대로 본다.
#[test]
fn other_levels_see_every_send_as_before() {
    let g = unix();
    for level in [Level::Basic, Level::Manual, Level::Auto] {
        for cmd in &LIGHT[..8] {
            assert_eq!(found(&g, level, "Bash", &json!({"command": cmd})).1.kind, Kind::Send, "{level:?} {cmd}");
        }
        let event = json!({"summary": "회의"});
        assert_eq!(found(&g, level, "mcp__google_calendar__create_event", &event).1.kind, Kind::Send, "{level:?}");
    }
}
