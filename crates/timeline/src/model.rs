use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::ops::{EditError, EditGroup, EditOp};
use crate::time::Ticks;

pub type ClipId = String;
pub type TrackId = String;
pub type AssetId = String;
pub type SceneId = String;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Clip {
    pub id: ClipId,
    pub track_id: TrackId,
    pub asset_id: AssetId,
    /// Position on the timeline.
    pub start: Ticks,
    /// Range used from the source media.
    pub source_in: Ticks,
    pub source_out: Ticks,
    pub scene_id: Option<SceneId>,
}

impl Clip {
    pub fn duration(&self) -> Ticks {
        self.source_out - self.source_in
    }
    pub fn end(&self) -> Ticks {
        self.start + self.duration()
    }
}

/// Comparable view of the timeline contents (excludes revision and undo history).
pub type TimelineSnapshot = BTreeMap<ClipId, Clip>;

#[derive(Debug, Default, Clone)]
pub struct Timeline {
    clips: BTreeMap<ClipId, Clip>,
    revision: u64,
    undo_stack: Vec<Vec<EditOp>>,
}

impl Timeline {
    pub fn new() -> Self {
        Self::default()
    }

    /// Rebuild from a stored snapshot (undo history starts empty at the snapshot).
    pub fn restore(snapshot: TimelineSnapshot, revision: u64) -> Timeline {
        Timeline { clips: snapshot, revision, undo_stack: Vec::new() }
    }

    /// Ops that would revert the most recent group (what `undo` would apply next).
    pub fn last_inverse(&self) -> Option<&[EditOp]> {
        self.undo_stack.last().map(|v| v.as_slice())
    }

    /// Replay a journaled undo whose original edit predates the restored snapshot: apply its stored ops
    /// as a new revision without touching the undo history.
    pub fn replay_ops(&mut self, ops: &[EditOp]) -> Result<u64, EditError> {
        self.apply_atomically(ops)?;
        self.revision += 1;
        Ok(self.revision)
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn clips(&self) -> impl Iterator<Item = &Clip> {
        self.clips.values()
    }

    pub fn clip(&self, id: &str) -> Option<&Clip> {
        self.clips.get(id)
    }

    pub fn snapshot(&self) -> TimelineSnapshot {
        self.clips.clone()
    }

    /// Apply every op of `group` or none of them. Returns the new revision.
    pub fn apply_group(&mut self, group: &EditGroup, base_revision: u64) -> Result<u64, EditError> {
        if base_revision != self.revision {
            return Err(EditError::RevisionMismatch { expected: base_revision, actual: self.revision });
        }
        let inverse = self.apply_atomically(&group.ops)?;
        self.undo_stack.push(inverse);
        self.revision += 1;
        Ok(self.revision)
    }

    /// Revert the most recent group. Undo is itself a new revision.
    pub fn undo(&mut self) -> Result<u64, EditError> {
        let inverse = self.undo_stack.pop().ok_or(EditError::NothingToUndo)?;
        match self.apply_atomically(&inverse) {
            Ok(_) => {
                self.revision += 1;
                Ok(self.revision)
            }
            Err(e) => {
                self.undo_stack.push(inverse);
                Err(e)
            }
        }
    }

    /// Applies ops to a working copy; commits only if all succeed. Returns the inverse ops in apply order.
    fn apply_atomically(&mut self, ops: &[EditOp]) -> Result<Vec<EditOp>, EditError> {
        let mut work = self.clips.clone();
        let mut inverses: Vec<Vec<EditOp>> = Vec::with_capacity(ops.len());
        for op in ops {
            inverses.push(op.apply(&mut work)?);
        }
        self.clips = work;
        Ok(inverses.into_iter().rev().flatten().collect())
    }
}
