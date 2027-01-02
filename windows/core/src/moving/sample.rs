//! 시험이 쓰는 옛 자료 폴더. 표는 server/*.py 가 만든 파일에서 뽑은 그대로고, 든 것은 모두 지어낸 것이다.
use crate::prelude::*;
use crate::store::sql_value;
use crate::temp;
use rusqlite::{params_from_iter, Connection};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

const NOW_SHAPE: &str = include_str!("old_schema.sql");
/// 처음 판의 표. 스레드도, 뒤에 더한 칸도 없다
const FIRST_SHAPE: &str = "CREATE TABLE entries(id INTEGER PRIMARY KEY AUTOINCREMENT, text TEXT, src TEXT, created REAL);
CREATE TABLE jobs(id INTEGER PRIMARY KEY AUTOINCREMENT, entry_id INTEGER, pos REAL, raw TEXT, title TEXT, cat TEXT, body TEXT, step INTEGER DEFAULT 0,
  status TEXT DEFAULT 'planning', plan TEXT DEFAULT '[]', summary TEXT, path TEXT, result_text TEXT, session_id TEXT, followup TEXT, error TEXT,
  notes TEXT DEFAULT '[]', created REAL, started REAL, finished REAL);
CREATE TABLE asks(id INTEGER PRIMARY KEY AUTOINCREMENT, job_id INTEGER, kind TEXT, title TEXT, what TEXT, frm TEXT, mac INTEGER DEFAULT 0,
  status TEXT DEFAULT 'pending', tool_name TEXT, tool_input TEXT, note TEXT, blocking INTEGER DEFAULT 1, created REAL, decided REAL, expires REAL);
CREATE TABLE kv(k TEXT PRIMARY KEY, v TEXT);
CREATE TABLE talk(id INTEGER PRIMARY KEY AUTOINCREMENT, role TEXT, text TEXT, at REAL, done INTEGER DEFAULT 1, failed INTEGER DEFAULT 0);
CREATE TABLE mine(id INTEGER PRIMARY KEY AUTOINCREMENT, title TEXT, frm TEXT, status TEXT DEFAULT 'open', created REAL, done_at REAL);
CREATE TABLE memos(id INTEGER PRIMARY KEY AUTOINCREMENT, url TEXT DEFAULT '', norm_url TEXT DEFAULT '', kind TEXT DEFAULT 'web', title TEXT DEFAULT '',
  source TEXT DEFAULT '', summary TEXT DEFAULT '', intent TEXT DEFAULT '', program TEXT DEFAULT '', action TEXT DEFAULT 'memo', apply_plan TEXT DEFAULT '',
  tags TEXT DEFAULT '[]', raw_notes TEXT DEFAULT '', applied TEXT DEFAULT '', talk_id INTEGER, pinned INTEGER DEFAULT 0, archived INTEGER DEFAULT 0,
  created REAL, updated REAL);";
/// 기록에 적힌 때
pub const DAY: f64 = 1_790_000_000.0;

/// 켜져 있는 옛 plop 하나. db 를 쥐고 있는 동안은 -wal 에 적은 것이 본 파일로 넘어가지 않는다.
pub struct OldPlop {
    pub dir: PathBuf,
    /// 작업 폴더. 결과와 첨부가 여기에 있다
    pub work: PathBuf,
    pub db: Connection,
}

impl OldPlop {
    fn on(file: &str, shape: &str) -> OldPlop {
        let work = crate::result::files::real(&temp::folder("old-plop")).unwrap();
        let dir = work.join("apps/plop/server/data"); // 적어 두지 않은 작업 폴더는 server 에서 세 칸 위다
        fs::create_dir_all(&dir).unwrap();
        fs::create_dir_all(work.join("_AI작업실/결과")).unwrap();
        let db = Connection::open(dir.join(file)).unwrap();
        db.execute_batch("PRAGMA journal_mode=WAL").unwrap();
        db.execute_batch(shape).unwrap();
        OldPlop { dir, work, db }
    }

    pub fn put(&self, table: &str, row: Value) {
        let row = row.as_object().unwrap();
        let cols = row.keys().map(|k| format!("\"{k}\"")).collect::<Vec<_>>().join(",");
        let sql = format!("INSERT INTO {table}({cols}) VALUES({})", vec!["?"; row.len()].join(","));
        self.db.execute(&sql, params_from_iter(row.values().map(sql_value))).unwrap();
    }

    pub fn kv(&self, k: &str, v: Value) {
        self.put("kv", json!({"k": k, "v": v.to_string()}));
    }

    pub fn file(&self, rel: &str, body: impl AsRef<[u8]>) {
        let at = self.dir.join(rel);
        fs::create_dir_all(at.parent().unwrap()).unwrap();
        fs::write(at, body).unwrap();
    }

    pub fn from(&self) -> String {
        self.dir.to_string_lossy().into_owned()
    }

    /// 요즘 판의 옛 plop 에 있을 만한 것을 하나씩.
    pub fn full() -> OldPlop {
        let o = OldPlop::on("plop.db", NOW_SHAPE);
        o.lines();
        o.jobs();
        o.rest();
        o.settings();
        o.files();
        o
    }

    /// 처음 판. 파일 이름도 옛 이름이다.
    pub fn first() -> OldPlop {
        let o = OldPlop::on(concat!("hu", "b.db"), FIRST_SHAPE);
        let done = |id: i64, title: &str, at: f64| json!({"id": id, "title": title, "body": title, "status": "done", "created": at, "finished": at + 60.0});
        o.put("jobs", done(1, "식빵 반죽 표 만들기", DAY));
        o.put("jobs", done(2, "가게 앞 안내문", now() - 3600.0));
        o.put("jobs", json!({"id": 3, "title": "지운 일", "status": "canceled", "created": DAY}));
        o.put("talk", json!({"role": "me", "text": "식빵 반죽 표 만들어 줘", "at": DAY}));
        let memo =
            json!({"id": 1, "url": "https://example.com/bread", "title": "반죽 온도", "summary": "겨울에는 물을 데워요.", "created": DAY, "updated": DAY});
        o.put("memos", memo);
        o.put("memos", json!({"id": 2, "title": "넘긴 메모", "applied": "{\"jobs\":[1]}", "created": DAY, "updated": DAY}));
        o.put("memos", json!({"id": 3, "title": "접은 메모", "archived": 1, "created": DAY, "updated": DAY}));
        o.kv("me", json!({"about": "동네 빵집을 해요"}));
        o
    }

    fn lines(&self) {
        self.put("projects", json!({"name": "빵집 주문서", "about": "단골 주문을 받는 화면", "state": "on", "created": DAY, "updated": DAY, "pinned": DAY}));
        self.put("projects", json!({"name": "가을 여행", "state": "on", "created": DAY, "updated": DAY}));
        let line = |id: i64, project: &str, title: &str| json!({"id": id, "project": project, "title": title, "state": "open", "created": DAY, "updated": DAY});
        for (id, project, title, more) in [
            (1, "빵집 주문서", "배달 칸 넣기", json!({"seen_at": DAY, "memo": "봄에 다시"})),
            (2, "빵집 주문서", "포장 상자 고르기", json!({"archived_at": DAY})),
            (3, "가을 여행", "숙소 비교하기", json!({"pinned": DAY})),
            (4, "가을 여행", "지운 줄", json!({"deleted_at": DAY, "deleted_was": "open", "deleted_by": "me"})),
        ] {
            let mut row = line(id, project, title);
            row.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
            self.put("threads", row);
        }
        for (kind, id, thread) in [("job", 1, 1), ("job", 2, 2), ("job", 3, 3), ("job", 6, 4), ("talk", 1, 1)] {
            self.put("thread_items", json!({"kind": kind, "ref": id, "thread": thread, "at": DAY}));
        }
        self.put("trash_projects", json!({"name": "봄 소풍", "row": "{}", "deleted_at": DAY}));
        self.put("entries", json!({"id": 1, "text": "주문서에 배달 칸 넣어 줘", "src": "app", "created": DAY, "sense": "[]"}));
    }

    fn jobs(&self) {
        let job = |id: i64, title: &str, status: &str| json!({"id": id, "entry_id": 1, "title": title, "body": title, "status": status, "created": DAY, "started": DAY});
        for (row, more) in [
            (
                job(1, "배달 칸 넣기", "done"),
                json!({"finished": DAY + 90.0, "path": "_AI작업실/결과/주문서.md", "summary": "칸을 넣었어요", "engine": "claude", "report": "{\"head\":\"됐어요\"}"}),
            ),
            (job(2, "포장 상자 고르기", "failed"), json!({"finished": DAY + 90.0, "error": "연결되지 않았어요", "path": "_AI작업실/결과/없는 것.md"})),
            (job(3, "숙소 비교하기", "running"), json!({"kind": "project", "followup": "바다가 보이는 곳만", "notes": "[{\"at\":1,\"t\":\"시작했어요.\"}]"})),
            (job(4, "바닷가 숙소 찾기", "done"), json!({"parent": 3, "kind": "mission", "finished": DAY + 30.0})),
            (job(5, "값 비교하기", "queued"), json!({"parent": 3, "kind": "mission", "after": "[4]"})),
            (job(6, "지운 줄의 일", "planning"), json!({})),
            (
                job(7, "주문 화면 고치기", "done"),
                json!({"finished": DAY + 90.0, "result_text": "고쳤어요.\n올리기: 주문 화면을 사이트에 | 새 판을 넣고 첫 화면을 봐요"}),
            ),
            (
                job(8, "간판 사진 바꾸기", "done"),
                json!({"finished": DAY + 90.0, "result_text": "바꿨어요.\n올리기: 간판 사진 | 바로 올려요", "report": "{\"head\":\"바꿨어요.\",\"missed\":\"아이폰에는 아직 없어요.\"}"}),
            ),
            (job(9, "휴무일 넣기", "done"), json!({"finished": DAY + 90.0, "result_text": "넣었어요. 앱에는 아직 안 올렸어요.\n바뀐 것: 없음 → 휴무일 한 줄"})),
        ] {
            let mut row = row;
            row.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
            self.put("jobs", row);
        }
        self.put("asks", json!({"id": 1, "job_id": 1, "kind": "tool", "title": "명령 하나", "status": "allowed", "created": DAY, "decided": DAY}));
        let choice =
            json!({"id": 3, "job_id": 1, "kind": "고르기", "title": "칸을 어디에 둘까요?", "status": "pending", "blocking": 0, "created": DAY, "more": "{}"});
        self.put("asks", choice);
        self.put("asks", json!({"id": 2, "job_id": 3, "kind": "tool", "title": "인터넷에서 찾기", "status": "pending", "created": DAY, "expires": DAY}));
        self.put(
            "runs",
            json!({"job_id": 1, "kind": "run", "started": DAY, "finished": DAY + 60.0, "input_tokens": 1200, "cost": 0.04, "ok": 1, "engine": "claude"}),
        );
        self.put("done", json!({"job_id": 1, "title": "배달 칸 넣기", "at": DAY + 90.0, "path": "_AI작업실/결과/주문서.md", "fresh": 1}));
        self.put("tool_calls", json!({"job_id": 1, "tool": "Edit", "file_path": "주문서.md", "ok": 1, "started": DAY}));
        self.put("marks", json!({"engine": "claude", "kind": "rate", "what": "1", "job_id": 1, "at": DAY, "lv": 2}));
        for (id, role, text, done) in [(1, "me", "주문서에 배달 칸 넣어 줘", 1), (2, "ai", "넣어 둘게요.", 1), (3, "me", "내일 날씨는?", 1), (4, "ai", "", 0)]
        {
            self.put("talk", json!({"id": id, "role": role, "text": text, "at": DAY + id as f64, "done": done, "pics": if id == 1 { json!("[\"2026-10-14/오븐.png\"]") } else { Value::Null }}));
        }
        self.put("finish_log", json!({"job_id": 1, "n": 1, "at": DAY, "data": "{\"t\": \"have\"}"}));
        self.put("limit_log", json!({"at": DAY, "kind": "5h", "pct": 40.0}));
    }

    fn rest(&self) {
        self.put("mine", json!({"title": "간판 글씨 정하기", "status": "open", "created": DAY, "due": "2026-10-20", "job_id": 1}));
        for (id, state) in [(1, "kept"), (2, "out"), (3, "applied"), (4, "folded")] {
            self.put(
                "memos",
                json!({"id": id, "title": format!("메모 {id}"), "state": state, "think": "{\"gist\":\"한 줄\"}", "created": DAY, "updated": DAY}),
            );
        }
        self.put("memos", json!({"id": 5, "url": "https://example.com/oven", "state": "reading", "created": DAY, "updated": DAY}));
        self.put("trash_memos", json!({"id": 9, "row": "{}", "title": "지운 메모", "deleted_at": DAY}));
        let daily = "{\"type\":\"daily\",\"h\":8,\"m\":0}";
        for (id, text, status) in [(1, "아침 8시에 오븐 켜기 알려 줘", "on"), (2, "금요일마다 재고 세기", "paused"), (3, "지난 알림", "done")]
        {
            self.put(
                "sched",
                json!({"id": id, "text": text, "kind": "run", "rule": daily, "status": status, "next": now() - 60.0, "created": DAY, "updated": DAY}),
            );
        }
        self.db.execute("UPDATE sched SET thread=1, until=? WHERE id=1", [DAY * 2.0]).unwrap();
        self.put("signals", json!({"source": "server", "key": "server:shop", "title": "주문 화면이 꺼졌어요", "state": "open", "thread": 1, "at": DAY}));
        self.put("agents", json!({"id": "helper", "label": "도우미", "seen": DAY}));
        self.put("msgs", json!({"id": 1, "agent": "helper", "dir": "in", "kind": "ask", "text": "반죽을 더 할까요?", "status": "waiting", "at": DAY + 500.0}));
        self.put("today", json!({"agent": "helper", "day": "2026-10-14", "data": "{}", "at": DAY}));
        self.put("feedback", json!({"text": "글씨가 작아요", "created": DAY}));
        self.put("capture_receipts", json!({"rid": "r1", "digest": "d", "reply": "{}"}));
        self.put("held", json!({"at": DAY, "text": "내일 장보기 목록", "state": "wait"}));
        for (k, v) in [
            ("me", json!({"about": "동네 빵집을 해요"})),
            ("remembered", json!({"web": 1, "write_shop": 1})),
            ("addons_on", json!({"tide": true})),
            ("signals_conf", json!({"sources": {"mail": {"on": true, "do": "ask"}}, "server_user": ["https://shop.example"]})),
            ("suggest_conf", json!({"on": true})),
            ("watch_controls", json!(["oven", "gone"])),
            ("execution:2", json!({"state": "retrying", "retry_at": now() + 60.0, "can_retry": true})),
            (
                "appfix",
                json!({"8": {"state": "in", "in_at": DAY + 95.0, "summary": "바꿨어요. 앱에 들어갔어요."}, "1": {"state": "in", "in_at": DAY, "summary": "앞 차례"}}),
            ),
            ("ship_done:8", json!({"at": DAY + 90.0, "finished": DAY + 90.0, "outcome": "done"})),
            ("phasestory:9", json!({"sig": "a", "plan": "휴무일을 넣기로 했어요.", "steps": ["달력을 고쳤어요."], "at": DAY + 95.0})),
            ("phasestory:8", json!({"sig": "b", "plan": "", "steps": ["앞 차례의 말"], "at": DAY + 80.0})),
            ("ship_quiet:9", json!({"what": "휴무일을 아이폰 앱에", "how": "", "at": DAY})),
            ("ship_quiet:8", json!({"what": "앞 차례에 미룬 것", "how": "", "at": DAY})),
            ("later:3", json!(["가까운 역도 적어 줘"])),
            ("usage:last", json!({"claude": 40})),
            ("dispatch_boot", json!(1)),
            ("born", json!(DAY)),
        ] {
            self.kv(k, v);
        }
        self.db.execute_batch("CREATE TABLE skills(name TEXT PRIMARY KEY, body TEXT); INSERT INTO skills VALUES('반죽 재기','…')").unwrap();
    }

    /// AI 의 주소는 아무도 없는 문(9번)으로 둔다. 나란히 도는 다른 시험이 이 설정을 읽고 말을 걸 수 있다.
    fn settings(&self) {
        let conf = json!({
            "owner": {"name": "빵집 주인"}, "lang": "ko", "parallel": 3, "evolve": {"on": true}, "port": 18787, "app_bundle": "app.example",
            "engines": {"claude": {"type": "claude_code"}, "mail": {"type": "openai", "base_url": "http://127.0.0.1:9/v1", "key": "bread-ai"}, "odd": {"type": "acp"}},
            "controls": [{"id": "oven", "label": "오븐 화면", "actions": {}}],
            "notify": {"push": true, "ntfy_token": "tk_0123456789abcdef"}, "permissions": {"secret": "ask", "web": "allow"},
            "channels": {
                "telegram": {"type": "telegram", "key_file": "bot.token", "chat_id": 41, "events": ["ask"]},
                "slack": {"type": "slack", "key": "slack-bot", "user": "U0000001", "off": true},
                "bell": {"type": "command", "argv": ["bell"]},
            },
            "access": {"mode": "enforce", "team": "bakery", "owners": ["baker@example.com"], "certs_file": ""},
            "job_kit": {"skip": ["maps"]}, "link": {"lan_port": 8791, "relay": "wss://relay.example"},
        });
        self.file("config.json", conf.to_string());
        self.file("hosts.txt", "# 바깥에서 여는 이름\nplop.bakery.example\n");
        self.file("engines/local.json", r#"{"type": "openai", "base_url": "http://127.0.0.1:9/v1"}"#);
        self.file("keybox.json", r#"{"bread-ai": {"hosts": ["ai.example"]}}"#);
        self.file("secrets/push.p8", "-----BEGIN PRIVATE KEY-----");
    }

    fn files(&self) {
        fs::write(self.work.join("_AI작업실/결과/주문서.md"), "# 주문서").unwrap();
        self.file("memory/me.md", "우유 대신 두유를 써요.");
        self.file("memory/projects/빵집.md", "주문은 전날 밤까지 받아요.");
        self.file("memory/.lock", "");
        self.file("addons/tide/addon.json", r#"{"name": "물때 알림", "prompt": "물때를 알려 줘", "when": {"type": "daily"}}"#);
        self.file("addons/tide/prompt.md", "물때를 알려 줘");
        self.file("daily/2026-10-14.md", "빵을 많이 구웠어요.");
        self.file("project_rules.json", "{}");
        self.file("evolve.json", r#"{"seq": 4, "trials": [{"id": 4, "lever": "note", "need": "code", "goal": "fail", "text": "먼저 읽기", "state": "trial", "born": 1.5, "jobs": {"2": 1}}]}"#);
        self.file("handoff/3.json", r#"{"n": 1}"#);
        self.file("handoff/1.json", r#"{"n": 1}"#);
        self.file("site/3.json", r#"{"sites": [{"state": "open", "opened": 1, "branch": "plop-3"}, {"state": "asking"}], "hub": [1]}"#);
        self.file(
            "connectors.json",
            r#"{"at": 1790000000, "seen": ["claude.ai Google Calendar"], "engines": {"claude": {
                "calendar": {"server": "claude_ai_Google_Calendar", "tools": ["mcp__claude_ai_Google_Calendar__list_events"], "from": "tools"}, "엉뚱한 것": {"tools": ["mcp__x__y"]}}}}"#,
        );
        self.file("siteopts.json", r#"{"jobs": {"3": "direct", "4": "엉뚱한 말"}, "entries": {"1": "reuse:3"}}"#);
        self.packs();
    }

    /// 붙인 것: 주소로 받은 꾸러미, 옛 plop 이 싣고 있던 것과 그 목록에서 받은 것, 무엇인지 모르는 것, 내 스킬, 키가 든 MCP 서버, 살펴보다 만 것.
    fn packs(&self) {
        self.file("bundle/maps/.claude-plugin/plugin.json", r#"{"name": "maps"}"#);
        self.file("bundle/maps/.plop-source.json", r#"{"received": true, "name": "maps", "about": "길 찾기"}"#);
        self.file("bundle/maps/skills/road/SKILL.md", "길을 찾는 법");
        self.file("bundle/browser/.claude-plugin/plugin.json", "{}");
        self.file("bundle/browser/.plop-source.json", r#"{"name": "browser"}"#);
        self.file("bundle/odd/.claude-plugin/plugin.json", "{}");
        self.file("bundle/odd-files/readme.txt", "플러그인이 아닌 폴더");
        self.file("../bundle/plugins/docs/.claude-plugin/plugin.json", r#"{"name": "docs", "description": "문서 만드는 법"}"#);
        self.file("../bundle/plugins/docs/hooks/hooks.json", "{}");
        self.file("../bundle/hashes.json", r#"{"docs": {"sha256": "그때의 값"}}"#);
        let item = |name: &str, more: Value| {
            let mut it = json!({"name": name, "kind": "skills", "source": "https://git.example/a", "rule": name});
            it.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
            it
        };
        let list = json!([
            item("docs", json!({"kind": "plugin"})),
            item("browser", json!({"about": "화면 눌러 보기"})),
            item("maps", json!({})),
            item("not-here", json!({})),
            item("speed", json!({"kind": "mcp", "server": {"command": "speed"}})),
            item("clicker", json!({"kind": "mcp", "server": {"command": "x"}, "start_off": true})),
            item("handing", json!({"user_only": true})),
        ]);
        self.file("../bundle/bundle.json", json!({"items": list}).to_string());
        self.file("bundle/mine/skills/반죽 재기/SKILL.md", "…");
        self.file("extend/mcp/notes.json", r#"{"received": true, "name": "notes", "server": {"command": "notes", "env": {"NOTES_KEY": "nk_0123456789"}}}"#);
        self.file("extend/staging/7/src/SKILL.md", "붙이기 전의 것");
    }

    /// 짝지은 폰 둘과 그 열쇠를 적는다.
    pub fn with_phones(&self) {
        use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
        let key = |n: u8| URL_SAFE_NO_PAD.encode([n; 32]);
        self.file("link/keys.json", json!({"v": 1, "mac": key(1), "room": key(2), "made": DAY, "home": "x"}).to_string());
        let push = |url: &str| json!({"id": "A".repeat(22), "key": key(9), "url": url});
        let phone = |id: &str, n: u8, push: Value| json!({"id": id, "pub": key(n), "name": format!("{id} 폰"), "kind": "iphone", "app": "3.4", "lang": "ko", "added": 1, "seen": 2, "via": null, "screen": null, "push": push});
        let list = json!([phone("부엌", 3, push("https://push.example/a")), phone("거실", 4, push("http://10.0.0.1/a")), {"id": "깨진 줄"}]);
        self.file("link/devices.json", json!({"v": 1, "devices": list}).to_string());
    }
}

/// 폴더에 든 것의 (크기, 고친 때, 지문). 하나라도 건드리면 달라진다.
pub fn print(dir: &Path) -> BTreeMap<PathBuf, (u64, SystemTime, String)> {
    let mut out = BTreeMap::new();
    for e in fs::read_dir(dir).into_iter().flatten().flatten() {
        let at = e.path();
        let m = fs::metadata(&at).unwrap(); // 윈도우는 폴더 목록에 적힌 시각을 늦게 고친다. 직접 물어야 지금 것이다
        let body = if m.is_dir() {
            out.extend(print(&at));
            String::new()
        } else {
            sha256_hex(&fs::read(&at).unwrap())
        };
        out.insert(at, (m.len(), m.modified().unwrap(), body));
    }
    out
}
