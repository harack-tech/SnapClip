use snapclip_domain::MediaTime;

use crate::AudioError;

const MAX_PCM_BLOCK_MILLIS: u64 = 100;
pub(crate) const MAX_PCM_BLOCK_BYTES: usize = 1_048_576;

#[derive(Clone, Debug, PartialEq)]
pub struct PcmBlock {
    source_start: MediaTime,
    sample_rate: u32,
    channel_count: u16,
    samples: Vec<f32>,
}

impl PcmBlock {
    pub fn new(
        source_start: MediaTime,
        sample_rate: u32,
        channel_count: u16,
        samples: Vec<f32>,
    ) -> Result<Self, AudioError> {
        if sample_rate == 0 {
            return Err(AudioError::InvalidPcm("sample rate must be positive"));
        }
        if !(1..=2).contains(&channel_count) {
            return Err(AudioError::InvalidPcm(
                "PCM blocks must contain mono or stereo samples",
            ));
        }
        if samples.is_empty() || !samples.len().is_multiple_of(usize::from(channel_count)) {
            return Err(AudioError::InvalidPcm(
                "sample count must contain complete interleaved frames",
            ));
        }
        if samples.iter().any(|sample| !sample.is_finite()) {
            return Err(AudioError::InvalidPcm("sample values must be finite"));
        }

        let frame_count = samples.len() / usize::from(channel_count);
        let block_bytes = samples
            .len()
            .checked_mul(std::mem::size_of::<f32>())
            .ok_or(AudioError::InvalidPcm("PCM block size overflowed"))?;
        if block_bytes > MAX_PCM_BLOCK_BYTES {
            return Err(AudioError::InvalidPcm(
                "PCM block exceeds the 1 MiB memory limit",
            ));
        }
        let max_frames = usize::try_from(u64::from(sample_rate) * MAX_PCM_BLOCK_MILLIS / 1_000)
            .map_err(|_| AudioError::InvalidPcm("sample rate exceeds the PCM block limit"))?
            .max(1);
        if frame_count == 0 || frame_count > max_frames {
            return Err(AudioError::InvalidPcm(
                "PCM block exceeds the 100 ms input limit",
            ));
        }
        Ok(Self {
            source_start,
            sample_rate,
            channel_count,
            samples,
        })
    }

    pub const fn source_start(&self) -> MediaTime {
        self.source_start
    }

    pub const fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub const fn channel_count(&self) -> u16 {
        self.channel_count
    }

    pub fn sample_frames(&self) -> usize {
        self.samples.len() / usize::from(self.channel_count)
    }

    pub fn samples(&self) -> &[f32] {
        &self.samples
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_complete_finite_mono_and_stereo_blocks() {
        assert!(PcmBlock::new(MediaTime::ZERO, 48_000, 1, vec![0.0; 4_800]).is_ok());
        assert!(PcmBlock::new(MediaTime::ZERO, 48_000, 2, vec![0.0; 9_600]).is_ok());
    }

    #[test]
    fn rejects_invalid_and_oversized_blocks() {
        assert!(PcmBlock::new(MediaTime::ZERO, 0, 2, vec![0.0; 2]).is_err());
        assert!(PcmBlock::new(MediaTime::ZERO, 48_000, 2, vec![0.0; 3]).is_err());
        assert!(PcmBlock::new(MediaTime::ZERO, 48_000, 1, vec![f32::NAN]).is_err());
        assert!(PcmBlock::new(MediaTime::ZERO, 48_000, 1, vec![0.0; 4_801]).is_err());
        assert!(PcmBlock::new(
            MediaTime::ZERO,
            10_000_000,
            1,
            vec![0.0; MAX_PCM_BLOCK_BYTES / std::mem::size_of::<f32>() + 1]
        )
        .is_err());
    }
}
