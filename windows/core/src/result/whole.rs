//! 파일이 여럿인 웹 화면을 한 장으로 묶는다. 미리 보기는 다른 주소에 닿지 못하게 가두어 두므로, 옆에 둔 모양과 그림을 화면 안에 넣어 준다.
//! 묶는 것은 그 화면과 같은 폴더(와 그 아래)에 있는 파일뿐이다.
use super::files::{self, kind_of, text_of};
use super::plain::{grp, has, rx, sub};
use crate::util::{ext, from_url};
use base64::prelude::*;
use std::cell::Cell;
use std::path::{Path, PathBuf};

rx!(STYLE, r#"(?i)<link\b(?=[^>]*\brel\s*=\s*["']?stylesheet)[^>]*?\bhref\s*=\s*["']?([^"'\s>]+)["']?[^>]*>"#);
rx!(SCRIPT, r#"(?i)<script\b([^>]*?)\bsrc\s*=\s*["']?([^"'\s>]+)["']?([^>]*)>\s*</script\s*>"#);
rx!(PICTURE, r#"(?i)(<(?:img|source|video|audio)\b[^>]*?\b(?:src|poster)\s*=\s*)(["'])([^"']+)["']"#);
rx!(URL, r#"(?i)url\(\s*["']?([^"')]+?)["']?\s*\)"#);
rx!(AWAY, r"(?i)^(?:[a-z][a-z0-9+.-]*:|//|/|#)");

/// 한 장에 넣어 주는 크기. 넘는 것은 빼고 보인다.
const ROOM: u64 = 24 << 20;

struct Bundle {
    home: PathBuf,
    left: Cell<u64>,
}

/// 옆의 파일을 넣은 한 장. 넣을 것이 없으면 None.
pub fn page(at: &Path) -> Option<String> {
    let html = text_of(at, 8 << 20);
    if ![&STYLE, &SCRIPT, &PICTURE, &URL].iter().any(|r| has(r, &html)) {
        return None;
    }
    let from = at.parent()?;
    let b = Bundle { home: files::real(from)?, left: Cell::new(ROOM) };
    let t = b.pictures(&html, from);
    let t = sub(&STYLE, &t, |c| b.style(from, grp(c, 1)).unwrap_or_else(|| grp(c, 0).to_string()));
    let t = sub(&SCRIPT, &t, |c| {
        let code = b.text(from, grp(c, 2), "js mjs").map(|(_, t)| t.replace("</script", r"<\/script"));
        code.map_or_else(|| grp(c, 0).to_string(), |code| format!("<script{}{}>{code}</script>", grp(c, 1), grp(c, 3)))
    });
    (t != html).then_some(t)
}

impl Bundle {
    /// 적힌 주소가 가리키는 옆 파일. 바깥 주소와 폴더 밖은 없는 것으로 친다.
    fn near(&self, from: &Path, link: &str) -> Option<PathBuf> {
        if has(&AWAY, link) {
            return None;
        }
        let p = files::real(&from.join(from_url(link.split(['?', '#']).next()?)))?;
        let inner = p.strip_prefix(&self.home).ok()?;
        if inner.components().any(|c| c.as_os_str().to_string_lossy().starts_with('.')) {
            return None;
        }
        let left = self.left.get().checked_sub(std::fs::metadata(&p).ok().filter(|m| m.is_file())?.len())?;
        self.left.set(left);
        Some(p)
    }

    fn text(&self, from: &Path, link: &str, kinds: &str) -> Option<(PathBuf, String)> {
        let p = self.near(from, link).filter(|p| kinds.split(' ').any(|k| k == ext(p)))?;
        let t = text_of(&p, ROOM);
        Some((p, t))
    }

    fn style(&self, from: &Path, link: &str) -> Option<String> {
        let (p, css) = self.text(from, link, "css")?;
        Some(format!("<style>{}</style>", self.urls(&css, p.parent()?).replace("</style", r"<\/style")))
    }

    fn urls(&self, t: &str, from: &Path) -> String {
        sub(&URL, t, |c| self.data(from, grp(c, 1)).map_or_else(|| grp(c, 0).to_string(), |d| format!("url({d})")))
    }

    fn pictures(&self, html: &str, from: &Path) -> String {
        let t = sub(&PICTURE, html, |c| self.data(from, grp(c, 3)).map_or_else(|| grp(c, 0).to_string(), |d| format!("{}\"{d}\"", grp(c, 1))));
        self.urls(&t, from)
    }

    fn data(&self, from: &Path, link: &str) -> Option<String> {
        const FONTS: [(&str, &str); 4] = [("woff2", "font/woff2"), ("woff", "font/woff"), ("ttf", "font/ttf"), ("otf", "font/otf")];
        let p = self.near(from, link)?;
        let media = kind_of(&p).filter(|k| ["image", "video", "audio"].contains(&k.0)).map(|k| k.1);
        let ctype = media.or_else(|| FONTS.iter().find(|f| f.0 == ext(&p)).map(|f| f.1))?;
        Some(format!("data:{ctype};base64,{}", BASE64_STANDARD.encode(std::fs::read(&p).ok()?)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_of_many_files_becomes_one() {
        let dir = crate::temp::folder("whole");
        let at = |n: &str| dir.join(n);
        std::fs::create_dir_all(at("가게/모양")).unwrap();
        std::fs::write(at("비밀.css"), "body{color:red}").unwrap();
        std::fs::write(at("가게/모양/main.css"), "h1{background:url('../점.png')}").unwrap();
        std::fs::write(at("가게/점.png"), b"\x89PNG").unwrap();
        std::fs::write(at("가게/app.js"), "document.title='</script>'").unwrap();
        let html = r#"<link rel="stylesheet" href="모양/main.css"><link href='../비밀.css' rel=stylesheet><link rel="icon" href="점.png"><img alt="" src="점.png"><script defer src="app.js?v=2"></script><script src="https://a.test/x.js"></script>"#;
        std::fs::write(at("가게/index.html"), html).unwrap();
        let got = page(&at("가게/index.html")).unwrap();
        assert!(got.starts_with("<style>h1{background:url(data:image/png;base64,iVBORw==)}</style>"), "{got}");
        assert!(got.contains(r"<script defer >document.title='<\/script>'</script>"), "{got}");
        assert!(got.contains(r#"<img alt="" src="data:image/png;base64,iVBORw==">"#), "{got}");
        assert!(got.contains("href='../비밀.css'") && got.contains("https://a.test/x.js"), "폴더 밖과 바깥 주소는 그대로: {got}");
        std::fs::write(at("가게/혼자.html"), "<style>a{}</style><h1>안녕</h1>").unwrap();
        assert_eq!(page(&at("가게/혼자.html")), None);
    }
}
