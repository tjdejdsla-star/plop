//! AI 에게 넘길 '이 사람에 대해 아는 것'(server/suggest.py interests). 받은 글을 통째로 넘기지 않고 한 줄씩 짧게, 비밀처럼 보이는 줄은 빼고 넘긴다.
use super::shelf::Shelf;
use crate::prelude::*;
use crate::project::rules;
use crate::talk::ATT_MARK;
use crate::{memory, own};
use regex::Regex;
use std::path::PathBuf;
use std::sync::LazyLock;

const DAYS: f64 = 14.0 * 86400.0;
/// 프로젝트 하나에서 보는 끝낸 일의 수
const EACH: i64 = 14;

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

/// 이 자료를 찾을 때 적힌 (제목, 까닭). 대어 보며 다시 적은 말에는 이 컴퓨터의 파일에서 본 것이 들 수 있어, 인터넷을 보는 AI 에게는 이것만 준다.
pub(super) fn found(i: &Value) -> (&str, &str) {
    match &i["first"] {
        Value::Null if truthy(&i["fit_at"]) => (st(&i["name"]), ""),
        Value::Null => (st(&i["title"]), st(&i["why"])),
        first => (st(&first["title"]), st(&first["why"])),
    }
}

/// 맡긴 말과 골라 온 것에서 보이는 것.
pub(super) fn done(s: &Store) -> Know {
    let shelf = Shelf::read(s);
    let titles = |list: Vec<&Value>| -> Vec<String> {
        let line = |i: &&Value| format!("{}{}", head(found(i).0, 60), if truthy(&i["topic"]) { format!(" ({})", st(&i["topic"])) } else { String::new() });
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

/// 지금 하는 일의 모습.
#[derive(Default)]
pub struct Work {
    /// "이름: 무엇을 하는 곳 / 폴더"
    pub projects: Vec<String>,
    /// 요즘 끝낸 일 "[프로젝트] 무엇: 어떻게 됐는지"
    pub done: Vec<String>,
}

pub fn work(s: &Store) -> Work {
    let rows = s.q("SELECT name, about FROM projects WHERE state='on' ORDER BY updated DESC LIMIT 12", []);
    let project = |r: &Row| {
        let name = r.s("name");
        // 다른 프로젝트와 가르려고 적은 뒷말은 뺀다
        let about = head(&one_line(r.s("about").split("맡지 않는 일").next().unwrap_or("")), 120);
        let dir = folder(s, name).map_or(String::new(), |d| format!(" / {}", d.display()));
        format!("{name}: {about}{dir}")
    };
    Work { projects: rows.iter().map(project).collect(), done: finished(s) }
}

/// 그 프로젝트의 것이 든 폴더. plop 자신을 다루는 프로젝트는 알려 둔 원본에서 본다.
pub fn folder(s: &Store, name: &str) -> Option<PathBuf> {
    let ours = || own::folder(s).filter(|_| ["plop", "플롭"].contains(&name.to_lowercase().as_str()));
    ours().or_else(|| rules::dir(s, name))
}

/// 프로젝트마다 요즘 끝낸 일 몇. 무엇이 이미 있고 어떤 모습인지 아는 바탕이 된다.
fn finished(s: &Store) -> Vec<String> {
    let sql = "SELECT topic, title, summary FROM (SELECT *, ROW_NUMBER() OVER (PARTITION BY topic ORDER BY finished DESC) AS n FROM jobs \
               WHERE status='done' AND parent IS NULL AND IFNULL(topic,'')!='' AND IFNULL(summary,'')!='' AND finished>=?) WHERE n<=? ORDER BY topic, n LIMIT 80";
    let rows = s.q(sql, (now() - 1.5 * DAYS, EACH));
    let kept = rows.iter().filter(|r| !memory::secret(r.s("title")) && !memory::secret(r.s("summary")));
    kept.map(|r| format!("[{}] {}: {}", r.s("topic"), head(r.s("title"), 40), head(&one_line(r.s("summary")), 110))).collect()
}

/// "- 하나\n- 둘"
pub fn lines(list: &[String]) -> String {
    if list.is_empty() {
        return "- (없음)".into();
    }
    list.iter().map(|x| format!("- {x}")).collect::<Vec<_>>().join("\n")
}
