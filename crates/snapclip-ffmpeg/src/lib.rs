//! Safe FFmpeg metadata probing with all FFI confined to this crate.

mod error;
mod metadata;
mod probe;
mod runtime;

pub use error::{ProbeError, ProbeErrorKind};
pub use metadata::{
    AudioInfo, DecoderAvailability, DisplayMatrix, MediaInfo, Rational, StreamInfo, StreamKind,
    VideoInfo,
};
pub use probe::probe_path;
pub use runtime::{
    initialize, runtime_info, FFmpegLibraryInfo, FFmpegLibraryVersion, FFmpegRuntimeInfo,
};
