use serde::{Deserialize, Serialize};

/// Flicks: 1/705,600,000 s. Divides evenly by common frame and audio sample rates.
pub const TICKS_PER_SECOND: i64 = 705_600_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize)]
pub struct Ticks(pub i64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct FrameRate {
    pub num: u32,
    pub den: u32,
}

impl Ticks {
    /// Start time of frame `frames` at `rate` (floored when a frame is not a whole number of ticks).
    pub fn from_frames(frames: i64, rate: FrameRate) -> Ticks {
        let v = frames as i128 * TICKS_PER_SECOND as i128 * rate.den as i128;
        Ticks(v.div_euclid(rate.num as i128) as i64)
    }

    pub fn from_samples(samples: i64, sample_rate: u32) -> Ticks {
        let v = samples as i128 * TICKS_PER_SECOND as i128;
        Ticks(v.div_euclid(sample_rate as i128) as i64)
    }

    /// Index of the frame containing this instant (floor).
    pub fn frame_index(self, rate: FrameRate) -> i64 {
        let v = self.0 as i128 * rate.num as i128;
        v.div_euclid(TICKS_PER_SECOND as i128 * rate.den as i128) as i64
    }

    /// Round down to the start of the containing frame.
    pub fn snap_to_frame(self, rate: FrameRate) -> Ticks {
        Ticks::from_frames(self.frame_index(rate), rate)
    }
}

impl std::ops::Add for Ticks {
    type Output = Ticks;
    fn add(self, rhs: Ticks) -> Ticks {
        Ticks(self.0 + rhs.0)
    }
}

impl std::ops::Sub for Ticks {
    type Output = Ticks;
    fn sub(self, rhs: Ticks) -> Ticks {
        Ticks(self.0 - rhs.0)
    }
}
