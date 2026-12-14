//! Safe, deterministic Snap Clip project and timeline domain types.

mod clip;
mod error;
mod gain;
mod ids;
mod media;
mod project;
mod serialization;
mod time;
mod track;

pub use clip::Clip;
pub use error::{DomainError, TimeError};
pub use gain::LinearGain;
pub use ids::{ClipId, MediaId, ProjectId, TrackId};
pub use media::{
    AudioStreamSummary, Fingerprint, MediaAsset, ProbeSummary, StreamDetails, StreamSummary,
    VideoStreamSummary,
};
pub use project::{Canvas, PreviewQuality, Project, ProjectSettings, CURRENT_SCHEMA_VERSION};
pub use serialization::{from_json, to_json};
pub use time::{FrameRate, MediaTime, StreamPts, TimeBase};
pub use track::{Track, TrackKind};

#[cfg(test)]
mod tests;
