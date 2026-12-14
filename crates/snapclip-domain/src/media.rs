use serde::{Deserialize, Serialize};

use crate::{DomainError, FrameRate, MediaId, MediaTime, StreamPts, TimeBase};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fingerprint {
    pub scheme: String,
    pub value: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProbeSummary {
    pub container_format: Option<String>,
    pub duration: Option<MediaTime>,
    pub streams: Vec<StreamSummary>,
}

impl ProbeSummary {
    pub(crate) fn validate(&self) -> Result<(), DomainError> {
        let mut indexes = std::collections::HashSet::with_capacity(self.streams.len());
        for stream in &self.streams {
            if !indexes.insert(stream.index)
                || (stream.start_pts.is_some() && stream.time_base.is_none())
            {
                return Err(DomainError::InvalidProbeSummary);
            }
            match &stream.details {
                StreamDetails::Video(video)
                    if video.width == Some(0)
                        || video.height == Some(0)
                        || matches!(
                            (video.width, video.height),
                            (Some(_), None) | (None, Some(_))
                        ) =>
                {
                    return Err(DomainError::InvalidProbeSummary);
                }
                StreamDetails::Audio(audio)
                    if audio.sample_rate == Some(0) || audio.channel_count == Some(0) =>
                {
                    return Err(DomainError::InvalidProbeSummary);
                }
                _ => {}
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StreamSummary {
    pub index: u32,
    pub time_base: Option<TimeBase>,
    pub start_pts: Option<i64>,
    pub duration: Option<MediaTime>,
    pub details: StreamDetails,
}

impl StreamSummary {
    pub fn start_timestamp(&self) -> Option<StreamPts> {
        match (self.start_pts, self.time_base) {
            (Some(pts), Some(time_base)) => Some(StreamPts::new(pts, time_base)),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum StreamDetails {
    Video(VideoStreamSummary),
    Audio(AudioStreamSummary),
    Other {
        codec_name: Option<String>,
        media_type: String,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VideoStreamSummary {
    pub codec_name: Option<String>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub pixel_format: Option<String>,
    pub average_frame_rate: Option<FrameRate>,
    pub nominal_frame_rate: Option<FrameRate>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AudioStreamSummary {
    pub codec_name: Option<String>,
    pub sample_rate: Option<u32>,
    pub channel_count: Option<u16>,
    pub channel_layout: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MediaAsset {
    media_id: MediaId,
    path: String,
    fallback_absolute_path: Option<String>,
    file_size_bytes: Option<u64>,
    modified_time_unix_ms: Option<i64>,
    fingerprint: Option<Fingerprint>,
    probe_result: Option<ProbeSummary>,
}

impl MediaAsset {
    pub fn new(media_id: MediaId, path: impl Into<String>) -> Result<Self, DomainError> {
        let path = path.into();
        if path.is_empty() {
            return Err(DomainError::InvalidMediaPath);
        }
        Ok(Self {
            media_id,
            path,
            fallback_absolute_path: None,
            file_size_bytes: None,
            modified_time_unix_ms: None,
            fingerprint: None,
            probe_result: None,
        })
    }

    pub const fn media_id(&self) -> &MediaId {
        &self.media_id
    }

    pub fn path(&self) -> &str {
        &self.path
    }

    pub fn fallback_absolute_path(&self) -> Option<&str> {
        self.fallback_absolute_path.as_deref()
    }

    pub const fn file_size_bytes(&self) -> Option<u64> {
        self.file_size_bytes
    }

    pub const fn modified_time_unix_ms(&self) -> Option<i64> {
        self.modified_time_unix_ms
    }

    pub const fn fingerprint(&self) -> Option<&Fingerprint> {
        self.fingerprint.as_ref()
    }

    pub const fn probe_result(&self) -> Option<&ProbeSummary> {
        self.probe_result.as_ref()
    }

    pub fn set_fallback_absolute_path(&mut self, path: Option<String>) {
        self.fallback_absolute_path = path;
    }

    pub fn set_file_metadata(
        &mut self,
        size_bytes: Option<u64>,
        modified_time_unix_ms: Option<i64>,
    ) {
        self.file_size_bytes = size_bytes;
        self.modified_time_unix_ms = modified_time_unix_ms;
    }

    pub fn set_fingerprint(&mut self, fingerprint: Option<Fingerprint>) {
        self.fingerprint = fingerprint;
    }

    pub fn set_probe_result(&mut self, probe_result: Option<ProbeSummary>) {
        self.probe_result = probe_result;
    }

    pub(crate) fn validate(&self) -> Result<(), DomainError> {
        if self.path.is_empty() {
            return Err(DomainError::InvalidMediaPath);
        }
        if let Some(probe_result) = &self.probe_result {
            probe_result.validate()?;
        }
        Ok(())
    }
}
