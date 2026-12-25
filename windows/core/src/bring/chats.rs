//! 이 PC 의 다른 AI 앱이 남긴 대화를 찾아 읽는다(server/chats.py, aiops.py). 그 앱의 파일에는 아무것도 적지 않는다.
//!
//!   Claude Code  ~/.claude/projects/<폴더>/<번호>.jsonl
//!   Codex        ~/.codex/sessions/<해>/<달>/<날>/rollout-<때>-<번호>.jsonl
//!   Gemini CLI   ~/.gemini/tmp/<프로젝트>/chats/session-<때>-<번호 앞 8자>.json(l)
use super::record::Record;
use crate::prelude::*;
use crate::store::scrub;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, UNIX_EPOCH};

const MOST: usize = 40;
/// 사람이 한 대화는 드물 수 있어 많이 들여다보되, 화면을 오래 붙잡지 않는다.
const LOOK: usize = 1500;
const PATIENCE: Duration = Duration::from_secs(4);
const FRESH: Duration = Duration::from_secs(60);
/// plop 이 일을 맡길 때 글 맨 앞에 붙이는 것들
const OURS: [&str; 6] = ["[지시문]", "[plop 작업 안내]", "[이 일의 번호와 진행 표시]", "[넘겨받은 일]", "[바통 받은 일]", "[이어서 시키는 말]"];

/// 찾아 둔 대화들.
#[derive(Default)]
pub struct Shelf(parking_lot::Mutex<Option<(Instant, Vec<Chat>)>>);

/// 다른 AI 앱에서 사람이 한 대화 하나.
#[derive(Clone, Debug)]
pub struct Chat {
    /// claude, codex, gemini
    pub ai: &'static str,
    pub id: String,
    /// 그 대화를 하던 폴더
    pub folder: String,
    /// 처음 한 말
    pub first: String,
    title: String,
    pub at: f64,
    pub path: PathBuf,
}

impl Chat {
    pub fn app(&self) -> &'static str {
        match self.ai {
            "claude" => "Claude Code",
            "codex" => "Codex",
            _ => "Gemini",
        }
    }

    pub fn title(&self) -> String {
        cut(&clean(if self.title.is_empty() { &self.first } else { &self.title }), 80)
    }

    pub fn card(&self) -> Value {
        json!({"engine": self.ai, "id": self.id, "first": head(&clean(&self.first), 140), "cwd": self.folder, "at": self.at})
    }

    fn read(ai: &'static str, path: PathBuf, at: f64) -> Option<Chat> {
        let r = Record::front(ai, &path);
        let first = r.said.iter().find(|s| s.me).map(|s| s.text.clone())?;
        // 'ok' 같은 한마디로 끝난 것은 되는지 보려고 불러 본 것이다
        let real = first.chars().count() > 3 || r.said.iter().filter(|s| s.me).count() > 1;
        let ours = OURS.iter().any(|head| first.starts_with(head));
        (real && !ours && !r.machine && !r.id.is_empty()).then_some(Chat { ai, id: r.id, folder: r.folder, first, title: r.title, at, path })
    }
}

/// 한 줄로, 열쇠처럼 보이는 것은 가린다.
pub fn clean(text: &str) -> String {
    scrub(&one_line(text), 0)
}

/// 그 아래 depth 층에 있는 것들.
fn under(dir: &Path, depth: usize) -> Vec<PathBuf> {
    let inside = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path());
    if depth == 0 {
        inside.collect()
    } else {
        inside.flat_map(|p| under(&p, depth - 1)).collect()
    }
}

/// 대화 기록 파일 모두, 요즘 것부터.
fn files() -> Vec<(f64, &'static str, PathBuf)> {
    let home = conf::ai_home();
    let named = |p: &Path, head: &str| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with(head) && n.to_string_lossy().contains(".json"));
    let claude = under(&home.join(".claude").join("projects"), 1).into_iter().filter(|p| p.extension().is_some_and(|e| e == "jsonl"));
    let codex = under(&home.join(".codex").join("sessions"), 3).into_iter().filter(|p| named(p, "rollout-"));
    let gemini = under(&home.join(".gemini").join("tmp"), 0).into_iter().flat_map(|p| under(&p.join("chats"), 0)).filter(|p| named(p, "session-"));
    let all = claude.map(|p| ("claude", p)).chain(codex.map(|p| ("codex", p))).chain(gemini.map(|p| ("gemini", p)));
    let at = |p: &Path| p.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs_f64());
    let mut all: Vec<_> = all.filter_map(|(ai, p)| Some((at(&p)?, ai, p))).collect();
    all.sort_by(|a, b| b.0.total_cmp(&a.0));
    all
}

/// since 뒤의 대화를 하던 폴더와 그 수. Claude Code 는 폴더마다 한곳에 모아 두므로 그 가운데 하나만 읽는다.
pub fn folders(since: f64) -> Vec<(String, usize)> {
    let end = Instant::now() + PATIENCE;
    let mut groups: HashMap<PathBuf, (&str, PathBuf, usize)> = HashMap::new();
    for (_, ai, p) in files().into_iter().take_while(|f| f.0 >= since) {
        let key = if ai == "claude" { p.parent().unwrap_or(&p).to_path_buf() } else { p.clone() };
        groups.entry(key).or_insert((ai, p, 0)).2 += 1;
    }
    let read = |(ai, p, n): (&str, PathBuf, usize)| (Record::front(ai, &p).folder, n);
    groups.into_values().take_while(|_| Instant::now() < end).map(read).filter(|(f, _)| !f.is_empty()).collect()
}

/// plop 이 일하고 답하며 만든 대화의 번호들.
fn ours(s: &Store) -> HashSet<String> {
    let jobs = s.q("SELECT session_id sid FROM jobs WHERE session_id IS NOT NULL", []).into_iter().map(|r| r.s("sid").to_string());
    let talks = s.q("SELECT v FROM kv WHERE k LIKE 'talk_session%'", []).into_iter().map(|r| st(&r.json("v")["sid"]).to_string());
    jobs.chain(talks).collect()
}

fn look(s: &Store) -> Vec<Chat> {
    let (ours, end) = (ours(s), Instant::now() + PATIENCE);
    let all = files().into_iter().take(LOOK).take_while(|_| Instant::now() < end);
    all.filter_map(|(at, ai, p)| Chat::read(ai, p, at)).filter(|c| !ours.contains(&c.id)).take(MOST).collect()
}

/// 요즘 대화들. 1분 안에는 다시 찾지 않는다(again 이면 지금 찾는다).
pub fn recent(app: &A, again: bool) -> Vec<Chat> {
    let shelf = app.of::<Shelf>();
    let mut kept = shelf.0.lock();
    if let Some((_, all)) = kept.as_ref().filter(|(at, _)| !again && at.elapsed() < FRESH) {
        return all.clone();
    }
    let all = look(&app.store);
    *kept = Some((Instant::now(), all.clone()));
    all
}

/// 번호로 찾는다. 번호로 길을 만들지 않고, 있는 파일들의 이름에서만 고른다.
pub fn find(s: &Store, ai: &str, id: &str) -> Option<Chat> {
    let fits = (8..=80).contains(&id.len()) && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    let end = if ai == "gemini" { id.get(..8)? } else { id };
    let named = |p: &Path| p.file_name().is_some_and(|n| n.to_string_lossy().split('.').next().is_some_and(|stem| stem.ends_with(end)));
    let mut all = files().into_iter().filter(|(_, a, p)| fits && *a == ai && named(p));
    all.find_map(|(at, ai, p)| Chat::read(ai, p, at).filter(|c| c.id == id)).filter(|c| !ours(s).contains(&c.id))
}
