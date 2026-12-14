use std::collections::HashSet;

use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize};

use crate::{
    Clip, ClipId, DomainError, FrameRate, MediaAsset, MediaId, MediaTime, ProjectId, Track, TrackId,
};

pub const CURRENT_SCHEMA_VERSION: u32 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Canvas {
    width: u32,
    height: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CanvasRepr {
    width: u32,
    height: u32,
}

impl<'de> Deserialize<'de> for Canvas {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = CanvasRepr::deserialize(deserializer)?;
        Self::new(value.width, value.height).map_err(D::Error::custom)
    }
}

impl Canvas {
    pub fn new(width: u32, height: u32) -> Result<Self, DomainError> {
        if width == 0 || height == 0 {
            return Err(DomainError::InvalidCanvas);
        }
        Ok(Self { width, height })
    }

    pub const fn width(self) -> u32 {
        self.width
    }

    pub const fn height(self) -> u32 {
        self.height
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PreviewQuality {
    P360,
    P480,
    P720,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectSettings {
    pub preview_quality: PreviewQuality,
}

impl Default for ProjectSettings {
    fn default() -> Self {
        Self {
            preview_quality: PreviewQuality::P720,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Project {
    project_id: ProjectId,
    schema_version: u32,
    name: String,
    canvas: Canvas,
    frame_rate: FrameRate,
    duration: MediaTime,
    media_assets: Vec<MediaAsset>,
    tracks: Vec<Track>,
    settings: ProjectSettings,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ProjectWire {
    project_id: ProjectId,
    schema_version: u32,
    name: String,
    canvas: Canvas,
    frame_rate: FrameRate,
    duration: MediaTime,
    media_assets: Vec<MediaAsset>,
    tracks: Vec<Track>,
    settings: ProjectSettings,
}

impl Project {
    pub fn new(
        project_id: ProjectId,
        name: impl Into<String>,
        canvas: Canvas,
        frame_rate: FrameRate,
        settings: ProjectSettings,
    ) -> Self {
        Self {
            project_id,
            schema_version: CURRENT_SCHEMA_VERSION,
            name: name.into(),
            canvas,
            frame_rate,
            duration: MediaTime::ZERO,
            media_assets: Vec::new(),
            tracks: Vec::new(),
            settings,
        }
    }

    pub const fn project_id(&self) -> &ProjectId {
        &self.project_id
    }

    pub const fn schema_version(&self) -> u32 {
        self.schema_version
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub const fn canvas(&self) -> Canvas {
        self.canvas
    }

    pub const fn frame_rate(&self) -> FrameRate {
        self.frame_rate
    }

    pub const fn duration(&self) -> MediaTime {
        self.duration
    }

    pub fn media_assets(&self) -> &[MediaAsset] {
        &self.media_assets
    }

    pub fn tracks(&self) -> &[Track] {
        &self.tracks
    }

    pub const fn settings(&self) -> &ProjectSettings {
        &self.settings
    }

    pub fn add_media_asset(&mut self, media_asset: MediaAsset) -> Result<(), DomainError> {
        media_asset.validate()?;
        if self
            .media_assets
            .iter()
            .any(|existing| existing.media_id() == media_asset.media_id())
        {
            return Err(DomainError::DuplicateId);
        }
        self.media_assets.push(media_asset);
        Ok(())
    }

    pub fn add_track(&mut self, mut track: Track) -> Result<(), DomainError> {
        if self
            .tracks
            .iter()
            .any(|existing| existing.track_id() == track.track_id())
        {
            return Err(DomainError::DuplicateId);
        }
        let order = u32::try_from(self.tracks.len()).map_err(|_| DomainError::InvalidTrackOrder)?;
        track.set_order(order);
        self.tracks.push(track);
        Ok(())
    }

    pub fn remove_track(&mut self, track_id: &TrackId) -> Result<Track, DomainError> {
        let position = self
            .tracks
            .iter()
            .position(|track| track.track_id() == track_id)
            .ok_or(DomainError::MissingTrack)?;
        let removed = self.tracks.remove(position);
        self.reindex_tracks()?;
        Ok(removed)
    }

    pub fn reorder_track(
        &mut self,
        track_id: &TrackId,
        new_order: usize,
    ) -> Result<(), DomainError> {
        if new_order >= self.tracks.len() {
            return Err(DomainError::InvalidTrackOrder);
        }
        let old_order = self
            .tracks
            .iter()
            .position(|track| track.track_id() == track_id)
            .ok_or(DomainError::MissingTrack)?;
        let track = self.tracks.remove(old_order);
        self.tracks.insert(new_order, track);
        self.reindex_tracks()
    }

    pub fn add_clip(&mut self, track_id: &TrackId, clip: Clip) -> Result<(), DomainError> {
        if clip.track_id() != track_id {
            return Err(DomainError::TrackClipMismatch);
        }
        if self.find_clip(clip.clip_id()).is_some() {
            return Err(DomainError::DuplicateId);
        }
        self.ensure_media_exists(clip.media_id())?;
        self.ensure_source_range(&clip)?;
        let track_position = self
            .tracks
            .iter()
            .position(|track| track.track_id() == track_id)
            .ok_or(DomainError::MissingTrack)?;
        let track = &self.tracks[track_position];
        track.accepts_clip(&clip)?;
        Self::ensure_no_overlap(track, &clip, None)?;
        let end = clip.timeline_end()?;
        let track = &mut self.tracks[track_position];
        track.clips_mut().push(clip);
        track.sort_clips();
        self.extend_duration(end);
        Ok(())
    }

    pub fn remove_clip(&mut self, clip_id: &ClipId) -> Result<Clip, DomainError> {
        let (track_position, clip_position) = self
            .find_clip_position(clip_id)
            .ok_or(DomainError::MissingClip)?;
        Ok(self.tracks[track_position]
            .clips_mut()
            .remove(clip_position))
    }

    pub fn move_clip(
        &mut self,
        clip_id: &ClipId,
        destination_track_id: &TrackId,
        new_timeline_start: MediaTime,
    ) -> Result<(), DomainError> {
        let (source_track_position, clip_position) = self
            .find_clip_position(clip_id)
            .ok_or(DomainError::MissingClip)?;
        let destination_position = self
            .tracks
            .iter()
            .position(|track| track.track_id() == destination_track_id)
            .ok_or(DomainError::MissingTrack)?;

        let mut moved = self.tracks[source_track_position].clips()[clip_position].clone();
        moved.set_track_id(destination_track_id.clone());
        moved.set_timeline_start(new_timeline_start);
        self.ensure_media_exists(moved.media_id())?;
        self.ensure_source_range(&moved)?;
        let destination = &self.tracks[destination_position];
        destination.accepts_clip(&moved)?;
        Self::ensure_no_overlap(destination, &moved, Some(clip_id))?;
        let end = moved.timeline_end()?;

        if source_track_position == destination_position {
            self.tracks[source_track_position].clips_mut()[clip_position] = moved;
            self.tracks[source_track_position].sort_clips();
        } else {
            self.tracks[source_track_position]
                .clips_mut()
                .remove(clip_position);
            let destination_position = self
                .tracks
                .iter()
                .position(|track| track.track_id() == destination_track_id)
                .ok_or(DomainError::MissingTrack)?;
            self.tracks[destination_position].clips_mut().push(moved);
            self.tracks[destination_position].sort_clips();
        }
        self.extend_duration(end);
        Ok(())
    }

    pub fn trim_clip(
        &mut self,
        clip_id: &ClipId,
        timeline_start: MediaTime,
        source_in: MediaTime,
        source_out: MediaTime,
    ) -> Result<(), DomainError> {
        let (track_position, clip_position) = self
            .find_clip_position(clip_id)
            .ok_or(DomainError::MissingClip)?;
        let mut trimmed = self.tracks[track_position].clips()[clip_position].clone();
        trimmed.trim_to(timeline_start, source_in, source_out)?;
        self.ensure_source_range(&trimmed)?;
        let track = &self.tracks[track_position];
        Self::ensure_no_overlap(track, &trimmed, Some(clip_id))?;
        let end = trimmed.timeline_end()?;
        self.tracks[track_position].clips_mut()[clip_position] = trimmed;
        self.tracks[track_position].sort_clips();
        self.extend_duration(end);
        Ok(())
    }

    pub fn split_clip(
        &mut self,
        clip_id: &ClipId,
        timeline_position: MediaTime,
        right_clip_id: ClipId,
    ) -> Result<(), DomainError> {
        if self.find_clip(&right_clip_id).is_some() {
            return Err(DomainError::DuplicateId);
        }
        let (track_position, clip_position) = self
            .find_clip_position(clip_id)
            .ok_or(DomainError::MissingClip)?;
        let (left, right) = self.tracks[track_position].clips()[clip_position]
            .split_at(timeline_position, right_clip_id)?;
        self.ensure_source_range(&left)?;
        self.ensure_source_range(&right)?;
        let track = &self.tracks[track_position];
        track.accepts_clip(&left)?;
        track.accepts_clip(&right)?;
        Self::ensure_no_overlap(track, &left, Some(clip_id))?;
        Self::ensure_no_overlap(track, &right, Some(clip_id))?;
        let right_end = right.timeline_end()?;
        let clips = self.tracks[track_position].clips_mut();
        clips[clip_position] = left;
        clips.push(right);
        self.tracks[track_position].sort_clips();
        self.extend_duration(right_end);
        Ok(())
    }

    pub fn validate(&self) -> Result<(), DomainError> {
        if self.schema_version != CURRENT_SCHEMA_VERSION {
            return Err(DomainError::UnsupportedSchemaVersion(self.schema_version));
        }

        for (index, track) in self.tracks.iter().enumerate() {
            if track.order() != u32::try_from(index).map_err(|_| DomainError::InvalidTrackOrder)? {
                return Err(DomainError::InvalidTrackOrder);
            }
        }

        let mut media_ids = HashSet::with_capacity(self.media_assets.len());
        for asset in &self.media_assets {
            asset.validate()?;
            if !media_ids.insert(asset.media_id()) {
                return Err(DomainError::DuplicateId);
            }
        }

        let mut track_ids = HashSet::with_capacity(self.tracks.len());
        let mut clip_ids = HashSet::new();
        for track in &self.tracks {
            if !track_ids.insert(track.track_id()) {
                return Err(DomainError::DuplicateId);
            }

            for clip in track.clips() {
                if clip.track_id() != track.track_id() {
                    return Err(DomainError::TrackClipMismatch);
                }
                if !clip_ids.insert(clip.clip_id()) {
                    return Err(DomainError::DuplicateId);
                }
                self.ensure_media_exists(clip.media_id())?;
                self.ensure_source_range(clip)?;
                track.accepts_clip(clip)?;
                let end = clip.timeline_end()?;
                if end > self.duration {
                    return Err(DomainError::ProjectDurationTooShort);
                }
            }
            if track
                .clips()
                .windows(2)
                .any(|pair| pair[1].timeline_start() < pair[0].timeline_start())
            {
                return Err(DomainError::InvalidClipOrder);
            }
            Self::ensure_track_has_no_overlaps(track)?;
        }
        Ok(())
    }

    pub(crate) fn from_wire(wire: ProjectWire) -> Result<Self, DomainError> {
        let project = Self {
            project_id: wire.project_id,
            schema_version: wire.schema_version,
            name: wire.name,
            canvas: wire.canvas,
            frame_rate: wire.frame_rate,
            duration: wire.duration,
            media_assets: wire.media_assets,
            tracks: wire.tracks,
            settings: wire.settings,
        };
        project.validate()?;
        Ok(project)
    }

    fn reindex_tracks(&mut self) -> Result<(), DomainError> {
        for (index, track) in self.tracks.iter_mut().enumerate() {
            track.set_order(u32::try_from(index).map_err(|_| DomainError::InvalidTrackOrder)?);
        }
        Ok(())
    }

    fn find_clip(&self, clip_id: &ClipId) -> Option<&Clip> {
        self.tracks
            .iter()
            .flat_map(Track::clips)
            .find(|clip| clip.clip_id() == clip_id)
    }

    fn find_clip_position(&self, clip_id: &ClipId) -> Option<(usize, usize)> {
        self.tracks
            .iter()
            .enumerate()
            .find_map(|(track_index, track)| {
                track
                    .clips()
                    .iter()
                    .position(|clip| clip.clip_id() == clip_id)
                    .map(|clip_index| (track_index, clip_index))
            })
    }

    fn ensure_media_exists(&self, media_id: &MediaId) -> Result<(), DomainError> {
        if self
            .media_assets
            .iter()
            .any(|asset| asset.media_id() == media_id)
        {
            Ok(())
        } else {
            Err(DomainError::MissingMediaAsset)
        }
    }

    fn ensure_source_range(&self, clip: &Clip) -> Result<(), DomainError> {
        let asset = self
            .media_assets
            .iter()
            .find(|asset| asset.media_id() == clip.media_id())
            .ok_or(DomainError::MissingMediaAsset)?;
        if clip.source_out() <= clip.source_in() {
            return Err(DomainError::InvalidSourceRange);
        }
        if let Some(duration) = asset.probe_result().and_then(|probe| probe.duration) {
            if clip.source_out() > duration {
                return Err(DomainError::InvalidSourceRange);
            }
        }
        Ok(())
    }

    fn ensure_no_overlap(
        track: &Track,
        candidate: &Clip,
        excluded_clip_id: Option<&ClipId>,
    ) -> Result<(), DomainError> {
        let candidate_end = candidate.timeline_end()?;
        for existing in track.clips() {
            if excluded_clip_id.is_some_and(|id| existing.clip_id() == id) {
                continue;
            }
            let existing_end = existing.timeline_end()?;
            if candidate.timeline_start() < existing_end
                && existing.timeline_start() < candidate_end
            {
                return Err(DomainError::ClipOverlap);
            }
        }
        Ok(())
    }

    fn ensure_track_has_no_overlaps(track: &Track) -> Result<(), DomainError> {
        let mut clips: Vec<&Clip> = track.clips().iter().collect();
        clips.sort_by_key(|clip| clip.timeline_start());
        for pair in clips.windows(2) {
            if pair[1].timeline_start() < pair[0].timeline_end()? {
                return Err(DomainError::ClipOverlap);
            }
        }
        Ok(())
    }

    fn extend_duration(&mut self, end: MediaTime) {
        if end > self.duration {
            self.duration = end;
        }
    }
}
