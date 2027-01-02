//! 연결된 서비스의 동작 하나를 질문과 진행 제목에 함께 쓴다. 허용 등급은 services가 정한다.
use super::*;

type Words = (&'static str, &'static str);

fn service(tool: &str) -> String {
    let mut name = tool.split("__").nth(1).unwrap_or("");
    if name == "codex_apps" {
        name = tool.split("__").nth(2).unwrap_or("").split(['_', '.']).next().unwrap_or("");
    }
    let lower = name.to_lowercase().replace(['-', ' '], "_");
    let name = lower.strip_prefix("claude_ai_").unwrap_or(&lower);
    let chat = targets::messenger(name);
    if !chat.is_empty() {
        return chat.into();
    }
    match name {
        "github" | "github_mcp_server" => "GitHub",
        "stripe" => "Stripe",
        "google_sheets" | "sheets" | "googlesheets" => "구글 시트",
        "google" if tool.contains("google_sheets") => "구글 시트",
        "google_drive" | "gdrive" | "drive" => "구글 드라이브",
        "home" | "home_assistant" | "homeassistant" | "hass" => "집 기기",
        "google_cloud_bigquery" | "bigquery" => "BigQuery",
        "gitlab" => "GitLab",
        "notion" => "노션",
        "blog" => "블로그",
        "wordpress" | "wp" => "워드프레스",
        "files" | "filesystem" => "파일 관리",
        "db" | "database" | "sql" => "데이터베이스",
        "supabase" => "Supabase",
        "postgres" | "postgresql" => "PostgreSQL",
        "gmail" => "Gmail",
        "calendar" | "gcal" => "캘린더",
        "google" | "google_calendar" if services::service(tool) == Some("캘린더") => "구글 캘린더",
        _ => return crate::store::scrub(&name.replace(['_', '-'], " "), 60),
    }
    .into()
}

fn mail(act: &str, input: &Value) -> Option<Words> {
    let add = ["addLabelIds", "add_label_ids", "add_labels"].iter().any(|k| truthy(&input[*k]));
    let remove = ["removeLabelIds", "remove_label_ids", "remove_labels"].iter().any(|k| truthy(&input[*k]));
    Some(match act {
        "create_filter" | "create_mail_filter" | "create_email_filter" | "add_filter" | "create_rule" | "create_message_rule" => {
            ("메일 분류 규칙 만들기", "메일 분류 규칙을 만들어도 될까요?")
        }
        "update_filter" | "modify_filter" | "update_rule" => ("메일 분류 규칙 바꾸기", "메일 분류 규칙을 바꿔도 될까요?"),
        "delete_filter" | "remove_filter" | "delete_rule" => ("메일 분류 규칙 지우기", "메일 분류 규칙을 지워도 될까요?"),
        "get_filter" | "list_filters" => ("메일 분류 규칙 보기", "메일 분류 규칙을 봐도 될까요?"),
        "spam" | "mark_spam" | "mark_as_spam" | "report_spam" | "move_to_spam" | "mark_message_as_spam" | "mark_thread_as_spam" => {
            ("스팸으로 표시하기", "메일을 스팸으로 표시해도 될까요?")
        }
        "not_spam" | "mark_not_spam" | "mark_as_not_spam" | "unspam" => ("스팸 표시 해제하기", "스팸 표시를 해제해도 될까요?"),
        "untrash" | "untrash_message" | "untrash_thread" | "restore_from_trash" | "untrash_email" | "restore_message" => {
            ("휴지통에서 메일 꺼내기", "휴지통에서 메일을 꺼내도 될까요?")
        }
        "trash" | "trash_message" | "trash_thread" | "move_to_trash" => ("메일을 휴지통으로 옮기기", "메일을 휴지통으로 옮겨도 될까요?"),
        "delete_draft" => ("메일 초안 지우기", "메일 초안을 지워도 될까요?"),
        "create_label" | "create_mail_label" => ("메일 라벨 만들기", "메일 라벨을 만들어도 될까요?"),
        "delete_label" => ("메일 라벨 지우기", "메일 라벨을 지워도 될까요?"),
        "list_labels" | "get_label" => ("메일 라벨 보기", "메일 라벨을 봐도 될까요?"),
        "label"
        | "label_email"
        | "label_thread"
        | "apply_labels"
        | "add_label"
        | "add_labels"
        | "add_label_to_message"
        | "add_labels_to_message"
        | "apply_label"
        | "label_message" => ("메일에 라벨 붙이기", "메일에 라벨을 붙여도 될까요?"),
        "remove_label" | "remove_labels" | "remove_label_from_message" | "remove_labels_from_message" => ("메일에서 라벨 떼기", "메일에서 라벨을 떼도 될까요?"),
        "modify_message"
        | "modify_thread"
        | "batch_modify_messages"
        | "modify_message_labels"
        | "update_message_labels"
        | "label_messages"
        | "set_labels"
        | "modify_thread_labels"
        | "modify_labels"
        | "update_labels"
        | "modify_label"
        | "update_label"
        | "rename_label" => match (add, remove) {
            (true, false) => ("메일에 라벨 붙이기", "메일에 라벨을 붙여도 될까요?"),
            (false, true) => ("메일에서 라벨 떼기", "메일에서 라벨을 떼도 될까요?"),
            _ => ("메일 라벨 바꾸기", "메일 라벨을 바꿔도 될까요?"),
        },
        "archive" | "archive_message" | "archive_thread" => ("메일 보관하기", "메일을 보관해도 될까요?"),
        "mark_as_read" | "mark_read" => ("읽은 메일로 표시하기", "읽은 메일로 표시해도 될까요?"),
        "mark_as_unread" | "mark_unread" => ("읽지 않은 메일로 표시하기", "읽지 않은 메일로 표시해도 될까요?"),
        _ => return None,
    })
}

fn calendar(act: &str, input: &Value) -> Option<Words> {
    let answer = first(input, &["response", "responseStatus", "response_status", "answer", "rsvp", "status"]).to_lowercase();
    let action = act.split('_').next()?;
    let response = match action {
        "accept" | "decline" | "reject" => action,
        "respond" | "reply" | "rsvp" | "answer" => &answer,
        _ if act.contains("response") || act.ends_with("_rsvp") => &answer,
        _ => return None,
    };
    Some(match response {
        "accept" | "accepted" | "yes" => ("초대 수락하기", "일정 초대를 수락해도 될까요?"),
        "decline" | "declined" | "reject" | "no" => ("초대 거절하기", "일정 초대를 거절해도 될까요?"),
        "tentative" | "maybe" => ("참석 미정으로 답하기", "참석 미정으로 답해도 될까요?"),
        _ => ("초대에 답하기", "일정 초대에 답해도 될까요?"),
    })
}

pub(in crate::permissions) fn words(tool: &str, input: &Value) -> Option<Words> {
    let act = services::act(tool);
    let act = [
        "github_",
        "notion_",
        "wordpress_",
        "wp_",
        "supabase_",
        "blog_",
        "database_",
        "gmail_",
        "google_calendar_",
        "stripe_",
        "google_sheets_",
        "sheets_",
        "slack_",
        "home_assistant_",
    ]
    .iter()
    .find_map(|prefix| act.strip_prefix(prefix))
    .unwrap_or(&act)
    .trim_start_matches('_');
    let low = tool.to_ascii_lowercase();
    if low.contains("sheets") || act.contains("sheet") {
        match act {
            "clear"
            | "clear_values"
            | "clear_sheet"
            | "clear_spreadsheet"
            | "clear_range"
            | "clear_cells"
            | "clear_sheet_range"
            | "clear_cell_values"
            | "batch_clear"
            | "batch_clear_values"
            | "clear_spreadsheet_values"
            | "spreadsheets_values_clear"
            | "clear_sheet_values"
            | "clear_sheet_contents"
            | "clear_contents"
            | "values_clear" => return Some(("시트 내용 비우기", "시트 내용을 비워도 될까요?")),
            "delete_sheet" | "remove_sheet" | "delete_worksheet" => return Some(("시트 지우기", "시트를 지워도 될까요?")),
            "delete_rows" | "delete_row" => return Some(("시트 행 지우기", "시트의 행을 지워도 될까요?")),
            "update_values" | "update_cells" | "update_range" | "update_sheet" | "batch_update_values" => {
                return Some(("시트 내용 바꾸기", "시트 내용을 바꿔도 될까요?"))
            }
            "append" | "append_values" | "append_rows" | "append_row" => return Some(("시트에 내용 추가하기", "시트에 내용을 추가해도 될까요?")),
            _ => {}
        }
    }
    match services::service(tool) {
        Some("메일") => return mail(act, input),
        Some("캘린더") => return calendar(act, input),
        Some(_) => return None,
        None => {}
    }
    Some(match act {
        "push_files" | "create_or_update_file" | "upload_file" | "update_file" | "create_file" | "put_file" | "create_or_update_file_contents"
            if low.contains("github") || low.contains("gitlab") || truthy(&input["repo"]) =>
        {
            ("저장소에 파일 올리기", "저장소에 파일을 올려도 될까요?")
        }
        "add_issue_comment"
        | "create_issue_comment"
        | "add_comment"
        | "create_comment"
        | "add_pull_request_comment"
        | "create_pull_request_review_comment"
        | "add_comment_to_pending_review"
        | "add_pull_request_review_comment" => ("댓글 달기", "댓글을 달아도 될까요?"),
        "approve_pull_request" | "approve_pr" => ("변경 요청 승인하기", "변경 요청을 승인해도 될까요?"),
        "create_pull_request_review" | "submit_pull_request_review" | "pull_request_review_write" | "review_pull_request" | "submit_review" => {
            match first(input, &["event", "review_event", "action"]).to_ascii_lowercase().as_str() {
                "approve" | "approved" => ("변경 요청 승인하기", "변경 요청을 승인해도 될까요?"),
                "request_changes" => ("수정 요청하기", "수정을 요청해도 될까요?"),
                "comment" => ("댓글 달기", "댓글을 달아도 될까요?"),
                _ if input["method"] == "delete_pending" => ("작성 중인 검토 지우기", "작성 중인 검토를 지워도 될까요?"),
                _ => ("변경 요청 검토하기", "변경 요청을 검토해도 될까요?"),
            }
        }
        "refund" | "create_refund" | "refund_payment" | "refund_charge" | "refund_payment_intent" | "create_payment_refund" => {
            ("결제 환불하기", "결제를 환불해도 될까요?")
        }
        "turn_on" | "turn_on_device" | "turn_on_light" if service(tool) == "집 기기" => ("집 기기 켜기", "집 기기를 켜도 될까요?"),
        "turn_off" | "turn_off_device" | "turn_off_light" if service(tool) == "집 기기" => ("집 기기 끄기", "집 기기를 꺼도 될까요?"),
        "update_page" | "edit_page" | "update_page_properties" | "patch_page" => ("페이지 수정하기", "페이지를 수정해도 될까요?"),
        "merge_pull_request" | "merge_pr" | "merge_merge_request" => ("변경 요청 합치기", "변경 요청을 합쳐도 될까요?"),
        "create_pull_request" | "open_pull_request" | "create_pr" => ("변경 요청 만들기", "변경 요청을 만들어도 될까요?"),
        "update_pull_request" | "edit_pull_request" => ("변경 요청 수정하기", "변경 요청을 수정해도 될까요?"),
        "close_pull_request" => ("변경 요청 닫기", "변경 요청을 닫아도 될까요?"),
        "create_issue" => ("문제 등록하기", "문제를 등록해도 될까요?"),
        "create_repository" => ("코드 저장소 만들기", "코드 저장소를 만들어도 될까요?"),
        "delete_repository" => ("코드 저장소 지우기", "코드 저장소를 지워도 될까요?"),
        "create_post" | "create_article" | "new_post" if st(&input["status"]) == "publish" || input["publish"] == true => {
            ("글 공개하기", "글을 공개해도 될까요?")
        }
        "publish_post" | "publish_article" | "publish" => ("글 공개하기", "글을 공개해도 될까요?"),
        "create_post" | "create_article" | "new_post" | "write_post" => ("글 만들기", "글을 만들어도 될까요?"),
        "delete_post" | "delete_posts" | "remove_post" | "delete_article" | "trash_post" => ("글 지우기", "글을 지워도 될까요?"),
        "update_post" | "edit_post" | "update_article" => ("글 수정하기", "글을 수정해도 될까요?"),
        "create_page" | "create_pages" | "new_page" => ("페이지 만들기", "페이지를 만들어도 될까요?"),
        "delete_page" | "delete_pages" | "remove_page" => ("페이지 지우기", "페이지를 지워도 될까요?"),
        "publish_page" => ("페이지 공개하기", "페이지를 공개해도 될까요?"),
        "delete_database" | "drop_database" => ("데이터베이스 지우기", "데이터베이스를 지워도 될까요?"),
        "delete_table" | "drop_table" => ("자료 표 지우기", "자료 표를 지워도 될까요?"),
        "create_database" => ("데이터베이스 만들기", "데이터베이스를 만들어도 될까요?"),
        "create_record" | "insert_row" | "add_record" | "create_item" => ("자료 추가하기", "자료를 추가해도 될까요?"),
        "delete_record"
        | "delete_records"
        | "delete_data"
        | "delete_item"
        | "delete_items"
        | "delete_document"
        | "delete_row"
        | "delete_rows"
        | "delete"
        | "delete_many"
        | "delete_entry"
        | "delete_entries"
        | "delete_block"
        | "remove_record"
        | "remove_data"
        | "delete_document_by_id" => ("자료 지우기", "자료를 지워도 될까요?"),
        "execute_sql" | "run_sql" | "execute_query" | "query" | "run_query" | "execute" | "write_query" | "sql" | "apply_migration" | "run_migration" => {
            let query = first(input, &["query", "sql", "statement", "migration", "sql_query"]);
            return operations::sql(query).map(|op| (op.step, op.question));
        }
        _ => return None,
    })
}

// 결제 도구가 보낸 정수는 통화의 최소 단위다. 통화를 모르면 원화나 달러로 단정하지 않는다.
fn amount(input: &Value) -> String {
    let currency = st(&input["currency"]).to_ascii_uppercase();
    let value = &input["amount"];
    let Some(n) = value.as_u64().or_else(|| st(value).parse().ok()) else {
        return crate::store::scrub(st(value), 50);
    };
    match currency.as_str() {
        "KRW" => format!("{n}원"),
        "JPY" | "VND" => format!("{n} {currency}"),
        "USD" | "EUR" | "GBP" | "CAD" | "AUD" | "CNY" => format!("{}.{:02} {currency}", n / 100, n % 100),
        _ => format!("{n} {currency}").trim().into(),
    }
}

fn reference(input: &Value) -> String {
    for key in ["pull_number", "pullNumber", "pr_number", "issue_number", "issueNumber", "number"] {
        let value = &input[key];
        if let Some(n) = value.as_u64().or_else(|| st(value).trim_start_matches('#').parse().ok()) {
            return format!("#{n}");
        }
    }
    String::new()
}

pub(super) fn unknown(tool: &str) -> Plain {
    Plain::new("연결한 도구를 써도 될까요?", rows(&[("도구", &service(tool))], ""), "내용")
}

pub(super) fn ask(tool: &str, input: &Value, kind: Kind) -> Option<Plain> {
    let (step, question) = words(tool, input)?;
    let read = |keys: &[&str]| crate::store::scrub(&one_line(first(input, keys)), 100);
    let mut target = read(&["summary", "subject", "title", "page_title", "post_title", "event_title", "eventName", "name", "url"]);
    if target.is_empty() {
        target = crate::store::scrub(first(&input["event"], &["summary", "title"]), 100);
    }
    let mut repo = read(&["repo", "repository"]);
    let owner = read(&["owner"]);
    if !owner.is_empty() && !repo.is_empty() && !repo.contains('/') {
        repo = format!("{owner}/{repo}");
    }
    let mut label = read(&["label", "label_name", "labelName"]);
    if label.is_empty() {
        label = ["labels", "label_names", "labelNames"]
            .iter()
            .flat_map(|k| input[*k].as_array())
            .flatten()
            .filter_map(Value::as_str)
            .map(|s| crate::store::scrub(s, 60))
            .take(5)
            .collect::<Vec<_>>()
            .join(", ");
    }
    let mut table = read(&["table", "table_name", "tableName", "database", "collection"]);
    if let Some(op) = operations::sql(first(input, &["query", "sql", "statement", "migration", "sql_query"])).filter(|op| op.step == step) {
        table = op.target;
    }
    if step.contains("분류 규칙") {
        let rule = &input["criteria"];
        let criteria = ["from", "to", "subject", "query"].iter().map(|k| crate::store::scrub(st(&rule[*k]), 100)).collect::<Vec<_>>();
        table = or(read(&["criteria", "filter", "from"]), &list(&criteria));
    } else if step.starts_with("시트") {
        let ranges = input["ranges"].as_array().into_iter().flatten().filter_map(Value::as_str).collect::<Vec<_>>().join(", ");
        table = or(read(&["range", "range_name", "a1_range", "cell_range"]), &crate::store::scrub(&ranges, 140));
        target = or(target, &read(&["sheet", "sheet_name", "sheetName", "spreadsheet_name"]));
        if target.is_empty() && table.is_empty() {
            target = targets::drive(tool, input);
        }
    } else if step.starts_with("집 기기") {
        table = read(&["device_name", "entity_name", "friendly_name", "device", "entity_id", "entityId"]);
        if let Some((_, name)) = table.split_once('.') {
            table = name.replace('_', " ");
        }
    }
    let mut file = read(&["path", "file_path", "filename"]);
    if file.is_empty() {
        file = list(
            &input["files"].as_array().into_iter().flatten().map(|f| crate::store::scrub(first(f, &["path", "filename", "name"]), 100)).collect::<Vec<_>>(),
        );
    }
    let number = if step.starts_with("변경 요청") || step.starts_with("문제") || step == "댓글 달기" || step == "수정 요청하기" {
        reference(input)
    } else {
        String::new()
    };
    let comment = if step == "댓글 달기" || step == "수정 요청하기" { quote(first(input, &["body", "comment", "text"])) } else { String::new() };
    let refund = step == "결제 환불하기";
    let mut money = String::new();
    if refund {
        money = amount(input);
        table = read(&["customer_name", "customer_email", "description", "payment", "payment_intent", "payment_intent_id", "charge", "charge_id"]);
    }
    let calendar = services::service(tool) == Some("캘린더");
    let desc = if calendar {
        "일정"
    } else if label.is_empty() && step.contains("라벨") && !input["name"].is_null() {
        "라벨"
    } else if step.starts_with("집 기기") || step.starts_with("시트") {
        "이름"
    } else {
        "제목"
    };
    let warning = match step {
        "변경 요청 합치기" => "원본 코드에 반영돼요.",
        "글 공개하기" | "페이지 공개하기" => "다른 사람이 볼 수 있어요.",
        "메일 라벨 지우기" => "메일은 그대로 남아요.",
        _ if calendar => "초대한 사람에게 답이 전달돼요.",
        _ if step.ends_with("지우기") => "되돌리기 어려워요.",
        _ => "",
    };
    let price = if matches!(st(&input["currency"]).to_ascii_lowercase().as_str(), "krw" | "jpy" | "vnd" | "usd" | "eur" | "gbp" | "cad" | "aud" | "cny") {
        "환불 금액"
    } else {
        "환불 금액(최소 단위)"
    };
    let field = if step.contains("분류 규칙") { "조건" } else { "대상" };
    let line = rows(
        &[
            ("도구", &service(tool)),
            ("저장소", &repo),
            ("대상", &number),
            (desc, &target),
            ("파일", &file),
            ("라벨", &label),
            (field, &table),
            (price, &money),
            ("내용", &comment),
        ],
        warning,
    );
    let p = Plain::new(question, line, "내용");
    let out = calendar
        || kind == Kind::Outbox
        || step.ends_with("공개하기")
        || refund
        || matches!(step, "변경 요청 합치기" | "변경 요청 승인하기" | "수정 요청하기" | "댓글 달기" | "저장소에 파일 올리기");
    Some(if out { p.out() } else { p })
}
