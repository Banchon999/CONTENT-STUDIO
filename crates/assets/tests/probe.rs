mod common;
use assets::{probe, MediaKind};
use timeline::{FrameRate, TICKS_PER_SECOND};

#[test]
fn probes_video_with_audio() {
    let t = tempfile::tempdir().unwrap();
    let m = probe(&common::ffprobe(), &common::video(t.path(), "v.mp4")).unwrap();
    assert_eq!(m.kind, MediaKind::Video);
    assert_eq!((m.width, m.height), (Some(640), Some(360)));
    assert_eq!(m.fps, Some(FrameRate { num: 30, den: 1 }));
    assert!(!m.vfr);
    let d = m.duration_ticks.unwrap();
    assert!((d - 2 * TICKS_PER_SECOND).abs() <= TICKS_PER_SECOND / 10, "duration {d}");
    assert_eq!(m.video_codec.as_deref(), Some("h264"));
    assert_eq!((m.audio_codec.as_deref(), m.channels), (Some("aac"), Some(2)));
}

#[test]
fn probes_wav_and_png() {
    let t = tempfile::tempdir().unwrap();
    let a = probe(&common::ffprobe(), &common::wav(t.path())).unwrap();
    assert_eq!((a.kind, a.sample_rate, a.channels), (MediaKind::Audio, Some(48000), Some(1)));
    let i = probe(&common::ffprobe(), &common::png(t.path())).unwrap();
    assert_eq!((i.kind, i.width, i.height, i.duration_ticks), (MediaKind::Image, Some(800), Some(600), None));
}
