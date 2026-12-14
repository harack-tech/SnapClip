//! Safe FFmpeg metadata probing with all FFI confined to this crate.

mod decoder;
mod error;
mod metadata;
mod probe;
mod runtime;

pub use decoder::{AudioDecoder, AudioDecoderConfig, VideoDecoder};
pub use error::{DecodeError, DecodeErrorKind, ProbeError, ProbeErrorKind};
pub use metadata::{
    AudioChunk, AudioInfo, DecoderAvailability, DisplayMatrix, MediaInfo, OutputChannelLayout,
    Rational, StreamInfo, StreamKind, StreamTimestamp, VideoFrame, VideoInfo, VideoPixelFormat,
};
pub use probe::probe_path;
pub use runtime::{
    initialize, runtime_info, FFmpegLibraryInfo, FFmpegLibraryVersion, FFmpegRuntimeInfo,
};
