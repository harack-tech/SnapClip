use serde::{Deserialize, Serialize};

use crate::{Clip, DomainError, LinearGain, TrackId};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum TrackKind {
    Video { visible: bool },
    Audio { muted: bool, gain: LinearGain },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Track {
    track_id: TrackId,
    name: String,
    order: u32,
    enabled: bool,
    locked: bool,
    kind: TrackKind,
    clips: Vec<Clip>,
}

impl Track {
    pub fn new(track_id: TrackId, name: impl Into<String>, kind: TrackKind) -> Self {
        Self {
            track_id,
            name: name.into(),
            order: 0,
            enabled: true,
            locked: false,
            kind,
            clips: Vec::new(),
        }
    }

    pub const fn track_id(&self) -> &TrackId {
        &self.track_id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub const fn order(&self) -> u32 {
        self.order
    }

    pub const fn is_enabled(&self) -> bool {
        self.enabled
    }

    pub const fn is_locked(&self) -> bool {
        self.locked
    }

    pub const fn kind(&self) -> &TrackKind {
        &self.kind
    }

    pub fn clips(&self) -> &[Clip] {
        &self.clips
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    pub fn set_locked(&mut self, locked: bool) {
        self.locked = locked;
    }

    pub fn set_kind(&mut self, kind: TrackKind) {
        self.kind = kind;
    }

    pub(crate) fn set_order(&mut self, order: u32) {
        self.order = order;
    }

    pub(crate) fn sort_clips(&mut self) {
        self.clips.sort_by_key(|clip| clip.timeline_start());
    }

    pub(crate) fn clips_mut(&mut self) -> &mut Vec<Clip> {
        &mut self.clips
    }

    pub(crate) fn accepts_clip(&self, clip: &Clip) -> Result<(), DomainError> {
        if clip.track_id() != &self.track_id {
            return Err(DomainError::TrackClipMismatch);
        }
        let compatible = matches!(
            (&self.kind, clip.gain()),
            (TrackKind::Video { .. }, None) | (TrackKind::Audio { .. }, _)
        );
        if compatible {
            Ok(())
        } else {
            Err(DomainError::TrackKindMismatch)
        }
    }
}
