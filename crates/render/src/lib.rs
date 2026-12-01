//! FFmpeg orchestration: locate, probe capabilities (verified by real encodes), choose encoders, build args.
mod capability;
mod encoder;

pub use capability::{check_required, locate_ffmpeg, locate_ffprobe, parse_encoders, parse_filters, probe_capabilities, CapsError, FfmpegCaps, HwEncoder};
pub use encoder::{escape_filter_path, select_encoder, transcode_args, Codec, EncoderChoice};
