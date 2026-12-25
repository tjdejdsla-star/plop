-- 옛 plop(server/*.py)이 만든 plop.db 의 틀을 그대로 뽑은 것. 시험이 이것으로 옛 기록을 만든다.
CREATE TABLE agents(id TEXT PRIMARY KEY, label TEXT, seen REAL, commands TEXT, typing REAL DEFAULT 0, created REAL);
CREATE TABLE asks(id INTEGER PRIMARY KEY AUTOINCREMENT, job_id INTEGER, kind TEXT, title TEXT, what TEXT, frm TEXT, mac INTEGER DEFAULT 0,
  status TEXT DEFAULT 'pending', tool_name TEXT, tool_input TEXT, note TEXT, blocking INTEGER DEFAULT 1, created REAL, decided REAL, expires REAL,
  sig TEXT, cat TEXT, why TEXT, more TEXT);
CREATE TABLE done(id INTEGER PRIMARY KEY AUTOINCREMENT, job_id INTEGER, title TEXT, cat TEXT, at REAL, path TEXT, summary TEXT, topic TEXT,
  fresh INTEGER);
CREATE TABLE entries(id INTEGER PRIMARY KEY AUTOINCREMENT, text TEXT, src TEXT, created REAL, sense TEXT);
CREATE TABLE feedback(id INTEGER PRIMARY KEY AUTOINCREMENT, text TEXT, src TEXT, status TEXT DEFAULT 'new', note TEXT, created REAL, updated REAL);
CREATE TABLE held(id INTEGER PRIMARY KEY AUTOINCREMENT, at REAL, wrote REAL, src TEXT, text TEXT, me INTEGER, reply INTEGER, why TEXT,
  forced INTEGER DEFAULT 0, hint TEXT, grp INTEGER, state TEXT DEFAULT 'wait', tier INTEGER, pin INTEGER DEFAULT 0, batch INTEGER, sent INTEGER,
  tries INTEGER DEFAULT 0, note TEXT, updated REAL);
CREATE TABLE held_batch(id INTEGER PRIMARY KEY AUTOINCREMENT, at REAL, why TEXT, items TEXT, plan TEXT, state TEXT, talk INTEGER, updated REAL);
CREATE TABLE finish_log(job_id INTEGER, n INTEGER, at REAL, data TEXT, PRIMARY KEY(job_id, n));
CREATE TABLE jobs(id INTEGER PRIMARY KEY AUTOINCREMENT, entry_id INTEGER, pos REAL, raw TEXT, title TEXT, cat TEXT, body TEXT,
  step INTEGER DEFAULT 0, status TEXT DEFAULT 'planning', plan TEXT DEFAULT '[]', summary TEXT, path TEXT, result_text TEXT, session_id TEXT,
  followup TEXT, error TEXT, notes TEXT DEFAULT '[]', created REAL, started REAL, finished REAL, est TEXT, engine TEXT, model TEXT, size TEXT,
  want TEXT, need TEXT, pick TEXT, lvl TEXT, uses TEXT, rate INTEGER, kind TEXT, parent INTEGER, after TEXT, council TEXT, talk_id INTEGER,
  topic TEXT, report TEXT, effort TEXT, handoff TEXT, hold TEXT, finish TEXT);
CREATE TABLE kv(k TEXT PRIMARY KEY, v TEXT);
CREATE TABLE limit_log(id INTEGER PRIMARY KEY AUTOINCREMENT, at REAL, kind TEXT, pct REAL, reset REAL);
CREATE TABLE marks(id INTEGER PRIMARY KEY AUTOINCREMENT, engine TEXT, kind TEXT, what TEXT, job_id INTEGER, at REAL, model TEXT, step INTEGER,
  lv INTEGER, feel INTEGER);
CREATE TABLE memos(id INTEGER PRIMARY KEY AUTOINCREMENT, url TEXT DEFAULT '', norm_url TEXT DEFAULT '', kind TEXT DEFAULT 'web',
  title TEXT DEFAULT '', source TEXT DEFAULT '', summary TEXT DEFAULT '', intent TEXT DEFAULT '', program TEXT DEFAULT '',
  action TEXT DEFAULT 'memo', apply_plan TEXT DEFAULT '', tags TEXT DEFAULT '[]', proposals TEXT DEFAULT '[]', raw_notes TEXT DEFAULT '',
  applied TEXT DEFAULT '', talk_id INTEGER, pinned INTEGER DEFAULT 0, archived INTEGER DEFAULT 0, created REAL, updated REAL, state TEXT,
  origin TEXT, body TEXT DEFAULT '', think TEXT, log TEXT, fresh INTEGER DEFAULT 0, grp TEXT, out_at REAL, out_thread INTEGER, later_at REAL,
  later_n INTEGER DEFAULT 0, later_sig TEXT, pondered_at REAL, ponder_n INTEGER DEFAULT 0, redo INTEGER DEFAULT 0, try_at REAL,
  tries INTEGER DEFAULT 0, files TEXT, reason TEXT, remind TEXT);
CREATE TABLE mine(id INTEGER PRIMARY KEY AUTOINCREMENT, title TEXT, frm TEXT, status TEXT DEFAULT 'open', created REAL, done_at REAL, job_id INTEGER,
  note TEXT, due TEXT, kind TEXT, detail TEXT);
CREATE TABLE msgs(id INTEGER PRIMARY KEY AUTOINCREMENT, agent TEXT, dir TEXT, kind TEXT DEFAULT 'info', text TEXT, options TEXT, reply_to INTEGER,
  status TEXT DEFAULT '', at REAL, expires REAL, read INTEGER DEFAULT 0, card TEXT, quiet INTEGER, level INTEGER, nid TEXT);
CREATE TABLE projects(name TEXT PRIMARY KEY, about TEXT, state TEXT DEFAULT 'on', created REAL, updated REAL, raw_name TEXT, raw_about TEXT,
  body TEXT, pinned REAL);
CREATE TABLE runs(id INTEGER PRIMARY KEY AUTOINCREMENT, job_id INTEGER, kind TEXT, started REAL, finished REAL, input_tokens INTEGER DEFAULT 0,
  output_tokens INTEGER DEFAULT 0, cache_read INTEGER DEFAULT 0, cache_write INTEGER DEFAULT 0, cost REAL DEFAULT 0, duration_ms INTEGER DEFAULT 0,
  turns INTEGER DEFAULT 0, gemini INTEGER DEFAULT 0, ok INTEGER DEFAULT 0, engine TEXT, model TEXT);
CREATE TABLE sched(id INTEGER PRIMARY KEY AUTOINCREMENT, text TEXT, att TEXT, want TEXT, kind TEXT DEFAULT 'run', rule TEXT, say TEXT, next REAL,
  status TEXT DEFAULT 'on', src TEXT, created REAL, last REAL, last_note TEXT, last_ref TEXT, runs INTEGER DEFAULT 0, updated REAL, thread INTEGER,
  until REAL, checks TEXT, quiet INTEGER, project TEXT);
CREATE TABLE signals(id INTEGER PRIMARY KEY AUTOINCREMENT, source TEXT, key TEXT UNIQUE, title TEXT, text TEXT, who TEXT, trusted INTEGER DEFAULT 0,
  state TEXT DEFAULT 'new', thread INTEGER, job INTEGER, ask TEXT, task TEXT, project TEXT, at REAL, updated REAL, detail TEXT);
CREATE TABLE talk(id INTEGER PRIMARY KEY AUTOINCREMENT, role TEXT, text TEXT, at REAL, done INTEGER DEFAULT 1, failed INTEGER DEFAULT 0, many TEXT,
  engine TEXT, why TEXT, att TEXT, pics TEXT, extra TEXT);
CREATE TABLE thread_items(kind TEXT, ref INTEGER, thread INTEGER, at REAL, PRIMARY KEY(kind, ref));
CREATE TABLE threads(id INTEGER PRIMARY KEY AUTOINCREMENT, project TEXT, cand TEXT, title TEXT, state TEXT DEFAULT 'open', created REAL,
  updated REAL, pinned REAL, archived_at REAL, memo TEXT, later_until REAL, origin TEXT, deleted_at REAL, deleted_was TEXT, deleted_by TEXT,
  purged INTEGER, title_by TEXT, seen_at REAL, old_title TEXT, deleted_why TEXT);
CREATE TABLE today(agent TEXT, day TEXT, data TEXT, at REAL, PRIMARY KEY(agent, day));
CREATE TABLE tool_calls(id INTEGER PRIMARY KEY AUTOINCREMENT, job_id INTEGER, step_idx INTEGER, step_title TEXT, engine TEXT, model TEXT,
  call_id TEXT, tool TEXT, input TEXT, file_path TEXT, ok INTEGER, result TEXT, started REAL, finished REAL, duration_ms INTEGER DEFAULT 0);
CREATE TABLE trash_projects(name TEXT PRIMARY KEY, row TEXT, deleted_at REAL, purged INTEGER DEFAULT 0);
CREATE INDEX asks_job ON asks(job_id, kind);
CREATE INDEX asks_pending ON asks(status) WHERE status='pending';
CREATE INDEX done_at ON done(at);
CREATE INDEX done_job ON done(job_id);
CREATE INDEX held_state ON held(state, id);
CREATE INDEX jobs_created ON jobs(created);
CREATE INDEX jobs_entry ON jobs(entry_id);
CREATE INDEX jobs_parent ON jobs(parent) WHERE parent IS NOT NULL;
CREATE INDEX jobs_status ON jobs(status, finished);
CREATE INDEX limit_log_kind ON limit_log(kind, at);
CREATE INDEX marks_job ON marks(job_id);
CREATE INDEX memos_norm ON memos(norm_url);
CREATE INDEX memos_upd ON memos(archived, pinned, updated);
CREATE INDEX msgs_agent ON msgs(agent, id);
CREATE INDEX msgs_reply ON msgs(reply_to) WHERE reply_to IS NOT NULL;
CREATE INDEX runs_job ON runs(job_id);
CREATE INDEX runs_started ON runs(started);
CREATE INDEX sched_next ON sched(status, next);
CREATE INDEX signals_thread ON signals(thread, state);
CREATE INDEX talk_at ON talk(at);
CREATE INDEX thread_items_t ON thread_items(thread);
CREATE INDEX tool_calls_job ON tool_calls(job_id, id);
CREATE INDEX tool_calls_started ON tool_calls(started);
CREATE TABLE trash_memos(id INTEGER PRIMARY KEY, row TEXT, title TEXT, kind TEXT, deleted_at REAL);
CREATE TABLE capture_receipts(rid TEXT PRIMARY KEY, digest TEXT NOT NULL, reply TEXT);
