mod frame_rate;
mod media_time;
mod stream_timestamp;

pub use frame_rate::FrameRate;
pub use media_time::MediaTime;
pub use stream_timestamp::{StreamPts, TimeBase};

use super::TimeError;

pub(super) fn round_u128_ratio_ties_even(
    numerator: u128,
    denominator: u128,
) -> Result<u128, TimeError> {
    if denominator == 0 {
        return Err(TimeError::InvalidRatio);
    }
    let quotient = numerator / denominator;
    let remainder = numerator % denominator;
    let doubled_remainder = remainder.checked_mul(2).ok_or(TimeError::Overflow)?;
    if doubled_remainder > denominator || (doubled_remainder == denominator && quotient % 2 == 1) {
        quotient.checked_add(1).ok_or(TimeError::Overflow)
    } else {
        Ok(quotient)
    }
}

pub(super) fn round_i128_ratio_ties_even(
    numerator: i128,
    denominator: i128,
) -> Result<i128, TimeError> {
    if denominator <= 0 {
        return Err(TimeError::InvalidRatio);
    }
    let quotient = numerator / denominator;
    let remainder = numerator % denominator;
    let doubled_remainder = remainder
        .checked_abs()
        .and_then(|value| value.checked_mul(2))
        .ok_or(TimeError::Overflow)?;
    if doubled_remainder > denominator || (doubled_remainder == denominator && quotient % 2 != 0) {
        quotient
            .checked_add(if numerator < 0 { -1 } else { 1 })
            .ok_or(TimeError::Overflow)
    } else {
        Ok(quotient)
    }
}
