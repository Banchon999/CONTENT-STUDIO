use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::model::{Clip, ClipId, TrackId};
use crate::time::Ticks;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum EditOp {
    InsertClip { clip: Clip },
    /// Sets the clip's source range; timeline start is unchanged.
    TrimClip { clip_id: ClipId, in_ticks: Ticks, out_ticks: Ticks },
    /// Splits at absolute timeline time `at`; the right half gets `new_clip_id`.
    SplitClip { clip_id: ClipId, at: Ticks, new_clip_id: ClipId },
    MoveClip { clip_id: ClipId, track_id: TrackId, start: Ticks },
    RemoveClip { clip_id: ClipId },
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct EditGroup {
    pub ops: Vec<EditOp>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum EditError {
    #[error("base revision {expected} does not match current revision {actual}")]
    RevisionMismatch { expected: u64, actual: u64 },
    #[error("clip {0} not found")]
    ClipNotFound(ClipId),
    #[error("clip {0} already exists")]
    DuplicateClip(ClipId),
    #[error("clips overlap on track {track_id} at {at:?}")]
    Overlap { track_id: TrackId, at: Ticks },
    #[error("invalid time range")]
    InvalidRange,
    #[error("nothing to undo")]
    NothingToUndo,
    #[error("contract conversion failed: {0}")]
    Contract(String),
}

type Clips = BTreeMap<ClipId, Clip>;

fn check_shape(c: &Clip) -> Result<(), EditError> {
    if c.start.0 < 0 || c.source_in.0 < 0 || c.source_in >= c.source_out {
        return Err(EditError::InvalidRange);
    }
    Ok(())
}

fn check_overlap(clips: &Clips, c: &Clip) -> Result<(), EditError> {
    for other in clips.values() {
        if other.id != c.id && other.track_id == c.track_id && c.start < other.end() && other.start < c.end() {
            return Err(EditError::Overlap { track_id: c.track_id.clone(), at: c.start.max(other.start) });
        }
    }
    Ok(())
}

fn get(clips: &Clips, id: &str) -> Result<Clip, EditError> {
    clips.get(id).cloned().ok_or_else(|| EditError::ClipNotFound(id.to_string()))
}

/// Replace (or insert) `c` after validating shape and overlap.
fn put(clips: &mut Clips, c: Clip) -> Result<(), EditError> {
    check_shape(&c)?;
    check_overlap(clips, &c)?;
    clips.insert(c.id.clone(), c);
    Ok(())
}

impl EditOp {
    /// Applies the op and returns the ops that undo it (in apply order).
    pub(crate) fn apply(&self, clips: &mut Clips) -> Result<Vec<EditOp>, EditError> {
        match self {
            EditOp::InsertClip { clip } => {
                if clips.contains_key(&clip.id) {
                    return Err(EditError::DuplicateClip(clip.id.clone()));
                }
                put(clips, clip.clone())?;
                Ok(vec![EditOp::RemoveClip { clip_id: clip.id.clone() }])
            }
            EditOp::RemoveClip { clip_id } => {
                let old = get(clips, clip_id)?;
                clips.remove(clip_id);
                Ok(vec![EditOp::InsertClip { clip: old }])
            }
            EditOp::TrimClip { clip_id, in_ticks, out_ticks } => {
                let old = get(clips, clip_id)?;
                put(clips, Clip { source_in: *in_ticks, source_out: *out_ticks, ..old.clone() })?;
                Ok(vec![EditOp::TrimClip { clip_id: clip_id.clone(), in_ticks: old.source_in, out_ticks: old.source_out }])
            }
            EditOp::MoveClip { clip_id, track_id, start } => {
                let old = get(clips, clip_id)?;
                put(clips, Clip { track_id: track_id.clone(), start: *start, ..old.clone() })?;
                Ok(vec![EditOp::MoveClip { clip_id: clip_id.clone(), track_id: old.track_id, start: old.start }])
            }
            EditOp::SplitClip { clip_id, at, new_clip_id } => {
                let old = get(clips, clip_id)?;
                if *at <= old.start || *at >= old.end() {
                    return Err(EditError::InvalidRange);
                }
                if clips.contains_key(new_clip_id) {
                    return Err(EditError::DuplicateClip(new_clip_id.clone()));
                }
                let cut = old.source_in + (*at - old.start);
                clips.insert(clip_id.clone(), Clip { source_out: cut, ..old.clone() });
                clips.insert(
                    new_clip_id.clone(),
                    Clip { id: new_clip_id.clone(), start: *at, source_in: cut, ..old.clone() },
                );
                Ok(vec![
                    EditOp::RemoveClip { clip_id: new_clip_id.clone() },
                    EditOp::TrimClip { clip_id: clip_id.clone(), in_ticks: old.source_in, out_ticks: old.source_out },
                ])
            }
        }
    }
}
