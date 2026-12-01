-- Timeline journal: every committed EditGroup (or undo) is one row; this IS autosave.
CREATE TABLE timelines (
  id         TEXT PRIMARY KEY,
  name       TEXT NOT NULL,
  fps_num    INTEGER NOT NULL,
  fps_den    INTEGER NOT NULL,
  created_at TEXT NOT NULL
);

CREATE TABLE timeline_groups (
  timeline_id  TEXT NOT NULL REFERENCES timelines(id) ON DELETE CASCADE,
  revision     INTEGER NOT NULL,
  kind         TEXT NOT NULL CHECK (kind IN ('edit', 'undo')),
  actor        TEXT NOT NULL,
  ops_json     TEXT NOT NULL,   -- the EditGroup applied (for 'undo': empty group)
  inverse_json TEXT NOT NULL,   -- ops that revert this row (for 'undo': the ops that were applied)
  at           TEXT NOT NULL,
  PRIMARY KEY (timeline_id, revision)
);

-- Full state every 200 revisions so loading never replays the whole history.
CREATE TABLE timeline_snapshots (
  timeline_id TEXT NOT NULL REFERENCES timelines(id) ON DELETE CASCADE,
  revision    INTEGER NOT NULL,
  clips_json  TEXT NOT NULL,
  at          TEXT NOT NULL,
  PRIMARY KEY (timeline_id, revision)
);
