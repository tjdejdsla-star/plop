//! 선 그림. AI 가 보낸 답에서 정해 둔 모양과 이름표만 통과시키고 색, 선 굵기, 낮밤은 여기서 입힌다. 스크립트나 바깥 주소가 든 답은 통째로 버린다.
use regex::Regex;
use std::fmt::Write;
use std::sync::LazyLock;

macro_rules! rx {
    ($($name:ident = $pat:expr;)*) => { $(static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new($pat).expect("고정 정규식"));)* };
}
rx! {
    BODY = r"(?s)<svg[^>]*>(.*)</svg>";
    NOTE = r"(?s)<!--.*?-->";
    PART = r#"<(/?)([a-zA-Z]+)((?:\s+[\w-]+="[^"<>]*")*)\s*(/?)>"#;
    ATTR = r#"([\w-]+)="([^"]*)""#;
    CLASS = r"^(?:[hpskrbgyf]|(?:n )?l[kshrbgyf] [tmw])$";
    SHAPE = r"^[-\d.,\sa-zA-Z()]*$";
    REF = r"^url\(#[\w-]+\)$";
    NAME = r"^[\w-]+$";
}

fn attrs(tag: &str) -> Option<&'static [&'static str]> {
    Some(match tag {
        "rect" => &["x", "y", "width", "height", "rx", "ry"],
        "circle" => &["cx", "cy", "r"],
        "ellipse" => &["cx", "cy", "rx", "ry"],
        "path" => &["d"],
        "g" => &[],
        "clipPath" => &["id"],
        _ => return None,
    })
}

/// 통과한 부품들의 글. 규칙과 다르면 까닭(AI 에게 돌려준다).
pub fn check(text: &str) -> Result<String, String> {
    let body = BODY.captures(text).ok_or("svg 가 없거나 끝까지 오지 않음")?[1].to_string();
    let body = NOTE.replace_all(&body, "");
    let (mut out, mut open, mut n, mut at) = (String::new(), vec![], 0, 0);
    for c in PART.captures_iter(&body) {
        let all = c.get(0).ok_or("읽지 못함")?;
        blank(&body[at..all.start()])?;
        at = all.end();
        let tag = c[2].to_string();
        let known = attrs(&tag).ok_or(format!("쓸 수 없는 것: {tag}"))?;
        if &c[1] == "/" {
            if open.pop() != Some(tag.clone()) {
                return Err(format!("닫는 자리가 어긋남: {tag}"));
            }
            let _ = write!(out, "</{tag}>");
            continue;
        }
        n += 1;
        let _ = write!(out, "<{tag}");
        for a in ATTR.captures_iter(&c[3]) {
            allow(known, &a[1], &a[2])?;
            let _ = write!(out, " {}=\"{}\"", &a[1], &a[2]);
        }
        out.push_str(if &c[4] == "/" { "/>" } else { ">" });
        if &c[4] != "/" {
            open.push(tag);
        }
    }
    blank(&body[at..])?;
    match open.pop() {
        Some(tag) => Err(format!("닫히지 않은 것: {tag}")),
        None if !(4..=400).contains(&n) => Err(format!("부품 수가 알맞지 않음: {n}")),
        None => Ok(out),
    }
}

fn blank(rest: &str) -> Result<(), String> {
    if rest.trim().is_empty() {
        Ok(())
    } else {
        Err(format!("읽지 못한 글: {}", rest.trim().chars().take(40).collect::<String>()))
    }
}

fn allow(known: &[&str], k: &str, v: &str) -> Result<(), String> {
    let ok = match k {
        "class" => CLASS.is_match(v),
        "clip-path" => REF.is_match(v),
        "id" => known.contains(&"id") && NAME.is_match(v),
        "transform" => SHAPE.is_match(v),
        _ if known.contains(&k) => SHAPE.is_match(v),
        _ => return Err(format!("쓸 수 없는 속성: {k}")),
    };
    if ok {
        Ok(())
    } else {
        Err(format!("값이 규칙과 다름: {k}=\"{}\"", v.chars().take(30).collect::<String>()))
    }
}

const DAY: [(&str, &str); 8] =
    [("h", "#FFFFFF"), ("p", "#FFFFFF"), ("s", "#E4E3E0"), ("k", "#1F1F1F"), ("r", "#D9694B"), ("b", "#6C9BC4"), ("g", "#85A698"), ("y", "#E6B765")];
const NIGHT: [(&str, &str); 8] =
    [("h", "#1D1D1D"), ("p", "#1D1D1D"), ("s", "#3A3A3A"), ("k", "#E4E4E2"), ("r", "#C9603F"), ("b", "#4F80AB"), ("g", "#5F8274"), ("y", "#CF9A46")];
/// 작은 칸(90px 아래)에서는 선을 굵히고 잔선을 뺀다. img 로 넣은 SVG 는 놓인 크기로 이 조건이 걸린다.
const SMALL: &str =
    "@media(max-width:90px){.h,.p,.s,.r,.b,.g,.y{stroke-width:6.5}.m{stroke-width:8}.w{stroke-width:14}.t{stroke-width:6}.ls.t,.lh.t{display:none}}";

/// 색과 선을 입힌 SVG 한 장.
pub fn dress(parts: &str, night: bool) -> String {
    let (colors, edge, white, faint) = if night { (NIGHT, "#E4E4E2", "#1D1D1D", "#6B6B69") } else { (DAY, "#1F1F1F", "#FFFFFF", "#A9A8A4") };
    // plop 이 그려 둔 그림만 쓰는 둘: f 는 뒤에 깔린 것의 테두리 없는 면, lf 는 색이 든 면 위의 밝은 무늬
    let (under, pale) = if night { ("#2B2B2B", "#C9DACF") } else { ("#E4E3E0", "#FFFFFF") };
    let mut css = String::new();
    for (n, c) in colors {
        let _ = write!(css, ".{n}{{fill:{c}}}.l{n}{{fill:none;stroke:{c}}}");
    }
    for (n, w) in [("t", 2.5), ("m", 4.5), ("w", 9.0)] {
        let _ = write!(css, ".{n}{{stroke-width:{w};stroke-linecap:round;stroke-linejoin:round}}");
    }
    let _ = write!(
        css,
        ".n{{fill:none}}.h,.p,.s,.r,.b,.g,.y{{stroke:{edge};stroke-width:3.2;stroke-linejoin:round}}.lh{{stroke:{white}}}.ls{{stroke:{faint}}}.f{{fill:{under}}}.lf{{fill:none;stroke:{pale}}}{SMALL}"
    );
    format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"-20 -20 440 440\"><style>{css}</style>{parts}</svg>")
}
