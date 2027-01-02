//! 연결 도구와 메일의 추가 항목을 같은 글로 보여 준다. 본문과 제목은 사용자가 쓴 그대로 둔다.
use super::*;

fn label(key: &str, db: bool) -> &'static str {
    match key {
        "path" | "filepath" => "파일 위치",
        "source" => "원래 위치",
        "destination" => "새 위치",
        "query" if !db => "검색어",
        "query" | "sql" | "command" | "statement" => "실행할 명령",
        "content" | "body" | "text" | "message" | "description" | "value" => "내용",
        "name" | "displayname" => "이름",
        "title" | "subject" | "summary" => "제목",
        "url" | "link" | "webviewlink" => "주소",
        "repo" | "repository" | "repositoryname" => "저장소",
        "owner" => "소유자",
        "branch" | "base" | "head" => "코드 버전",
        "filename" | "file" => "파일",
        "replyto" => "답장 받을 주소",
        "from" | "sender" => "보내는 계정",
        "to" | "recipients" => "받는 사람",
        "email" | "emailaddress" | "address" => "메일 주소",
        "label" | "labels" | "labelname" | "labelnames" => "라벨",
        "addlabelids" => "붙일 라벨",
        "removelabelids" => "뗄 라벨",
        "channel" | "channelname" | "room" => "대화방",
        "database" | "db" => "데이터베이스",
        "table" | "tablename" => "표",
        "filter" | "where" | "condition" | "criteria" => "조건",
        "range" | "ranges" | "cellrange" => "범위",
        "sheet" | "sheetname" => "시트",
        "amount" => "금액",
        "currency" => "통화",
        "reason" => "이유",
        "mergemethod" => "합치는 방법",
        "event" => "동작",
        "status" => "상태",
        "page" => "페이지",
        "date" => "날짜",
        "start" => "시작",
        "end" => "끝",
        _ => "추가 내용",
    }
}

fn field(key: &str, value: &Value, db: bool, out: &mut Vec<String>) {
    let key = key.to_ascii_lowercase().replace(['-', '_'], "");
    if key.ends_with("id") || key.ends_with("number") || key.ends_with("ids") && !key.ends_with("labelids") {
        return;
    }
    match value {
        Value::Array(a) => {
            for item in a {
                field(&key, item, db, out);
            }
        }
        Value::String(s) if matches!(key.as_str(), "html" | "bodyhtml" | "htmlbody") => {
            let text = crate::reading::html::mail_text(s);
            if !text.trim().is_empty() {
                out.push(format!("본문: {text}"));
            }
        }
        Value::Object(m) => {
            for (k, v) in m {
                field(k, v, db, out);
            }
        }
        Value::String(s) if !s.trim().is_empty() && !s.trim().chars().all(|c| c.is_numeric() || c == '#') => {
            if key.ends_with("labelids") && s.starts_with("Label_") {
                return;
            }
            let sql = s.split_whitespace().next().is_some_and(|word| {
                matches!(word.to_ascii_lowercase().as_str(), "select" | "insert" | "delete" | "update" | "drop" | "alter" | "truncate" | "create" | "with")
            });
            let name = label(&key, db || sql);
            let value = match (key.as_str(), s.as_str()) {
                ("mergemethod", "squash") => "변경 기록을 하나로 합치기",
                ("mergemethod", "merge") => "변경 기록을 유지하며 합치기",
                ("mergemethod", "rebase") => "변경 기록을 순서대로 적용하기",
                ("reason", "requested_by_customer") => "고객 요청",
                ("reason", "duplicate") => "중복 결제",
                ("event", "APPROVE") => "승인",
                ("event", "REQUEST_CHANGES") => "수정 요청",
                ("event", "COMMENT") => "댓글",
                _ => s,
            };
            out.push(format!("{name}: {value}"));
        }
        Value::Bool(b) => out.push(format!("{}: {}", label(&key, db), if *b { "예" } else { "아니요" })),
        _ => {}
    }
}

pub(crate) fn fields(tool: &str, input: &Value, skip: &[(&str, &str)]) -> Vec<String> {
    let db = ["database", "sqlite", "postgres", "mysql", "supabase", "__db__", "sql"].iter().any(|k| tool.to_ascii_lowercase().contains(k));
    let mut lines = Vec::new();
    let filtered;
    let data = if let Some(map) = input.as_object().filter(|_| !skip.is_empty()) {
        filtered =
            Value::Object(map.iter().filter(|(key, _)| !skip.iter().any(|(k, _)| key.as_str() == *k)).take(20).map(|(k, v)| (k.clone(), v.clone())).collect());
        &filtered
    } else {
        input
    };
    field("", &crate::store::request_preview(data), db, &mut lines);
    lines
}
