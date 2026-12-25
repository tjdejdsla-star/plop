//! 저장해 둔 메일(eml)과 웹 페이지 묶음(mht): 머리글과 본문, 붙은 파일.
use super::{clean, decode, flat, ole};
use crate::os;
use crate::reading::html::Html;
use crate::util::{from_url, head, one_line};
use base64::engine::general_purpose::{GeneralPurpose, GeneralPurposeConfig};
use base64::engine::DecodePaddingMode;
use base64::{alphabet, Engine};
use regex::{Captures, Regex};
use std::sync::LazyLock;

/// 겹겹이 싸인 메일을 들어가는 깊이
const DEEP: usize = 12;
const LONG: usize = 200_000;

const LOOSE: GeneralPurpose = GeneralPurpose::new(
    &alphabet::STANDARD,
    GeneralPurposeConfig::new().with_decode_padding_mode(DecodePaddingMode::Indifferent).with_decode_allow_trailing_bits(true),
);

/// 붙은 파일: (이름, 내용)
pub(super) type Attached = Vec<(String, Vec<u8>)>;

struct Part<'a> {
    head: Vec<(String, String)>,
    body: &'a [u8],
}

fn find(b: &[u8], what: &[u8], from: usize) -> Option<usize> {
    b.get(from..)?.windows(what.len()).position(|w| w == what).map(|i| from + i)
}

fn said(raw: &[u8], charset: &str) -> String {
    let korean = ["euc-kr", "ks_c_5601-1987", "ks_c_5601", "cp949", "x-windows-949"].contains(&charset);
    match charset {
        _ if korean => os::cp949(raw).unwrap_or_else(|| String::from_utf8_lossy(raw).into_owned()),
        "iso-8859-1" | "latin1" | "windows-1252" => ole::latin(raw),
        _ => decode(raw, false).unwrap_or_else(|| String::from_utf8_lossy(raw).into_owned()),
    }
}

fn base64(raw: &[u8]) -> Vec<u8> {
    let kept: Vec<u8> = raw.iter().copied().filter(|c| c.is_ascii_alphanumeric() || b"+/".contains(c)).collect();
    LOOSE.decode(&kept).unwrap_or_default()
}

/// "=EA=B0=80" 꼴. under 는 머리글에서 빈칸을 _ 로 적는 것.
fn quoted(raw: &[u8], under: bool) -> Vec<u8> {
    let hex = |c: u8| (c as char).to_digit(16).map(|d| d as u8);
    let (mut out, mut i) = (Vec::with_capacity(raw.len()), 0);
    while let Some(c) = raw.get(i).copied() {
        i += 1;
        match (c, raw.get(i).copied(), raw.get(i + 1).copied()) {
            (b'=', Some(b'\r'), Some(b'\n')) => i += 2,
            (b'=', Some(b'\n'), _) => i += 1,
            (b'=', Some(a), Some(b)) if hex(a).is_some() && hex(b).is_some() => {
                out.push(hex(a).unwrap_or(0) << 4 | hex(b).unwrap_or(0));
                i += 2;
            }
            (b'_', _, _) if under => out.push(b' '),
            _ => out.push(c),
        }
    }
    out
}

/// 머리글 한 줄. "=?UTF-8?B?…?=" 로 싸인 것을 푼다.
fn heading(s: &str) -> String {
    static WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"=\?([^?\s]+)\?([bBqQ])\?([^?]*)\?=(?:\s+(=\?))?").unwrap());
    let one = |c: &Captures| {
        let raw = if c[2].eq_ignore_ascii_case("b") { base64(c[3].as_bytes()) } else { quoted(c[3].as_bytes(), true) };
        said(&raw, &c[1].to_lowercase()) + c.get(4).map_or("", |m| m.as_str())
    };
    // 이어진 두 덩이 사이의 빈칸은 글이 아니다. 앞의 것을 풀면 뒤의 것이 다시 보인다
    let mut text = head(s, 20_000);
    while WORD.is_match(&text) {
        text = WORD.replace(&text, one).into_owned();
    }
    one_line(&text)
}

impl<'a> Part<'a> {
    fn read(raw: &'a [u8]) -> Part<'a> {
        let ends = [find(raw, b"\r\n\r\n", 0).map(|i| (i, i + 4)), find(raw, b"\n\n", 0).map(|i| (i, i + 2))];
        let (end, from) = ends.into_iter().flatten().min().unwrap_or((raw.len(), raw.len()));
        let text = said(&raw[..end], "");
        let mut head: Vec<(String, String)> = vec![];
        for line in text.lines() {
            if let (true, Some(last)) = (line.starts_with([' ', '\t']), head.last_mut()) {
                last.1 += &format!(" {}", line.trim());
            } else if let Some((k, v)) = line.split_once(':') {
                head.push((k.trim().to_lowercase(), v.trim().to_string()));
            }
        }
        Part { head, body: &raw[from..] }
    }

    fn get(&self, name: &str) -> &str {
        self.head.iter().find(|(k, _)| k == name).map_or("", |(_, v)| v)
    }

    /// text/plain 처럼 앞에 적힌 종류
    fn kind(&self) -> String {
        let t = self.get("content-type").split(';').next().unwrap_or("").trim().to_lowercase();
        if t.is_empty() {
            "text/plain".into()
        } else {
            t
        }
    }

    /// 줄에 딸린 값: boundary="…", filename*=UTF-8''%EA…, 나눠 적은 filename*0=…
    fn param(&self, line: &str, name: &str) -> String {
        static ONE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#";\s*([\w-]+)(\*\d+)?(\*)?\s*=\s*(?:"((?:\\.|[^"\\])*)"|([^;\s]*))"#).unwrap());
        let (mut all, mut signs) = (String::new(), false);
        for c in ONE.captures_iter(self.get(line)).filter(|c| c[1].eq_ignore_ascii_case(name)) {
            signs |= c.get(3).is_some();
            all += &c.get(4).or(c.get(5)).map_or("", |m| m.as_str()).replace('\\', "");
        }
        if signs {
            from_url(all.rsplit('\'').next().unwrap_or(&all))
        } else {
            heading(&all)
        }
    }

    fn content(&self) -> Vec<u8> {
        match self.get("content-transfer-encoding").to_lowercase().as_str() {
            "base64" => base64(self.body),
            "quoted-printable" => quoted(self.body, false),
            _ => self.body.to_vec(),
        }
    }

    fn name(&self) -> String {
        let named = [("content-disposition", "filename"), ("content-type", "name")].map(|(line, k)| self.param(line, k));
        clean(named.iter().find(|n| !n.is_empty()).map_or("", String::as_str), 120)
    }

    fn inner(&self) -> Vec<Part<'a>> {
        let mark = format!("--{}", self.param("content-type", "boundary")).into_bytes();
        if mark.len() < 3 {
            return vec![];
        }
        let mut cuts = vec![];
        let mut at = 0;
        while let Some(i) = find(self.body, &mark, at) {
            at = i + mark.len();
            if i == 0 || self.body[i - 1] == b'\n' {
                cuts.push((i, at));
            }
        }
        let ends = cuts.iter().skip(1).map(|c| c.0).chain([self.body.len()]);
        let parts = cuts.iter().zip(ends).map(|((_, from), to)| &self.body[*from..to]).filter(|p| !p.starts_with(b"--"));
        parts.map(|p| Part::read(p.strip_prefix(b"\r\n").or(p.strip_prefix(b"\n")).unwrap_or(p))).collect()
    }
}

/// 본문이 될 것(글, 웹 페이지)과 붙은 파일을 가른다.
#[derive(Default)]
struct Sorted {
    plain: Option<String>,
    html: Option<String>,
    files: Attached,
}

fn sort(p: &Part, deep: usize, to: &mut Sorted) {
    let (kind, name) = (p.kind(), p.name());
    if kind.starts_with("multipart/") && deep < DEEP {
        return p.inner().iter().for_each(|x| sort(x, deep + 1, to));
    }
    let loose = name.is_empty() && !p.get("content-disposition").to_lowercase().starts_with("attachment");
    let text = || said(&p.content(), &p.param("content-type", "charset").to_lowercase());
    match kind.as_str() {
        "text/plain" if loose && to.plain.is_none() => to.plain = Some(text()),
        "text/html" if loose && to.html.is_none() => to.html = Some(text()),
        _ => to.files.push((if name.is_empty() { "붙은 파일".into() } else { name }, p.content())),
    }
}

pub(super) fn read(raw: &[u8]) -> (String, Attached) {
    let mail = Part::read(raw);
    let mut got = Sorted::default();
    sort(&mail, 0, &mut got);
    let told = [("제목", "subject"), ("보낸 사람", "from"), ("받는 사람", "to"), ("때", "date")];
    let head = told.iter().map(|(k, h)| (k, heading(mail.get(h)))).filter(|(_, v)| !v.is_empty());
    let mut lines: Vec<String> = head.map(|(k, v)| format!("{k}: {}", flat(&v, 400))).collect();
    let page = || Html::new(got.html.as_deref().unwrap_or("")).body(LONG);
    let body = got.plain.clone().filter(|t| !t.trim().is_empty()).unwrap_or_else(page);
    lines.extend([String::new(), body.replace('\r', "")]);
    (lines.join("\n"), got.files)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_letter_opens_with_its_files() {
        let raw = concat!(
            "Subject: =?UTF-8?B?7Jyg?=\r\n =?utf-8?q?=EB=9E=8C_A?=\r\nFrom: a@example.com\r\nContent-Type: multipart/mixed;\r\n boundary=\"B\"\r\n\r\n",
            "--B\r\nContent-Type: multipart/alternative; boundary=C\r\n\r\n--C\r\nContent-Type: text/plain\r\nContent-Transfer-Encoding: quoted-printable\r\n\r\n",
            "body=20=\r\nhere\r\n--C\r\nContent-Type: text/html\r\n\r\n<p>other</p>\r\n--C--\r\n",
            "--B\r\nContent-Type: application/octet-stream\r\nContent-Transfer-Encoding: base64\r\n",
            "Content-Disposition: attachment; filename*0*=UTF-8''%EA%B0; filename*1*=%80.txt\r\n\r\naW5z\r\naWRl\r\n--B--\r\n"
        );
        let (text, files) = read(raw.as_bytes());
        assert_eq!(text, "제목: 유람 A\n보낸 사람: a@example.com\n\nbody here\n");
        assert_eq!(files, [("가.txt".to_string(), b"inside".to_vec())]);
    }

    #[test]
    fn a_page_alone_and_a_broken_letter_are_read_too() {
        let (text, files) = read(b"Subject: x\nContent-Type: text/html\n\n<style>p{}</style><p>first</p><p>second</p>");
        assert_eq!((text.as_str(), files.len()), ("제목: x\n\nfirst\nsecond", 0));
        assert_eq!(read(b"Content-Type: multipart/mixed; boundary=\"\"\n\n--").0.trim(), "");
        read(&[0xFF; 50]);
    }
}
