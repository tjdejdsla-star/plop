//! 연결된 도구의 이름 대신 요청에 실제로 적힌 파일과 받는 곳을 표시한다.
use super::*;
use crate::permissions::doing::tool_step;

fn value(input: &Value, keys: &[&str]) -> String {
    crate::store::scrub(&one_line(first(input, keys)), 200)
}

fn source(input: &Value) -> String {
    value(
        input,
        &[
            "source",
            "source_path",
            "sourcePath",
            "from",
            "old_path",
            "oldPath",
            "path",
            "file_path",
            "filePath",
            "directory",
            "directory_path",
            "directoryPath",
            "folder",
            "folder_path",
            "folderPath",
            "file",
            "filename",
            "file_name",
            "fileName",
            "name",
        ],
    )
}

pub(super) fn file(tool: &str, input: &Value) -> Option<Plain> {
    let path = source(input);
    let dest = value(input, &["destination", "destination_path", "destinationPath", "to", "target", "new_path", "newPath", "new_name", "newName"]);
    let (question, label, next, note) = match tool_step(tool)? {
        "파일 쓰기" => ("파일을 써도 될까요?", "파일", "", "같은 이름의 파일이 있으면 기존 내용을 덮어쓸 수 있어요."),
        "파일 만들기" => ("파일을 만들어도 될까요?", "파일", "", ""),
        "파일 고치기" => ("파일을 고쳐도 될까요?", "파일", "", ""),
        "파일 읽기" if !path.is_empty() => ("파일을 읽어도 될까요?", "파일", "", "읽기만 해요."),
        "폴더 내용 보기" => ("폴더 내용을 봐도 될까요?", "폴더", "", "읽기만 해요."),
        "폴더 만들기" => ("폴더를 만들어도 될까요?", "폴더", "", ""),
        "파일 옮기기" => ("파일을 옮겨도 될까요?", "파일", "옮길 곳", ""),
        "파일 복사하기" => ("파일을 복사해도 될까요?", "파일", "복사할 곳", ""),
        "파일 이름 바꾸기" => ("파일 이름을 바꿔도 될까요?", "파일", "이름", ""),
        "파일 지우기" => ("파일을 지워도 될까요?", "파일", "", "지우면 되돌리기 어려워요."),
        "폴더 지우기" => ("폴더를 지워도 될까요?", "폴더", "", "지우면 되돌리기 어려워요."),
        _ => return None,
    };
    let mut fields = vec![(label, path.as_str())];
    if !next.is_empty() {
        fields.push((next, dest.as_str()));
    }
    Some(Plain::new(question, rows(&fields, note), "내용"))
}

pub(super) fn detail(tool: &str, input: &Value) -> String {
    match tool_step(tool) {
        Some("파일 쓰기" | "파일 만들기") if !first(input, &["content", "text", "body"]).is_empty() && !source(input).is_empty() => {
            first(input, &["content", "text", "body"]).into()
        }
        Some("폴더 만들기" | "폴더 내용 보기" | "파일 읽기" | "파일 지우기" | "폴더 지우기") if !source(input).is_empty() => {
            String::new()
        }
        _ => detail::fields(tool, input, &[]).join("\n"),
    }
}

pub(super) fn drive(tool: &str, input: &Value) -> String {
    let keys = [
        "file_name",
        "fileName",
        "filename",
        "name",
        "title",
        "path",
        "file_path",
        "filePath",
        "webViewLink",
        "web_view_link",
        "file_url",
        "fileUrl",
        "url",
        "link",
    ];
    let file = &input["file"];
    for name in [value(input, &keys), value(file, &keys), value(input, &["file"])] {
        if !name.is_empty() {
            return name;
        }
    }
    let low = tool.to_lowercase();
    if !["google_drive", "googledrive", "gdrive", "google_docs", "google_sheets", "google_slides"].iter().any(|s| low.contains(s)) {
        return String::new();
    }
    let id = first(input, &["file_id", "fileId", "document_id", "documentId", "spreadsheetId", "presentationId", "id"]);
    let id = if id.is_empty() { st(&file["id"]) } else { id };
    if !id.is_empty() && id.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-') {
        return format!("https://drive.google.com/open?id={id}");
    }
    String::new()
}

pub(super) fn share(tool: &str, input: &Value, who: &str, file: &str, text: &str) -> Plain {
    let low = tool.to_lowercase();
    let place = if low.contains("onedrive") {
        "원드라이브"
    } else if low.contains("dropbox") {
        "드롭박스"
    } else if file.is_empty() && (low.contains("google") || low.contains("gdrive")) {
        "구글 드라이브"
    } else {
        ""
    };
    let account = people(&input["permission"], &["emailAddress", "email_address", "email"]);
    let who = if who.is_empty() { &account } else { who };
    let line = rows(&[("받는 사람", who), ("받는 곳", place), ("파일", file), ("보내는 내용", text)], "공유하면 다른 사람이 파일을 볼 수 있어요.");
    Plain::new("드라이브 파일을 공유해도 될까요?", line, "내용").out()
}

pub(super) fn messenger(low: &str) -> &'static str {
    let names = [
        ("slack", "슬랙"),
        ("teams", "팀즈"),
        ("discord", "디스코드"),
        ("telegram", "텔레그램"),
        ("kakao", "카카오톡"),
        ("whatsapp", "왓츠앱"),
        ("google_chat", "구글 채팅"),
    ];
    names.iter().find(|(key, _)| low.contains(key)).map_or("", |(_, title)| *title)
}

pub(super) fn place(tool: &str, input: &Value) -> String {
    let service = messenger(&tool.to_lowercase());
    let mut room = value(input, &["channel_name", "channelName", "room_name", "roomName", "channel_url", "channelUrl", "room_url"]);
    if room.is_empty() {
        room = value(&input["channel"], &["name", "url"]);
    }
    if room.is_empty() {
        let raw = value(input, &["channel", "room", "channel_id", "channelId", "chat_id", "room_id"]);
        if raw.starts_with('#') || raw.chars().any(|c| c.is_lowercase() || !c.is_ascii()) {
            room = raw;
        }
    }
    [service, room.as_str()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ")
}
