#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Rational {
    numerator: i64,
    denominator: i64,
}

impl Rational {
    pub(crate) fn from_parts(numerator: i64, denominator: i64) -> Option<Self> {
        (denominator != 0).then_some(Self {
            numerator,
            denominator,
        })
    }

    pub fn numerator(self) -> i64 {
        self.numerator
    }

    pub fn denominator(self) -> i64 {
        self.denominator
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum StreamKind {
    Video,
    Audio,
    Subtitle,
    Data,
    Attachment,
    Unknown,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DecoderAvailability {
    Available { name: String },
    Unavailable { codec_name: String },
    NotApplicable,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DisplayMatrix {
    pub values: [i32; 9],
    pub rotation_degrees: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct VideoInfo {
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub pixel_format: Option<String>,
    pub sample_aspect_ratio: Option<Rational>,
    pub display_aspect_ratio: Option<Rational>,
    pub average_frame_rate: Option<Rational>,
    pub real_frame_rate: Option<Rational>,
    pub display_matrix: Option<DisplayMatrix>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AudioInfo {
    pub sample_rate: Option<u32>,
    pub channel_count: Option<u16>,
    pub channel_layout: Option<String>,
    pub sample_format: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct StreamInfo {
    pub index: usize,
    pub kind: StreamKind,
    pub codec_name: String,
    pub decoder: DecoderAvailability,
    pub time_base: Option<Rational>,
    pub start_pts: Option<i64>,
    pub duration_pts: Option<i64>,
    pub bit_rate: Option<u64>,
    pub video: Option<VideoInfo>,
    pub audio: Option<AudioInfo>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MediaInfo {
    pub format_name: String,
    pub format_long_name: Option<String>,
    pub start_time_microseconds: Option<i64>,
    pub duration_microseconds: Option<i64>,
    pub bit_rate: Option<u64>,
    pub streams: Vec<StreamInfo>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StreamTimestamp {
    pts: i64,
    time_base: Rational,
}

impl StreamTimestamp {
    pub(crate) const fn new(pts: i64, time_base: Rational) -> Self {
        Self { pts, time_base }
    }

    pub const fn pts(self) -> i64 {
        self.pts
    }

    pub const fn time_base(self) -> Rational {
        self.time_base
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct VideoFrame {
    timestamp: Option<StreamTimestamp>,
    width: u32,
    height: u32,
    pixel_format: VideoPixelFormat,
    rgba: Vec<u8>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum VideoPixelFormat {
    Rgba8,
}

impl VideoFrame {
    pub(crate) const fn new(
        timestamp: Option<StreamTimestamp>,
        width: u32,
        height: u32,
        rgba: Vec<u8>,
    ) -> Self {
        Self {
            timestamp,
            width,
            height,
            pixel_format: VideoPixelFormat::Rgba8,
            rgba,
        }
    }

    pub const fn timestamp(&self) -> Option<StreamTimestamp> {
        self.timestamp
    }

    pub const fn width(&self) -> u32 {
        self.width
    }

    pub const fn height(&self) -> u32 {
        self.height
    }

    pub const fn pixel_format(&self) -> VideoPixelFormat {
        self.pixel_format
    }

    pub fn rgba(&self) -> &[u8] {
        &self.rgba
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OutputChannelLayout {
    Mono,
    Stereo,
}

impl OutputChannelLayout {
    pub const fn channel_count(self) -> u16 {
        match self {
            Self::Mono => 1,
            Self::Stereo => 2,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct AudioChunk {
    timestamp: Option<StreamTimestamp>,
    sample_rate: u32,
    channel_count: u16,
    sample_frames: usize,
    samples: Vec<f32>,
}

impl AudioChunk {
    pub(crate) const fn new(
        timestamp: Option<StreamTimestamp>,
        sample_rate: u32,
        channel_count: u16,
        sample_frames: usize,
        samples: Vec<f32>,
    ) -> Self {
        Self {
            timestamp,
            sample_rate,
            channel_count,
            sample_frames,
            samples,
        }
    }

    pub const fn timestamp(&self) -> Option<StreamTimestamp> {
        self.timestamp
    }

    pub const fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub const fn channel_count(&self) -> u16 {
        self.channel_count
    }

    pub const fn sample_frames(&self) -> usize {
        self.sample_frames
    }

    pub fn samples(&self) -> &[f32] {
        &self.samples
    }
}

#[cfg(test)]
mod tests {
    use super::Rational;

    #[test]
    fn rational_rejects_zero_denominator_and_preserves_signed_values() {
        assert!(Rational::from_parts(1, 0).is_none());
        assert_eq!(
            Rational::from_parts(-3, 2),
            Some(Rational {
                numerator: -3,
                denominator: 2,
            })
        );
    }
}
