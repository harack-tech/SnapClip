use snapclip_domain::{Clip, LinearGain, MediaTime, Track, TrackKind};

use crate::{pcm::MAX_PCM_BLOCK_BYTES, AudioError, PcmBlock};

pub const MAX_MIX_TRACKS: usize = 4;
const MAX_MIX_BLOCK_MILLIS: u64 = 100;
const NANOS_PER_SECOND: i128 = 1_000_000_000;

pub struct MixInput<'a> {
    pub track: &'a Track,
    pub clip: &'a Clip,
    pub pcm: &'a PcmBlock,
}

pub struct AudioMixer {
    sample_rate: u32,
    channel_count: u16,
}

impl AudioMixer {
    pub fn new(sample_rate: u32, channel_count: u16) -> Result<Self, AudioError> {
        if sample_rate == 0 {
            return Err(AudioError::InvalidMix("sample rate must be positive"));
        }
        if !(1..=2).contains(&channel_count) {
            return Err(AudioError::InvalidMix(
                "output must contain one or two channels",
            ));
        }
        Ok(Self {
            sample_rate,
            channel_count,
        })
    }

    pub const fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub const fn channel_count(&self) -> u16 {
        self.channel_count
    }

    pub fn mix_into(
        &self,
        timeline_start: MediaTime,
        output: &mut [f32],
        inputs: &[MixInput<'_>],
    ) -> Result<(), AudioError> {
        if inputs.len() > MAX_MIX_TRACKS {
            return Err(AudioError::InvalidMix(
                "at most four audio tracks may be mixed at once",
            ));
        }
        let channels = usize::from(self.channel_count);
        if output.is_empty() || !output.len().is_multiple_of(channels) {
            return Err(AudioError::InvalidMix(
                "output buffer must contain complete interleaved frames",
            ));
        }
        if output
            .len()
            .checked_mul(std::mem::size_of::<f32>())
            .is_none_or(|bytes| bytes > MAX_PCM_BLOCK_BYTES)
        {
            return Err(AudioError::InvalidMix(
                "mix output exceeds the 1 MiB memory limit",
            ));
        }
        let sample_frames = output.len() / channels;
        let max_frames =
            usize::try_from(u64::from(self.sample_rate) * MAX_MIX_BLOCK_MILLIS / 1_000)
                .map_err(|_| AudioError::InvalidMix("sample rate exceeds the mix block limit"))?
                .max(1);
        if sample_frames > max_frames {
            return Err(AudioError::InvalidMix(
                "mix output block exceeds the 100 ms limit",
            ));
        }
        output.fill(0.0);

        let result = (|| -> Result<(), AudioError> {
            for input in inputs {
                if !input.track.is_enabled() || !input.clip.is_enabled() {
                    continue;
                }
                let (muted, track_gain) = match input.track.kind() {
                    TrackKind::Audio { muted, gain } => (*muted, *gain),
                    TrackKind::Video { .. } => {
                        return Err(AudioError::InvalidMix(
                            "video tracks cannot be sent to the audio mixer",
                        ));
                    }
                };
                if muted {
                    continue;
                }
                if input.clip.track_id() != input.track.track_id() {
                    return Err(AudioError::InvalidMix(
                        "clip does not belong to the supplied track",
                    ));
                }
                if input.pcm.sample_rate() != self.sample_rate
                    || input.pcm.channel_count() != self.channel_count
                {
                    return Err(AudioError::InvalidMix(
                        "PCM rate and channel count must match the selected device output",
                    ));
                }

                let gain = track_gain.value()
                    * input.clip.gain().unwrap_or_else(LinearGain::unity).value();
                let clip_start = input.clip.timeline_start().as_nanos();
                let clip_end = input
                    .clip
                    .timeline_end()
                    .map_err(|_| AudioError::TimestampOverflow)?
                    .as_nanos();
                let source_in = input.clip.source_in().as_nanos();
                let source_out = input.clip.source_out().as_nanos();
                let block_start = input.pcm.source_start().as_nanos();
                let timeline_start_scaled =
                    scale_nanos(timeline_start.as_nanos(), self.sample_rate)?;
                let clip_start_scaled = scale_nanos(clip_start, self.sample_rate)?;
                let clip_end_scaled = scale_nanos(clip_end, self.sample_rate)?;
                let source_in_scaled = scale_nanos(source_in, self.sample_rate)?;
                let source_out_scaled = scale_nanos(source_out, self.sample_rate)?;
                let block_start_scaled = scale_nanos(block_start, self.sample_rate)?;
                let block_end_scaled = block_start_scaled
                    .checked_add(
                        i128::try_from(input.pcm.sample_frames())
                            .map_err(|_| AudioError::TimestampOverflow)?
                            .checked_mul(NANOS_PER_SECOND)
                            .ok_or(AudioError::TimestampOverflow)?,
                    )
                    .ok_or(AudioError::TimestampOverflow)?;

                for frame_index in 0..sample_frames {
                    let frame_offset = i128::try_from(frame_index)
                        .map_err(|_| AudioError::TimestampOverflow)?
                        .checked_mul(NANOS_PER_SECOND)
                        .ok_or(AudioError::TimestampOverflow)?;
                    let timeline_scaled = timeline_start_scaled
                        .checked_add(frame_offset)
                        .ok_or(AudioError::TimestampOverflow)?;
                    if timeline_scaled < clip_start_scaled || timeline_scaled >= clip_end_scaled {
                        continue;
                    }
                    let source_scaled = source_in_scaled
                        .checked_add(
                            timeline_scaled
                                .checked_sub(clip_start_scaled)
                                .ok_or(AudioError::TimestampOverflow)?,
                        )
                        .ok_or(AudioError::TimestampOverflow)?;
                    if source_scaled < source_in_scaled
                        || source_scaled >= source_out_scaled
                        || source_scaled < block_start_scaled
                        || source_scaled >= block_end_scaled
                    {
                        continue;
                    }
                    let source_frame =
                        usize::try_from((source_scaled - block_start_scaled) / NANOS_PER_SECOND)
                            .map_err(|_| AudioError::TimestampOverflow)?;
                    let source_sample = source_frame
                        .checked_mul(channels)
                        .ok_or(AudioError::TimestampOverflow)?;
                    let output_sample = frame_index
                        .checked_mul(channels)
                        .ok_or(AudioError::TimestampOverflow)?;
                    for channel in 0..channels {
                        let mixed = output[output_sample + channel]
                            + input.pcm.samples()[source_sample + channel] * gain;
                        if !mixed.is_finite() {
                            return Err(AudioError::InvalidMix(
                                "mixed sample overflowed the finite f32 range",
                            ));
                        }
                        output[output_sample + channel] = mixed;
                    }
                }
            }

            for sample in output.iter_mut() {
                *sample = sample.clamp(-1.0, 1.0);
            }
            Ok(())
        })();
        if result.is_err() {
            output.fill(0.0);
        }
        result
    }
}

fn scale_nanos(nanos: u64, sample_rate: u32) -> Result<i128, AudioError> {
    i128::from(nanos)
        .checked_mul(i128::from(sample_rate))
        .ok_or(AudioError::TimestampOverflow)
}

#[cfg(test)]
mod tests {
    use snapclip_domain::{ClipId, MediaId, TrackId};

    use super::*;

    fn track_with_clip(
        track_number: u8,
        gain: f32,
        clip_gain: Option<f32>,
        muted: bool,
        samples: Vec<f32>,
        source_start: MediaTime,
    ) -> (Track, Clip, PcmBlock) {
        let track_id = TrackId::new(format!("track-{track_number}")).expect("valid test ID");
        let track_gain = LinearGain::new(gain).expect("valid test gain");
        let track = Track::new(
            track_id.clone(),
            "audio",
            TrackKind::Audio {
                muted,
                gain: track_gain,
            },
        );
        let clip = Clip::new(
            ClipId::new(format!("clip-{track_number}")).expect("valid test ID"),
            MediaId::new(format!("media-{track_number}")).expect("valid test ID"),
            track_id,
            MediaTime::ZERO,
            MediaTime::ZERO,
            MediaTime::from_nanos(100_000_000),
            clip_gain.map(|value| LinearGain::new(value).expect("valid test gain")),
        )
        .expect("valid test clip");
        let pcm = PcmBlock::new(source_start, 48_000, 1, samples).expect("valid test PCM");
        (track, clip, pcm)
    }

    #[test]
    fn aligns_and_mixes_four_tracks() {
        let inputs = (0..4)
            .map(|index| {
                track_with_clip(
                    index,
                    1.0,
                    None,
                    false,
                    vec![(index as f32 + 1.0) * 0.1; 4],
                    MediaTime::ZERO,
                )
            })
            .collect::<Vec<_>>();
        let mix_inputs = inputs
            .iter()
            .map(|(track, clip, pcm)| MixInput { track, clip, pcm })
            .collect::<Vec<_>>();
        let mixer = AudioMixer::new(48_000, 1).expect("valid output");
        let mut output = [0.0; 4];

        mixer
            .mix_into(MediaTime::ZERO, &mut output, &mix_inputs)
            .expect("four-track mix");

        assert_eq!(output, [1.0; 4]);
    }

    #[test]
    fn preserves_consecutive_sample_positions_at_48khz() {
        let samples = [0.11, 0.22, 0.33, 0.44, 0.55];
        let (track, clip, pcm) =
            track_with_clip(1, 1.0, None, false, samples.to_vec(), MediaTime::ZERO);
        let mixer = AudioMixer::new(48_000, 1).expect("valid output");
        let input = [MixInput {
            track: &track,
            clip: &clip,
            pcm: &pcm,
        }];
        let mut output = [0.0; 5];

        mixer
            .mix_into(MediaTime::ZERO, &mut output, &input)
            .expect("sample-aligned mix");

        assert_eq!(output, samples);
    }

    #[test]
    fn applies_mute_gain_clip_range_and_hard_clipping() {
        let (track, clip, pcm) =
            track_with_clip(1, 2.0, Some(0.5), false, vec![0.75; 4], MediaTime::ZERO);
        let mixer = AudioMixer::new(48_000, 1).expect("valid output");
        let input = [MixInput {
            track: &track,
            clip: &clip,
            pcm: &pcm,
        }];
        let mut output = [0.0; 4];
        mixer
            .mix_into(MediaTime::ZERO, &mut output, &input)
            .expect("single-track mix");
        assert_eq!(output, [0.75; 4]);

        let (muted_track, muted_clip, muted_pcm) =
            track_with_clip(2, 1.0, None, true, vec![0.5; 4], MediaTime::ZERO);
        let muted_input = [MixInput {
            track: &muted_track,
            clip: &muted_clip,
            pcm: &muted_pcm,
        }];
        mixer
            .mix_into(MediaTime::ZERO, &mut output, &muted_input)
            .expect("muted track");
        assert_eq!(output, [0.0; 4]);

        let (loud_track, loud_clip, loud_pcm) =
            track_with_clip(3, 10.0, None, false, vec![0.5; 4], MediaTime::ZERO);
        let loud_input = [MixInput {
            track: &loud_track,
            clip: &loud_clip,
            pcm: &loud_pcm,
        }];
        mixer
            .mix_into(MediaTime::ZERO, &mut output, &loud_input)
            .expect("clipped mix");
        assert_eq!(output, [1.0; 4]);
    }

    #[test]
    fn respects_clip_source_and_timeline_boundaries() {
        let (track, clip, pcm) = track_with_clip(
            1,
            1.0,
            None,
            false,
            vec![0.25; 4],
            MediaTime::from_nanos(50_000_000),
        );
        let mixer = AudioMixer::new(48_000, 1).expect("valid output");
        let input = [MixInput {
            track: &track,
            clip: &clip,
            pcm: &pcm,
        }];
        let mut output = [1.0; 4];

        mixer
            .mix_into(MediaTime::from_nanos(50_000_000), &mut output, &input)
            .expect("clip range mix");

        assert_eq!(output, [0.25; 4]);
    }

    #[test]
    fn rejects_too_many_tracks_and_rate_mismatch() {
        let inputs = (0..5)
            .map(|index| track_with_clip(index, 1.0, None, false, vec![0.1; 4], MediaTime::ZERO))
            .collect::<Vec<_>>();
        let mix_inputs = inputs
            .iter()
            .map(|(track, clip, pcm)| MixInput { track, clip, pcm })
            .collect::<Vec<_>>();
        let mixer = AudioMixer::new(48_000, 1).expect("valid output");
        let mut output = [0.0; 4];
        assert!(mixer
            .mix_into(MediaTime::ZERO, &mut output, &mix_inputs)
            .is_err());

        let (track, clip, pcm) =
            track_with_clip(6, 1.0, None, false, vec![0.1; 4], MediaTime::ZERO);
        let mismatch_input = [MixInput {
            track: &track,
            clip: &clip,
            pcm: &pcm,
        }];
        let stereo_mixer = AudioMixer::new(44_100, 1).expect("valid output");
        assert!(stereo_mixer
            .mix_into(MediaTime::ZERO, &mut output, &mismatch_input)
            .is_err());
    }
}
