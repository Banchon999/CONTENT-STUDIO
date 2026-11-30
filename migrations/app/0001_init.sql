-- app.db — per machine, owned and written only by Rust Core. Never synced between machines.
CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE machine_profile (key TEXT PRIMARY KEY, value TEXT NOT NULL, detected_at TEXT NOT NULL);
CREATE TABLE recent_projects (project_id TEXT PRIMARY KEY, path TEXT NOT NULL, opened_at TEXT NOT NULL);
CREATE TABLE desktop_clients (
  id          TEXT PRIMARY KEY,
  name        TEXT NOT NULL,
  harness     TEXT NOT NULL,
  model_label TEXT,
  token_hash  TEXT NOT NULL,   -- sha256 of the client token; the token itself is never stored
  created_at  TEXT NOT NULL
);
CREATE TABLE audit_logs (
  id     INTEGER PRIMARY KEY AUTOINCREMENT,
  at     TEXT NOT NULL,
  actor  TEXT NOT NULL,
  action TEXT NOT NULL,
  data   TEXT
);
