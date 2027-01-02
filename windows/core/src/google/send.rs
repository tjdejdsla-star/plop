//! 일이 부탁한 메일 보내기와 Drive 올리기. 내용을 카드로 보여 허락받은 그대로만, 한 번만 한다.
//! 같은 것을 두 번 보내지 않게 지문과 어디까지 갔는지를 적어 둔다. 받는 사람이나 본문은 적지 않는다.
use super::book::{visible, Book};
use super::net::{self, Trouble};
use super::{access, Live};
use crate::lastask;
use crate::permissions::{kinds::Kind, kinds::Mode, levels, plain, words};
use crate::prelude::*;
use crate::result::files;
use crate::store::NewAsk;
use crate::taken::size;
use crate::threads::{self, text::rx};
use base64::{
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
    Engine,
};
use levels::Level;
use std::path::PathBuf;

const ASK: &str = "플롭 직접 전송";
const WAIT: f64 = 120.0;
const MAIL_MOST: u64 = 15 * 1024 * 1024;
const DRIVE_MOST: u64 = 5 * 1024 * 1024;
const BODY: usize = 16_000;
const FILES: usize = 5;
/// 보내도 되는 파일이 놓이는 자리(작업실 안)
const PLACES: [&str; 3] = ["drafts", "첨부", "reports"];
const TYPES: &str = "txt md csv pdf hwp hwpx doc docx ppt pptx xls xlsx rtf png jpg jpeg gif heic webp mp3 wav m4a mp4 mov zip";
const TABLE: &str = "CREATE TABLE IF NOT EXISTS google_sent(k TEXT PRIMARY KEY, job INTEGER, phase TEXT, receipt TEXT, at REAL)";

rx!(MAILBOX, r"[a-zA-Z0-9_+%'-]+(?:\.[a-zA-Z0-9_+%'-]+)*@[a-zA-Z0-9](?:[a-zA-Z0-9-]*[a-zA-Z0-9])?(?:\.[a-zA-Z0-9](?:[a-zA-Z0-9-]*[a-zA-Z0-9])?)+");
rx!(PRIVATE, r"(?i)password|비밀번호|암호|개인키");
rx!(RECEIPT, r"^[a-zA-Z0-9_-]{1,256}$");

type Got<T> = Result<T, Bad>;

fn no(text: &str) -> Bad {
    Bad::new(403, text)
}

fn wrong(text: &str) -> Bad {
    Bad::new(400, text)
}

/// 보낼 것 하나.
struct Parcel {
    /// 카드에 보일 내용
    what: String,
    /// 같은 것인지 견줄 재료
    same: Value,
    data: Vec<u8>,
    ctype: String,
    /// 올린 뒤 견줄 이름, 크기, 지문
    check: Option<(String, usize, String)>,
}

struct Attached {
    name: String,
    mime: &'static str,
    data: Vec<u8>,
}

fn text(v: &Value, most: usize, field: &str) -> Got<String> {
    let t = st(v).trim().to_string();
    if t.is_empty() || t.chars().count() > most || !visible(&t) {
        return Err(wrong(&format!("{field} 항목을 확인해 주세요.")));
    }
    Ok(t)
}

/// 묻기 전에 파일의 내용을 손에 쥔다: 허락한 뒤에 바뀐 것이 나가지 않게.
fn attached(v: &Value, most: u64) -> Got<Attached> {
    let place = text(v, 1024, "파일 경로")?;
    let shop = files::real(&conf::workshop_dir()).ok_or(wrong("작업실 폴더를 찾지 못했어요."))?;
    let at = files::full(&place).filter(|p| p.exists()).or_else(|| paths_in_shop(&place));
    let real = at.as_deref().and_then(files::real).ok_or(wrong("그 파일을 찾지 못했어요. 작업실 안의 경로를 적어 주세요."))?;
    let inside = real.strip_prefix(&shop).map_err(|_| no("작업실 안의 파일을 골라 주세요."))?;
    let parts: Vec<String> = inside.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
    let shown = inside.to_string_lossy();
    let fine = parts.len() >= 2
        && PLACES.contains(&parts[0].as_str())
        && !parts.iter().any(|p| p.starts_with('.'))
        && TYPES.split(' ').any(|t| t == ext(&real))
        && !words::secret(&shown)
        && !PRIVATE.is_match(&shown);
    // 바로가기로 걸린 파일이면 적힌 자리와 진짜 자리가 다르다
    let straight = at.as_ref().is_some_and(|a| !std::fs::symlink_metadata(a).is_ok_and(|m| m.file_type().is_symlink()));
    if !fine || !straight {
        return Err(no("작업실의 첨부·drafts·reports 안에서 전송 가능한 일반 파일을 골라 주세요."));
    }
    let size = std::fs::metadata(&real).ok().filter(|m| m.is_file()).map_or(0, |m| m.len());
    if size == 0 || size > most {
        return Err(wrong("파일 종류와 크기를 확인해 주세요. 메일은 합계 15MB, Drive는 파일당 5MB까지예요."));
    }
    let data = std::fs::read(&real).map_err(|_| wrong("파일을 열지 못했어요. 다른 프로그램이 쓰는 중이면 닫고 다시 해 주세요."))?;
    if data.len() as u64 != size {
        return Err(wrong("파일이 바뀌었어요. 저장한 뒤 다시 지정해 주세요."));
    }
    let mime = files::kind_of(&real).map_or("application/octet-stream", |(_, m)| m);
    Ok(Attached { name: parts[parts.len() - 1].clone(), mime, data })
}

/// "drafts/표지.pdf" 처럼 작업실부터 적은 자리.
fn paths_in_shop(place: &str) -> Option<PathBuf> {
    crate::paths::plain(place).then(|| conf::workshop_dir().join(place)).filter(|p| p.exists())
}

fn hash(data: &[u8]) -> String {
    sha256_hex(data)
}

/// 머리글의 우리말은 정해진 꼴(RFC 2047)로 적는다. 한 조각이 75자를 넘지 않게 끊는다.
fn headline(s: &str) -> String {
    if s.is_ascii() {
        return s.into();
    }
    let mut parts: Vec<String> = vec![String::new()];
    for c in s.chars() {
        if parts[parts.len() - 1].len() + c.len_utf8() > 42 {
            parts.push(String::new());
        }
        parts.last_mut().expect("늘 하나는 있다").push(c);
    }
    parts.iter().map(|p| format!("=?UTF-8?B?{}?=", STANDARD.encode(p))).collect::<Vec<_>>().join("\r\n ")
}

fn lines76(data: &[u8]) -> String {
    let all = STANDARD.encode(data);
    all.as_bytes().chunks(76).map(|c| String::from_utf8_lossy(c).into_owned()).collect::<Vec<_>>().join("\r\n")
}

fn letter(from: &str, to: &str, subject: &str, body: &str, files: &[Attached]) -> String {
    let head = format!("From: {from}\r\nTo: {to}\r\nSubject: {}\r\nMIME-Version: 1.0\r\n", headline(subject));
    let text = format!("Content-Type: text/plain; charset=utf-8\r\nContent-Transfer-Encoding: base64\r\n\r\n{}\r\n", lines76(body.as_bytes()));
    if files.is_empty() {
        return head + &text;
    }
    let edge = format!("plop-{}", token(24));
    let mut out = format!("{head}Content-Type: multipart/mixed; boundary=\"{edge}\"\r\n\r\n--{edge}\r\n{text}");
    for f in files {
        out += &format!(
            "--{edge}\r\nContent-Type: {}\r\nContent-Transfer-Encoding: base64\r\nContent-Disposition: attachment; filename*=UTF-8''{}\r\n\r\n{}\r\n",
            f.mime,
            url_part(&f.name),
            lines76(&f.data)
        );
    }
    out + &format!("--{edge}--\r\n")
}

fn only(d: &Value, keys: &[&str], say: &str) -> Got<()> {
    match d.as_object().is_some_and(|m| m.keys().all(|k| keys.contains(&k.as_str()))) {
        true => Ok(()),
        false => Err(wrong(say)),
    }
}

fn mail(d: &Value, from: &str) -> Got<Parcel> {
    only(d, &["to", "subject", "body", "files", "account", "why"], "받는 사람, 제목, 본문과 첨부만 지정하세요.")?;
    let (to, subject) = (text(&d["to"], 254, "수신자")?, text(&d["subject"], 200, "제목")?);
    if [to.as_str(), from].iter().any(|a| MAILBOX.find(a).is_none_or(|m| m.as_str() != *a)) {
        return Err(wrong("확인된 이메일 주소 한 개를 지정하세요."));
    }
    let body = st(&d["body"]).replace("\r\n", "\n");
    let plain = body.replace(['\n', '\t', '\r'], "");
    if body.trim().is_empty() || body.chars().count() > BODY || !visible(&plain) {
        return Err(wrong("메일 본문은 1~16,000자로 적어 주세요."));
    }
    let list = d["files"].as_array().cloned().unwrap_or_default();
    if list.len() > FILES || !(d["files"].is_null() || d["files"].is_array()) {
        return Err(wrong("첨부 파일은 5개까지 가능해요."));
    }
    let (mut files, mut left) = (vec![], MAIL_MOST);
    for f in &list {
        let one = attached(f, left)?;
        left -= one.data.len() as u64;
        files.push(one);
    }
    let mut what = format!("보내는 계정  {from}\n받는 사람  {to}\n제목  {subject}");
    if !files.is_empty() {
        what += &format!("\n첨부  {}", files.iter().map(|f| format!("{} ({})", f.name, size(f.data.len() as u64))).collect::<Vec<_>>().join(", "));
    }
    let raw = URL_SAFE_NO_PAD.encode(letter(from, &to, &subject, &body, &files));
    let prints: Vec<Value> = files.iter().map(|f| json!([f.name, hash(&f.data)])).collect();
    Ok(Parcel {
        what: format!("{what}\n\n{body}"),
        same: json!([from, to, subject, body, prints]),
        data: json!({"raw": raw}).to_string().into_bytes(),
        ctype: "application/json".into(),
        check: None,
    })
}

fn drive(d: &Value, account: &str) -> Got<Parcel> {
    only(d, &["file", "account", "why"], "plop 에서 새 파일을 만들 때는 파일 경로만 지정하세요.")?;
    let f = attached(&d["file"], DRIVE_MOST)?;
    let edge = format!("plop-{}", token(32));
    let about = json!({"name": f.name, "mimeType": f.mime});
    let mut data =
        format!("--{edge}\r\nContent-Type: application/json; charset=UTF-8\r\n\r\n{about}\r\n--{edge}\r\nContent-Type: {}\r\n\r\n", f.mime).into_bytes();
    data.extend(&f.data);
    data.extend(format!("\r\n--{edge}--\r\n").bytes());
    let print = hash(&f.data);
    Ok(Parcel {
        what: format!("계정  {account}\n위치  내 드라이브 최상위\n파일  {} ({})\n새 파일로 저장하며 공유하지 않아요.", f.name, size(f.data.len() as u64)),
        same: json!([account, f.name, print]),
        data,
        ctype: format!("multipart/related; boundary={edge}"),
        check: Some((f.name, f.data.len(), print)),
    })
}

// ---------------------------------------------------------------- 해도 되는 일인가
/// 도는 일이고, 바깥에서 온 부탁이 아니며, 보내기를 막아 두지 않았을 때만.
fn allowed(app: &A, jid: i64, kind: Kind, service: &str) -> Got<Row> {
    let s = &app.store;
    let j = s.job(jid).filter(|j| j.s("status") == "running" && !["review", "project"].contains(&j.s("kind")));
    let j = j.ok_or(no("현재 실행 중인 작업에서만 쓸 수 있어요."))?;
    let c = conf::get();
    let facts = levels::facts(s, Some(&j));
    let (level, from) = levels::effective(&c, s, &facts);
    let blocked = levels::table(&c).iter().any(|(k, m)| *k == Kind::Send && *m == Mode::Block) || levels::Policy::new(&c, level).mode(kind) == Mode::Block;
    if level < Level::Basic || from == "outside" || facts.outside || blocked || crate::connectors::paused(service) {
        return Err(no("이 작업의 권한이나 연결 설정으로는 실행할 수 없어요."));
    }
    Ok(j)
}

/// Super 에서 카드 없이 보내도 되나: 내 Drive 에 두는 것과 나에게 보내는 메일. 바로 답하는 대화에서는 내가 쓴 글에 있는 주소가 그 하나뿐인 메일도.
/// 주소가 여럿이면 붙여 넣은 글일 수 있고, AI 가 고른 계정이 내 글에 없으면 잘못 고른 것일 수 있어 묻는다.
fn told(app: &A, j: &Row, service: &str, from: &str, d: &Value) -> bool {
    let s = &app.store;
    if levels::effective(&conf::get(), s, &levels::facts(s, Some(j))).0 != Level::Super {
        return false;
    }
    if s.n("SELECT COUNT(*) FROM google_sent WHERE job=? AND phase IN ('writing','uncertain')", [j.i("id")]) > 0 {
        return false; // 앞서 갔는지 모르는 것이 있으면 사람이 본다
    }
    let entry = j.oi("entry_id").and_then(|e| s.entry(e)).map(|e| e.s("text").to_string()).unwrap_or_default();
    let said = format!("{entry} {}", threads::typed(s, j)).to_lowercase();
    let who = st(&d["account"]).trim().to_lowercase();
    if !who.is_empty() && !said.contains(&who) {
        return false;
    }
    let to = st(&d["to"]).trim().to_lowercase();
    if service == "drive" || to == from.to_lowercase() {
        return true;
    }
    if lastask::on(s, j) {
        return false; // 남에게 가는 것은 끝에 한 번에 여쭌다
    }
    let mut named: Vec<&str> = MAILBOX.find_iter(&said).map(|m| m.as_str()).collect();
    named.sort_unstable();
    named.dedup();
    named == [to.as_str()]
}

/// 묻지 못한 까닭.
enum Unasked {
    /// 사람이 허락하지 않았다
    No(Bad),
    /// 마지막 카드에 적어 두었다. 허락받은 뒤 같은 요청을 다시 할 수 있어야 한다
    Later(String),
}

/// 하는 동안 묻지 않는 일이면 마지막 카드에 적어 둔다.
fn later(app: &A, j: &Row, service: &str, d: &Value, (title, p): (&str, &Parcel)) -> Result<(), Unasked> {
    let input = json!({"title": title, "what": p.what, "exact": p.same}); // 첨부 내용의 지문까지 같아야 같은 요청이다
    if lastask::take(&app.store, j, ASK, &input, "/") {
        return Ok(());
    }
    let row = |head: &str| p.what.lines().find_map(|l| l.strip_prefix(head)).map(str::trim);
    let line = row("받는 사람  ").or_else(|| row("파일  ")).or_else(|| p.what.lines().next()).unwrap_or("");
    let redo = format!("{} {d}", if service == "mail" { "plop_gmail_send" } else { "plop_drive_upload" });
    let deed = lastask::Deed { title, line, why: st(&d["why"]), detail: &p.what, out: true, redo: &redo, ..lastask::Deed::new(ASK, &input, "/") };
    Err(Unasked::Later(lastask::defer(app, j, &deed).0))
}

fn approve(app: &A, j: &Row, title: &str, what: &str, why: &str) -> Got<()> {
    let s = &app.store;
    let id = s.add_ask(NewAsk {
        kind: ASK.into(),
        title: title.into(),
        what: what.into(),
        from: "플롭".into(),
        job: Some(j.i("id")),
        timeout: Some(WAIT),
        why: Some("표시된 내용에 한 번만 적용돼요. 답하지 않으면 실행하지 않아요.".into()),
        more: json!({"say": title, "once": true, "yes_label": "이번만 허용", "no_label": "거절", "why": plain::reason(why, Some(j))}),
        ..NewAsk::default()
    });
    match s.wait_ask(id, WAIT + 2.0) {
        Some(a) if a.s("status") == "allowed" => Ok(()),
        _ => Err(no("확인을 받지 못해 중단했어요. 다시 시도하지 않았어요.")),
    }
}

// ---------------------------------------------------------------- 한 번만
fn mark(s: &Store, print: &str, phase: &str, receipt: Option<&str>) {
    s.x("UPDATE google_sent SET phase=?, receipt=?, at=? WHERE k=?", (phase, receipt, now(), print));
}

/// 처음 보는 것이면 None, 이미 보낸 것이면 그 번호.
fn claim(s: &Store, print: &str, jid: i64) -> Got<Option<Value>> {
    s.script(TABLE);
    if s.x("INSERT OR IGNORE INTO google_sent VALUES(?,?,'review',NULL,?)", (print, jid, now())) == 1 {
        return Ok(None);
    }
    let was = s.one("SELECT phase, receipt FROM google_sent WHERE k=?", [print]);
    match was.as_ref().map_or("", |r| r.s("phase")) {
        "done" => Ok(was.map(|r| json!({"ok": true, "id": r.s("receipt"), "already_completed": true}))),
        "declined" => Err(no("이미 거절했거나 만료된 요청이에요. 다시 실행하지 않았어요.")),
        "rejected" => Err(wrong("이 전송은 실패했어요. 계정과 권한을 확인하고 새 작업으로 요청하세요.")),
        _ => Err(wrong("진행 중이거나 결과를 확인할 수 없어요. 중복 전송을 막았으니 먼저 Google에서 확인하세요.")),
    }
}

fn refused(t: Trouble) -> Bad {
    Bad::new(if t.unsure { 409 } else { 400 }, t.say)
}

fn send(app: &A, jid: i64, d: &Value, service: &'static str) -> Got<Value> {
    let s = &app.store;
    let kind = if service == "mail" { Kind::Outbox } else { Kind::Send };
    let j = allowed(app, jid, kind, service)?;
    if !(d["account"].is_null() || d["account"].is_string()) {
        return Err(wrong("account 는 계정 별칭이나 주소 한 개로 적어 주세요."));
    }
    let (grant, account) = {
        let book = Book::load().map_err(refused)?;
        let a = book.pick(service, st(&d["account"])).map_err(refused)?;
        (a.grant.clone(), a.email.clone())
    };
    let p = if service == "mail" { mail(d, &account) } else { drive(d, &account) }?;
    let print = hash(json!([jid, service, p.same]).to_string().as_bytes());
    if let Some(before) = claim(s, &print, jid)? {
        return Ok(before);
    }
    let title = if service == "mail" { "Gmail로 이 메일을 보낼까요?" } else { "내 Drive에 파일을 올릴까요?" };
    let fine = match () {
        _ if told(app, &j, service, &account, d) => Ok(()),
        _ if lastask::on(s, &j) => later(app, &j, service, d, (title, &p)),
        _ => approve(app, &j, title, &p.what, st(&d["why"])).map_err(Unasked::No),
    };
    // 답을 기다리는 사이 일이 멈췄거나 다시 시작했으면 그 허락은 이 실행의 것이 아니다
    let again = || match allowed(app, jid, kind, service) {
        Ok(now) if now.f("started") == j.f("started") => Ok(()),
        _ => Err(no("작업이 멈추거나 다시 시작되어 전송을 중단했어요.")),
    };
    match fine.and_then(|()| again().map_err(Unasked::No)) {
        Ok(()) => {}
        Err(Unasked::No(e)) => {
            mark(s, &print, "declined", None);
            return Err(e);
        }
        Err(Unasked::Later(say)) => {
            s.x("DELETE FROM google_sent WHERE k=? AND phase='review'", [&print]);
            return Err(no(&say));
        }
    }
    match hand_over(app, service, &grant, &p, &print) {
        Ok(id) => {
            mark(s, &print, "done", Some(&id));
            let how = if p.check.is_some() { "checksum" } else { "gmail_id" };
            Ok(json!({"ok": true, "id": id, "already_completed": false, "verified": how}))
        }
        Err(t) => {
            mark(s, &print, if t.unsure { "uncertain" } else { "rejected" }, None);
            Err(refused(t))
        }
    }
}

/// 한 번 보내고 받은 번호를 확인한다. 토큰이 맞지 않다고 해도 다시 보내지 않는다.
fn hand_over(app: &A, service: &str, grant: &str, p: &Parcel, print: &str) -> Result<String, Trouble> {
    let token = access(app, service, grant)?;
    let places = app.of::<Live>().places.lock().clone();
    mark(&app.store, print, "writing", None);
    let got = net::write(if service == "mail" { &places.mail } else { &places.drive }, &token, &p.ctype, &p.data)?;
    let id = st(&got["id"]).to_string();
    if !RECEIPT.is_match(&id) {
        return Err(Trouble::unsure("Google에서 완료 번호를 받지 못했어요. 다시 보내지 말고 결과를 확인하세요."));
    }
    let same = p
        .check
        .as_ref()
        .is_none_or(|(name, size, print)| got["name"] == name.as_str() && num(&got["size"]) as usize == *size && got["sha256Checksum"] == print.as_str());
    if !same {
        return Err(Trouble::unsure("Drive에서 응답한 파일과 원본이 달라요. 다시 올리지 말고 Drive를 확인하세요."));
    }
    Ok(id)
}

pub fn gmail_send(app: &A, jid: i64, d: &Value) -> Got<Value> {
    send(app, jid, d, "mail")
}

pub fn drive_upload(app: &A, jid: i64, d: &Value) -> Got<Value> {
    send(app, jid, d, "drive")
}
