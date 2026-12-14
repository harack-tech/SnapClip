use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize};

use super::{round_u128_ratio_ties_even, MediaTime, TimeError};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(deny_unknown_fields)]
pub struct FrameRate {
    numerator: u32,
    denominator: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FrameRateRepr {
    numerator: u32,
    denominator: u32,
}

impl<'de> Deserialize<'de> for FrameRate {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = FrameRateRepr::deserialize(deserializer)?;
        Self::new(value.numerator, value.denominator).map_err(D::Error::custom)
    }
}

impl FrameRate {
    pub fn new(numerator: u32, denominator: u32) -> Result<Self, TimeError> {
        if numerator == 0 || denominator == 0 {
            return Err(TimeError::InvalidRatio);
        }
        let divisor = gcd(numerator, denominator);
        Ok(Self {
            numerator: numerator / divisor,
            denominator: denominator / divisor,
        })
    }

    pub const fn numerator(self) -> u32 {
        self.numerator
    }

    pub const fn denominator(self) -> u32 {
        self.denominator
    }

    pub fn time_at_frame(self, frame_index: u64) -> Result<MediaTime, TimeError> {
        let numerator = u128::from(frame_index)
            .checked_mul(u128::from(self.denominator))
            .and_then(|value| value.checked_mul(1_000_000_000))
            .ok_or(TimeError::Overflow)?;
        let nanos = round_u128_ratio_ties_even(numerator, u128::from(self.numerator))?;
        let nanos = i128::try_from(nanos).map_err(|_| TimeError::Overflow)?;
        MediaTime::from_signed_nanos(nanos)
    }
}

fn gcd(mut left: u32, mut right: u32) -> u32 {
    while right != 0 {
        let remainder = left % right;
        left = right;
        right = remainder;
    }
    left
}
