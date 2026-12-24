//! 받은 사진·소리·영상·문서를 작업실/첨부/날짜/ 에 두고 [첨부] 글로 만든다(server/server.py save_files). 다시 보여 주는 주소도 여기.
use super::docs;
use crate::http::FileReply;
use crate::prelude::*;
use base64::Engine;
use regex::Regex;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

/// 받은 글 끝에 붙는 첨부 덩어리의 머리
pub const MARK: &str = "\n\n[첨부]\n";
const MOST: usize = 10;
const MAX_FILE: usize = 20 * 1024 * 1024;
const MAX_VIDEO: usize = 70 * 1024 * 1024;
const LOOK: &str = "\n(사진은 Read 도구로 그 파일을 열어 내용을 직접 보고 처리한다.)";
const NOT_HEARD: &str = pc!("없음 (화면에서 받아쓰지 못했다. 이 PC 에는 음성 받아쓰기 도구가 없으니, 듣지 못했다고 솔직히 말한다)");
const NOT_SEEN: &str = pc!("\n  이 PC 에서는 영상의 장면을 뽑지 못한다. 직접 열어 볼 수 없으면 영상을 보지 못했다고 솔직히 말한다.");
const NO_TEXT: &str = "\n  뽑은 글: 없음 (이 형식에서는 글을 뽑지 못했다. 직접 열 수 있으면 열어 보고, 열 수 없으면 열지 못했다고 솔직히 말한다)";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Picture,
    Sound,
    Video,
    Paper,
}

/// 받는 종류: (MIME, 갈래, 확장자)
const TYPES: [(&str, Kind, &str); 32] = [
    ("image/jpeg", Kind::Picture, "jpg"),
    ("image/png", Kind::Picture, "png"),
    ("image/webp", Kind::Picture, "webp"),
    ("image/gif", Kind::Picture, "gif"),
    ("audio/webm", Kind::Sound, "webm"),
    ("audio/mp4", Kind::Sound, "m4a"),
    ("audio/x-m4a", Kind::Sound, "m4a"),
    ("audio/m4a", Kind::Sound, "m4a"),
    ("audio/aac", Kind::Sound, "aac"),
    ("audio/mpeg", Kind::Sound, "mp3"),
    ("audio/wav", Kind::Sound, "wav"),
    ("audio/x-wav", Kind::Sound, "wav"),
    ("audio/ogg", Kind::Sound, "ogg"),
    ("video/mp4", Kind::Video, "mp4"),
    ("video/quicktime", Kind::Video, "mov"),
    ("video/x-m4v", Kind::Video, "m4v"),
    ("application/pdf", Kind::Paper, "pdf"),
    ("text/plain", Kind::Paper, "txt"),
    ("text/markdown", Kind::Paper, "md"),
    ("text/csv", Kind::Paper, "csv"),
    ("application/vnd.openxmlformats-officedocument.wordprocessingml.document", Kind::Paper, "docx"),
    ("application/vnd.openxmlformats-officedocument.presentationml.presentation", Kind::Paper, "pptx"),
    ("application/vnd.openxmlformats-officedocument.spreadsheetml.sheet", Kind::Paper, "xlsx"),
    ("application/x-hwp", Kind::Paper, "hwp"),
    ("application/haansofthwp", Kind::Paper, "hwp"),
    ("application/vnd.hancom.hwp", Kind::Paper, "hwp"),
    ("application/vnd.hancom.hwpx", Kind::Paper, "hwpx"),
    ("application/hwp+zip", Kind::Paper, "hwpx"),
    ("application/rtf", Kind::Paper, "rtf"),
    ("text/rtf", Kind::Paper, "rtf"),
    ("application/msword", Kind::Paper, "doc"),
    ("application/vnd.ms-excel", Kind::Paper, "csv"), // 윈도우는 엑셀이 깔리면 csv 를 이 이름으로 보낸다
];
/// 종류를 뭉뚱그려 온 것은 이름의 확장자로 가린다.
const LOOSE: [&str; 5] = ["", "application/octet-stream", "binary/octet-stream", "application/zip", "application/x-zip-compressed"];

fn kind_of(f: &Value) -> Option<(Kind, &'static str)> {
    let typ = st(&f["type"]).split(';').next().unwrap_or("").trim().to_lowercase();
    let ext = st(&f["name"]).rsplit_once('.').map(|(_, e)| e.to_lowercase()).unwrap_or_default();
    if LOOSE.contains(&typ.as_str()) {
        return TYPES.iter().find(|(_, k, e)| *k == Kind::Paper && *e == ext).map(|(_, k, e)| (*k, *e));
    }
    if typ == "application/vnd.ms-excel" && ext != "csv" {
        return None;
    }
    TYPES.iter().find(|(t, _, _)| *t == typ).map(|(_, k, e)| (*k, *e))
}

struct File {
    kind: Kind,
    ext: &'static str,
    raw: Vec<u8>,
    said: String,
}

fn check(f: &Value) -> Result<File, Bad> {
    if !f.is_object() {
        return bad(400, "첨부 형식이 맞지 않아요.");
    }
    let Some((kind, ext)) = kind_of(f) else {
        return bad(415, "사진, 영상, 음성, 문서(pdf·한글·워드·엑셀·파워포인트·글) 파일만 첨부할 수 있어요.");
    };
    let Ok(raw) = base64::engine::general_purpose::STANDARD.decode(st(&f["data"])) else {
        return bad(400, "첨부 파일을 읽지 못했어요.");
    };
    match raw.len() {
        0 => bad(400, "첨부 파일이 비어 있어요."),
        n if kind == Kind::Video && n > MAX_VIDEO => bad(413, "영상 하나는 70MB 까지예요. 짧게 잘라 보내 주세요."),
        n if kind != Kind::Video && n > MAX_FILE => bad(413, "첨부 파일 하나는 20MB 까지예요."),
        _ => Ok(File { kind, ext, raw, said: one_line(st(&f["transcript"])) }),
    }
}

/// 받은 첨부를 저장하고 (글 끝에 붙일 [첨부] 덩어리, 개수)를 준다. 이름은 여기서 정하고 받은 이름은 쓰지 않는다.
pub fn save(files: &Value) -> Result<(String, usize), Bad> {
    let list = files.as_array().filter(|l| !l.is_empty());
    let Some(list) = list else { return Ok((String::new(), 0)) };
    if list.len() > MOST {
        return bad(400, "첨부는 한 번에 10개까지예요.");
    }
    // 하나라도 틀리면 아무것도 남기지 않는다
    let got = list.iter().map(check).collect::<Result<Vec<_>, _>>()?;
    let at = now();
    let dir = conf::attach_dir().join(day(at));
    let stamp = fmt("%H%M%S", at);
    let mut lines = vec![];
    for (i, f) in got.iter().enumerate() {
        let path = free_name(&dir, &format!("{stamp}-{}", i + 1), f.ext);
        if let Err(e) = write_file(&path, &f.raw) {
            note!("첨부를 저장하지 못했어요: {e}");
            return bad(500, "첨부를 저장하지 못했어요. 작업 폴더에 쓸 수 있는지 확인해 주세요.");
        }
        lines.push(line(f, &path));
    }
    Ok((format!("{MARK}{}{LOOK}", lines.join("\n")), got.len()))
}

/// 이 컴퓨터에서 찾은 그림을 첨부 폴더로 베껴 와 첨부 덩어리를 만든다. (자리, 그 그림을 이르는 말)
pub fn bring_in(found: &[(PathBuf, String)]) -> Option<String> {
    let at = now();
    let (dir, stamp) = (conf::attach_dir().join(day(at)), fmt("%H%M%S", at));
    let copy = |(i, (from, say)): (usize, &(PathBuf, String))| {
        let to = free_name(&dir, &format!("{stamp}-{}", i + 1), &ext(from));
        std::fs::create_dir_all(&dir).and_then(|()| std::fs::copy(from, &to)).ok()?;
        Some(format!("- 사진: {}\n  {say}", to.display()))
    };
    let lines: Vec<String> = found.iter().enumerate().filter_map(copy).collect();
    (!lines.is_empty()).then(|| format!("{MARK}{}{LOOK}\n(사용자가 말한 최근 그림을 plop 이 찾아 붙인 것이다.)", lines.join("\n")))
}

fn free_name(dir: &Path, stem: &str, ext: &str) -> PathBuf {
    let taken = |s: &str| std::fs::read_dir(dir).into_iter().flatten().flatten().any(|e| e.file_name().to_string_lossy().starts_with(&format!("{s}.")));
    let name = std::iter::once(stem.to_string()).chain((2..).map(|k| format!("{stem}-{k}"))).find(|s| !taken(s)).unwrap_or_default();
    dir.join(format!("{name}.{ext}"))
}

fn line(f: &File, path: &Path) -> String {
    let at = path.display();
    match f.kind {
        Kind::Picture => format!("- 사진: {at}"),
        Kind::Sound => format!("- 음성: {at}\n  받아쓴 글: {}", if f.said.is_empty() { NOT_HEARD } else { &f.said }),
        Kind::Video => format!("- 영상: {at}{NOT_SEEN}"),
        Kind::Paper => format!("- 문서: {at}{}", paper(f.ext, path)),
    }
}

/// 문서 줄 아래에 붙일 말. 글을 뽑았으면 옆에 .txt 로 두고 그 자리를 알려 준다.
fn paper(ext: &str, path: &Path) -> String {
    if ext == "pdf" {
        return "\n  (PDF 는 그 파일을 직접 열어 읽는다.)".into();
    }
    let text = docs::extract(path);
    let n = text.chars().count();
    if n == 0 {
        return NO_TEXT.into();
    }
    if matches!(ext, "txt" | "md" | "csv") {
        return format!("\n  뽑은 글: {} (약 {n}자)", path.display());
    }
    let side = PathBuf::from(format!("{}.txt", path.display()));
    match write_file(&side, text.as_bytes()) {
        Ok(()) => format!("\n  뽑은 글: {} (약 {n}자. 글만 뽑은 것이라 표와 그림의 모양은 빠져 있다)", side.display()),
        Err(_) => "\n  뽑은 글: 없음 (글을 뽑았지만 저장하지 못했다)".into(),
    }
}

/// 받아 둔 사진과 영상의 자리. 이름만 보고 정하고 디스크에는 아직 묻지 않는다(까닭은 paths).
fn place(day: &str, name: &str) -> Option<PathBuf> {
    static DAY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\d{4}-\d{2}-\d{2}$").unwrap());
    static NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\d{6}-\d+(?:-\d+)?(?:-frame-[1-4]\.jpg|\.(?:jpg|png|webp|gif|mp4|mov|m4v))$").unwrap());
    (DAY.is_match(day) && NAME.is_match(name)).then(|| conf::attach_dir().join(day).join(name.replace("-frame-", "-장면-")))
}

/// GET /att/날짜/이름. 받아 둔 사진과 영상만 내준다.
pub(super) fn show(_: &A, rq: &Rq) -> Res {
    let (day, name) = (rq.s(0), rq.s(1));
    let there = place(day, name).filter(|p| std::fs::symlink_metadata(p).is_ok_and(|m| m.is_file()));
    let Some(path) = there else { return bad(404, "첨부를 찾지 못했어요.") };
    let (ctype, cache) = match name.rsplit('.').next().unwrap_or("") {
        "mov" => ("video/quicktime".to_string(), None),
        "mp4" | "m4v" => ("video/mp4".to_string(), None),
        "jpg" => ("image/jpeg".to_string(), Some("private, max-age=86400")),
        ext => (format!("image/{ext}"), Some("private, max-age=86400")),
    };
    let headers = cache.map(|c| ("cache-control", c.to_string())).into_iter().collect();
    Ok(Reply::File(FileReply { path, ctype, headers }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn b64(raw: &[u8]) -> String {
        base64::engine::general_purpose::STANDARD.encode(raw)
    }

    #[test]
    fn a_kind_comes_from_the_type_or_the_name() {
        assert_eq!(kind_of(&json!({"type": "image/png; x=1"})), Some((Kind::Picture, "png")));
        assert_eq!(kind_of(&json!({"type": "application/octet-stream", "name": "보고서.HWPX"})), Some((Kind::Paper, "hwpx")));
        assert_eq!(kind_of(&json!({"type": "", "name": "a.exe"})), None);
        assert_eq!(kind_of(&json!({"type": "application/x-msdownload", "name": "a.pdf"})), None);
    }

    #[test]
    fn bad_files_are_refused_with_a_reason() {
        let code = |v: Value| save(&v).unwrap_err().code;
        assert_eq!(code(json!(["x"])), 400);
        assert_eq!(code(json!([{"type": "image/png", "data": "%%"}])), 400);
        assert_eq!(code(json!([{"type": "image/png", "data": ""}])), 400);
        assert_eq!(code(json!([{"type": "font/ttf", "data": b64(b"x")}])), 415);
        assert_eq!(code(json!(vec![json!({}); 11])), 400);
        assert_eq!(save(&Value::Null).unwrap(), (String::new(), 0));
    }

    #[test]
    fn only_a_picture_we_named_ourselves_has_a_place() {
        assert!(place("2026-01-02", "101112-1.png").is_some() && place("2026-01-02", "101112-1-2-frame-3.jpg").is_some());
        for (day, name) in [(r"\\evil\share", "101112-1.png"), ("2026-01-02", r"\\evil\a.png"), ("..", "101112-1.png"), ("2026-01-02", "101112-1.png:x")] {
            assert_eq!(place(day, name), None, "{day} {name}");
        }
    }
}
