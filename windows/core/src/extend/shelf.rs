//! 받아 쓰기 좋은 꾸러미의 목록. 만든 이의 공개 저장소에서 받으며, plop 에는 싣지 않는다.
//! 받기를 누르면 여느 것처럼 살펴본 뒤 붙일지 묻는다. 줄마다: 이름, 하는 일, 받을 곳, 저장소 안의 자리들, 맞는 일의 말.

pub struct Book {
    pub name: &'static str,
    pub about: &'static str,
    pub git: &'static str,
    pub paths: &'static [&'static str],
    pub rule: &'static str,
}

pub const BOOKS: [Book; 6] = [
    Book {
        name: "docs",
        about: "워드·PDF·파워포인트·엑셀 파일을 만들고 고치는 법",
        git: "https://github.com/anthropics/skills.git",
        paths: &["skills/docx", "skills/pdf", "skills/pptx", "skills/xlsx"],
        rule: r"docx|워드|word\s*(파일|문서)|pdf|pptx|ppt|파워포인트|발표\s*자료|슬라이드|xlsx|엑셀|excel|스프레드시트|보고서\s*파일",
    },
    Book {
        name: "kordoc",
        about: "한글(HWP) 문서를 읽고 만드는 법",
        git: "https://github.com/chrisryugj/kordoc.git",
        paths: &["plugins/kordoc"],
        rule: r"hwp|hwpx|한글\s*(파일|문서)|공문|기안|품의|안내문",
    },
    Book {
        name: "korean-law",
        about: "법제처 자료로 법령과 판례를 찾는 법",
        git: "https://github.com/chrisryugj/korean-law-mcp.git",
        paths: &["plugins/korean-law"],
        rule: "법령|법률|조례|시행령|시행규칙|판례|법제처",
    },
    Book {
        name: "modern-web-guidance",
        about: "요즘 브라우저에 맞게 웹 화면을 만드는 법",
        git: "https://github.com/GoogleChrome/modern-web-guidance.git",
        paths: &[],
        rule: r"html|css|웹\s*(화면|페이지|사이트|앱)|javascript|자바스크립트|프론트",
    },
    Book {
        name: "impeccable",
        about: "화면 디자인을 다듬는 법",
        git: "https://github.com/pbakaus/impeccable.git",
        paths: &["plugin"],
        rule: r"웹\s*(화면|페이지|사이트)|랜딩|대시보드|디자인|시안|\bui\b|\bux\b|화면\s*(다듬|고치|만들|설계)",
    },
    Book {
        name: "scrapling",
        about: "웹에서 자료를 모으는 법",
        git: "https://github.com/D4Vinci/Scrapling.git",
        paths: &["agent-skill/Scrapling-Skill"],
        rule: r"긁어|스크래핑|스크랩|크롤|scrap|crawl|사이트에서\s*(모아|가져|뽑)|웹\s*자료\s*(모아|수집)|수집해",
    },
];

pub fn find(name: &str) -> Option<&'static Book> {
    BOOKS.iter().find(|b| b.name == name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_book_says_when_it_fits() {
        for b in &BOOKS {
            assert!(regex::Regex::new(b.rule).is_ok_and(|re| !re.is_match("안녕")), "{}", b.name);
            assert!(b.git.starts_with("https://") && b.git.ends_with(".git"));
        }
    }
}
