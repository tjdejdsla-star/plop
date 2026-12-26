//! 링크로 보낼 글: 끝난 일의 결과를 보기 조각으로 나누고, 이 PC 의 자리(파일 경로)는 뺀다.
use crate::prelude::*;
use regex::Regex;
use std::sync::LazyLock;

const MOST: usize = 600;
const LONG: usize = 20_000;

/// 집과 작업 폴더. 이름에 빈칸이 든 폴더는 아래의 꼴만으로는 앞부분만 걸려서 따로 본다.
fn own_places() -> Option<Regex> {
    let either = |p: std::path::PathBuf| {
        let p = p.to_string_lossy().replace('\\', "/");
        let p = p.trim_end_matches('/').to_string();
        (p.len() > 3).then(|| p.split('/').map(regex::escape).collect::<Vec<_>>().join(r"[\\/]"))
    };
    let all: Vec<String> = [conf::work_dir(), conf::home()].into_iter().filter_map(either).collect();
    Regex::new(&format!(r"(?i)(?:{})(?:[\\/][^\s)\]]*)?", all.join("|"))).ok().filter(|_| !all.is_empty())
}

struct Hide(Option<Regex>);

impl Hide {
    fn from(&self, line: &str) -> String {
        static ANY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"(?i)(?:\b[a-z]:[\\/]|/(?:Users|home)/|~[\\/])[^\s)\]"'<>|]*"#).expect("고정된 꼴"));
        let line = self.0.as_ref().map_or(line.into(), |r| r.replace_all(line, "…"));
        ANY.replace_all(&line, "…").into_owned()
    }
}

/// 결과 글 → 보기 조각. 마크다운 기호는 뗀다.
fn blocks(text: &str, hide: &Hide) -> Vec<Value> {
    static HEAD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^#{1,6}\s+(.*)").expect("고정된 꼴"));
    static ITEM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?:[-*•]|\d+[.)])\s+(.*)").expect("고정된 꼴"));
    static LINK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[([^\]]+)\]\([^)]+\)").expect("고정된 꼴"));
    static MARK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\*\*|__|`").expect("고정된 꼴"));
    static WHERE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^(?:파일|경로|file)\s*[:：]").expect("고정된 꼴"));
    let (mut out, mut code): (Vec<Value>, Option<Vec<String>>) = (vec![], None);
    let boxed = |lines: Vec<String>| json!({"t": "code", "s": lines.join("\n").chars().take(LONG).collect::<String>()});
    for line in text.lines() {
        if line.trim().starts_with("```") {
            match code.take() {
                Some(lines) => out.push(boxed(lines)),
                None => code = Some(vec![]),
            }
            continue;
        }
        let safe = hide.from(line);
        if let Some(lines) = &mut code {
            lines.push(safe);
            continue;
        }
        let safe = safe.trim();
        if let Some(h) = HEAD.captures(safe) {
            out.push(json!({"t": "h", "s": h[1].trim_matches(['*', ' '])}));
            continue;
        }
        let item = ITEM.captures(safe);
        let said = LINK.replace_all(item.as_ref().map_or(safe, |m| m.get(1).map_or("", |g| g.as_str())), "$1");
        let said = MARK.replace_all(&said, "");
        if !said.is_empty() && !WHERE.is_match(&said) {
            out.push(json!({"t": if item.is_some() { "li" } else { "p" }, "s": said}));
        }
    }
    out.extend(code.filter(|c| !c.is_empty()).map(boxed));
    out.truncate(MOST);
    out
}

/// 끝난 일 하나 → {v, title, meta, blocks}. 그런 일이 없으면 None.
pub fn of(s: &Store, jid: i64) -> Option<Value> {
    let job = s.job(jid)?;
    let done = s.one("SELECT title, summary FROM done WHERE job_id=? ORDER BY at DESC LIMIT 1", [jid]);
    let pick = |k: &str| done.as_ref().map(|d| d.s(k)).filter(|t| !t.is_empty()).unwrap_or(job.s(k)).to_string();
    let hide = Hide(own_places());
    let title = Some(crate::threads::text::plain(&hide.from(&pick("title")), Some(80))).filter(|t| !t.is_empty()).unwrap_or_else(|| "결과".into());
    let (summary, body) = (pick("summary"), crate::result::lines::reported(job.s("result_text")));
    let mut all = blocks(&summary, &hide);
    if !body.trim().is_empty() && body.trim() != summary.trim() {
        all.push(json!({"t": "h", "s": "자세히"}));
        all.extend(blocks(body, &hide));
    }
    let when = job.of("finished").unwrap_or_else(now);
    Some(json!({"v": 1, "title": title, "meta": fmt("%-m월 %-d일 plop 결과", when), "blocks": all}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_result_is_cut_into_plain_pieces() {
        let text = "# **정리**\n- 하나 [자세히](https://a.b/c)\n2) `둘`\n그냥 **글**\n파일: C:\\Users\\hong\\a.txt\n```\ncode\n```\n";
        let got = blocks(text, &Hide(None));
        let seen: Vec<_> = got.iter().map(|b| (st(&b["t"]), st(&b["s"]))).collect();
        assert_eq!(seen, [("h", "정리"), ("li", "하나 자세히"), ("li", "둘"), ("p", "그냥 글"), ("code", "code")]);
    }

    #[test]
    fn places_on_this_pc_are_left_out() {
        let hide = Hide(Regex::new(r"(?i)(?:C:[\\/]Users[\\/]Hong\ Gil)(?:[\\/][^\s)\]]*)?").ok());
        for line in [r"C:\Users\Hong Gil\plop\보고서.docx", "D:/자료/표.xlsx", "/Users/me/a", r"~\문서\a.md"] {
            assert_eq!(hide.from(&format!("{line} 에 두었어요")), "… 에 두었어요", "{line}");
        }
        assert_eq!(hide.from("3~5일 걸려요. 비율은 1:3"), "3~5일 걸려요. 비율은 1:3");
        assert_eq!(hide.from("https://example.com/home/a"), "https://example.com/home/a".replace("/home/a", "…"));
    }
}
