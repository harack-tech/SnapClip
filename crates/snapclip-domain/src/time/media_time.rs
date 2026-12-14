use serde::{Deserialize, Serialize};

use super::TimeError;

#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct MediaTime(u64);

impl MediaTime {
    pub const ZERO: Self = Self(0);

    pub const fn from_nanos(nanos: u64) -> Self {
        Self(nanos)
    }

    pub fn from_signed_nanos(nanos: i128) -> Result<Self, TimeError> {
        if nanos < 0 {
            return Err(TimeError::NegativeTime);
        }
        let nanos = u64::try_from(nanos).map_err(|_| TimeError::Overflow)?;
        Ok(Self(nanos))
    }

    pub const fn as_nanos(self) -> u64 {
        self.0
    }

    pub fn checked_add(self, other: Self) -> Result<Self, TimeError> {
        self.0
            .checked_add(other.0)
            .map(Self)
            .ok_or(TimeError::Overflow)
    }

    pub fn checked_sub(self, other: Self) -> Result<Self, TimeError> {
        self.0
            .checked_sub(other.0)
            .map(Self)
            .ok_or(TimeError::NegativeTime)
    }
}
