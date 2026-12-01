-- Global (machine-level) job queue in app.db (M1: moves out of the M0 scratch db).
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
