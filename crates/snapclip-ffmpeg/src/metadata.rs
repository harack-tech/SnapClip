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
