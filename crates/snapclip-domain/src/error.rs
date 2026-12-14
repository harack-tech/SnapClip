use std::error::Error;
use std::fmt;

#[derive(Debug)]
pub enum DomainError {
    InvalidId,
    DuplicateId,
    InvalidCanvas,
    InvalidGain,
    InvalidMediaPath,
    InvalidProbeSummary,
    InvalidSourceRange,
    ClipOverlap,
    MissingClip,
    MissingTrack,
    MissingMediaAsset,
    TrackClipMismatch,
    TrackKindMismatch,
    InvalidTrackOrder,
    InvalidClipOrder,
    ProjectDurationTooShort,
    UnsupportedSchemaVersion(u32),
    Time(TimeError),
    Json(serde_json::Error),
}

impl fmt::Display for DomainError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidId => formatter.write_str("IDs must not be empty or whitespace"),
            Self::DuplicateId => formatter.write_str("duplicate ID"),
            Self::InvalidCanvas => formatter.write_str("canvas dimensions must be nonzero"),
            Self::InvalidGain => formatter.write_str("linear gain must be finite and nonnegative"),
            Self::InvalidMediaPath => formatter.write_str("media path must not be empty"),
            Self::InvalidProbeSummary => {
                formatter.write_str("media probe summary contains inconsistent stream metadata")
            }
            Self::InvalidSourceRange => {
                formatter.write_str("source_out must be greater than source_in")
            }
            Self::ClipOverlap => formatter.write_str("clips on the same track must not overlap"),
            Self::MissingClip => formatter.write_str("clip does not exist"),
            Self::MissingTrack => formatter.write_str("track does not exist"),
            Self::MissingMediaAsset => formatter.write_str("media asset does not exist"),
            Self::TrackClipMismatch => {
                formatter.write_str("clip track_id does not match its containing track")
            }
            Self::TrackKindMismatch => {
                formatter.write_str("clip gain does not match the track kind")
            }
            Self::InvalidTrackOrder => {
                formatter.write_str("track order must match its project position")
            }
            Self::InvalidClipOrder => {
                formatter.write_str("clips must be ordered by timeline start")
            }
            Self::ProjectDurationTooShort => {
                formatter.write_str("project duration must include every clip end")
            }
            Self::UnsupportedSchemaVersion(version) => {
                write!(formatter, "unsupported project schema version: {version}")
            }
            Self::Time(error) => error.fmt(formatter),
            Self::Json(error) => write!(formatter, "project JSON error: {error}"),
        }
    }
}

impl Error for DomainError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Time(error) => Some(error),
            Self::Json(error) => Some(error),
            _ => None,
        }
    }
}

impl From<TimeError> for DomainError {
    fn from(error: TimeError) -> Self {
        Self::Time(error)
    }
}

impl From<serde_json::Error> for DomainError {
    fn from(error: serde_json::Error) -> Self {
        Self::Json(error)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimeError {
    NegativeTime,
    Overflow,
    InvalidRatio,
}

impl fmt::Display for TimeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NegativeTime => formatter.write_str("project time must be nonnegative"),
            Self::Overflow => formatter.write_str("time arithmetic overflow"),
            Self::InvalidRatio => {
                formatter.write_str("time ratio numerator and denominator must be nonzero")
            }
        }
    }
}

impl Error for TimeError {}
