//! 담은 링크를 열어 제목, 설명, 대표 그림을 채운다. AI 를 부르지 않으므로 AI 가 쉬는 동안에도 메모가 무엇인지 보인다.
//! (Mac 판은 이것까지 AI 가 읽을 때 함께 한다: server/memo.py ponder)
use super::table::{self, LIVE};
use super::{files, save};
use crate::prelude::*;
use crate::reading::film;
use crate::reading::link::{self, Kind};
use crate::reading::net::Web;
use crate::reading::page::{self, Page};
use regex::Regex;
use std::sync::LazyLock;

/// 본문에서 옮겨 두는 길이. 나중에 이 글로 물음에 답하므로 넉넉히 남긴다
const BODY: usize = 7000;

/// 아직 열어 보지 않은 링크 하나. 다른 PC 에서 옮겨 온 묵은 메모까지 한꺼번에 열지는 않는다.
pub fn next(s: &Store) -> Option<Row> {
    let sql =
        format!("SELECT * FROM memos WHERE IFNULL(url,'')!='' AND read_at IS NULL AND {LIVE} AND (state='reading' OR redo=1 OR created>?) ORDER BY id LIMIT 1");
    s.one(&sql, [now() - 86400.0])
}

pub fn look(s: &Store, web: &Web, m: &Row) {
    let id = m.i("id");
    match page::long(web, m.s("url"), BODY) {
        Ok(mut page) => {
            // 영상은 자막까지 읽으면 무슨 이야기인지 다 안 것이다
            if let Some(script) = film::script(m.s("url")) {
                (page.body, page.lack) = (script, None);
            }
            fill(s, m, &page);
            if let Some(at) = &page.picture {
                files::cover(s, web, id, at);
            }
        }
        Err(why) => table::set(s, id, json!({"read_at": now(), "lack": format!("{} 읽지 못했어요: {why}", subject(m))})),
    }
    s.changed();
}

/// "유튜브 영상을", "인스타그램 게시물을", "이 주소를"
fn subject(m: &Row) -> &'static str {
    match Kind::named(m.s("kind")) {
        Some(Kind::Youtube) => "유튜브 영상을",
        Some(Kind::Instagram) => "인스타그램 게시물을",
        Some(Kind::Pinterest) => "핀을",
        _ => "이 주소를",
    }
}

fn fill(s: &Store, m: &Row, p: &Page) {
    let mut cols = json!({"read_at": now(), "lack": p.lack, "source": head(&p.from, 48), "raw_notes": head(&notes(p), save::NOTES)});
    if !p.title.is_empty() && bare_title(m) {
        cols["title"] = json!(clip(&p.title, 100));
    }
    if !p.about.is_empty() && !m.b("summary") {
        cols["summary"] = json!(clip(&p.about, 500));
    }
    table::set(s, m.i("id"), cols);
}

/// 읽은 것을 한 글로. AI 가 따져 볼 때 이것을 읽는다.
fn notes(p: &Page) -> String {
    let lines = [("제목", &p.title), ("사이트", &p.from), ("설명", &p.about), ("본문 앞부분", &p.body)];
    let lines: Vec<String> = lines.iter().filter(|(_, v)| !v.is_empty()).map(|(k, v)| format!("{k}: {v}")).collect();
    lines.join("\n")
}

/// 제목이 비었거나 주소와 사이트 이름뿐인가. 이런 제목은 읽은 제목으로 바꿔도 된다.
pub fn bare_title(m: &Row) -> bool {
    static ADDRESS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?:https?://)?[\w.-]+\.[a-z]{2,}(?:/\S*)?$").expect("고정 정규식"));
    let t = m.s("title").trim().to_lowercase();
    let url = m.s("url").trim();
    t.is_empty()
        || (!url.is_empty()
            && ([link::site(url), m.s("source").trim().to_lowercase(), url.to_lowercase(), link::norm(url).to_lowercase()].contains(&t)
                || ADDRESS.is_match(&t)))
}
