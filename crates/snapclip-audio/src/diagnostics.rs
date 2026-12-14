use std::sync::atomic::{AtomicU64, AtomicU8, Ordering};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum AudioHealth {
    Ready = 0,
    Running = 1,
    Paused = 2,
    Failed = 3,
    Stopped = 4,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AudioDiagnostics {
    pub health: AudioHealth,
    pub rendered_sample_frames: u64,
    pub underrun_callbacks: u64,
    pub underrun_sample_frames: u64,
    pub producer_full_events: u64,
}

pub(crate) struct SharedDiagnostics {
    health: AtomicU8,
    rendered_sample_frames: AtomicU64,
    underrun_callbacks: AtomicU64,
    underrun_sample_frames: AtomicU64,
    producer_full_events: AtomicU64,
}

impl SharedDiagnostics {
    pub(crate) const fn new() -> Self {
        Self {
            health: AtomicU8::new(AudioHealth::Ready as u8),
            rendered_sample_frames: AtomicU64::new(0),
            underrun_callbacks: AtomicU64::new(0),
            underrun_sample_frames: AtomicU64::new(0),
            producer_full_events: AtomicU64::new(0),
        }
    }

    pub(crate) fn snapshot(&self) -> AudioDiagnostics {
        AudioDiagnostics {
            health: self.health(),
            rendered_sample_frames: self.rendered_sample_frames.load(Ordering::Relaxed),
            underrun_callbacks: self.underrun_callbacks.load(Ordering::Relaxed),
            underrun_sample_frames: self.underrun_sample_frames.load(Ordering::Relaxed),
            producer_full_events: self.producer_full_events.load(Ordering::Relaxed),
        }
    }

    pub(crate) fn health(&self) -> AudioHealth {
        match self.health.load(Ordering::Acquire) {
            1 => AudioHealth::Running,
            2 => AudioHealth::Paused,
            3 => AudioHealth::Failed,
            4 => AudioHealth::Stopped,
            0 => AudioHealth::Ready,
            _ => AudioHealth::Failed,
        }
    }

    pub(crate) fn set_health(&self, health: AudioHealth) {
        self.health.store(health as u8, Ordering::Release);
    }

    pub(crate) fn mark_failed(&self) {
        self.set_health(AudioHealth::Failed);
    }

    pub(crate) fn record_rendered(&self, sample_frames: usize) {
        let Ok(sample_frames) = u64::try_from(sample_frames) else {
            self.mark_failed();
            return;
        };
        self.rendered_sample_frames
            .fetch_add(sample_frames, Ordering::Relaxed);
    }

    pub(crate) fn record_underrun(&self, missing_samples: usize, channel_count: usize) {
        if missing_samples == 0 {
            return;
        }
        if channel_count == 0 {
            self.mark_failed();
            return;
        }
        self.underrun_callbacks.fetch_add(1, Ordering::Relaxed);
        let missing_frames = missing_samples / channel_count
            + usize::from(!missing_samples.is_multiple_of(channel_count));
        if let Ok(missing_frames) = u64::try_from(missing_frames) {
            self.underrun_sample_frames
                .fetch_add(missing_frames, Ordering::Relaxed);
        } else {
            self.mark_failed();
        }
    }

    pub(crate) fn record_producer_full(&self) {
        self.producer_full_events.fetch_add(1, Ordering::Relaxed);
    }

    pub(crate) fn reset_generation(&self) {
        self.rendered_sample_frames.store(0, Ordering::Relaxed);
        self.underrun_callbacks.store(0, Ordering::Relaxed);
        self.underrun_sample_frames.store(0, Ordering::Relaxed);
        self.producer_full_events.store(0, Ordering::Relaxed);
        self.set_health(AudioHealth::Ready);
    }

    pub(crate) fn reset_clock(&self) {
        self.rendered_sample_frames.store(0, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_rendered_frames_underruns_and_health() {
        let diagnostics = SharedDiagnostics::new();
        diagnostics.record_rendered(128);
        diagnostics.record_underrun(4, 2);
        diagnostics.mark_failed();

        assert_eq!(
            diagnostics.snapshot(),
            AudioDiagnostics {
                health: AudioHealth::Failed,
                rendered_sample_frames: 128,
                underrun_callbacks: 1,
                underrun_sample_frames: 2,
                producer_full_events: 0,
            }
        );
    }
}
