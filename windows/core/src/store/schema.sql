CREATE TABLE IF NOT EXISTS entries(id INTEGER PRIMARY KEY AUTOINCREMENT, text TEXT, src TEXT, created REAL);
CREATE TABLE IF NOT EXISTS jobs(
  id INTEGER PRIMARY KEY AUTOINCREMENT, entry_id INTEGER, pos REAL, raw TEXT, title TEXT, cat TEXT,
  body TEXT, step INTEGER DEFAULT 0, status TEXT DEFAULT 'planning', plan TEXT DEFAULT '[]',
  summary TEXT, path TEXT, result_text TEXT, session_id TEXT, followup TEXT, error TEXT,
  notes TEXT DEFAULT '[]', created REAL, started REAL, finished REAL);
CREATE TABLE IF NOT EXISTS asks(
  id INTEGER PRIMARY KEY AUTOINCREMENT, job_id INTEGER, kind TEXT, title TEXT, what TEXT, frm TEXT,
  mac INTEGER DEFAULT 0, status TEXT DEFAULT 'pending', tool_name TEXT, tool_input TEXT, note TEXT,
  blocking INTEGER DEFAULT 1, created REAL, decided REAL, expires REAL);
-- State and thread lookups read a small, id-ordered set many times per refresh.
CREATE INDEX IF NOT EXISTS asks_pending ON asks(status) WHERE status='pending';
CREATE TABLE IF NOT EXISTS runs(
  id INTEGER PRIMARY KEY AUTOINCREMENT, job_id INTEGER, kind TEXT, started REAL, finished REAL,
  input_tokens INTEGER DEFAULT 0, output_tokens INTEGER DEFAULT 0, cache_read INTEGER DEFAULT 0,
  cache_write INTEGER DEFAULT 0, cost REAL DEFAULT 0, duration_ms INTEGER DEFAULT 0,
  turns INTEGER DEFAULT 0, gemini INTEGER DEFAULT 0, ok INTEGER DEFAULT 0);
CREATE TABLE IF NOT EXISTS done(
  id INTEGER PRIMARY KEY AUTOINCREMENT, job_id INTEGER, title TEXT, cat TEXT, at REAL, path TEXT, summary TEXT);
CREATE TABLE IF NOT EXISTS kv(k TEXT PRIMARY KEY, v TEXT);
CREATE TABLE IF NOT EXISTS talk(id INTEGER PRIMARY KEY AUTOINCREMENT, role TEXT, text TEXT, at REAL, done INTEGER DEFAULT 1, failed INTEGER DEFAULT 0);
CREATE TABLE IF NOT EXISTS mine(id INTEGER PRIMARY KEY AUTOINCREMENT, title TEXT, frm TEXT, status TEXT DEFAULT 'open', created REAL, done_at REAL);
CREATE TABLE IF NOT EXISTS agents(id TEXT PRIMARY KEY, label TEXT, seen REAL, commands TEXT, typing REAL DEFAULT 0, created REAL);
CREATE TABLE IF NOT EXISTS msgs(
  id INTEGER PRIMARY KEY AUTOINCREMENT, agent TEXT, dir TEXT, kind TEXT DEFAULT 'info', text TEXT, options TEXT,
  reply_to INTEGER, status TEXT DEFAULT '', at REAL, expires REAL, read INTEGER DEFAULT 0);
CREATE INDEX IF NOT EXISTS msgs_agent ON msgs(agent, id);
CREATE TABLE IF NOT EXISTS marks(id INTEGER PRIMARY KEY AUTOINCREMENT, engine TEXT, kind TEXT, what TEXT, job_id INTEGER, at REAL);
CREATE TABLE IF NOT EXISTS limit_log(id INTEGER PRIMARY KEY AUTOINCREMENT, at REAL, kind TEXT, pct REAL, reset REAL);
CREATE INDEX IF NOT EXISTS limit_log_kind ON limit_log(kind, at);
CREATE TABLE IF NOT EXISTS feedback(id INTEGER PRIMARY KEY AUTOINCREMENT, text TEXT, src TEXT, status TEXT DEFAULT 'new', note TEXT, created REAL, updated REAL);
CREATE TABLE IF NOT EXISTS today(agent TEXT, day TEXT, data TEXT, at REAL, PRIMARY KEY(agent, day));
CREATE TABLE IF NOT EXISTS tool_calls(
  id INTEGER PRIMARY KEY AUTOINCREMENT, job_id INTEGER, step_idx INTEGER, step_title TEXT,
  engine TEXT, model TEXT, call_id TEXT, tool TEXT, input TEXT, file_path TEXT,
  ok INTEGER, result TEXT, started REAL, finished REAL, duration_ms INTEGER DEFAULT 0);
CREATE INDEX IF NOT EXISTS tool_calls_job ON tool_calls(job_id, id);
CREATE INDEX IF NOT EXISTS tool_calls_started ON tool_calls(started);
-- 줄여 적은 도구 결과의 온전한 글. 며칠만 남긴다
CREATE TABLE IF NOT EXISTS tool_outs(call INTEGER PRIMARY KEY, text TEXT);
-- 완주의 기록: 한 줄씩 쌓고 고치지 않는다(work/finish)
CREATE TABLE IF NOT EXISTS finish_log(job_id INTEGER, n INTEGER, at REAL, data TEXT, PRIMARY KEY(job_id, n));
