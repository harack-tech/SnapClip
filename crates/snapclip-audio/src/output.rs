use std::{sync::Arc, time::Duration};

use cpal::{
    traits::{DeviceTrait, StreamTrait},
    Data, Device, SampleFormat, Stream, StreamConfig,
};
use ringbuf::{
    traits::{Consumer, Observer, Producer, Split},
    HeapCons, HeapProd, HeapRb,
};

use crate::{
    device::{default_output_configuration, AudioDeviceInfo, OutputConfig},
    diagnostics::{AudioHealth, SharedDiagnostics},
    AudioDiagnostics, AudioError, PcmBlock,
};

pub const AUDIO_QUEUE_LATENCY_MILLIS: u32 = 200;
const MAX_AUDIO_QUEUE_BYTES: usize = 1_048_576;

pub struct AudioOutput {
    device: Device,
    device_name: String,
    stream_config: StreamConfig,
    config: OutputConfig,
    stream: Option<Stream>,
    producer: Option<HeapProd<f32>>,
    diagnostics: Arc<SharedDiagnostics>,
}

impl AudioOutput {
    pub fn open_default() -> Result<Self, AudioError> {
        let (device, device_name, supported_config, config) = default_output_configuration()?;
        let stream_config = supported_config.config();
        let diagnostics = Arc::new(SharedDiagnostics::new());
        let (producer, stream) =
            create_output(&device, &stream_config, config, diagnostics.clone())?;
        Ok(Self {
            device,
            device_name,
            stream_config,
            config,
            stream: Some(stream),
            producer: Some(producer),
            diagnostics,
        })
    }

    pub fn device_info(&self) -> Result<AudioDeviceInfo, AudioError> {
        AudioDeviceInfo::from_device(&self.device, self.device_name.clone(), Some(self.config))
    }

    pub const fn config(&self) -> OutputConfig {
        self.config
    }

    pub fn queue_capacity_sample_frames(&self) -> usize {
        self.producer
            .as_ref()
            .map(|producer| producer.vacant_len() + producer.occupied_len())
            .unwrap_or(0)
            / usize::from(self.config.channels())
    }

    pub fn available_sample_frames(&self) -> usize {
        self.producer
            .as_ref()
            .map(|producer| producer.vacant_len())
            .unwrap_or(0)
            / usize::from(self.config.channels())
    }

    pub fn write_pcm(&mut self, block: &PcmBlock) -> Result<(), AudioError> {
        if self.diagnostics.health() == AudioHealth::Failed {
            return Err(AudioError::OutputStreamFailed);
        }
        if block.sample_rate() != self.config.sample_rate()
            || block.channel_count() != self.config.channels()
        {
            return Err(AudioError::InvalidPcm(
                "PCM rate and channels must match the selected device output",
            ));
        }
        let producer = self.producer.as_mut().ok_or(AudioError::StreamStopped)?;
        push_pcm(
            producer,
            block.samples(),
            self.config.channels(),
            &self.diagnostics,
        )
    }

    pub fn play(&self) -> Result<(), AudioError> {
        if self.diagnostics.health() == AudioHealth::Stopped || self.stream.is_none() {
            return Err(AudioError::StreamStopped);
        }
        if self.diagnostics.health() == AudioHealth::Failed {
            return Err(AudioError::OutputStreamFailed);
        }
        self.diagnostics.set_health(AudioHealth::Running);
        self.stream
            .as_ref()
            .ok_or(AudioError::StreamStopped)?
            .play()
            .map_err(|error| {
                self.diagnostics.mark_failed();
                AudioError::StreamPlay(error.to_string())
            })
    }

    pub fn pause(&self) -> Result<(), AudioError> {
        if self.diagnostics.health() == AudioHealth::Stopped || self.stream.is_none() {
            return Err(AudioError::StreamStopped);
        }
        self.diagnostics.set_health(AudioHealth::Paused);
        self.stream
            .as_ref()
            .ok_or(AudioError::StreamStopped)?
            .pause()
            .map_err(|error| {
                self.diagnostics.mark_failed();
                AudioError::StreamPause(error.to_string())
            })
    }

    pub fn stop(&mut self) -> Result<(), AudioError> {
        let pause_result = if self.diagnostics.health() == AudioHealth::Running {
            self.stream
                .as_ref()
                .map(|stream| stream.pause())
                .transpose()
                .map_err(|error| AudioError::StreamPause(error.to_string()))
        } else {
            Ok(None)
        };
        self.stream.take();
        self.producer.take();
        self.diagnostics.set_health(AudioHealth::Stopped);
        self.diagnostics.reset_clock();
        pause_result.map(|_| ())
    }

    pub fn reinitialize(&mut self) -> Result<(), AudioError> {
        self.stop()?;
        self.diagnostics.reset_generation();
        let (device, device_name, supported_config, config) = default_output_configuration()?;
        let stream_config = supported_config.config();
        let (producer, stream) =
            create_output(&device, &stream_config, config, self.diagnostics.clone())
                .inspect_err(|_| self.diagnostics.mark_failed())?;
        self.device = device;
        self.device_name = device_name;
        self.stream_config = stream_config;
        self.config = config;
        self.producer = Some(producer);
        self.stream = Some(stream);
        Ok(())
    }

    pub fn diagnostics(&self) -> AudioDiagnostics {
        self.diagnostics.snapshot()
    }
}

fn create_output(
    device: &Device,
    stream_config: &StreamConfig,
    config: OutputConfig,
    diagnostics: Arc<SharedDiagnostics>,
) -> Result<(HeapProd<f32>, Stream), AudioError> {
    let channels = usize::from(config.channels());
    let capacity_samples = queue_capacity_samples(config)?;
    let (producer, mut consumer) = HeapRb::<f32>::new(capacity_samples).split();
    let callback_diagnostics = diagnostics.clone();
    let error_diagnostics = diagnostics;
    let stream = device
        .build_output_stream_raw(
            stream_config,
            config.sample_format().cpal(),
            move |data, _| {
                render_output(data, &mut consumer, channels, &callback_diagnostics);
            },
            move |_| error_diagnostics.mark_failed(),
            Some(Duration::from_secs(1)),
        )
        .map_err(|error| AudioError::StreamBuild(error.to_string()))?;
    Ok((producer, stream))
}

fn queue_capacity_samples(config: OutputConfig) -> Result<usize, AudioError> {
    let channels = usize::from(config.channels());
    let capacity_frames = usize::try_from(config.sample_rate())
        .ok()
        .and_then(|rate| {
            rate.checked_mul(AUDIO_QUEUE_LATENCY_MILLIS as usize)
                .map(|frames| frames / 1_000)
        })
        .filter(|frames| *frames > 0)
        .ok_or(AudioError::UnsupportedOutputConfiguration)?;
    let capacity_samples = capacity_frames
        .checked_mul(channels)
        .ok_or(AudioError::UnsupportedOutputConfiguration)?;
    if capacity_samples
        .checked_mul(std::mem::size_of::<f32>())
        .is_none_or(|bytes| bytes > MAX_AUDIO_QUEUE_BYTES)
    {
        return Err(AudioError::UnsupportedOutputConfiguration);
    }
    Ok(capacity_samples)
}

fn render_output(
    data: &mut Data,
    consumer: &mut HeapCons<f32>,
    channel_count: usize,
    diagnostics: &SharedDiagnostics,
) {
    if diagnostics.health() != AudioHealth::Running {
        clear_output(data, diagnostics);
        return;
    }
    let callback_samples = match data.sample_format() {
        SampleFormat::F32 => data.as_slice_mut::<f32>().map(|output| {
            let missing = fill_f32(output, consumer);
            (output.len(), missing)
        }),
        SampleFormat::I16 => data.as_slice_mut::<i16>().map(|output| {
            let mut missing = 0;
            for sample in output.iter_mut() {
                *sample = match consumer.try_pop() {
                    Some(value) => to_i16(value),
                    None => {
                        missing += 1;
                        0
                    }
                };
            }
            (output.len(), missing)
        }),
        SampleFormat::U16 => data.as_slice_mut::<u16>().map(|output| {
            let mut missing = 0;
            for sample in output.iter_mut() {
                *sample = match consumer.try_pop() {
                    Some(value) => to_u16(value),
                    None => {
                        missing += 1;
                        32_768
                    }
                };
            }
            (output.len(), missing)
        }),
        _ => None,
    };
    if let Some((sample_count, missing_samples)) = callback_samples {
        if sample_count % channel_count != 0 {
            diagnostics.mark_failed();
            return;
        }
        let frames = sample_count / channel_count;
        diagnostics.record_rendered(frames);
        diagnostics.record_underrun(missing_samples, channel_count);
    } else {
        diagnostics.mark_failed();
    }
}

fn push_pcm(
    producer: &mut HeapProd<f32>,
    samples: &[f32],
    channel_count: u16,
    diagnostics: &SharedDiagnostics,
) -> Result<(), AudioError> {
    let channels = usize::from(channel_count);
    if samples.is_empty() || !samples.len().is_multiple_of(channels) {
        return Err(AudioError::InvalidPcm(
            "ring writes must contain complete interleaved frames",
        ));
    }
    if producer.vacant_len() < samples.len() {
        diagnostics.record_producer_full();
        return Err(AudioError::QueueFull);
    }
    if producer.push_slice(samples) != samples.len() {
        diagnostics.mark_failed();
        return Err(AudioError::OutputStreamFailed);
    }
    Ok(())
}

fn clear_output(data: &mut Data, diagnostics: &SharedDiagnostics) {
    let sample_count = match data.sample_format() {
        SampleFormat::F32 => data.as_slice_mut::<f32>().map(|samples| {
            samples.fill(0.0);
            samples.len()
        }),
        SampleFormat::I16 => data.as_slice_mut::<i16>().map(|samples| {
            samples.fill(0);
            samples.len()
        }),
        SampleFormat::U16 => data.as_slice_mut::<u16>().map(|samples| {
            samples.fill(32_768);
            samples.len()
        }),
        _ => None,
    };
    if sample_count.is_none() {
        diagnostics.mark_failed();
    }
}

fn fill_f32(output: &mut [f32], consumer: &mut HeapCons<f32>) -> usize {
    let mut missing = 0;
    for sample in output {
        *sample = match consumer.try_pop() {
            Some(value) => value.clamp(-1.0, 1.0),
            None => {
                missing += 1;
                0.0
            }
        };
    }
    missing
}

fn to_i16(sample: f32) -> i16 {
    let sample = sample.clamp(-1.0, 1.0);
    if sample <= -1.0 {
        i16::MIN
    } else {
        (sample * i16::MAX as f32).round() as i16
    }
}

fn to_u16(sample: f32) -> u16 {
    ((sample.clamp(-1.0, 1.0) * 0.5 + 0.5) * u16::MAX as f32).round() as u16
}

#[cfg(test)]
mod tests {
    use crate::device::OutputSampleFormat;

    use super::*;
    use ringbuf::traits::{Consumer, Producer, Split};

    #[test]
    fn ring_capacity_is_fixed_and_full_writes_backpressure() {
        let channels = 2;
        let capacity_frames = 4;
        let (mut producer, mut consumer) = HeapRb::<f32>::new(capacity_frames * channels).split();
        assert_eq!(producer.push_slice(&[0.25; 8]), 8);
        assert_eq!(producer.vacant_len(), 0);
        assert_eq!(producer.push_slice(&[0.5; 2]), 0);
        assert_eq!(consumer.try_pop(), Some(0.25));
        assert_eq!(producer.vacant_len(), 1);
    }

    #[test]
    fn full_queue_rejects_whole_write_and_counts_backpressure() {
        let (mut producer, _consumer) = HeapRb::<f32>::new(4).split();
        let diagnostics = SharedDiagnostics::new();
        assert_eq!(producer.push_slice(&[0.1; 4]), 4);

        assert!(matches!(
            push_pcm(&mut producer, &[0.2; 2], 2, &diagnostics),
            Err(AudioError::QueueFull)
        ));
        assert_eq!(diagnostics.snapshot().producer_full_events, 1);
        assert_eq!(producer.occupied_len(), 4);
    }

    #[test]
    fn conversion_clamps_finite_samples() {
        assert_eq!(to_i16(2.0), i16::MAX);
        assert_eq!(to_i16(-2.0), i16::MIN);
        assert_eq!(to_u16(1.0), u16::MAX);
        assert_eq!(to_u16(-1.0), 0);
    }

    #[test]
    fn callback_buffer_is_zero_filled_after_ring_underrun() {
        let (mut producer, mut consumer) = HeapRb::<f32>::new(4).split();
        assert_eq!(producer.push_slice(&[0.25, -0.5]), 2);
        let mut output = [1.0; 4];

        let missing = fill_f32(&mut output, &mut consumer);

        assert_eq!(output, [0.25, -0.5, 0.0, 0.0]);
        assert_eq!(missing, 2);
    }

    #[test]
    fn queue_capacity_matches_two_hundred_milliseconds() {
        let frames = u64::from(48_000_u32) * u64::from(AUDIO_QUEUE_LATENCY_MILLIS) / 1_000;
        let samples = frames * 2;
        assert_eq!(frames, 9_600);
        assert_eq!(
            samples * u64::from(std::mem::size_of::<f32>() as u32),
            76_800
        );
        assert_eq!(frames * 1_000_000_000 / u64::from(48_000_u32), 200_000_000);
        assert_eq!(
            queue_capacity_samples(OutputConfig::new(48_000, 2, OutputSampleFormat::F32))
                .expect("standard stereo rate"),
            19_200
        );
        assert!(
            queue_capacity_samples(OutputConfig::new(700_000, 2, OutputSampleFormat::F32)).is_err()
        );
    }
}
