//! 묻지 않고 지나간 동작을 진행 화면의 말로 바꾼다: "웹 페이지 만들려고", "글꼴이 있는지 보려고".
use super::card::{explain, host, plain_say};
use super::classify::{path_of, shell_of, READS, WRITES};
use super::kinds::Kind;
use super::place::Ground;
use super::services::{self, Level};
use super::shell::{progs, scan, Shell};
use crate::util::{cut, one_line, st};
use serde_json::Value;

/// 메일과 일정의 단계에는 주소, 제목, 검색어가 들어가지 않는다. 허용 여부는 services에서 따로 정한다.
pub(super) fn service_step(tool: &str, input: &Value) -> Option<&'static str> {
    let service = services::service(tool)?;
    let act = services::act(tool);
    let prefixes = ["plop_gmail_", "plop_drive_", "gmail_", "google_calendar_", "calendar_", "google_drive_"];
    let act = prefixes.iter().find_map(|p| act.strip_prefix(p)).unwrap_or(&act);
    let act = act.replace('_', "");
    Some(match (service, act.as_str()) {
        ("메일", "send" | "sendmessage" | "sendmail" | "sendemail" | "senddraft") => "메일 보내기",
        ("메일", "reply" | "replyall" | "replytomessage" | "replytoemail" | "replyemail" | "replytothread") => "메일 답장하기",
        ("메일", "forward" | "forwardmessage" | "forwardemail" | "forwardemails" | "forwardthread") => "메일 전달하기",
        ("메일", "draft" | "createdraft" | "createemaildraft" | "draftemail" | "savedraft" | "createdraftreply") => "메일 초안 저장하기",
        ("메일", "updatedraft" | "modifydraft" | "editdraft") => "메일 초안 고치기",
        ("메일", "listdrafts" | "getdrafts") => "메일 초안 목록 보기",
        ("메일", "readdraft" | "getdraft") => "메일 초안 읽기",
        ("메일", "search" | "searchmail" | "searchmessages" | "searchemails" | "searchemailids" | "searchthreads" | "findmessages" | "findemails") => {
            "메일 찾기"
        }
        ("메일", "list" | "listmessages" | "listemails" | "listthreads") => "메일 목록 보기",
        (
            "메일",
            "read"
            | "readmessage"
            | "getmessage"
            | "getthread"
            | "readthread"
            | "reademail"
            | "reademailthread"
            | "batchreademail"
            | "batchreademailthreads"
            | "getemail"
            | "fetchmessage",
        ) => "메일 읽기",
        ("메일", "readattachment" | "getattachment") => "첨부 파일 읽기",
        ("메일", "downloadattachment" | "downloadattachments") => "첨부 파일 받기",
        ("메일", "deletemessage" | "deletemessages" | "deletethread" | "deleteemail" | "deleteemails") => "메일 지우기",
        ("메일", "archiveemails") => "메일 보관하기",
        ("메일", "applylabelstoemails" | "bulklabelmatchingemails") => "메일에 라벨 붙이기",
        ("메일", "batchmodifyemail" | "setlabelcolor") => "메일 라벨 바꾸기",
        ("메일", "listsendingaddresses") => "보내는 주소 보기",
        ("메일", "getprofile") => "메일 계정 보기",
        ("캘린더", "list" | "listevents" | "getevents" | "listcalendarevents") => "일정 목록 보기",
        ("캘린더", "search" | "searchevents" | "findevents" | "searchcalendarevents") => "일정 찾기",
        ("캘린더", "getevent" | "readevent" | "getcalendarevent") => "일정 보기",
        ("캘린더", "listcalendars" | "getcalendars") => "캘린더 목록 보기",
        ("캘린더", "freebusy" | "getfreebusy" | "queryfreebusy" | "findfreetime" | "checkavailability") => "빈 시간 찾기",
        ("캘린더", "deleteevent" | "removeevent" | "deletecalendarevent") => "일정 지우기",
        ("캘린더", "invite" | "sendinvitation" | "inviteattendees") => "일정 초대 보내기",
        (
            "캘린더",
            "createevent"
            | "makeevent"
            | "addevent"
            | "insertevent"
            | "quickadd"
            | "createcalendarevent"
            | "updateevent"
            | "patchevent"
            | "modifyevent"
            | "updatecalendarevent"
            | "saveevent",
        ) => match services::of(tool, input) {
            Some((_, Level::Out)) => "일정 초대 보내기",
            _ if matches!(act.as_str(), "updateevent" | "patchevent" | "modifyevent" | "updatecalendarevent") => "일정 고치기",
            _ if act == "saveevent" => "일정 저장하기",
            _ => "일정 만들기",
        },
        ("드라이브", "share" | "sharefile" | "sharedocument") => "파일 공유하기",
        ("드라이브", "upload" | "uploadfile") => "파일 올리기",
        ("드라이브", "read" | "getfile") => "파일 읽기",
        ("드라이브", "search") => "파일 찾기",
        ("드라이브", "list") => "파일 목록 보기",
        ("드라이브", "createdocument" | "createspreadsheet" | "createpresentation") => "파일 만들기",
        ("드라이브", act) => return file_step(act),
        _ => return None,
    })
}

/// 입력값이 없는 예전 기록에도 같은 이름을 쓴다.
pub(crate) fn tool_step(tool: &str) -> Option<&'static str> {
    step_for(tool, &Value::Null)
}

/// 읽기와 변경이 섞인 동작을 읽기로 잘못 표시하지 않도록 전체 이름을 맞춘다.
pub(crate) fn step_for(tool: &str, input: &Value) -> Option<&'static str> {
    if let Some((step, _)) = super::plain::actions::words(tool, input) {
        return Some(step);
    }
    if let Some(step) = service_step(tool, input) {
        return Some(step);
    }
    let act = tool.rsplit("__").next()?.rsplit(['.', ':']).next()?;
    Some(match act.to_ascii_lowercase().replace(['-', '_'], "").as_str() {
        "listposts" | "getposts" | "listarticles" | "wplistposts" => "글 목록 보기",
        "searchposts" | "findposts" | "searcharticles" => "글 찾기",
        "getpost" | "readpost" | "getarticle" => "글 읽기",
        "listpages" | "getpages" => "페이지 목록 보기",
        "searchpages" | "searchpage" | "findpages" | "findpage" => "페이지 찾기",
        "getpage" | "readpage" => "페이지 읽기",
        _ if services::speaks(tool) && services::service(tool).is_none() => "메시지 보내기",
        act => return file_step(act),
    })
}

fn file_step(act: &str) -> Option<&'static str> {
    Some(match act {
        "ls" | "listdir" | "listdirectory" | "readdir" | "listdirectorywithsizes" | "listfolder" => "폴더 내용 보기",
        "listfiles" => "파일 목록 보기",
        "findfiles" | "searchfiles" => "파일 찾기",
        "readfile" | "readtextfile" | "readmultiplefiles" => "파일 읽기",
        "writefile" | "writetextfile" | "savefile" => "파일 쓰기",
        "createfile" | "newfile" => "파일 만들기",
        "editfile" | "updatefile" | "patchfile" => "파일 고치기",
        "movefile" => "파일 옮기기",
        "copyfile" => "파일 복사하기",
        "renamefile" => "파일 이름 바꾸기",
        "createdirectory" | "makedirectory" | "createfolder" | "mkdir" => "폴더 만들기",
        "deletefile" | "removefile" => "파일 지우기",
        "deletedirectory" | "removedirectory" | "deletefolder" => "폴더 지우기",
        _ => return None,
    })
}

/// 예전 카드는 서비스 이름과 동작을 한 줄에 적었다. 대상 경로나 검색어는 진행 제목에 넣지 않는다.
pub(crate) fn recorded_tool(text: &str) -> Option<&'static str> {
    if let Some(rest) = text.strip_prefix("연결된 도구 '") {
        let (service, tail) = rest.split_once("' 쓰기")?;
        let act = tail.trim_start().strip_prefix('(').and_then(|t| t.split_once(')')).map(|(a, _)| a);
        let step = act.and_then(|a| tool_step(&format!("mcp__{service}__{a}")).or_else(|| tool_step(a)));
        return Some(step.unwrap_or("연결된 도구 사용하기"));
    }
    if text.starts_with("mcp__") {
        return Some(tool_step(text).unwrap_or("연결된 도구 사용하기"));
    }
    if !text.bytes().all(|c| c.is_ascii_alphanumeric() || b"_.:-".contains(&c)) {
        return None;
    }
    tool_step(text)
}

fn generic(tool: &str, what: &str) -> bool {
    !tool.is_empty() && (what == tool || what.is_empty() || matches!(what, "연결된 도구 사용하기" | "도구 실행하기") || what.starts_with("연결된 도구 '"))
}

/// 구체적인 설명은 보존하고 도구 이름만 남은 옛 기록을 바꾼다.
pub(super) fn action<'a>(tool: &str, what: &'a str) -> &'a str {
    if generic(tool, what) {
        let fallback = if tool.starts_with("mcp__") { "연결된 도구 사용하기" } else { "도구 실행하기" };
        return tool_step(tool).or_else(|| recorded_tool(what)).unwrap_or(fallback);
    }
    what
}

/// 일의 기록에 남길, 하려는 일. 진행 화면에 그대로 나가므로 파일 주소와 도구 이름은 넣지 않는다. what 은 카드의 글.
pub fn of(g: &Ground, tool: &str, input: &Value, what: &str) -> String {
    let s = |k: &str| input[k].as_str().unwrap_or("").trim();
    let (kind, name) = crate::talk::thing(&path_of(input).replace('\\', "/"));
    match tool {
        "Write" if name.starts_with('‘') || ["문서", "코드"].contains(&name.as_str()) => format!("{name} 쓰려고"),
        "Write" => format!("{name} 만들려고"),
        _ if WRITES.contains(&tool) => format!("{name} 고치려고"),
        "Glob" | "Grep" => "파일을 찾으려고".into(),
        "LS" => "폴더 내용 보기".into(),
        _ if READS.contains(&tool) => match kind {
            "photo" | "video" => format!("{name} 보려고"),
            "sound" => format!("{name} 들으려고"),
            _ => format!("{name} 읽으려고"),
        },
        "WebSearch" if s("query").is_empty() => "인터넷에서 찾아보려고".into(),
        "WebSearch" => format!("‘{}’ 찾아보려고", cut(&one_line(s("query")), 40)),
        "WebFetch" => match host(s("url")) {
            h if h.is_empty() => "웹 페이지 읽으려고".into(),
            h => format!("{h} 읽으려고"),
        },
        _ if shell_of(tool, input).is_some() && plain_say(s("description")).is_empty() => {
            let does = explain(g, Kind::Command, tool, input);
            let does: Vec<&str> = does["does"].as_array().into_iter().flatten().map(st).collect();
            deed(&does).unwrap_or_else(|| look(shell_of(tool, input).unwrap_or(Shell::Bash), s("command"))).into()
        }
        _ if tool.starts_with("mcp__") && generic(tool, what) => step_for(tool, input).unwrap_or_else(|| action(tool, what)).into(),
        _ if tool.starts_with("mcp__") => super::plain::actions::words(tool, input).map_or(what, |v| v.0).into(),
        _ => action(tool, what).into(),
    }
}

/// 준비하거나 치우는 일. 다른 일을 함께 하면 그것이 이름이 된다.
const SMALL: [&str; 6] = ["폴더 만들기", "파일 쓰기", "파일 복사하기", "파일 옮기기", "임시 파일 지우기", "파일 권한 바꾸기"];

/// 설명 없이 돌린 명령이 하는 일 가운데 가장 큰 것의 이름. 뒤에 붙은 파일 주소는 뗀다.
fn deed(does: &[&str]) -> Option<&'static str> {
    let names: Vec<&'static str> = does.iter().filter_map(|d| named(d)).collect();
    names.iter().find(|n| !SMALL.contains(n)).or(names.first()).copied()
}

/// 카드의 풀이 한 줄 → 과정에 적을 이름. 하는 일을 알 수 없는 줄이면 None.
fn named(line: &str) -> Option<&'static str> {
    use super::labels::{GIT_WORDS, PROG_WORDS, RUN_WORDS};
    const OWN: [(&str, &str); 17] = [
        ("지우기: 임시 파일", "임시 파일 지우기"),
        ("지우기", "파일 지우기"),
        ("옮기기", "파일 옮기기"),
        ("복사하기", "파일 복사하기"),
        ("이름 바꾸기", "파일 이름 바꾸기"),
        ("새로 만들기", "파일 쓰기"),
        ("파일 쓰기", "파일 쓰기"),
        ("폴더 만들기", "폴더 만들기"),
        ("바로 가기 만들기", "바로 가기 만들기"),
        ("열기", "파일이나 앱 열기"),
        ("설치", "프로그램 설치"),
        ("프로그램 끄기", "프로그램 끄기"),
        ("인터넷에서 읽기", "인터넷에서 읽기"),
        ("인터넷으로 보내기", "인터넷으로 보내기"),
        ("코드 실행하기", "코드 실행하기"),
        ("직접 작성한 코드 실행하기", "코드 실행하기"),
        ("코드 기록 다루기", "코드 기록 다루기"),
    ];
    const HERE: [&str; 2] = [pc!("이 PC 안의 주소 확인하기"), pc!("이 PC 안의 주소로 보내기")];
    let act = line.split(": ").next().unwrap_or(line);
    let own = OWN.iter().find(|(l, _)| *l == line).or_else(|| OWN.iter().find(|(l, _)| *l == act)).map(|(_, name)| *name);
    let known =
        || GIT_WORDS.iter().chain(RUN_WORDS).chain(PROG_WORDS).map(|(_, w)| *w).chain(HERE).chain(super::labels::EXTRA.iter().copied()).find(|w| *w == act);
    own.or_else(known)
}

/// 읽기만 하는 명령의 이름. 무엇을 하는지 모르면 모른다고 넓게 적는다.
fn look(sh: Shell, cmd: &str) -> &'static str {
    let Some(res) = scan(sh, cmd) else { return "컴퓨터에서 작업하기" };
    let quiet = |n: &str| progs::has(progs::QUIET, n) || progs::has(progs::WRAPPERS, n);
    let Some(p) = res.progs.iter().find(|p| !quiet(&p.name)) else { return "컴퓨터에서 확인하기" };
    match p.name.as_str() {
        _ if !progs::reads(p) => "컴퓨터에서 작업하기",
        "grep" | "egrep" | "fgrep" | "rg" | "ag" | "find" | "fd" | "mdfind" | "findstr" | "select-string" | "where" | "which" => "파일 찾아보기",
        "cat" | "sed" | "head" | "tail" | "awk" | "less" | "nl" | "bat" | "jq" | "type" | "get-content" => "파일 읽기",
        "ls" | "dir" | "tree" | "du" | "eza" | "get-childitem" => "폴더 확인하기",
        "git" => "코드 기록 확인하기",
        "ps" | "pgrep" | "lsof" | "top" | "tasklist" | "get-process" => "실행 중인 프로그램 확인하기",
        _ => "컴퓨터에서 확인하기",
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::unix;
    use super::*;
    use serde_json::json;

    /// 준비하고 치우는 일보다 정말 하는 일이 이름이 되고, 내부 이름이나 주소는 나오지 않는다.
    #[test]
    fn a_command_is_named_after_its_biggest_work() {
        let g = unix();
        let rows = [
            ("mkdir -p out && python3 make.py", "코드 실행하기"),
            ("F=$(mktemp); curl -s https://example.com/a > \"$F\"; rm \"$F\"", "인터넷에서 읽기"),
            ("rm -rf build", "파일 지우기"),
            ("mkdir -p out", "폴더 만들기"),
            ("cargo build", "앱 만들기"),
            ("git -C ~/Work/x push", "코드 저장소에 올리기"),
            ("git worktree prune", "쓰지 않는 작업 폴더 기록 지우기"),
            ("npm install", "프로그램 설치"),
            ("curl -s http://127.0.0.1:8787/health", pc!("이 PC 안의 주소 확인하기")),
            ("q --fast", "프로그램 실행하기"),
            ("lsof -i :8787", "실행 중인 프로그램 확인하기"),
            ("cd a; cat b.md | head -5", "파일 읽기"),
        ];
        for (cmd, name) in rows {
            assert_eq!(of(&g, "Bash", &json!({"command": cmd}), ""), name, "{cmd}");
        }
        assert_eq!(crate::testing::without_english(rows.map(|r| r.1)), [""; 0]);
    }

    #[test]
    fn service_actions_work_for_each_connector_and_for_old_records() {
        let g = unix();
        for (tool, step) in [
            ("mcp__gmail__send_message", "메일 보내기"),
            ("mcp__plop__plop_gmail_send", "메일 보내기"),
            ("plop_gmail_send", "메일 보내기"),
            ("mcp__codex_apps__gmail_send_draft", "메일 보내기"),
            ("mcp__codex_apps__gmail__create_draft", "메일 초안 저장하기"),
            ("mcp__claude_ai_Gmail__search_threads", "메일 찾기"),
            ("mcp__codex_apps__gmail.search_email_ids", "메일 찾기"),
            ("mcp__gmail__list_messages", "메일 목록 보기"),
            ("mcp__gmail__readEmail", "메일 읽기"),
            ("mcp__google_calendar__create_event", "일정 만들기"),
            ("mcp__calendar__list-events", "일정 목록 보기"),
            ("mcp__codex_apps__google_calendar__update_event", "일정 고치기"),
            ("mcp__claude_ai_Google_Calendar__find_events", "일정 찾기"),
            ("mcp__google_drive__share_file", "파일 공유하기"),
            ("mcp__chat__send_message", "메시지 보내기"),
            ("mcp__gmail__delete_and_list_messages", "연결된 도구 사용하기"),
            ("mcp__calendar__delete_and_list_events", "연결된 도구 사용하기"),
        ] {
            assert_eq!(recorded_tool(tool), Some(step), "{tool}");
            assert_eq!(of(&g, tool, &json!({}), tool), step);
            assert_eq!(action(tool, "연결된 도구 사용하기"), step);
        }
        let source = include_str!("doing.rs").split("pub(crate) fn tool_step(").next().unwrap();
        let labels = crate::testing::korean_in(source).into_iter().filter(|s| s.ends_with('기'));
        let all = labels.flat_map(|s| [crate::threads::text::going(s.strip_suffix('기').unwrap()), s]);
        assert_eq!(crate::testing::without_english(all), Vec::<String>::new());
    }

    #[test]
    fn only_tool_names_are_replaced() {
        let g = unix();
        let input = json!({});
        let service = "메일 보기: 모임 공지";
        assert_eq!(of(&g, "mcp__gmail__list_messages", &input, service), service);
        let words = [
            ("list_posts", "글 목록 보기"),
            ("searchPosts", "글 찾기"),
            ("get_post", "글 읽기"),
            ("list-pages", "페이지 목록 보기"),
            ("wiki.search_pages", "페이지 찾기"),
            ("getPage", "페이지 읽기"),
            ("list_directory_with_sizes", "폴더 내용 보기"),
            ("list_files", "파일 목록 보기"),
            ("search_files", "파일 찾기"),
            ("read_text_file", "파일 읽기"),
            ("mcp__blog__delete_and_list_posts", "연결된 도구 사용하기"),
            ("unknown_tool", "도구 실행하기"),
        ];
        for (tool, name) in words {
            assert_eq!(of(&g, tool, &input, tool), name);
        }
        let labels = words.into_iter().flat_map(|(_, name)| [name.to_string(), crate::threads::text::going(name.strip_suffix('기').unwrap())]);
        assert_eq!(crate::testing::without_english(labels), [""; 0]);
    }

    /// 표에 새 말을 더해도 영어가 빠지지 않는다.
    #[test]
    fn every_label_has_english() {
        use super::super::labels::{GIT_WORDS, PROG_WORDS, RUN_WORDS};
        let all = GIT_WORDS.iter().chain(RUN_WORDS).chain(PROG_WORDS).map(|(_, w)| *w).chain(super::super::labels::EXTRA.iter().copied());
        assert_eq!(crate::testing::without_english(all), [""; 0]);
    }
}
