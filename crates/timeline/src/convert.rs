//! Conversion between the wire contract (`contracts::EditOp`) and the internal model.
use contracts as c;

use crate::model::Clip;
use crate::ops::{EditError, EditOp};
use crate::time::Ticks;

fn ulid(s: &str) -> Result<c::Ulid, EditError> {
    s.parse().map_err(|e| EditError::Contract(format!("{e}")))
}

fn opt_ulid(s: &Option<String>) -> Result<Option<c::Ulid>, EditError> {
    s.as_deref().map(ulid).transpose()
}

fn tv(t: Ticks) -> c::TicksValue {
    c::TicksValue(t.0)
}

impl TryFrom<c::EditOp> for EditOp {
    type Error = EditError;
    fn try_from(op: c::EditOp) -> Result<Self, EditError> {
        Ok(match op {
            c::EditOp::InsertClipOp(o) => EditOp::InsertClip {
                clip: Clip {
                    id: o.clip_id.to_string(),
                    track_id: o.track_id.to_string(),
                    asset_id: o.asset_id.to_string(),
                    start: Ticks(o.start.0),
                    source_in: Ticks(o.source_in.0),
                    source_out: Ticks(o.source_out.0),
                    scene_id: o.scene_id.map(|s| s.to_string()),
                },
            },
            c::EditOp::TrimClipOp(o) => EditOp::TrimClip {
                clip_id: o.clip_id.to_string(),
                in_ticks: Ticks(o.in_ticks.0),
                out_ticks: Ticks(o.out_ticks.0),
            },
            c::EditOp::SplitClipOp(o) => EditOp::SplitClip {
                clip_id: o.clip_id.to_string(),
                at: Ticks(o.at.0),
                new_clip_id: o.new_clip_id.to_string(),
            },
            c::EditOp::MoveClipOp(o) => EditOp::MoveClip {
                clip_id: o.clip_id.to_string(),
                track_id: o.track_id.to_string(),
                start: Ticks(o.start.0),
            },
            c::EditOp::RemoveClipOp(o) => EditOp::RemoveClip { clip_id: o.clip_id.to_string() },
        })
    }
}

impl TryFrom<EditOp> for c::EditOp {
    type Error = EditError;
    fn try_from(op: EditOp) -> Result<Self, EditError> {
        Ok(match op {
            EditOp::InsertClip { clip } => c::EditOp::InsertClipOp(c::InsertClipOp {
                op: c::InsertClipOpOp::InsertClip,
                clip_id: ulid(&clip.id)?,
                track_id: ulid(&clip.track_id)?,
                asset_id: ulid(&clip.asset_id)?,
                start: tv(clip.start),
                source_in: tv(clip.source_in),
                source_out: tv(clip.source_out),
                scene_id: opt_ulid(&clip.scene_id)?,
            }),
            EditOp::TrimClip { clip_id, in_ticks, out_ticks } => c::EditOp::TrimClipOp(c::TrimClipOp {
                op: c::TrimClipOpOp::TrimClip,
                clip_id: ulid(&clip_id)?,
                in_ticks: tv(in_ticks),
                out_ticks: tv(out_ticks),
            }),
            EditOp::SplitClip { clip_id, at, new_clip_id } => c::EditOp::SplitClipOp(c::SplitClipOp {
                op: c::SplitClipOpOp::SplitClip,
                clip_id: ulid(&clip_id)?,
                at: tv(at),
                new_clip_id: ulid(&new_clip_id)?,
            }),
            EditOp::MoveClip { clip_id, track_id, start } => c::EditOp::MoveClipOp(c::MoveClipOp {
                op: c::MoveClipOpOp::MoveClip,
                clip_id: ulid(&clip_id)?,
                track_id: ulid(&track_id)?,
                start: tv(start),
            }),
            EditOp::RemoveClip { clip_id } => c::EditOp::RemoveClipOp(c::RemoveClipOp {
                op: c::RemoveClipOpOp::RemoveClip,
                clip_id: ulid(&clip_id)?,
            }),
        })
    }
}
