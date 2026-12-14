use serde::{Deserialize, Serialize};

use crate::{ClipId, DomainError, LinearGain, MediaId, MediaTime, TrackId};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Clip {
    clip_id: ClipId,
    media_id: MediaId,
    track_id: TrackId,
    timeline_start: MediaTime,
    source_in: MediaTime,
    source_out: MediaTime,
    gain: Option<LinearGain>,
    enabled: bool,
}

impl Clip {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        clip_id: ClipId,
        media_id: MediaId,
        track_id: TrackId,
        timeline_start: MediaTime,
        source_in: MediaTime,
        source_out: MediaTime,
        gain: Option<LinearGain>,
    ) -> Result<Self, DomainError> {
        if source_out <= source_in {
            return Err(DomainError::InvalidSourceRange);
        }
        Ok(Self {
            clip_id,
            media_id,
            track_id,
            timeline_start,
            source_in,
            source_out,
            gain,
            enabled: true,
        })
    }

    pub const fn clip_id(&self) -> &ClipId {
        &self.clip_id
    }

    pub const fn media_id(&self) -> &MediaId {
        &self.media_id
    }

    pub const fn track_id(&self) -> &TrackId {
        &self.track_id
    }

    pub const fn timeline_start(&self) -> MediaTime {
        self.timeline_start
    }

    pub const fn source_in(&self) -> MediaTime {
        self.source_in
    }

    pub const fn source_out(&self) -> MediaTime {
        self.source_out
    }

    pub const fn gain(&self) -> Option<LinearGain> {
        self.gain
    }

    pub const fn is_enabled(&self) -> bool {
        self.enabled
    }

    pub fn duration(&self) -> Result<MediaTime, DomainError> {
        Ok(self.source_out.checked_sub(self.source_in)?)
    }

    pub fn timeline_end(&self) -> Result<MediaTime, DomainError> {
        Ok(self.timeline_start.checked_add(self.duration()?)?)
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    pub fn trim_to(
        &mut self,
        timeline_start: MediaTime,
        source_in: MediaTime,
        source_out: MediaTime,
    ) -> Result<(), DomainError> {
        if source_out <= source_in {
            return Err(DomainError::InvalidSourceRange);
        }
        self.timeline_start = timeline_start;
        self.source_in = source_in;
        self.source_out = source_out;
        Ok(())
    }

    pub fn split_at(
        &self,
        timeline_position: MediaTime,
        right_clip_id: ClipId,
    ) -> Result<(Self, Self), DomainError> {
        let timeline_end = self.timeline_end()?;
        if timeline_position <= self.timeline_start || timeline_position >= timeline_end {
            return Err(DomainError::InvalidSourceRange);
        }
        let left_duration = timeline_position.checked_sub(self.timeline_start)?;
        let source_split = self.source_in.checked_add(left_duration)?;

        let mut left = self.clone();
        left.source_out = source_split;

        let right = Self {
            clip_id: right_clip_id,
            media_id: self.media_id.clone(),
            track_id: self.track_id.clone(),
            timeline_start: timeline_position,
            source_in: source_split,
            source_out: self.source_out,
            gain: self.gain,
            enabled: self.enabled,
        };
        Ok((left, right))
    }

    pub(crate) fn set_track_id(&mut self, track_id: TrackId) {
        self.track_id = track_id;
    }

    pub(crate) fn set_timeline_start(&mut self, timeline_start: MediaTime) {
        self.timeline_start = timeline_start;
    }
}
