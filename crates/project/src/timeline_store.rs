//! Timeline persistence: an append-only journal of EditGroups in project.db (autosave) plus periodic
//! snapshots. A group row and the project revision bump commit in one transaction, so a crash leaves
//! either the whole edit or none of it.
use rusqlite::{params, OptionalExtension};
use timeline::{EditGroup, EditOp, FrameRate, Timeline, TimelineSnapshot};

use crate::package::{now, ProjectError, ProjectPackage};

pub const SNAPSHOT_EVERY: u64 = 200;

fn json<T: serde::Serialize>(v: &T) -> Result<String, ProjectError> {
    Ok(serde_json::to_string(v)?)
}

impl ProjectPackage {
    pub fn create_timeline(&mut self, name: &str, rate: FrameRate) -> Result<String, ProjectError> {
        let id = ulid::Ulid::new().to_string();
        self.conn().execute(
            "INSERT INTO timelines(id, name, fps_num, fps_den, created_at) VALUES (?1,?2,?3,?4,?5)",
            params![id, name, rate.num, rate.den, now()],
        )?;
        self.timelines.insert(id.clone(), Timeline::new());
        Ok(id)
    }

    /// Latest snapshot + replay of later journal rows.
    pub fn load_timeline(&self, id: &str) -> Result<Timeline, ProjectError> {
        let exists: bool = self.conn().query_row("SELECT EXISTS(SELECT 1 FROM timelines WHERE id=?1)", [id], |r| r.get(0))?;
        if !exists {
            return Err(ProjectError::TimelineNotFound(id.to_string()));
        }
        let snap: Option<(u64, String)> = self
            .conn()
            .query_row(
                "SELECT revision, clips_json FROM timeline_snapshots WHERE timeline_id=?1 ORDER BY revision DESC LIMIT 1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let mut tl = match snap {
            Some((rev, clips)) => Timeline::restore(serde_json::from_str::<TimelineSnapshot>(&clips)?, rev),
            None => Timeline::new(),
        };
        let mut st = self.conn().prepare(
            "SELECT revision, kind, ops_json, inverse_json FROM timeline_groups WHERE timeline_id=?1 AND revision>?2 ORDER BY revision",
        )?;
        let rows = st.query_map(params![id, tl.revision()], |r| {
            Ok((r.get::<_, u64>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?))
        })?;
        for row in rows {
            let (rev, kind, ops, inverse) = row?;
            let corrupt = |e: String| ProjectError::Corrupt(format!("timeline {id} revision {rev}: {e}"));
            if kind == "edit" {
                let group: EditGroup = serde_json::from_str(&ops)?;
                tl.apply_group(&group, rev - 1).map_err(|e| corrupt(e.to_string()))?;
            } else if tl.undo().is_err() {
                // The undone edit is older than the snapshot: apply the journaled ops directly.
                let applied: Vec<EditOp> = serde_json::from_str(&inverse)?;
                tl.replay_ops(&applied).map_err(|e| corrupt(e.to_string()))?;
            }
            if tl.revision() != rev {
                return Err(corrupt(format!("replay reached {}", tl.revision())));
            }
        }
        Ok(tl)
    }

    pub fn timeline_snapshot_revisions(&self, id: &str) -> Result<Vec<u64>, ProjectError> {
        let mut st = self.conn().prepare("SELECT revision FROM timeline_snapshots WHERE timeline_id=?1 ORDER BY revision")?;
        let revs = st.query_map([id], |r| r.get(0))?.collect::<Result<Vec<u64>, _>>()?;
        Ok(revs)
    }

    fn cached_timeline(&mut self, id: &str) -> Result<Timeline, ProjectError> {
        match self.timelines.remove(id) {
            Some(tl) => Ok(tl),
            None => self.load_timeline(id),
        }
    }

    /// Persist one journal row + project revision bump (+ snapshot) atomically.
    fn persist(&mut self, id: &str, tl: &Timeline, kind: &str, actor: &str, ops: &str, inverse: &str) -> Result<(), ProjectError> {
        let rev = tl.revision();
        let snapshot = if rev.is_multiple_of(SNAPSHOT_EVERY) { Some(json(&tl.snapshot())?) } else { None };
        let tx = self.conn_mut().transaction()?;
        let t = now();
        tx.execute(
            "INSERT INTO timeline_groups(timeline_id, revision, kind, actor, ops_json, inverse_json, at) VALUES (?1,?2,?3,?4,?5,?6,?7)",
            params![id, rev, kind, actor, ops, inverse, t],
        )?;
        tx.execute("UPDATE project_meta SET revision = revision + 1", [])?;
        let prev: u64 = tx.query_row("SELECT revision FROM project_meta", [], |r| r.get(0))?;
        tx.execute(
            "INSERT INTO project_revisions(revision, actor, summary, created_at) VALUES (?1, ?2, ?3, ?4)",
            params![prev, actor, format!("timeline {kind}"), t],
        )?;
        if let Some(clips) = snapshot {
            tx.execute(
                "INSERT INTO timeline_snapshots(timeline_id, revision, clips_json, at) VALUES (?1,?2,?3,?4)",
                params![id, rev, clips, t],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Apply `group` at `base_revision` and journal it. On any failure nothing changes.
    pub fn commit_edit(&mut self, id: &str, group: &EditGroup, base_revision: u64, actor: &str) -> Result<u64, ProjectError> {
        let mut tl = self.cached_timeline(id)?;
        let before = tl.clone();
        let result = (|| {
            let rev = tl.apply_group(group, base_revision)?;
            let inverse = json(&tl.last_inverse().unwrap_or(&[]))?;
            self.persist(id, &tl, "edit", actor, &json(group)?, &inverse)?;
            Ok(rev)
        })();
        self.timelines.insert(id.to_string(), if result.is_ok() { tl } else { before });
        result
    }

    pub fn undo_edit(&mut self, id: &str, actor: &str) -> Result<u64, ProjectError> {
        let mut tl = self.cached_timeline(id)?;
        let before = tl.clone();
        let result = (|| {
            let applied = json(&tl.last_inverse().unwrap_or(&[]))?;
            let rev = tl.undo()?;
            self.persist(id, &tl, "undo", actor, &json(&EditGroup::default())?, &applied)?;
            Ok(rev)
        })();
        self.timelines.insert(id.to_string(), if result.is_ok() { tl } else { before });
        result
    }
}
