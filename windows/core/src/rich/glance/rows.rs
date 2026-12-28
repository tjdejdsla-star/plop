//! 도식 블록의 줄과 칸.
use crate::rich::read::{lines, plain};
use crate::util::head;
use regex::Regex;
use serde_json::{json, Map, Value};
use std::sync::LazyLock;

const NAME: usize = 60;
const SAY: usize = 90;

macro_rules! rx {
    ($($name:ident = $pat:expr;)*) => { $(static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new($pat).expect("고정 정규식"));)* };
}
rx! {
    NUMBERED = r"^\s*\d{1,2}[.)]\s+";
    BULLET = r"^(\s*)[-+•]\s+";
    GROUP = r"^\s*\[(.+)\]\s*$";
    FOOT = r"^\s*>\s*(.+)$";
}

#[derive(Debug, Default)]
pub(super) struct Row {
    pub cells: Vec<String>,
    /// 짚을 것
    pub key: bool,
    /// 0 은 그대로 쓴 줄, 1 은 `- `, 2 는 더 들여 쓴 `- `
    pub depth: usize,
    /// `[지금 | 값]` 처럼 묶음의 이름인 줄
    pub group: bool,
}

/// 블록 하나.
#[derive(Debug, Default)]
pub(super) struct Sheet {
    pub top: Row,
    pub rows: Vec<Row>,
    pub foot: String,
}

fn starred(s: &str) -> Option<&str> {
    s.trim().strip_prefix('*').filter(|r| !r.starts_with('*'))
}

impl Row {
    fn read(line: &str) -> Row {
        let group = GROUP.captures(line).map(|c| c[1].to_string());
        let depth = BULLET.captures(line).map_or(0, |c| if c[1].replace('\t', "  ").len() < 2 { 1 } else { 2 });
        let text = group.clone().unwrap_or_else(|| BULLET.replace(line, "").into_owned());
        let text = NUMBERED.replace(&text, "");
        let key = starred(&text);
        let text = key.unwrap_or(&text).trim();
        // 앞 칸을 비운 줄(`| 왼쪽 | 오른쪽`)은 그대로 두고, 표처럼 양끝을 막은 줄만 벗긴다
        let text = if text.starts_with('|') && text.ends_with('|') { text.trim_matches('|') } else { text };
        let mut cells: Vec<String> = text.split('|').enumerate().map(|(i, c)| head(&plain(c), if i == 0 { NAME } else { SAY })).collect();
        // `| * 이름 |` 처럼 칸 안에 붙인 표시
        let inner = starred(&cells[0]).map(|s| s.trim().to_string());
        let key = key.is_some() || inner.is_some();
        if let Some(name) = inner {
            cells[0] = name;
        }
        Row { cells, key, depth, group: group.is_some() }
    }

    pub fn at(&self, i: usize) -> &str {
        self.cells.get(i).map_or("", String::as_str)
    }

    pub fn has(&self, i: usize) -> bool {
        !self.at(i).is_empty()
    }

    /// 있는 칸만 이름을 붙여 싣는다. 이름이 "" 인 칸은 건너뛴다.
    pub fn show(&self, names: &[&str]) -> Value {
        let mut out = Map::new();
        for (i, name) in names.iter().enumerate().filter(|(i, n)| !n.is_empty() && self.has(*i)) {
            let (text, say) = self.at(i).split_once(" / ").map_or((self.at(i), ""), |(a, b)| (a.trim(), b.trim()));
            // 덧붙인 말의 자리가 따로 있는 칸만 둘로 나누고, 나머지는 한 줄로 잇는다
            let small = match *name {
                "name" => Some("sub".to_string()),
                "of" | "was" | "now" | "a" | "b" => Some(format!("{name}Sub")),
                _ => None,
            };
            let mut put = |key: &str, text: &str| match out.get(key).and_then(Value::as_str).map(|was| format!("{was}, {text}")) {
                Some(both) => out.insert(key.into(), json!(both)),
                None => out.insert(key.into(), json!(text)),
            };
            put(name, text);
            if !say.is_empty() {
                put(small.as_deref().unwrap_or(name), say);
            }
        }
        if self.key {
            out.insert("key".into(), json!(true));
        }
        Value::Object(out)
    }
}

impl Sheet {
    pub fn read(body: &str) -> Sheet {
        let mut sheet = Sheet::default();
        for line in lines(body) {
            match FOOT.captures(line) {
                Some(c) => sheet.foot = plain(&c[1]),
                None => sheet.rows.push(Row::read(line)),
            }
        }
        sheet.rows.retain(|r| r.cells.iter().any(|c| !c.is_empty()));
        if sheet.rows.first().is_some_and(|r| !r.group && !r.key && r.depth == 0) {
            sheet.top = sheet.rows.remove(0);
        }
        // 짚는 것은 하나뿐이다. 여럿을 짚으면 처음 것만 남긴다
        let first = sheet.rows.iter().position(|r| r.key);
        sheet.rows.iter_mut().enumerate().for_each(|(i, r)| r.key = Some(i) == first);
        sheet
    }
}
