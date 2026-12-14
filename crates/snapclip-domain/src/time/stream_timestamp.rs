use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize};

use super::{round_i128_ratio_ties_even, MediaTime, TimeError};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TimeBase {
    numerator: u32,
    denominator: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TimeBaseRepr {
    numerator: u32,
    denominator: u32,
}

impl<'de> Deserialize<'de> for TimeBase {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = TimeBaseRepr::deserialize(deserializer)?;
        Self::new(value.numerator, value.denominator).map_err(D::Error::custom)
    }
}

impl TimeBase {
    pub fn new(numerator: u32, denominator: u32) -> Result<Self, TimeError> {
        if numerator == 0 || denominator == 0 {
            return Err(TimeError::InvalidRatio);
        }
        Ok(Self {
            numerator,
            denominator,
        })
    }

    pub const fn numerator(self) -> u32 {
        self.numerator
    }

    pub const fn denominator(self) -> u32 {
        self.denominator
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StreamPts {
    pts: i64,
    time_base: TimeBase,
}

impl StreamPts {
    pub const fn new(pts: i64, time_base: TimeBase) -> Self {
        Self { pts, time_base }
    }

    pub const fn pts(self) -> i64 {
        self.pts
    }

    pub const fn time_base(self) -> TimeBase {
        self.time_base
    }

    pub fn to_media_time(self) -> Result<MediaTime, TimeError> {
        if self.pts < 0 {
            return Err(TimeError::NegativeTime);
        }
        let numerator = i128::from(self.pts)
            .checked_mul(i128::from(self.time_base.numerator))
            .and_then(|value| value.checked_mul(1_000_000_000))
            .ok_or(TimeError::Overflow)?;
        let nanos = round_i128_ratio_ties_even(numerator, i128::from(self.time_base.denominator))?;
        MediaTime::from_signed_nanos(nanos)
    }
}
