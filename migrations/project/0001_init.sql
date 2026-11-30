-- project.db — owned and written only by Rust Core.
CREATE TABLE project_meta (
  id                  TEXT PRIMARY KEY,
  name                TEXT NOT NULL,
  schema_version      INTEGER NOT NULL,
  revision            INTEGER NOT NULL DEFAULT 0,
  last_sync_revision  INTEGER NOT NULL DEFAULT 0,
  created_at          TEXT NOT NULL
);

CREATE TABLE project_revisions (
  revision   INTEGER PRIMARY KEY,
  actor      TEXT NOT NULL,
  summary    TEXT NOT NULL,
  created_at TEXT NOT NULL
);

-- Each pack/unpack records a sync point; the ordered list is the project's lineage.
CREATE TABLE sync_points (
  seq      INTEGER PRIMARY KEY AUTOINCREMENT,
  sync_id  TEXT NOT NULL UNIQUE,
  revision INTEGER NOT NULL,
  machine  TEXT NOT NULL,
  at       TEXT NOT NULL
);

CREATE TABLE assets (
  id          TEXT PRIMARY KEY,
  storage     TEXT NOT NULL CHECK (storage IN ('project', 'global', 'external')),
  rel_path    TEXT,          -- relative to the package (project) or library root (global)
  abs_path    TEXT,          -- external assets only
  file_name   TEXT NOT NULL,
  sha256      TEXT NOT NULL,
  size        INTEGER NOT NULL,
  created_at  TEXT NOT NULL
);
CREATE INDEX assets_sha256 ON assets(sha256);

CREATE TABLE handoff_tasks (
  id               TEXT PRIMARY KEY,
  status           TEXT NOT NULL,
  to_client        TEXT NOT NULL,
  task_json        TEXT NOT NULL,
  result_json      TEXT,
  claimed_by       TEXT,
  lease_expires_at TEXT,
  updated_at       TEXT NOT NULL
);
CREATE INDEX handoff_tasks_status ON handoff_tasks(status, to_client);

CREATE TABLE handoff_events (
  id      INTEGER PRIMARY KEY AUTOINCREMENT,
  task_id TEXT NOT NULL REFERENCES handoff_tasks(id) ON DELETE CASCADE,
  event   TEXT NOT NULL,
  actor   TEXT NOT NULL,
  data    TEXT,
  at      TEXT NOT NULL
);

CREATE TABLE jobs (
  id               TEXT PRIMARY KEY,
  pool             TEXT NOT NULL,
  status           TEXT NOT NULL CHECK (status IN ('queued','leased','succeeded','failed','cancelled')),
  payload          TEXT NOT NULL,
  attempt          INTEGER NOT NULL DEFAULT 0,
  max_attempts     INTEGER NOT NULL DEFAULT 5,
  lease_owner      TEXT,
  lease_expires_at INTEGER,       -- unix millis
  result           TEXT,
  error            TEXT,
  created_at       TEXT NOT NULL,
  updated_at       TEXT NOT NULL
);
CREATE INDEX jobs_ready ON jobs(pool, status);

CREATE TABLE job_attempts (
  id         INTEGER PRIMARY KEY AUTOINCREMENT,
  job_id     TEXT NOT NULL REFERENCES jobs(id) ON DELETE CASCADE,
  attempt    INTEGER NOT NULL,
  worker_id  TEXT NOT NULL,
  started_at TEXT NOT NULL,
  ended_at   TEXT,
  outcome    TEXT
);
