//! 글 다듬기: 마크다운 기호를 걷고, 파일 이름과 폴더 위치를 쉬운 말로 바꾼다(server/readable.py 의 앞쪽).
//! 저장한 글은 그대로 두고 화면으로 나가는 글만 다듬는다. 다음 AI 는 원래 글을 읽어야 한다.
use crate::rich;
use fancy_regex::Regex;
use std::sync::LazyLock;

/// 정규식이 찾은 한 곳
pub(super) type Captures<'a> = fancy_regex::Captures<'a, str>;

/// 정규식으로 바꾼다. 정규식이 감당하지 못하는 글이면 그대로 둔다.
pub(super) fn sub(re: &Regex, s: &str, f: impl FnMut(&Captures) -> String) -> String {
    match re.try_replacen(s, 0, f) {
        Ok(c) => c.into_owned(),
        Err(_) => s.to_string(),
    }
}

pub(super) fn has(re: &Regex, s: &str) -> bool {
    re.is_match(s).unwrap_or(false)
}

/// 잡은 묶음의 글. 없으면 빈 글.
pub(super) fn grp<'a>(c: &Captures<'a>, i: usize) -> &'a str {
    c.get(i).map(|m| m.as_str()).unwrap_or("")
}

/// 고정 정규식 하나: rx!(이름, r"…");
macro_rules! rx {
    ($name:ident, $pat:expr) => {
        pub(super) static $name: std::sync::LazyLock<fancy_regex::Regex> = std::sync::LazyLock::new(|| fancy_regex::Regex::new(&$pat).unwrap());
    };
}
pub(super) use rx;

// ---------------------------------------------------------------- 파일 이름·위치 → 쉬운 말
/// 확장자마다 사람이 부르는 이름.
const KINDS: [(&str, &str); 12] = [
    ("글", "md markdown txt rtf"),
    ("화면", "html htm"),
    ("그림", "png jpg jpeg webp gif heic svg tif tiff bmp"),
    ("영상", "mp4 mov m4v webm"),
    ("소리", "mp3 m4a wav aiff caf"),
    ("문서", "pdf doc docx hwp hwpx pages key keynote ppt pptx"),
    ("표", "csv tsv xls xlsx numbers"),
    ("코드", "py swift js mjs cjs ts tsx jsx sh command zsh rb go rs java kt c h cpp m mm metal css scss ps1 bat cmd"),
    ("설정", "json plist yaml yml toml ini conf env xcconfig entitlements"),
    ("기록", "log"),
    ("자료", "db sqlite sqlite3"),
    ("묶음", "zip tgz gz tar dmg ipa app xcarchive exe msi"),
];
/// 파일 이름처럼 생겼지만 기술의 이름인 것.
const NAMES: [&str; 10] = ["node.js", "next.js", "vue.js", "three.js", "p5.js", "d3.js", "chart.js", "nuxt.js", "express.js", "socket.io"];

/// 긴 것부터 이어 붙인 고르기 묶음(a|b|c). 짧은 것이 앞서면 긴 것이 잘린다.
fn longest_first(mut words: Vec<&str>) -> String {
    words.sort_by_key(|w| std::cmp::Reverse(w.chars().count()));
    words.join("|")
}

static EXTS: LazyLock<String> = LazyLock::new(|| longest_first(KINDS.iter().flat_map(|k| k.1.split(' ')).collect()));
static WORDS: LazyLock<String> = LazyLock::new(|| longest_first(KINDS.iter().map(|k| k.0).chain(["폴더"]).collect()));

/// 위치가 아닌 인터넷 주소
const URL_PAT: &str = r#"https?://[^\s<>()\[\]」'"`]+"#;
/// 위치 하나가 끝나는 자리
const STOP: &str = r#"\s,;)\]」'"`<>|"#;

rx!(URL, URL_PAT);
rx!(FILE_URL, r#"file://[^\s<>()\[\]」'"`]+"#);
rx!(
    ABS,
    format!(
        r#"(?<![\w가-힣])[A-Za-z]:[\\/][^{STOP}]*|\\\\[\w.\-]+\\[^{STOP}]*|%[A-Za-z]+%\\[^{STOP}]*|(?:~|/Users|/Volumes|/home|/tmp|/private|/var|/opt|/mnt|/Library|/Applications|/System|/etc)(?:[\\/][^{STOP}]*)+"#
    )
);
rx!(REL, r"(?<![\w/\\.\-~])(?:\.{1,2}[\\/])?[\w.\-가-힣~]+(?:[\\/][\w.\-가-힣~]+)+[\\/]?(?::\d+(?::\d+)?)?");
rx!(NAME, format!(r"(?i)(?<![\w/\\.\-])[\w\-가-힣.*]*[\w가-힣*]\.(?:{})\b(?::\d+(?::\d+)?)?", *EXTS));
rx!(SPACED, r"`(?:[A-Za-z]:|~)[\\/][^`]*[\\/]([^`\\/]+)`");
rx!(LINE_NO, r":\d+(?::\d+)?$");
rx!(IS_REL, format!(r"(?i)\.(?:{})\b|[\\/]$|^_AI|^drafts|^projects|^Work[\\/]|^작업실", *EXTS));
rx!(PAREN, format!(r"\s*[(（]\s*(?:{0})\x03(?:\s*[,·]\s*(?:{0})\x03)*\s*[)）]", *WORDS));
rx!(WORD_FILE, format!(r"((?:{})\x03) 파일(?![가-힣])", *WORDS));
rx!(WORD_TWICE, format!(r"(({})\x03)\s*\2(?=(?:에서는|에서도|에서|에는|에도|에|을|를|이|가|은|는|으로|로|의|도|만)?(?![가-힣]))", *WORDS));
rx!(WORD_RUN, format!(r"((?:{})\x03)(?:\s*[,·와과]\s*\1)+", *WORDS));
rx!(JOSA, format!(r"({})\x03 ?(으로|로|을|를|이에요|예요|이|가|은|는|과|와)(?![가-힣])", *WORDS));
rx!(JOSA_GAP, format!(r"({})\x03 (에서는|에서도|에서|에는|에도|에게|에|의|도|만)(?![가-힣])", *WORDS));
rx!(HELD, r"\x02(\d+)\x02");
rx!(EXT_JOSA, format!(r"(?i)(\.(?:{}))(?=[가-힣])", *EXTS));
rx!(CODE_PAREN, r"\s*[(（]\s*`[^`\n]{1,48}`(?:\s*[,·/와과및]\s*`[^`\n]{1,48}`)*\s*(?:등)?\s*[)）]");
rx!(CODE_LINE, r"(코드|설정|글|화면)\s+\d{1,6}(?:\s*[~\-–,]\s*\d{1,6})*(?:\s*번?\s*줄)?(?![\d가-힣]|\s*[~\-–,]\s*\d)");
rx!(CODE_RUN, r"(코드|설정)(\s*[,·]\s*\1)+");

/// 바꾼 낱말 뒤에는 표시(\x03)를 달아 두었다가 조사를 맞춘 뒤 뗀다.
fn word_for(path: &str) -> String {
    let p = sub(&LINE_NO, path.trim_end_matches(['/', '\\', '.', ',']), |_| String::new());
    let base = p.rsplit(['/', '\\']).next().unwrap_or("");
    let word = match base.rsplit_once('.') {
        None => "폴더",
        Some((_, ext)) => {
            let ext = ext.to_lowercase();
            KINDS.iter().find(|k| k.1.split(' ').any(|e| e == ext)).map(|k| k.0).unwrap_or("파일")
        }
    };
    format!("{word}\x03")
}

/// 받침에 맞는 조사(글을 / 화면을 / 표를, 글로 / 화면으로).
fn josa(word: &str, j: &str) -> String {
    let code = word.chars().last().map(|c| c as u32).filter(|c| (0xAC00..=0xD7A3).contains(c)).map(|c| (c - 0xAC00) % 28);
    let (has, rieul) = (code.is_some_and(|c| c > 0), code == Some(8));
    let pick = |a: &str, b: &str| if has { a.to_string() } else { b.to_string() };
    match j {
        "으로" | "로" => if !has || rieul { "로" } else { "으로" }.into(),
        "을" | "를" => pick("을", "를"),
        "이" | "가" => pick("이", "가"),
        "은" | "는" => pick("은", "는"),
        "과" | "와" => pick("과", "와"),
        "이에요" | "예요" => pick("이에요", "예요"),
        _ => j.into(),
    }
}

/// 파일 이름과 폴더 위치를 쉬운 말로. 인터넷 주소(https)는 그대로 둔다.
pub fn hide_paths(text: &str) -> String {
    if text.is_empty() {
        return String::new();
    }
    let mut keep: Vec<String> = vec![];
    let t = sub(&URL, text, |m| {
        keep.push(grp(m, 0).to_string());
        format!("\x02{}\x02", keep.len() - 1)
    });
    // '시안.md에' 처럼 조사가 바로 붙으면 이름의 끝을 못 찾는다. 띄워 두면 아래에서 조사까지 맞춘다
    let t = sub(&EXT_JOSA, &t, |m| format!("{} ", grp(m, 1)));
    let t = sub(&FILE_URL, &t, |m| word_for(grp(m, 0)));
    let t = sub(&ABS, &t, |m| word_for(grp(m, 0)));
    let t = sub(&REL, &t, |m| {
        let s = grp(m, 0);
        // '12/3', '1/2', 'and/or' 같은 것은 위치가 아니다
        if !has(&IS_REL, s) || NAMES.contains(&s.to_lowercase().as_str()) {
            return s.to_string();
        }
        word_for(s)
    });
    let t = sub(&NAME, &t, |m| {
        let s = grp(m, 0);
        if NAMES.contains(&s.to_lowercase().as_str()) {
            return s.to_string();
        }
        word_for(s)
    });
    // '점검표(글)' 처럼 괄호 안에 바꾼 말만 남으면 괄호째 빼고, 같은 말이 잇달면 하나로
    let t = sub(&PAREN, &t, |_| String::new());
    let t = sub(&WORD_FILE, &t, |m| grp(m, 1).to_string());
    let t = sub(&WORD_TWICE, &t, |m| grp(m, 1).to_string());
    let t = sub(&WORD_RUN, &t, |m| grp(m, 1).to_string());
    let t = sub(&JOSA, &t, |m| format!("{}{}", grp(m, 1), josa(grp(m, 1), grp(m, 2))));
    let t = sub(&JOSA_GAP, &t, |m| format!("{}{}", grp(m, 1), grp(m, 2)));
    let t = t.replace('\x03', "");
    let t = sub(&CODE_LINE, &t, |m| grp(m, 1).to_string());
    let t = sub(&CODE_RUN, &t, |m| grp(m, 1).to_string());
    sub(&HELD, &t, |m| grp(m, 1).parse::<usize>().ok().and_then(|i| keep.get(i).cloned()).unwrap_or_default())
}

/// 위치에서 폴더를 떼고 이름만 남긴다. 인터넷 주소와 울타리 안의 코드는 그대로 둔다.
pub fn names_only(text: &str) -> String {
    let last = |m: &Captures| {
        let s = grp(m, 0);
        s.trim_end_matches(['/', '\\']).rsplit(['/', '\\']).next().unwrap_or(s).to_string()
    };
    let bare = |t: &str| {
        // 코드 표시 안의 위치에는 빈칸이 들기도 한다(`C:\내 문서\a.md`)
        let t = sub(&SPACED, t, |m| format!("`{}`", grp(m, 1)));
        let t = sub(&ABS, &sub(&FILE_URL, &t, last), last);
        sub(&REL, &t, |m| if has(&IS_REL, grp(m, 0)) { last(m) } else { grp(m, 0).to_string() })
    };
    let mut code = false;
    let mut line = |l: &str| {
        let fence = has(&FENCE, l);
        code ^= fence;
        if fence || code {
            return l.to_string();
        }
        let (mut out, mut at) = (String::new(), 0);
        for web in URL.find_iter(l).flatten() {
            out += &bare(&l[at..web.start()]);
            out += web.as_str();
            at = web.end();
        }
        out + &bare(&l[at..])
    };
    text.split('\n').map(&mut line).collect::<Vec<_>>().join("\n")
}

/// 위치를 가리키는 글 하나인가(코드 표시 안에 든 것이 파일인지 볼 때).
pub(super) fn looks_like_path(s: &str) -> bool {
    let s = s.trim();
    if s.is_empty() || URL.find(s).ok().flatten().is_some_and(|m| m.as_str() == s) {
        return false;
    }
    let whole = |re: &Regex| re.find(s).ok().flatten().is_some_and(|m| m.as_str() == s);
    has(&FILE_URL, s) || has(&ABS, s) || (has(&REL, s) && has(&IS_REL, s)) || (whole(&NAME) && !NAMES.contains(&s.to_lowercase().as_str()))
}

// ---------------------------------------------------------------- 마크다운 기호 걷기
rx!(IMG, r"!\[([^\]]*)\]\(([^)]*)\)");
rx!(LINK, r#"\[([^\]\n]+)\]\(\s*<?([^)>\s]*)>?(?:\s+"[^"]*")?\s*\)"#);
rx!(BOLD, r"(\*\*|__)(?=\S)(.+?)(?<=\S)\1");
rx!(ITALIC, r"(?<![\w*])\*(?=[^\s*])([^*\n]+?)(?<=[^\s*])\*(?![A-Za-z0-9_*])");
rx!(STRIKE, r"~~(?=\S)(.+?)(?<=\S)~~");
rx!(TICK, r"`([^`\n]+)`");
rx!(TABLE_SEP, r"^\s*\|?\s*:?-{2,}:?\s*(\|\s*:?-{2,}:?\s*)*\|?\s*$");
rx!(RULE, r"^\s*([-*_])(\s*\1){2,}\s*$");
rx!(HEADING, r"^\s{0,3}#{1,6}\s+(.*?)\s*#*\s*$");
rx!(HEADING_BARE, r"^\s{0,3}#{1,6}\s*$");
rx!(BULLET, r"^(\s*)[-*+•]\s+(?:\[([ xX])\]\s+)?(.*)$");
rx!(QUOTE, r"^\s*(?:>\s?)+");
rx!(TIP, r"^\s*(?:>\s?)+\[!\s*([^\]\s]+)\s*\]\s*(.*)$");
rx!(TAG, r"(?i)</?(?:br|b|strong|i|em|u|code|span|div|p|sup|sub|small|mark)\b[^>]*>");
rx!(BR, r"(?i)<br\s*/?>");
rx!(ANGLE_URL, r"<(https?://[^>\s]+)>");
rx!(FENCE, r"^\s*(```|~~~)");
rx!(STRAY_HASH, r"(?<!\S)#{1,6}(?=\S)(?![0-9])");
rx!(MARKS, r"(?m)[#*_`|>\[\]~<]|^\s*[-+•]\s|[\\/]|\.\w{1,5}\b");
rx!(HELD_RICH, r"\x04(\d+)\x04");

fn is_web(url: &str) -> bool {
    let u = url.to_lowercase();
    u.starts_with("http://") || u.starts_with("https://")
}

/// 줄 앞에 붙어 남은 # 은 걷는다('#1' 같은 번호는 둔다).
fn stray_hash(t: String) -> String {
    if t.trim_start().starts_with('#') {
        sub(&STRAY_HASH, &t, |_| String::new())
    } else {
        t
    }
}

fn common(text: &str) -> String {
    // 인터넷의 그림은 이름을 누르는 링크로. 바깥에서 바로 받아 보이지 않는다
    let t = sub(&IMG, text, |m| if is_web(grp(m, 2).trim()) && !grp(m, 1).trim().is_empty() { grp(m, 0)[1..].to_string() } else { String::new() });
    let t = sub(&ANGLE_URL, &t, |m| grp(m, 1).to_string());
    let t = sub(&BR, &t, |_| " ".into());
    sub(&TAG, &t, |_| String::new())
}

/// 괄호 안에 코드 이름만 적은 것("(`a.py`, `b.py`)")은 괄호째 뺀다.
fn no_code_paren(text: &str, places: bool) -> String {
    if places {
        text.to_string()
    } else {
        sub(&CODE_PAREN, text, |_| String::new())
    }
}

/// 한 줄 안의 꾸밈을 모두 걷는다. places 면 파일 위치를 그대로 둔다.
pub fn inline(text: &str, places: bool) -> String {
    let t = common(&no_code_paren(text, places));
    let t = sub(&LINK, &t, |m| {
        let (label, url) = (grp(m, 1).trim(), grp(m, 2).trim());
        if is_web(url) && (label == url || label.is_empty()) {
            url.to_string()
        } else {
            label.to_string()
        }
    });
    let t = sub(&BOLD, &t, |m| grp(m, 2).to_string());
    let t = sub(&STRIKE, &t, |m| grp(m, 1).to_string());
    let t = sub(&ITALIC, &t, |m| grp(m, 1).to_string());
    // 빈칸이 든 위치(C:\내 문서\a.md)는 코드 표시를 떼면 어디까지가 위치인지 모른다. 떼기 전에 바꾼다
    let t = sub(&TICK, &t, |m| {
        let s = grp(m, 1);
        if !places && looks_like_path(s) && s.contains(' ') {
            word_for(s)
        } else {
            s.to_string()
        }
    });
    let t = stray_hash(t.replace("**", "").replace("``", ""));
    let t = if places { t } else { hide_paths(&t) };
    t.replace('\x03', "")
}

/// 한 줄 안의 꾸밈에서 **굵게**, `코드`, [이름](https…)만 살린다.
pub fn inline_rich(text: &str, places: bool) -> String {
    let hide = |s: &str| if places { s.to_string() } else { hide_paths(s) };
    let mut held: Vec<String> = vec![];
    let mut hold = |v: String| {
        held.push(v);
        format!("\x04{}\x04", held.len() - 1)
    };
    let t = sub(&LINK, &common(&no_code_paren(text, places)), |m| {
        let (label, url) = (grp(m, 1).trim(), grp(m, 2).trim());
        if !is_web(url) {
            return hide(label);
        }
        let l = hide(label);
        if l.is_empty() || l == url {
            hold(url.to_string())
        } else {
            hold(format!("[{l}]({url})"))
        }
    });
    let t = sub(&TICK, &t, |m| {
        let s = grp(m, 1);
        if !places && looks_like_path(s) {
            hide(s)
        } else {
            hold(format!("`{s}`"))
        }
    });
    let t = sub(&BOLD, &t, |m| format!("**{}**", grp(m, 2)));
    let t = sub(&STRIKE, &t, |m| grp(m, 1).to_string());
    let t = sub(&ITALIC, &t, |m| grp(m, 1).to_string());
    let t = hide(&stray_hash(t.replace("``", "")));
    sub(&HELD_RICH, &t, |m| grp(m, 1).parse::<usize>().ok().and_then(|i| held.get(i).cloned()).unwrap_or_default())
}

/// 표 한 줄의 칸들.
pub(super) fn cells(line: &str) -> Vec<&str> {
    line.trim().trim_matches('|').split('|').map(str::trim).collect()
}

pub(super) fn is_row(line: &str) -> bool {
    let s = line.trim();
    s.starts_with('|') && s.matches('|').count() >= 2
}

/// 기호 없는 글: 목록은 '· ' 짧은 줄, 표는 '칸 · 칸' 줄, 코드 울타리는 빼고 안의 줄만.
pub fn md_plain(text: &str, places: bool) -> String {
    if text.is_empty() || !has(&MARKS, text) {
        return text.to_string();
    }
    let (mut out, mut code) = (Vec::<String>::new(), false);
    for line in rich::flatten(&text.replace("\r\n", "\n")).split('\n') {
        if has(&FENCE, line) {
            code = !code;
            continue;
        }
        if code {
            out.push(line.trim_end().into());
            continue;
        }
        if (line.contains('|') && has(&TABLE_SEP, line)) || has(&RULE, line) || has(&HEADING_BARE, line) {
            continue;
        }
        let mut ln = match HEADING.captures(line) {
            Ok(Some(c)) => grp(&c, 1).to_string(),
            _ => line.to_string(),
        };
        ln = match TIP.captures(ln.clone().as_str()) {
            Ok(Some(c)) => [grp(&c, 1), grp(&c, 2)].into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(": "),
            _ => sub(&QUOTE, &ln, |_| String::new()),
        };
        if is_row(&ln) {
            ln = cells(&ln).into_iter().filter(|c| !c.is_empty()).collect::<Vec<_>>().join(" · ");
        }
        if let Ok(Some(c)) = BULLET.captures(ln.clone().as_str()) {
            let deep = grp(&c, 1).replace('\t', "    ").len() >= 2;
            ln = format!("{}· {}", if deep { "  " } else { "" }, grp(&c, 3));
        }
        out.push(inline(&ln, places).trim_end().into());
    }
    squeeze(&out.join("\n"))
}

/// 빈 줄은 하나까지, 줄 안의 겹친 빈칸은 하나로(줄 맨 앞 들여쓰기는 둔다).
fn squeeze(t: &str) -> String {
    let mut out: Vec<String> = vec![];
    for line in t.split('\n') {
        let pad = line.len() - line.trim_start_matches(' ').len();
        let mut body = line[pad..].trim_end().to_string();
        while body.contains("  ") {
            body = body.replace("  ", " ");
        }
        if body.is_empty() && out.last().is_none_or(|l| l.is_empty()) {
            continue;
        }
        out.push(if body.is_empty() { body } else { format!("{}{body}", &line[..pad]) });
    }
    out.join("\n").trim().to_string()
}

/// 한 줄 자리(밑글, 알림, 보고 머리): 기호를 걷고 줄바꿈을 띄어쓰기로.
pub fn one_line(text: &str, places: bool) -> String {
    let t = md_plain(text, places);
    if t.contains('\n') {
        crate::util::one_line(&t.replace("· ", ""))
    } else {
        t
    }
}

// ---------------------------------------------------------------- 위치를 묻는 말
rx!(
    ASK_PLACE,
    r"(?i)(파일|결과|저장|문서|그림|사진|시안|영상|자료|글|폴더|만든\s*것|앱)\S{0,6}\s*\S{0,6}\s*(어디|위치|경로|주소|폴더\s*(가|는|이|좀|알려))|(어디|어느\s*폴더)\S{0,3}\s*(에|다)?\s*(있|저장|뒀|두었|넣었|만들|보관|놓)|(위치|경로|파일\s*(이름|명)|파일\s*주소|폴더)\s*(좀\s*)?(알려|말해|보여|뭐|어디|는\?|\?)|\b(path|where\s+is|file\s*name)\b"
);

/// 사용자가 파일이나 결과의 자리를 물었나. 그 답에서는 위치를 그대로 둔다.
pub fn asks_place(text: &str) -> bool {
    let t = crate::util::one_line(text);
    !t.is_empty() && has(&ASK_PLACE, &t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_become_plain_words() {
        assert_eq!(hide_paths("drafts/보고.md 를 고쳤어요"), "글을 고쳤어요");
        assert_eq!(hide_paths(r"C:\Users\kim\Work\drafts\a.html 로 만들었어요"), "화면으로 만들었어요");
        assert_eq!(hide_paths("작업실/표.xlsx 과 https://a.com/b.md 를 봤어요"), "표와 https://a.com/b.md 를 봤어요");
        assert_eq!(hide_paths("12/3 회의, node.js 설명"), "12/3 회의, node.js 설명");
        assert_eq!(hide_paths("점검표(a.md)를 만들고 server.py:12 를 고침"), "점검표를 만들고 코드를 고침");
        assert_eq!(hide_paths(r"`\\nas\share\a.pdf` 에 있어요"), "`문서` 에 있어요");
        assert_eq!(hide_paths("고친 곳: a.py 17, 26줄"), "고친 곳: 코드");
        assert_eq!(hide_paths("a.py 60,000번 돌렸어요"), "코드 60,000번 돌렸어요");
    }

    #[test]
    fn a_place_can_be_cut_down_to_its_name() {
        let t = "표는 작업실/여행/비용.csv 에 있어요. https://a.com/b/c.html 12/3, /tmp/여행/ 와 C:\\일\\보고.md:12";
        assert_eq!(names_only(t), "표는 비용.csv 에 있어요. https://a.com/b/c.html 12/3, 여행 와 보고.md:12");
        assert_eq!(names_only(r"`C:\새 폴더\내 표.csv` 와 `~/내 글/a.md`"), "`내 표.csv` 와 `a.md`");
        assert_eq!(names_only("[글](drafts/a.md)\n```\ncat drafts/a.md\n```"), "[글](a.md)\n```\ncat drafts/a.md\n```");
    }

    #[test]
    fn markdown_marks_go_away() {
        let t = "## 결과\n\n- **핵심**: `a.md` 를 봤어요\n  - 둘째\n| 이름 | 값 |\n|---|---|\n| 가 | 1 |\n```py\nx = 1\n```\n\n\n끝";
        assert_eq!(md_plain(t, false), "결과\n\n· 핵심: 글을 봤어요\n  · 둘째\n이름 · 값\n가 · 1\nx = 1\n\n끝");
        assert_eq!(md_plain("> [!팁] 먼저 맡겨요\n> 나중에 찾아요", false), "팁: 먼저 맡겨요\n나중에 찾아요");
        assert_eq!(one_line("- 하나\n- 둘", false), "하나 둘");
        assert_eq!(inline("[보고서](https://a.com/x) 와 [글](drafts/a.md)", false), "보고서 와 글");
        assert_eq!(inline(r"`C:\내 문서\보고 서.md` 를 고침", false), "글을 고침");
        assert_eq!(inline("*기울임*도, 2*3*4 와 *a*b", false), "기울임도, 2*3*4 와 *a*b");
        assert_eq!(inline("![간판](https://a.com/x.png) ![](https://a.com/y.png)![글](x.png)", false).trim(), "간판");
    }

    #[test]
    fn a_question_about_the_place_is_found() {
        assert!(asks_place("그 파일 어디에 있어?"));
        assert!(asks_place("결과 저장 위치 알려 줘"));
        assert!(!asks_place("보고서 써 줘"));
    }
}
