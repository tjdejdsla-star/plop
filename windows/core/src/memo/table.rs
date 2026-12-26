//! 메모 표와 줄 하나(server/linkmemo.py SCHEMA, server/memo.py ensure·_log·_talk). Mac 판과 같은 표라 자료를 옮겨 와도 그대로 읽힌다.
use crate::prelude::*;

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS memos(
  id INTEGER PRIMARY KEY AUTOINCREMENT, url TEXT DEFAULT '', norm_url TEXT DEFAULT '', kind TEXT DEFAULT 'web', title TEXT DEFAULT '',
  source TEXT DEFAULT '', summary TEXT DEFAULT '', intent TEXT DEFAULT '', program TEXT DEFAULT '', action TEXT DEFAULT 'memo',
  apply_plan TEXT DEFAULT '', tags TEXT DEFAULT '[]', proposals TEXT DEFAULT '[]', raw_notes TEXT DEFAULT '', applied TEXT DEFAULT '',
  talk_id INTEGER, pinned INTEGER DEFAULT 0, archived INTEGER DEFAULT 0, created REAL, updated REAL);
CREATE INDEX IF NOT EXISTS memos_norm ON memos(norm_url);
CREATE INDEX IF NOT EXISTS memos_upd ON memos(archived, pinned, updated);
CREATE TABLE IF NOT EXISTS trash_memos(id INTEGER PRIMARY KEY, row TEXT, title TEXT, kind TEXT, deleted_at REAL);";
/// 나중에 더한 칸.
const COLS: [(&str, &str); 23] = [
    ("state", "TEXT"),
    ("origin", "TEXT"),
    ("body", "TEXT DEFAULT ''"),
    ("think", "TEXT"),
    ("log", "TEXT"),
    ("fresh", "INTEGER DEFAULT 0"),
    ("grp", "TEXT"),
    ("out_at", "REAL"),
    ("out_thread", "INTEGER"),
    ("later_at", "REAL"),
    ("later_n", "INTEGER DEFAULT 0"),
    ("later_sig", "TEXT"),
    ("pondered_at", "REAL"),
    ("ponder_n", "INTEGER DEFAULT 0"),
    ("redo", "INTEGER DEFAULT 0"),
    ("try_at", "REAL"),
    ("tries", "INTEGER DEFAULT 0"),
    ("files", "TEXT"),
    ("reason", "TEXT"),
    ("remind", "TEXT"),
    // 링크를 읽어 둔 때. 비었으면 아직 열어 보지 않았다(윈도우 판)
    ("read_at", "REAL"),
    ("lack", "TEXT"),
    // 접힌 것을 다시 꺼낸 때. 이때부터 다시 일주일을 센다
    ("front_at", "REAL"),
];
const LOG_MOST: usize = 24;
/// 예전에는 덧붙인 말을 기록의 이 머리로만 알아보았다
pub const NOTE_HEAD: &str = "덧붙이셨어요: ";

pub fn tables(s: &Store) {
    s.script(SCHEMA);
    for (col, kind) in COLS {
        s.add_column("memos", col, kind);
    }
    s.script("CREATE INDEX IF NOT EXISTS memos_state ON memos(state, updated)");
}

/// 메모가 지금 어디에 있나.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State {
    Reading,
    Kept,
    /// 꺼내 여쭤보는 중
    Out,
    Applied,
    /// 보관
    Folded,
}

/// 담아 둔 것으로 치는 상태(SQL).
pub const LIVE: &str = "IFNULL(state,'kept') IN ('reading','kept','out')";

impl State {
    pub fn of(m: &Row) -> State {
        match m.s("state") {
            "reading" => State::Reading,
            "out" => State::Out,
            "applied" => State::Applied,
            "folded" => State::Folded,
            _ => State::Kept,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            State::Reading => "reading",
            State::Kept => "kept",
            State::Out => "out",
            State::Applied => "applied",
            State::Folded => "folded",
        }
    }

    pub fn live(self) -> bool {
        !matches!(self, State::Applied | State::Folded)
    }
}

pub fn row(s: &Store, id: i64) -> Option<Row> {
    s.one("SELECT * FROM memos WHERE id=?", [id])
}

/// 칸을 고친다. 고친 때는 부른 쪽이 정한다(목록의 차례가 바뀐다).
pub fn set(s: &Store, id: i64, cols: Value) {
    s.set_cols("memos", id, cols.as_object().unwrap_or(&Map::new()), "");
}

/// 접었던 메모가 돌아갈 자리. 적용한 적이 있으면 적용함이다(다시 적용해 같은 일이 겹치지 않게).
pub fn unfolded(m: &Row) -> State {
    let a = m.json("applied");
    if ["to", "jobs", "line"].iter().any(|k| truthy(&a[*k])) {
        State::Applied
    } else {
        State::Kept
    }
}

// ---------------------------------------------------------------- 기록
/// 기록 한 줄.
pub fn log(s: &Store, id: i64, text: &str) {
    push(s, id, json!({"at": now(), "text": head(&one_line(text), 200)}));
}

/// 사용자가 덧붙인 말. 화면이 입력창 옆의 주고받기로 따로 보인다.
pub fn log_mine(s: &Store, id: i64, say: &str) {
    push(s, id, json!({"at": now(), "text": format!("{NOTE_HEAD}{}", head(&one_line(say), 120)), "who": "me", "say": head(&one_line(say), 600)}));
}

/// 덧붙인 말에 plop 이 한 답.
pub fn log_reply(s: &Store, id: i64, text: &str) {
    push(s, id, json!({"at": now(), "text": head(&one_line(text), 200), "who": "plop"}));
}

fn push(s: &Store, id: i64, line: Value) {
    let _one = s.lock(); // 읽고 붙이고 쓰는 사이 다른 줄이 사라지지 않게
    let Some(m) = row(s, id) else { return };
    let mut all = m.json("log").as_array().cloned().unwrap_or_default();
    all.push(line);
    let from = all.len().saturating_sub(LOG_MOST);
    s.x("UPDATE memos SET log=? WHERE id=?", (json!(all[from..]).to_string(), id));
}

/// 덧붙인 말 하나와 그 답.
pub struct Talk {
    pub me: String,
    pub re: Option<String>,
    pub at: f64,
}

pub fn talk(m: &Row) -> Vec<Talk> {
    let mut out: Vec<Talk> = vec![];
    for x in m.json("log").as_array().into_iter().flatten() {
        let (text, who) = (st(&x["text"]), st(&x["who"]));
        if who == "me" || (who.is_empty() && text.starts_with(NOTE_HEAD)) {
            let me = Some(st(&x["say"])).filter(|t| !t.is_empty()).unwrap_or(text.strip_prefix(NOTE_HEAD).unwrap_or(text));
            out.push(Talk { me: me.into(), re: None, at: num(&x["at"]) });
        } else if who == "plop" {
            if let Some(last) = out.last_mut().filter(|t| t.re.is_none()) {
                last.re = Some(text.into());
            }
        }
    }
    out
}

/// 아직 답하지 않은 덧붙인 말들.
pub fn unanswered(m: &Row) -> Vec<String> {
    let mut left: Vec<String> = talk(m).into_iter().rev().take_while(|t| t.re.is_none()).map(|t| t.me).collect();
    left.reverse();
    left
}
