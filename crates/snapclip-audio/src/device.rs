use cpal::{
    traits::{DeviceTrait, HostTrait},
    Device, SampleFormat, SupportedStreamConfig, SupportedStreamConfigRange,
};

use crate::AudioError;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OutputSampleFormat {
    F32,
    I16,
    U16,
}

impl OutputSampleFormat {
    pub(crate) fn from_cpal(format: SampleFormat) -> Option<Self> {
        match format {
            SampleFormat::F32 => Some(Self::F32),
            SampleFormat::I16 => Some(Self::I16),
            SampleFormat::U16 => Some(Self::U16),
            _ => None,
        }
    }

    pub(crate) const fn cpal(self) -> SampleFormat {
        match self {
            Self::F32 => SampleFormat::F32,
            Self::I16 => SampleFormat::I16,
            Self::U16 => SampleFormat::U16,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct OutputConfig {
    sample_rate: u32,
    channels: u16,
    sample_format: OutputSampleFormat,
}

impl OutputConfig {
    pub(crate) const fn new(
        sample_rate: u32,
        channels: u16,
        sample_format: OutputSampleFormat,
    ) -> Self {
        Self {
            sample_rate,
            channels,
            sample_format,
        }
    }

    pub const fn sample_rate(self) -> u32 {
        self.sample_rate
    }

    pub const fn channels(self) -> u16 {
        self.channels
    }

    pub const fn sample_format(self) -> OutputSampleFormat {
        self.sample_format
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SupportedOutputConfig {
    channels: u16,
    min_sample_rate: u32,
    max_sample_rate: u32,
    sample_format: Option<OutputSampleFormat>,
}

impl SupportedOutputConfig {
    pub const fn channels(self) -> u16 {
        self.channels
    }

    pub const fn min_sample_rate(self) -> u32 {
        self.min_sample_rate
    }

    pub const fn max_sample_rate(self) -> u32 {
        self.max_sample_rate
    }

    pub const fn sample_format(self) -> Option<OutputSampleFormat> {
        self.sample_format
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AudioDeviceInfo {
    name: String,
    supported_output_configs: Vec<SupportedOutputConfig>,
    selected_config: Option<OutputConfig>,
}

impl AudioDeviceInfo {
    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn supported_output_configs(&self) -> &[SupportedOutputConfig] {
        &self.supported_output_configs
    }

    pub const fn selected_config(&self) -> Option<OutputConfig> {
        self.selected_config
    }

    pub(crate) fn from_device(
        device: &Device,
        name: String,
        selected_config: Option<OutputConfig>,
    ) -> Result<Self, AudioError> {
        let configs = device
            .supported_output_configs()
            .map_err(|error| AudioError::DeviceEnumeration(error.to_string()))?
            .map(SupportedOutputConfig::from)
            .collect();
        Ok(Self {
            name,
            supported_output_configs: configs,
            selected_config,
        })
    }
}

pub fn enumerate_output_devices() -> Result<Vec<AudioDeviceInfo>, AudioError> {
    let host = cpal::default_host();
    let devices = host
        .output_devices()
        .map_err(|error| AudioError::DeviceEnumeration(error.to_string()))?;
    devices
        .map(|device| {
            let name = device
                .description()
                .map_err(|error| AudioError::DeviceEnumeration(error.to_string()))?;
            AudioDeviceInfo::from_device(&device, name.name().to_owned(), None)
        })
        .collect()
}

pub(crate) fn default_output_configuration(
) -> Result<(Device, String, SupportedStreamConfig, OutputConfig), AudioError> {
    let host = cpal::default_host();
    let device = host
        .default_output_device()
        .ok_or(AudioError::NoDefaultOutputDevice)?;
    let name = device
        .description()
        .map_err(|error| AudioError::DeviceConfiguration(error.to_string()))?;
    let default = device
        .default_output_config()
        .map_err(|error| AudioError::DeviceConfiguration(error.to_string()))?;
    let native_rate = default.sample_rate();
    let supported = device
        .supported_output_configs()
        .map_err(|error| AudioError::DeviceConfiguration(error.to_string()))?;
    let mut candidates = Vec::new();
    for range in supported {
        let Some(sample_format) = OutputSampleFormat::from_cpal(range.sample_format()) else {
            continue;
        };
        let channels = range.channels();
        if !(1..=2).contains(&channels)
            || native_rate < range.min_sample_rate()
            || native_rate > range.max_sample_rate()
        {
            continue;
        }
        let config = range.with_sample_rate(native_rate);
        candidates.push((
            OutputConfig::new(native_rate, channels, sample_format),
            config,
        ));
    }

    let selected =
        choose_configuration(&candidates).ok_or(AudioError::UnsupportedOutputConfiguration)?;
    Ok((
        device,
        name.name().to_owned(),
        selected.1.clone(),
        selected.0,
    ))
}

fn choose_configuration(
    candidates: &[(OutputConfig, SupportedStreamConfig)],
) -> Option<&(OutputConfig, SupportedStreamConfig)> {
    candidates.iter().min_by_key(|(config, _)| {
        let channel_rank = if config.channels == 2 { 0 } else { 1 };
        let format_rank = match config.sample_format {
            OutputSampleFormat::F32 => 0,
            OutputSampleFormat::I16 => 1,
            OutputSampleFormat::U16 => 2,
        };
        (channel_rank, format_rank)
    })
}

impl From<SupportedStreamConfigRange> for SupportedOutputConfig {
    fn from(config: SupportedStreamConfigRange) -> Self {
        Self {
            channels: config.channels(),
            min_sample_rate: config.min_sample_rate(),
            max_sample_rate: config.max_sample_rate(),
            sample_format: OutputSampleFormat::from_cpal(config.sample_format()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(
        channels: u16,
        sample_rate: u32,
        format: OutputSampleFormat,
    ) -> (OutputConfig, SupportedStreamConfig) {
        let output = OutputConfig::new(sample_rate, channels, format);
        let native = cpal::SupportedStreamConfig::new(
            channels,
            sample_rate,
            cpal::SupportedBufferSize::Unknown,
            format.cpal(),
        );
        (output, native)
    }

    #[test]
    fn prefers_stereo_then_f32_at_the_native_rate() {
        let candidates = [
            config(2, 48_000, OutputSampleFormat::I16),
            config(1, 48_000, OutputSampleFormat::F32),
            config(2, 48_000, OutputSampleFormat::F32),
            config(2, 44_100, OutputSampleFormat::F32),
        ];
        let selected = choose_configuration(&candidates).expect("supported config");
        assert_eq!(
            selected.0,
            OutputConfig::new(48_000, 2, OutputSampleFormat::F32)
        );
    }

    #[test]
    fn reports_no_supported_mono_or_stereo_format() {
        assert!(choose_configuration(&[]).is_none());
    }
}
