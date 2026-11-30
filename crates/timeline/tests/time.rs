use timeline::{FrameRate, Ticks, TICKS_PER_SECOND};

const fn fr(num: u32, den: u32) -> FrameRate {
    FrameRate { num, den }
}

#[test]
fn ticks_per_second_is_flicks() {
    assert_eq!(TICKS_PER_SECOND, 705_600_000);
}

#[test]
fn one_frame_is_an_exact_integer_for_common_rates() {
    assert_eq!(Ticks::from_frames(1, fr(24, 1)).0, 29_400_000);
    assert_eq!(Ticks::from_frames(1, fr(30000, 1001)).0, 23_543_520);
    assert_eq!(Ticks::from_frames(1, fr(24000, 1001)).0, 29_429_400);
    assert_eq!(Ticks::from_frames(1, fr(25, 1)).0, 28_224_000);
    assert_eq!(Ticks::from_frames(1, fr(60, 1)).0, 11_760_000);
}

#[test]
fn one_sample_is_an_exact_integer_for_common_rates() {
    assert_eq!(Ticks::from_samples(1, 48_000).0, 14_700);
    assert_eq!(Ticks::from_samples(1, 44_100).0, 16_000);
}

#[test]
fn snap_to_frame_rounds_down_to_frame_boundary() {
    let rate = fr(30, 1);
    let frame = Ticks::from_frames(1, rate).0;
    assert_eq!(Ticks(frame * 10 + 5).snap_to_frame(rate), Ticks(frame * 10));
    assert_eq!(Ticks(frame * 10).snap_to_frame(rate), Ticks(frame * 10));
    assert_eq!(Ticks(-1).snap_to_frame(rate), Ticks(-frame));
}

#[test]
fn many_ntsc_frames_do_not_drift() {
    // one hour of 29.97 fps = 107,892 frames (rounded) must stay exact
    let rate = fr(30000, 1001);
    assert_eq!(Ticks::from_frames(107_892, rate).0, 107_892 * 23_543_520);
}
