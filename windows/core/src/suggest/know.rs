//! AI 에게 넘길 '이 사람에 대해 아는 것'(server/suggest.py interests). 받은 글을 통째로 넘기지 않고 한 줄씩 짧게, 비밀처럼 보이는 줄은 빼고 넘긴다.
use super::shelf::Shelf;
use crate::memory;
use crate::prelude::*;
use crate::talk::ATT_MARK;
use regex::Regex;
use std::sync::LazyLock;

const DAYS: f64 = 14.0 * 86400.0;

#[derive(Default)]
pub struct Know {
    /// 기억해 둔 것 가운데 관심사
    pub me: Vec<String>,
    /// 요즘 맡긴 말
    pub recent: Vec<String>,
    /// 요즘 일의 주제
    pub topics: Vec<String>,
    pub liked: Vec<String>,
    pub disliked: Vec<String>,
}

pub fn gather(app: &A) -> Know {
    Know { me: memory::interests(app), ..done(&app.store) }
}

/// 맡긴 말과 골라 온 것에서 보이는 것.
pub(super) fn done(s: &Store) -> Know {
    let shelf = Shelf::read(s);
    let titles = |list: Vec<&Value>| -> Vec<String> {
        let line = |i: &&Value| format!("{}{}", head(st(&i["title"]), 60), if truthy(&i["topic"]) { format!(" ({})", st(&i["topic"])) } else { String::new() });
        list.iter().take(10).map(line).collect()
    };
    let topics = |side: &str| -> Vec<String> {
        let mut all: Vec<(&String, i64)> = shelf.0[side].as_object().into_iter().flatten().map(|(k, v)| (k, int(v))).collect();
        all.sort_by_key(|(_, n)| -n);
        all.iter().take(8).map(|(k, _)| format!("주제: {k}")).collect()
    };
    Know {
        me: vec![],
        recent: recent(s),
        topics: cats(s),
        liked: [titles(shelf.kept()), topics("more")].concat(),
        disliked: [titles(shelf.hidden()), topics("less")].concat(),
    }
}

impl Know {
    /// 아는 것이 하나도 없다.
    pub fn nothing(&self) -> bool {
        self.me.is_empty() && self.recent.is_empty() && self.topics.is_empty() && self.liked.is_empty()
    }
}

fn recent(s: &Store) -> Vec<String> {
    static URL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"https?://\S+").expect("고정 정규식"));
    // 맡긴 말과 나눈 대화를 함께 본다. 같은 말이 두 군데에 있으면 하나로 친다
    let sql = "SELECT text, created at FROM entries WHERE created>=?1 AND IFNULL(src,'') NOT IN ('schedule','suggest','agent','signal','test') \
               UNION ALL SELECT text, at FROM talk WHERE role='me' AND at>=?1 ORDER BY at DESC LIMIT 200";
    let mut out: Vec<String> = vec![];
    for r in s.q(sql, [now() - DAYS]) {
        let text = r.s("text").split(ATT_MARK).next().unwrap_or("").to_string();
        let line = head(&one_line(&URL.replace_all(&text, "(주소)")), 80);
        if line.chars().count() >= 4 && !memory::secret(&text) && !out.contains(&line) && out.len() < 30 {
            out.push(line);
        }
    }
    out
}

fn cats(s: &Store) -> Vec<String> {
    let rows = s.q("SELECT cat FROM jobs WHERE created>=? AND IFNULL(cat,'')!='' GROUP BY cat ORDER BY MAX(id) DESC LIMIT 10", [now() - DAYS]);
    rows.iter().map(|r| r.s("cat").trim().to_string()).collect()
}

/// "- 하나\n- 둘"
pub fn lines(list: &[String]) -> String {
    if list.is_empty() {
        return "- (없음)".into();
    }
    list.iter().map(|x| format!("- {x}")).collect::<Vec<_>>().join("\n")
}
