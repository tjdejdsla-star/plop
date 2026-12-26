//! 받은 사진·소리·영상·문서를 작업실/첨부/날짜/ 에 두고 [첨부] 글로 만든다(server/server.py save_files). 다시 보여 주는 주소도 여기.
use crate::http::FileReply;
use crate::listen;
use crate::prelude::*;
use crate::result::files::Found;
use crate::result::light;
use crate::taken::{self, clean, docs, ext_of, up};
use base64::Engine;
use regex::Regex;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

/// 받은 글 끝에 붙는 첨부 덩어리의 머리
pub const MARK: &str = "\n\n[첨부]\n";
const MOST: usize = 10;
const LOOK: &str = "\n(사진은 Read 도구로 그 파일을 열어 내용을 직접 보고 처리한다.)";
const NOT_HEARD: &str = "없음 (화면에서 받아쓰지 못했다. 들을 수 있으면 그 파일을 직접 듣고, 들을 수 없으면 듣지 못했다고 솔직히 말한다)";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Picture,
    Sound,
    Video,
    Paper,
    /// 무엇이든. taken 이 살펴 AI 가 읽을 것을 만든다
    Other,
}

/// 무엇인지 아는 종류: (MIME, 갈래, 확장자)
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

/// 갈래와 저장할 확장자. 문서는 종류와 이름이 어긋나면(text/plain 으로 온 .py) 이름을 믿는다.
fn kind_of(typ: &str, name: &str) -> (Kind, String) {
    let typ = typ.split(';').next().unwrap_or("").trim().to_lowercase();
    let ext = ext_of(name, "");
    let known = if LOOSE.contains(&typ.as_str()) {
        TYPES.iter().find(|(_, k, e)| matches!(k, Kind::Paper | Kind::Video) && *e == ext)
    } else {
        TYPES.iter().find(|(t, k, e)| *t == typ && (*k != Kind::Paper || ext.is_empty() || *e == ext))
    };
    known.map_or_else(|| (Kind::Other, ext_of(name, &typ)), |(_, k, e)| (*k, e.to_string()))
}

enum From {
    Sent(Vec<u8>),
    /// 나눠 올려 둔 큰 파일(taken::up)
    Up(PathBuf),
}

struct File {
    kind: Kind,
    ext: String,
    from: From,
    said: String,
    name: String,
}

fn check(f: &Value) -> Result<File, Bad> {
    if !f.is_object() {
        return bad(400, "첨부 형식이 맞지 않아요.");
    }
    let (from, name, typ) = if truthy(&f["up"]) {
        let up = up::claim(&f["up"])?;
        (From::Up(up.path), up.name, up.kind)
    } else {
        let raw = base64::engine::general_purpose::STANDARD.decode(st(&f["data"])).or(bad(400, "첨부 파일을 읽지 못했어요."))?;
        if raw.is_empty() {
            return bad(400, "첨부 파일이 비어 있어요.");
        }
        if raw.len() as u64 > up::AT_ONCE {
            return bad(413, "이 화면에서는 파일 하나를 70MB까지 보낼 수 있어요. 더 큰 파일은 plop 을 새로 고친 뒤 다시 붙여 주세요.");
        }
        (From::Sent(raw), clean(st(&f["name"]), 120), st(&f["type"]).to_string())
    };
    let (kind, ext) = kind_of(&typ, &name);
    Ok(File { kind, ext, from, said: one_line(st(&f["transcript"])), name })
}

/// 받은 첨부를 저장하고 (글 끝에 붙일 [첨부] 덩어리, 개수)를 준다. 저장하는 이름은 여기서 정하고, 받은 이름은 글로만 적는다.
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
        let path = free_name(&dir, &format!("{stamp}-{}", i + 1), &f.ext);
        let kept = match &f.from {
            From::Sent(raw) => write_file(&path, raw),
            From::Up(at) => std::fs::create_dir_all(&dir).and_then(|()| up::place(at, &path)),
        };
        if let Err(e) = kept {
            note!("첨부를 저장하지 못했어요: {e}");
            return bad(500, "첨부를 저장하지 못했어요. 작업 폴더에 쓸 수 있는지 확인해 주세요.");
        }
        lines.push(line(f, &path));
    }
    Ok((format!("{MARK}{}{LOOK}", lines.join("\n")), got.len()))
}

/// 받아 둔 그림 한 장: 자리와, 화면이 여는 주소.
pub(super) struct Pic {
    pub path: PathBuf,
    pub url: String,
}

/// 화면이 그려 보낸 작은 JPEG 들(data: 주소)을 저장한다. 빈 칸은 None. 하나라도 틀리면 아무것도 남기지 않는다.
pub(super) fn pictures(sent: Vec<&str>) -> Result<Vec<Option<Pic>>, Bad> {
    let read = |s: &str| {
        let raw = s.strip_prefix("data:image/jpeg;base64,").and_then(|b| base64::engine::general_purpose::STANDARD.decode(b).ok());
        raw.filter(|r| r.starts_with(&[0xff, 0xd8, 0xff])).map(Some).ok_or(Bad::new(400, "표시한 곳의 그림을 읽지 못했어요."))
    };
    let got = sent.into_iter().map(|s| if s.is_empty() { Ok(None) } else { read(s) }).collect::<Result<Vec<_>, _>>()?;
    let at = now();
    let (dir, stamp) = (conf::attach_dir().join(day(at)), fmt("%H%M%S", at));
    let keep = |(i, raw): (usize, Option<Vec<u8>>)| {
        let Some(raw) = raw else { return Ok(None) };
        let path = free_name(&dir, &format!("{stamp}-{}", i + 1), "jpg");
        if let Err(e) = write_file(&path, &raw) {
            note!("표시한 곳의 그림을 저장하지 못했어요: {e}");
            return bad(500, "첨부를 저장하지 못했어요. 작업 폴더에 쓸 수 있는지 확인해 주세요.");
        }
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        Ok(Some(Pic { url: format!("/att/{}/{name}", day(at)), path }))
    };
    got.into_iter().enumerate().map(keep).collect()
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
    dir.join(if ext.is_empty() { name } else { format!("{name}.{ext}") })
}

fn line(f: &File, path: &Path) -> String {
    if let Some(film) = (f.kind == Kind::Video).then(|| taken::record(path)).flatten() {
        return film;
    }
    let at = path.display();
    let mut line = match f.kind {
        Kind::Picture => return format!("- 사진: {at}"),
        Kind::Sound => {
            // 화면이 받아쓰지 못한 녹음은 이 컴퓨터가 받아쓴다
            let said = Some(f.said.clone()).filter(|s| !s.is_empty()).or_else(|| listen::text(path));
            format!("- 음성: {at}\n  받아쓴 글: {}", said.as_deref().unwrap_or(NOT_HEARD))
        }
        Kind::Paper => format!("- 문서: {at}{}", docs::line(path)),
        Kind::Video | Kind::Other => {
            let seen = taken::settle(path, &f.name);
            format!("- {}: {}{}", seen.kind, seen.path.display(), seen.more)
        }
    };
    if !f.name.is_empty() && !line.starts_with("- 사진") {
        line += &format!("\n  보낸 이름: {}", f.name);
    }
    line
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
    let film = Found { path, kind: if ctype.starts_with("video") { "video" } else { "image" }, ctype: "video/mp4" };
    let (path, ctype) = light::of(rq, &film).map_or((film.path, ctype), |l| (l.path, l.ctype.into()));
    Ok(Reply::File(FileReply { path, ctype, headers }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_kind_comes_from_the_type_or_the_name() {
        let got = |typ: &str, name: &str| {
            let (kind, ext) = kind_of(typ, name);
            format!("{kind:?} {ext}")
        };
        assert_eq!(got("image/png; x=1", ""), "Picture png");
        assert_eq!(got("application/octet-stream", "보고서.HWPX"), "Paper hwpx");
        assert_eq!(got("application/vnd.ms-excel", "a.csv"), "Paper csv");
        for (typ, name, want) in [("text/plain", "a.py", "Other py"), ("application/vnd.ms-excel", "a.xls", "Other xls"), ("", "a.exe", "Other exe")] {
            assert_eq!(got(typ, name), want);
        }
    }

    #[test]
    fn bad_files_are_refused_with_a_reason() {
        let code = |v: Value| save(&v).unwrap_err().code;
        assert_eq!(code(json!(["x"])), 400);
        assert_eq!(code(json!([{"type": "image/png", "data": "%%"}])), 400);
        assert_eq!(code(json!([{"type": "image/png", "data": ""}])), 400);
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
