//! Timeline model: integer time (flicks), clips, and reversible edit operations.
mod convert;
pub mod model;
pub mod ops;
pub mod time;

pub use model::{AssetId, Clip, ClipId, SceneId, Timeline, TimelineSnapshot, TrackId};
pub use ops::{EditError, EditGroup, EditOp};
pub use time::{FrameRate, Ticks, TICKS_PER_SECOND};
